use super::{
    db,
    events::{self, Event},
    tasks, Connection,
};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    source_id: i64,
    id: Option<i64>,
    revision: Option<i64>,
    task_id: Option<i64>,
    action: String,
    body: Value,
    scope: String,
    original: Option<String>,
    cutoff: Option<String>,
    response: Option<String>,
}

async fn check_source(c: &mut Connection, id: i64) -> Result<(), String> {
    let role: Option<String> =
        sqlx::query_scalar("SELECT access_role FROM calendar_sources WHERE selected=1 AND id=?")
            .bind(id)
            .fetch_optional(c)
            .await
            .map_err(db)?;
    if !role.as_deref().is_some_and(events::writable) {
        return Err("Select an editable calendar.".into());
    }
    Ok(())
}

async fn create(
    c: &mut Connection,
    input: &Edit,
    body: &Value,
    review: bool,
) -> Result<i64, String> {
    events::validate(body)?;
    let id = events::draft(c, input.source_id).await?;
    if let Some(task) = input.task_id {
        crate::integrations::require_active_task(c, task).await?;
        if body["start"]["dateTime"].is_null() || body["recurrence"].is_array() {
            return Err("Choose a timed work session.".into());
        }
        tasks::link(c, id, task, "session").await?;
    }
    events::queue(c, id, "create", body, review).await?;
    Ok(id)
}

fn truncate(body: &Value, until: &str) -> Result<Value, String> {
    let rules = body["recurrence"]
        .as_array()
        .ok_or("Missing repeat schedule.")?;
    if rules.len() != 1
        || !matches!(until.len(), 8 | 16)
        || !until
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, 'T' | 'Z'))
    {
        return Err("This custom repeat schedule cannot be split safely.".into());
    }
    let rule = rules[0]
        .as_str()
        .filter(|s| s.starts_with("RRULE:"))
        .ok_or("Missing repeat rule.")?;
    let parts: Vec<_> = rule
        .split(';')
        .filter(|s| !s.starts_with("COUNT=") && !s.starts_with("UNTIL="))
        .collect();
    let mut result = body.clone();
    result["recurrence"] = json!([format!("{};UNTIL={until}", parts.join(";"))]);
    Ok(result)
}

pub async fn save(c: &mut Connection, input: Edit) -> Result<(), String> {
    check_source(c, input.source_id).await?;
    let fields = events::patch(&input.body, None);
    let Some(id) = input.id else {
        if input.action != "create" {
            return Err("Choose an event to edit.".into());
        }
        create(c, &input, &fields, false).await?;
        return Ok(());
    };
    let old = events::get(c, id).await?;
    if old.source_id != input.source_id || Some(old.revision) != input.revision {
        return Err("This event changed. Reopen it and try again.".into());
    }
    if matches!(
        old.pending.as_deref(),
        Some("conflict" | "uncertain" | "sending")
    ) {
        return Err("Resolve the pending change first.".into());
    }
    let mut body = old.body.clone();
    let notify = events::guests(&body);
    let deleting = input.action == "delete";
    if input.action == "respond" {
        if body["organizer"]["self"] == true || input.scope == "following" {
            return Err("Choose one invitation or the whole series.".into());
        }
        let status = input
            .response
            .as_deref()
            .filter(|s| matches!(*s, "accepted" | "tentative" | "declined"))
            .ok_or("Invalid invitation response.")?;
        let me = body["attendees"]
            .as_array_mut()
            .and_then(|guests| guests.iter_mut().find(|g| g["self"] == true))
            .ok_or("You are not a guest of this event.")?;
        me["responseStatus"] = json!(status);
        if input.scope == "occurrence" {
            events::times(&fields)?;
            body["start"] = fields["start"].clone();
            body["end"] = fields["end"].clone();
        }
    } else {
        if !matches!(input.action.as_str(), "delete" | "update")
            || body["organizer"]["self"] == false
            || body["locked"] == true
        {
            return Err("Only the organizer can change this meeting.".into());
        }
        if !deleting {
            for (key, v) in fields.as_object().ok_or("Invalid event.")? {
                body[key] = v.clone();
            }
            events::validate(&body)?;
        }
    }
    match input.scope.as_str() {
        "occurrence" | "following" => {
            let original = input.original.as_deref().ok_or("Choose an occurrence.")?;
            if old.body["recurrence"]
                .as_array()
                .is_none_or(|v| v.is_empty())
                || old.pending.is_some()
            {
                return Err("Sync the series before editing an occurrence.".into());
            }
            if original.len() == 10 {
                events::day(original)?;
            } else {
                events::instant(original)?;
            }
            if input.scope == "occurrence" {
                let duplicate:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM calendar_schedule WHERE source_id=?
                    AND json_extract(body,'$._instance.series')=? AND json_extract(body,'$._instance.original')=?)")
                    .bind(input.source_id).bind(&old.google_event_id).bind(original).fetch_one(&mut *c).await.map_err(db)?;
                if duplicate {
                    return Err("This occurrence already has a pending change.".into());
                }
                let instance = events::draft(c, input.source_id).await?;
                body.as_object_mut()
                    .ok_or("Invalid meeting.")?
                    .remove("recurrence");
                body["_instance"] =
                    json!({"series":old.google_event_id,"etag":old.etag,"original":original});
                events::queue(c, instance, &input.action, &body, notify).await?;
                set_scope(c, instance, &input).await?;
            } else {
                let prior = truncate(
                    &old.body,
                    input.cutoff.as_deref().ok_or("Missing series boundary.")?,
                )?;
                events::queue(c, id, "update", &prior, notify || events::guests(&body)).await?;
                set_scope(c, id, &input).await?;
                if !deleting {
                    let parent: String = sqlx::query_scalar(
                        "SELECT operation_key FROM calendar_changes WHERE event_id=?",
                    )
                    .bind(id)
                    .fetch_one(&mut *c)
                    .await
                    .map_err(db)?;
                    let mut next = events::patch(&body, None);
                    next["_depends"] = json!(parent);
                    create(c, &input, &next, notify).await?;
                }
            }
        }
        "series" | "event" => {
            if deleting {
                if old.kind.as_deref() == Some("deadline") {
                    tasks::unlink(c, &old, true).await?;
                }
                events::delete(c, &old, notify).await?;
            } else {
                if let (Some(task), Some("deadline")) = (old.task_id, old.kind.as_deref()) {
                    tasks::apply_deadline(c, task, &body).await?;
                }
                events::queue(c, id, &input.action, &body, notify).await?;
                if input.scope == "series" {
                    set_scope(c, id, &input).await?;
                }
            }
        }
        _ => return Err("Choose how much of this series to edit.".into()),
    }
    Ok(())
}
async fn set_scope(c: &mut Connection, id: i64, input: &Edit) -> Result<(), String> {
    sqlx::query("UPDATE calendar_changes SET scope=?,occurrence_key=? WHERE event_id=?")
        .bind(&input.scope)
        .bind(&input.original)
        .bind(id)
        .execute(c)
        .await
        .map_err(db)?;
    Ok(())
}

