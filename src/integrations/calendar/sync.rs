use super::{
    db,
    events::{self, Event},
    google::{self, Google},
    tasks, Connection,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::collections::HashSet;

pub async fn review(c: &mut Connection, id: i64, state: &str, message: &str) -> Result<(), String> {
    sqlx::query("UPDATE calendar_changes SET state=?,last_error=?,review_required=1,revision=revision+1,retry_at=NULL WHERE event_id=?")
        .bind(state).bind(message).bind(id).execute(&mut *c).await.map_err(db)?;
    events::bump(c, id).await
}

pub async fn incoming(c: &mut Connection, source: i64, item: &Value) -> Result<(), String> {
    let id = item["id"]
        .as_str()
        .ok_or("Google returned an event without an identifier.")?;
    let old: Option<Event> =
        sqlx::query_as("SELECT * FROM calendar_schedule WHERE source_id=? AND google_event_id=?")
            .bind(source)
            .bind(id)
            .fetch_optional(&mut *c)
            .await
            .map_err(db)?;
    let cancelled = item["status"] == "cancelled";
    if old.is_none() && cancelled && item["recurringEventId"].is_null() {
        return Ok(());
    }
    if let Some(event) = &old {
        if event.etag.is_some() && event.etag.as_deref() == item["etag"].as_str() && !cancelled {
            return Ok(());
        }
        if cancelled && event.body["status"] == "cancelled" && event.pending.is_none() {
            return Ok(());
        }
    }
    let local = events::save_remote(c, source, item).await?;
    let Some(event) = old else { return Ok(()) };
    if event.pending.is_some() {
        let delivered = matches!(event.pending.as_deref(), Some("uncertain" | "sending"))
            && !cancelled
            && event.action.as_deref() != Some("delete")
            && events::patch(&event.body, Some(item)) == json!({});
        if delivered {
            events::discard(c, local).await?;
        } else if cancelled && event.action.as_deref() == Some("delete") {
            tasks::unlink(c, &event, false).await?;
            events::discard(c, local).await?;
        } else {
            review(c, local, "conflict", google::CONFLICT).await?;
        }
        return Ok(());
    }
    if cancelled {
        tasks::unlink(c, &event, true).await?;
    } else if let (Some(task), Some("deadline")) = (event.task_id, event.kind.as_deref()) {
        let mut savepoint = sqlx::Connection::begin(&mut *c).await.map_err(db)?;
        match tasks::apply_deadline(&mut savepoint, task, item).await {
            Ok(()) => savepoint.commit().await.map_err(db)?,
            Err(message) => {
                savepoint.rollback().await.map_err(db)?;
                events::queue(c, local, "update", &event.body, true).await?;
                review(c, local, "conflict", &message).await?;
            }
        }
    }
    Ok(())
}

async fn pull(pool: &SqlitePool, api: &Google<'_>, source: &Source) -> Result<(), String> {
    let mut full = source.token.is_none();
    let (items, token) = match api.changes(&source.key, source.token.as_deref()).await {
        Err(e) if e == google::EXPIRED => {
            full = true;
            api.changes(&source.key, None).await?
        }
        other => other?,
    };
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    let selected: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM calendar_sources WHERE id=? AND selected)")
            .bind(source.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
    if !selected {
        return Ok(());
    }
    if full {
        let present: HashSet<_> = items.iter().filter_map(|i| i["id"].as_str()).collect();
        let previous: Vec<String> = sqlx::query_scalar(
            "SELECT google_event_id FROM calendar_events WHERE source_id=? AND state='active'",
        )
        .bind(source.id)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        for id in previous {
            if !present.contains(id.as_str()) {
                incoming(&mut tx, source.id, &json!({"id":id,"status":"cancelled"})).await?;
            }
        }
    }
    for item in &items {
        incoming(&mut tx, source.id, item).await?;
    }
    sqlx::query("UPDATE calendar_sources SET sync_token=?,last_sync_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?")
        .bind(token).bind(source.id).execute(&mut *tx).await.map_err(db)?;
    tx.commit().await.map_err(db)
}

#[derive(sqlx::FromRow)]
struct Source {
    id: i64,
    key: String,
    token: Option<String>,
    access_role: String,
}

async fn send(api: &Google<'_>, source: &Source, event: &Event) -> Result<Value, String> {
    let action = event.action.as_deref().ok_or("Missing calendar action.")?;
    if action != "delete" && action != "respond" {
        events::validate(&event.body)?;
    }
    api.send(
        &source.key,
        &event.google_event_id,
        action,
        &event.body,
        event.remote_json.as_ref(),
        event.etag.as_deref(),
    )
    .await
}

// Resolve a new exception by its original wall time before editing Google's instance.
// Persist the real instance ID so an interrupted write can use normal conflict handling.
async fn bind_instance(
    pool: &SqlitePool,
    api: &Google<'_>,
    source: &Source,
    event: &Event,
) -> Result<Option<Event>, String> {
    let instance = &event.body["_instance"];
    let series = instance["series"]
        .as_str()
        .ok_or("Invalid meeting series.")?;
    let original = instance["original"]
        .as_str()
        .ok_or("Missing occurrence time.")?;
    let master = api.fetch(&source.key, series).await?;
    let remote = api.instance(&source.key, series, original).await?;
    let remote_id = remote["id"]
        .as_str()
        .ok_or("Missing instance identifier.")?;
    let moved = match (
        events::stamp(&remote["start"]),
        events::stamp(&remote["originalStartTime"]),
    ) {
        (Some(s), Some(t)) if s.len() > 10 => events::instant(s)? != events::instant(t)?,
        (s, t) => s != t,
    };
    let conflict = master["etag"] != instance["etag"]
        || moved
        || remote["status"] == "cancelled"
        || ["summary", "attendees", "location", "description"]
            .iter()
            .any(|key| remote[key] != master[key]);
    let mut tx = pool.begin().await.map_err(db)?;
    let existing: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM calendar_events WHERE source_id=? AND google_event_id=?",
    )
    .bind(source.id)
    .bind(remote_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    if let Some(id) = existing {
        let existing_event = events::get(&mut tx, id).await?;
        if existing_event.pending.is_some() {
            return Err("Resolve the existing occurrence change first.".into());
        }
        sqlx::query("UPDATE calendar_changes SET event_id=? WHERE event_id=?")
            .bind(id)
            .bind(event.id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        events::discard(&mut tx, event.id).await?;
    } else {
        sqlx::query("UPDATE calendar_events SET google_event_id=? WHERE id=?")
            .bind(remote_id)
            .bind(event.id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    let id = events::save_remote(&mut tx, source.id, &remote).await?;
    let mut local = event.body.clone();
    if let Some(object) = local.as_object_mut() {
        object.remove("_instance");
    }
    local["recurringEventId"] = json!(series);
    local["originalStartTime"] = remote["originalStartTime"].clone();
    sqlx::query(
        "UPDATE calendar_changes SET payload_json=?,base_json=?,base_etag=? WHERE event_id=?",
    )
    .bind(local)
    .bind(&remote)
    .bind(remote["etag"].as_str())
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let result = if conflict {
        review(&mut tx, id, "conflict", google::CONFLICT).await?;
        None
    } else {
        Some(events::get(&mut tx, id).await?)
    };
    tx.commit().await.map_err(db)?;
    Ok(result)
}

async fn deliver(
    pool: &SqlitePool,
    api: &Google<'_>,
    source: &Source,
    event: Event,
) -> Result<(), String> {
    let claimed = sqlx::query(
        "UPDATE calendar_changes SET state='sending',attempts=attempts+1
        WHERE event_id=? AND state='queued' AND EXISTS(
          SELECT 1 FROM calendar_events e JOIN calendar_sources s ON s.id=e.source_id
          WHERE e.id=? AND e.revision=? AND s.selected=1)",
    )
    .bind(event.id)
    .bind(event.id)
    .bind(event.revision)
    .execute(pool)
    .await
    .map_err(db)?;
    if claimed.rows_affected() == 0 {
        return Ok(());
    }
    let event = if event.body.get("_instance").is_some() {
        match bind_instance(pool, api, source, &event).await {
            Ok(Some(bound)) => bound,
            Ok(None) => return Ok(()),
            Err(message) => {
                review(
                    &mut *pool.acquire().await.map_err(db)?,
                    event.id,
                    "blocked",
                    &message,
                )
                .await?;
                return Ok(());
            }
        }
    } else {
        event
    };
    let result = send(api, source, &event).await;
    let latest = if matches!(
        result.as_ref().err().map(String::as_str),
        Some(google::CONFLICT | google::MISSING | google::EXPIRED)
    ) {
        match api.fetch(&source.key, &event.google_event_id).await {
            Ok(body) => Some(body),
            Err(error) if error == google::MISSING || error == google::EXPIRED => {
                Some(json!({"id":event.google_event_id,"status":"cancelled"}))
            }
            Err(error) => {
                review(
                    &mut *pool.acquire().await.map_err(db)?,
                    event.id,
                    "uncertain",
                    &error,
                )
                .await?;
                return Err(error);
            }
        }
    } else {
        None
    };
    let mut tx = pool.begin().await.map_err(db)?;
    match result {
        Ok(body) => {
            let actual = events::save_remote(&mut tx, source.id, &body).await?;
            if actual != event.id {
                return Err("Google returned a different event ID.".into());
            }
            if event.action.as_deref() == Some("delete") {
                tasks::unlink(&mut tx, &event, false).await?;
            }
            events::discard(&mut tx, event.id).await?;
        }
        Err(e) if e == google::LIMITED || e == google::AUTH => {
            sqlx::query("UPDATE calendar_changes SET state='queued',last_error=?,retry_at=datetime('now',printf('+%d seconds',min(3600, 15 << min(attempts,8)))) WHERE event_id=?")
            .bind(&e).bind(event.id).execute(&mut *tx).await.map_err(db)?;
            tx.commit().await.map_err(db)?;
            return Err(e);
        }
        Err(e) => {
            if let Some(remote) = latest {
                events::save_remote(&mut tx, source.id, &remote).await?;
            }
            let state = match e.as_str() {
                google::NETWORK => "uncertain",
                google::CONFLICT | google::MISSING | google::EXPIRED => "conflict",
                _ => "blocked",
            };
            review(&mut tx, event.id, state, &e).await?;
        }
    }
    tx.commit().await.map_err(db)
}

pub async fn run(pool: &SqlitePool, api: &Google<'_>) -> Result<(), String> {
    sqlx::query("UPDATE calendar_changes SET state='uncertain',review_required=1,last_error='Interrupted delivery. Verify before retrying.' WHERE state='sending'")
        .execute(pool).await.map_err(db)?;
    let calendars = api.sources().await?;
    let mut tx = pool.begin().await.map_err(db)?;
    google::store_sources(&mut tx, &calendars).await?;
    let sources:Vec<Source>=sqlx::query_as("SELECT id,google_calendar_id AS key,sync_token AS token,access_role FROM calendar_sources WHERE selected=1")
        .fetch_all(&mut *tx).await.map_err(db)?;
    tx.commit().await.map_err(db)?;
    let mut problem = None;
    for source in sources {
        if source.access_role == "unavailable" {
            problem =
                Some("A selected calendar is no longer accessible. Check Integrations.".into());
            continue;
        }
        if let Err(error) = pull(pool, api, &source).await {
            if error == google::AUTH || error == google::LIMITED || error == google::NETWORK {
                return Err(error);
            }
            problem = Some(error);
            continue;
        }
        if !events::writable(&source.access_role) {
            continue;
        }
        let ready:Vec<Event>=sqlx::query_as("SELECT s.* FROM calendar_schedule s JOIN calendar_changes c ON c.id=s.change_id
           WHERE s.source_id=? AND s.pending='queued' AND (c.retry_at IS NULL OR c.retry_at<=datetime('now'))
           AND NOT EXISTS(SELECT 1 FROM calendar_changes parent WHERE parent.operation_key=json_extract(c.payload_json,'$._depends'))
           ORDER BY c.id LIMIT 100").bind(source.id).fetch_all(pool).await.map_err(db)?;
        let more = ready.len() == 100 || ready.iter().any(|e| e.body["recurrence"].is_array());
        for item in ready {
            deliver(pool, api, &source, item).await?;
        }
        if more {
            super::WAKE.notify_one();
        }
    }
    problem.map_or(Ok(()), Err)
}
