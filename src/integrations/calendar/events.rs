use super::{db, Connection};
use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use serde::Serialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Debug, sqlx::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: i64,
    pub source_id: i64,
    pub google_event_id: String,
    pub revision: i64,
    pub body: Value,
    pub pending: Option<String>,
    pub last_error: Option<String>,
    pub action: Option<String>,
    pub kind: Option<String>,
    pub task_id: Option<i64>,
    pub change_id: Option<i64>,
    pub remote_json: Option<Value>,
    pub etag: Option<String>,
}

pub fn writable(role: &str) -> bool {
    matches!(role, "writer" | "owner" | "writerWithoutPrivateAccess")
}
pub fn guests(body: &Value) -> bool {
    body["attendees"].as_array().is_some_and(|a| !a.is_empty())
}

pub fn day(s: &str) -> Result<NaiveDate, String> {
    if s.len() != 10 || s.starts_with("0000") {
        return Err("Invalid calendar date.".into());
    }
    s.parse().map_err(|_| "Invalid calendar date.".into())
}
pub fn instant(s: &str) -> Result<String, String> {
    Ok(DateTime::parse_from_rfc3339(s)
        .map_err(|_| "Invalid calendar time.")?
        .with_timezone(&Utc)
        .to_rfc3339_opts(SecondsFormat::Millis, true))
}
pub fn stamp(point: &Value) -> Option<&str> {
    point["date"]
        .as_str()
        .or_else(|| point["dateTime"].as_str())
}

pub struct Times {
    pub days: Option<(String, String)>,
    pub times: Option<(String, String)>,
}
pub fn times(body: &Value) -> Result<Times, String> {
    let (a, b) = (&body["start"], &body["end"]);
    if [a, b]
        .iter()
        .any(|p| p["date"].is_string() == p["dateTime"].is_string())
    {
        return Err("Choose a calendar date or a time for both endpoints.".into());
    }
    if let (Some(s), Some(e)) = (a["date"].as_str(), b["date"].as_str()) {
        if day(e)? <= day(s)? {
            return Err("End date must follow start date.".into());
        }
        return Ok(Times {
            days: Some((s.into(), e.into())),
            times: None,
        });
    }
    let start = instant(a["dateTime"].as_str().unwrap_or_default())?;
    let end = instant(b["dateTime"].as_str().unwrap_or_default())?;
    if end <= start {
        return Err("End time must follow start time.".into());
    }
    Ok(Times {
        days: None,
        times: Some((start, end)),
    })
}

pub fn validate(body: &Value) -> Result<(), String> {
    times(body)?;
    if body["summary"]
        .as_str()
        .is_none_or(|s| s.trim().is_empty() || s.len() > 1024 || s.chars().any(char::is_control))
    {
        return Err("Enter a valid event title.".into());
    }
    for field in ["description", "location"] {
        if !body[field].is_null() && body[field].as_str().is_none_or(|s| s.len() > 32000) {
            return Err("Invalid event text.".into());
        }
    }
    for field in ["start", "end"] {
        if let Some(z) = body[field]["timeZone"].as_str() {
            z.parse::<chrono_tz::Tz>()
                .map_err(|_| "Invalid time zone.")?;
        }
    }
    for field in ["recurrence", "attendees"] {
        if body.get(field).is_some_and(|v| !v.is_array()) {
            return Err("Invalid recurrence or guest list.".into());
        }
    }
    if let Some(rules) = body["recurrence"].as_array() {
        if rules.len() > 256
            || rules.iter().any(|r| {
                r.as_str().is_none_or(|s| {
                    s.len() > 4096
                        || s.chars().any(char::is_control)
                        || !["RRULE:", "EXDATE", "RDATE", "EXRULE:"]
                            .iter()
                            .any(|p| s.starts_with(p))
                })
            })
        {
            return Err("Invalid recurrence rule.".into());
        }
    }
    if let Some(guests) = body["attendees"].as_array() {
        for g in guests {
            if g["email"].as_str().is_none_or(|s| {
                s.len() > 254
                    || s.chars().any(char::is_whitespace)
                    || !s
                        .split_once('@')
                        .is_some_and(|(l, r)| !l.is_empty() && !r.is_empty() && !r.contains('@'))
            }) {
                return Err("Check guest email addresses.".into());
            }
        }
    }
    Ok(())
}

pub async fn get(c: &mut Connection, id: i64) -> Result<Event, String> {
    sqlx::query_as("SELECT * FROM calendar_schedule WHERE id=?")
        .bind(id)
        .fetch_optional(c)
        .await
        .map_err(db)?
        .ok_or("Calendar entry no longer exists.".into())
}

pub async fn draft(c: &mut Connection, source: i64) -> Result<i64, String> {
    sqlx::query_scalar("INSERT INTO calendar_events(source_id,google_event_id,state) VALUES (?,?,'draft') RETURNING id")
        .bind(source).bind(Uuid::new_v4().simple().to_string()).fetch_one(c).await.map_err(db)
}