async fn accept_remote(c: &mut Connection, event: &Event) -> Result<(), String> {
    if event.action.as_deref() == Some("delete") && event.task_id.is_some() {
        tasks::unlink(c, event, true).await?;
    } else if let (Some(task), Some("deadline")) = (event.task_id, event.kind.as_deref()) {
        if let Some(remote) = &event.remote_json {
            if remote["status"] == "cancelled" {
                tasks::unlink(c, event, true).await?;
            } else if let Err(e) = tasks::apply_deadline(c, task, remote).await {
                return Err(format!(
                    "The Google date cannot be applied. Keep your local deadline instead. {e}"
                ));
            }
        } else {
            tasks::unlink(c, event, true).await?;
        }
    }
    let children:Vec<i64>=sqlx::query_scalar("SELECT event_id FROM calendar_changes WHERE json_extract(payload_json,'$._depends')=(SELECT operation_key FROM calendar_changes WHERE event_id=?)").bind(event.id).fetch_all(&mut *c).await.map_err(db)?;
    for id in children {
        events::discard(c, id).await?;
    }
    events::discard(c, event.id).await
}

pub async fn resolve(
    c: &mut Connection,
    id: i64,
    revision: i64,
    local: bool,
) -> Result<(), String> {
    let e = events::get(c, id).await?;
    if e.revision != revision
        || !(matches!(
            e.pending.as_deref(),
            Some("review" | "blocked" | "uncertain" | "conflict")
        ) || (!local && e.pending.as_deref() == Some("queued")))
    {
        return Err("Refresh the comparison before deciding.".into());
    }
    if !local {
        return accept_remote(c, &e).await;
    }
    check_source(c, e.source_id).await?;
    let connected: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM calendar_account WHERE state='connected')")
            .fetch_one(&mut *c)
            .await
            .map_err(db)?;
    if !connected {
        return Err("Reconnect the original account before approving changes.".into());
    }
    let conflict = e.pending.as_deref() == Some("conflict");
    if e.remote_json
        .as_ref()
        .is_some_and(|b| b["status"] == "cancelled")
    {
        if e.action.as_deref() == Some("respond") {
            return Err("The organizer cancelled this invitation. Discard the reply.".into());
        }
        if e.action.as_deref() == Some("delete") {
            return accept_remote(c, &e).await;
        }
        sqlx::query("UPDATE calendar_events SET google_event_id=?,etag=NULL,remote_json=NULL,state='draft' WHERE id=?")
          .bind(uuid::Uuid::new_v4().simple().to_string()).bind(id).execute(&mut *c).await.map_err(db)?;
    }
    let state = if conflict
        && (events::guests(&e.body) || e.remote_json.as_ref().is_some_and(events::guests))
    {
        "review"
    } else {
        "queued"
    };
    sqlx::query("UPDATE calendar_changes SET state=?,last_error=NULL,retry_at=NULL,revision=revision+1,
       base_json=(SELECT remote_json FROM calendar_events WHERE id=event_id),
       base_etag=(SELECT etag FROM calendar_events WHERE id=event_id),
       action=CASE WHEN (SELECT state FROM calendar_events WHERE id=event_id)='draft' AND json_extract(payload_json,'$._instance') IS NULL THEN 'create'
                   WHEN action='create' AND (SELECT state FROM calendar_events WHERE id=event_id)='active' THEN 'update' ELSE action END
       WHERE event_id=?").bind(state).bind(id).execute(&mut *c).await.map_err(db)?;
    events::bump(c, id).await
}
