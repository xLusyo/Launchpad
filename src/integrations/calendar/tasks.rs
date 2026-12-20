use super::{
    db,
    events::{self, Event},
    Connection,
};
use chrono::{Local, Utc};
use serde_json::{json, Value};

async fn today(c: &mut Connection) -> Result<String, String> {
    let zone: Option<String> = sqlx::query_scalar("SELECT timezone FROM app_settings WHERE id=1")
        .fetch_one(c)
        .await
        .map_err(db)?;
    Ok(match zone.and_then(|s| s.parse::<chrono_tz::Tz>().ok()) {
        Some(z) => Utc::now().with_timezone(&z).date_naive(),
        None => Local::now().date_naive(),
    }
    .to_string())
}

pub fn deadline(title: &str, due: &str, done: bool) -> Result<Value, String> {
    let next = events::day(due)?
        .succ_opt()
        .filter(|d| d.to_string().len() == 10)
        .ok_or("Deadline is outside the calendar range.")?;
    let summary = if done {
        format!("✓ Completed · {title}")
    } else {
        title.into()
    };
    Ok(
        json!({"summary":summary,"start":{"date":due},"end":{"date":next.to_string()},"transparency":"transparent"}),
    )
}

pub async fn link(c: &mut Connection, event: i64, task: i64, kind: &str) -> Result<(), String> {
    sqlx::query("INSERT INTO calendar_task_links(event_id,task_id,kind) VALUES(?,?,?)")
        .bind(event)
        .bind(task)
        .bind(kind)
        .execute(c)
        .await
        .map_err(db)?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Target {
    task: i64,
    title: String,
    due: Option<String>,
    done: bool,
    source: Option<i64>,
    event: Option<i64>,
    enabled: bool,
    active: bool,
}
pub async fn reconcile(c: &mut Connection) -> Result<(), String> {
    let connected: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM calendar_account)")
        .fetch_one(&mut *c)
        .await
        .map_err(db)?;
    if !connected {
        return Ok(());
    }
    let today = today(c).await?;
    let rows:Vec<Target>=sqlx::query_as("WITH targets AS (
        SELECT t.id task,t.title,t.due_date due,t.completed_at IS NOT NULL done,
           coalesce(ls.source_id,(SELECT id FROM calendar_sources WHERE is_default=1)) source,
           l.event_id event,a.id IS NOT NULL active,
           (coalesce(ts.sync_mode,'inherit')='always' OR
           (coalesce(ts.sync_mode,'inherit')='inherit' AND coalesce(ls.sync_deadlines,0))) AND
           NOT coalesce(ts.deadline_unlinked,0) enabled
        FROM project_tasks t LEFT JOIN active_project_tasks a ON a.id=t.id
        LEFT JOIN calendar_list_settings ls ON ls.list_id=t.list_id
        LEFT JOIN calendar_task_settings ts ON ts.task_id=t.id
        LEFT JOIN calendar_task_links l ON l.task_id=t.id AND l.kind='deadline'
        WHERE t.due_date IS NOT NULL OR l.event_id IS NOT NULL)
        SELECT t.* FROM targets t LEFT JOIN calendar_schedule e ON e.id=t.event
        WHERE (event IS NULL AND active AND enabled AND due>=? AND EXISTS (
            SELECT 1 FROM calendar_sources s WHERE s.id=t.source AND s.selected
            AND s.access_role IN ('owner','writer','writerWithoutPrivateAccess')))
           OR (event IS NOT NULL AND (NOT active OR NOT enabled OR due IS NULL OR e.action='delete'
           OR json_extract(e.body,'$.start.date') IS NOT due
           OR json_extract(e.body,'$.summary') IS NOT (CASE WHEN done THEN '✓ Completed · ' ELSE '' END)||title))")
        .bind(&today).fetch_all(&mut *c).await.map_err(db)?;
    let mut remove:Vec<Event>=sqlx::query_as("SELECT e.* FROM calendar_schedule e LEFT JOIN active_project_tasks t ON t.id=e.task_id
      WHERE e.kind='session' AND (t.id IS NULL OR t.completed_at IS NOT NULL) AND e.action IS NOT 'delete'
      AND julianday(json_extract(e.body,'$.start.dateTime'))>julianday('now')").fetch_all(&mut *c).await.map_err(db)?;
    for row in rows {
        let existing = match row.event {
            Some(id) => Some(events::get(c, id).await?),
            None => None,
        };
        if !row.enabled || !row.active || row.due.is_none() {
            if let Some(event) = existing {
                if event.action.as_deref() != Some("delete")
                    && events::stamp(&event.body["start"]).is_some_and(|s| s >= today.as_str())
                {
                    remove.push(event);
                }
            }
            continue;
        }
        let Some(due) = row.due else { continue };
        let body = deadline(&row.title, &due, row.done)?;
        if let Some(event) = existing {
            if event.pending.as_deref() == Some("conflict") {
                continue;
            }
            let mut updated = event.body.clone();
            for k in ["summary", "start", "end", "transparency"] {
                updated[k] = body[k].clone();
            }
            if event.action.as_deref() == Some("delete")
                && event.remote_json.as_ref() == Some(&updated)
            {
                if !matches!(event.pending.as_deref(), Some("sending" | "uncertain")) {
                    events::discard(c, event.id).await?;
                }
            } else if updated != event.body || event.action.as_deref() == Some("delete") {
                events::queue(c, event.id, "update", &updated, false).await?;
            }
        } else if let Some(source) = row.source {
            let id = events::draft(c, source).await?;
            link(c, id, row.task, "deadline").await?;
            events::queue(c, id, "create", &body, false).await?;
        }
    }
    let bulk = remove.len() > 1;
    for event in remove {
        events::delete(c, &event, bulk).await?;
    }
    Ok(())
}

pub async fn unlink(c: &mut Connection, event: &Event, manual: bool) -> Result<(), String> {
    if manual && event.kind.as_deref() == Some("deadline") {
        sqlx::query(
            "INSERT INTO calendar_task_settings(task_id,deadline_unlinked) VALUES(?,1)
          ON CONFLICT(task_id) DO UPDATE SET deadline_unlinked=1",
        )
        .bind(event.task_id)
        .execute(&mut *c)
        .await
        .map_err(db)?;
    }
    sqlx::query("DELETE FROM calendar_task_links WHERE event_id=?")
        .bind(event.id)
        .execute(c)
        .await
        .map_err(db)?;
    Ok(())
}

pub async fn apply_deadline(c: &mut Connection, task: i64, body: &Value) -> Result<(), String> {
    let Some(start) = body["start"]["date"].as_str() else {
        return Err("A task deadline must be an all-day event.".into());
    };
    let expected = deadline("", start, false)?;
    if expected["end"]["date"] != body["end"]["date"]
        || body["recurrence"].as_array().is_some_and(|r| !r.is_empty())
    {
        return Err("A deadline must cover one day without a Google repeat rule.".into());
    }
    crate::project_management::tasks::move_deadline(c, task, start).await
}