pub async fn queue(
    c: &mut Connection,
    id: i64,
    action: &str,
    body: &Value,
    review: bool,
) -> Result<(), String> {
    let key = Uuid::new_v4().to_string();
    let review = review || guests(body);

    let changed=sqlx::query("INSERT INTO calendar_changes(operation_key,event_id,action,payload_json,base_json,base_etag,state,review_required)
        SELECT ?,e.id,?,?,e.remote_json,e.etag,
          CASE WHEN ? OR a.state!='connected' THEN 'review' ELSE 'queued' END,
          (? OR a.state!='connected')
        FROM calendar_events e JOIN calendar_sources s ON s.id=e.source_id
        JOIN calendar_account a ON a.id=s.account_id WHERE e.id=?
        ON CONFLICT(event_id) DO UPDATE SET payload_json=excluded.payload_json,
          action=CASE WHEN calendar_changes.action='create' AND excluded.action='update' THEN 'create' ELSE excluded.action END,
          state=CASE WHEN calendar_changes.state IN ('blocked','conflict') THEN calendar_changes.state
                 WHEN calendar_changes.review_required THEN 'review' ELSE excluded.state END,
          review_required=max(calendar_changes.review_required,excluded.review_required),
          revision=calendar_changes.revision+1,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),retry_at=NULL
        WHERE calendar_changes.state NOT IN ('sending','uncertain')")
        .bind(key).bind(action).bind(body).bind(review).bind(review).bind(id).execute(&mut *c).await.map_err(db)?;
    if changed.rows_affected() != 1 {
        return Err(
            "This event is being sent. Wait for synchronization before editing again.".into(),
        );
    }
    super::WAKE.notify_one();
    bump(c, id).await
}
pub async fn bump(c: &mut Connection, id: i64) -> Result<(), String> {
    sqlx::query("UPDATE calendar_events SET revision=revision+1 WHERE id=?")
        .bind(id)
        .execute(c)
        .await
        .map_err(db)?;
    Ok(())
}

pub async fn discard(c: &mut Connection, id: i64) -> Result<(), String> {
    sqlx::query("DELETE FROM calendar_changes WHERE event_id=?")
        .bind(id)
        .execute(&mut *c)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM calendar_task_links WHERE event_id=? AND EXISTS(SELECT 1 FROM calendar_events WHERE id=? AND state!='active')").bind(id).bind(id).execute(&mut *c).await.map_err(db)?;
    sqlx::query("DELETE FROM calendar_events WHERE id=? AND state='draft'")
        .bind(id)
        .execute(&mut *c)
        .await
        .map_err(db)?;
    bump(c, id).await
}

pub async fn delete(c: &mut Connection, event: &Event, review: bool) -> Result<(), String> {
    if event.action.as_deref() == Some("create")
        && !matches!(event.pending.as_deref(), Some("sending" | "uncertain"))
    {
        return discard(c, event.id).await;
    }
    queue(c, event.id, "delete", &event.body, review).await
}

pub async fn save_remote(c: &mut Connection, source: i64, body: &Value) -> Result<i64, String> {
    let cancelled = body["status"] == "cancelled";
    let t = if cancelled {
        Times {
            days: None,
            times: None,
        }
    } else {
        times(body)?
    };
    let id = body["id"].as_str().ok_or("Google event has no ID.")?;
    let (sd, ed) = t.days.unzip();
    let (st, et) = t.times.unzip();
    sqlx::query_scalar("INSERT INTO calendar_events(source_id,google_event_id,etag,remote_json,state,start_day,end_day,start_utc,end_utc,time_zone,series_google_id,original_start,is_series)
      VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)
      ON CONFLICT(source_id,google_event_id) DO UPDATE SET etag=excluded.etag,remote_json=excluded.remote_json,
      state=excluded.state,start_day=excluded.start_day,end_day=excluded.end_day,start_utc=excluded.start_utc,end_utc=excluded.end_utc,
      time_zone=excluded.time_zone,series_google_id=coalesce(excluded.series_google_id,calendar_events.series_google_id),
      original_start=coalesce(excluded.original_start,calendar_events.original_start),is_series=excluded.is_series,revision=revision+1 RETURNING id")
      .bind(source).bind(id).bind(body["etag"].as_str()).bind(body).bind(if cancelled{"cancelled"}else{"active"})
      .bind(sd).bind(ed).bind(st).bind(et).bind(body["start"]["timeZone"].as_str())
      .bind(body["recurringEventId"].as_str()).bind(stamp(&body["originalStartTime"])).bind(body["recurrence"].is_array())
      .fetch_one(c).await.map_err(db)
}

// Only send properties managed by the editor. Preserve provider-owned fields via PATCH.
pub fn patch(body: &Value, original: Option<&Value>) -> Value {
    let mut fields = json!({});
    for k in [
        "summary",
        "description",
        "location",
        "start",
        "end",
        "attendees",
        "recurrence",
        "transparency",
    ] {
        if let Some(v) = body.get(k) {
            if original.and_then(|o| o.get(k)) != Some(v) {
                fields[k] = v.clone();
            }
        }
    }
    fields
}
