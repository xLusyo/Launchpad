pub mod auth;

use super::{db, events, Connection};
use reqwest::{header::IF_MATCH, Client, Method, Url};
use serde_json::{json, Value};
use std::time::Duration;

pub fn http() -> Result<Client, String> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| "Cannot initialize the calendar connection.".into())
}
pub struct Google<'a> {
    pub client: &'a Client,
    pub access: &'a str,
    #[cfg(test)]
    pub test_server: Option<&'a str>,
}

pub const EXPIRED: &str = "Calendar sync position expired.";
pub const CONFLICT: &str = "Google changed this event. Compare versions before sending.";
pub const AUTH: &str = "Reconnect Google Calendar to continue syncing.";
pub const NETWORK: &str = "Google did not confirm this request. Check your connection.";
pub const LIMITED: &str = "Google Calendar is busy. Launchpad will retry.";
pub const MISSING: &str = "This Google event is unavailable.";

fn endpoint(path: &[&str]) -> Result<Url, String> {
    let mut url =
        Url::parse("https://www.googleapis.com/calendar/v3").map_err(|e| e.to_string())?;
    for segment in path {
        if segment.is_empty() || matches!(*segment, "." | "..") {
            return Err("Invalid Google resource.".into());
        }
        url.path_segments_mut()
            .map_err(|_| "Invalid Google endpoint.")?
            .push(segment);
    }
    Ok(url)
}
impl Google<'_> {
    async fn request(
        &self,
        method: Method,
        url: Url,
        body: Option<&Value>,
        etag: Option<&str>,
    ) -> Result<Value, String> {
        #[cfg(test)]
        let url = if let Some(server) = self.test_server {
            let mut target = Url::parse(server).expect("local test URL");
            target.set_path(url.path());
            target.set_query(url.query());
            target
        } else {
            url
        };
        let mut request = self.client.request(method, url).bearer_auth(self.access);
        if let Some(data) = body {
            request = request.json(data);
        }
        if let Some(tag) = etag {
            request = request.header(IF_MATCH, tag);
        }
        let result = request.send().await.map_err(|_| NETWORK)?;
        match result.status().as_u16() {
            204 => Ok(Value::Null),
            200..=299 => result.json().await.map_err(|_| NETWORK.into()),
            401 => Err(AUTH.into()),
            404 => Err(MISSING.into()),
            409 | 412 => Err(CONFLICT.into()),
            410 => Err(EXPIRED.into()),
            429 => Err(LIMITED.into()),
            500..=599 => Err(NETWORK.into()),
            403 => {
                let error: Value = result
                    .json()
                    .await
                    .map_err(|_| "Google denied calendar access.")?;
                if matches!(
                    error["error"]["errors"][0]["reason"].as_str(),
                    Some("rateLimitExceeded" | "userRateLimitExceeded" | "quotaExceeded")
                ) {
                    Err(LIMITED.into())
                } else {
                    Err("Google denied this action. Check calendar access and organizer permissions.".into())
                }
            }
            _ => Err(
                "Google rejected the calendar change. Check event dates, guests and repeat rules."
                    .into(),
            ),
        }
    }
    async fn pages(&self, url: Url) -> Result<(Vec<Value>, Option<String>), String> {
        let mut items = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut page = url.clone();
        loop {
            let data = self.request(Method::GET, page, None, None).await?;
            if let Some(batch) = data["items"].as_array() {
                items.extend(batch.iter().cloned());
            }
            let Some(token) = data["nextPageToken"].as_str() else {
                return Ok((items, data["nextSyncToken"].as_str().map(String::from)));
            };
            if !seen.insert(token.to_owned()) {
                return Err("Google repeated a calendar page token.".into());
            }
            page = url.clone();
            page.query_pairs_mut().append_pair("pageToken", token);
        }
    }
    pub async fn sources(&self) -> Result<Vec<Value>, String> {
        let mut url = endpoint(&["users", "me", "calendarList"])?;
        url.query_pairs_mut()
            .append_pair("minAccessRole", "reader")
            .append_pair("showHidden", "true");
        Ok(self.pages(url).await?.0)
    }
    pub async fn changes(
        &self,
        source: &str,
        token: Option<&str>,
    ) -> Result<(Vec<Value>, String), String> {
        let mut url = endpoint(&["calendars", source, "events"])?;
        url.query_pairs_mut()
            .append_pair("showDeleted", "true")
            .append_pair("singleEvents", "false")
            .append_pair("maxResults", "1000");
        if let Some(t) = token {
            url.query_pairs_mut().append_pair("syncToken", t);
        }
        let (items, next) = self.pages(url).await?;
        Ok((
            items,
            next.ok_or("Google did not return a calendar sync position.")?,
        ))
    }
    pub async fn instance(
        &self,
        calendar: &str,
        series: &str,
        original: &str,
    ) -> Result<Value, String> {
        let mut url = endpoint(&["calendars", calendar, "events", series, "instances"])?;
        let at = if original.len() == 10 {
            format!("{original}T00:00:00Z")
        } else {
            original.into()
        };
        url.query_pairs_mut()
            .append_pair("originalStart", &at)
            .append_pair("showDeleted", "true");
        self.pages(url)
            .await?
            .0
            .into_iter()
            .find(|v| {
                let Some(key) = events::stamp(&v["originalStartTime"]) else {
                    return false;
                };
                key == original
                    || (key.len() > 10 && events::instant(key) == events::instant(original))
            })
            .ok_or(CONFLICT.into())
    }
    pub async fn fetch(&self, cal: &str, id: &str) -> Result<Value, String> {
        self.request(
            Method::GET,
            endpoint(&["calendars", cal, "events", id])?,
            None,
            None,
        )
        .await
    }
    pub async fn send(
        &self,
        cal: &str,
        id: &str,
        action: &str,
        body: &Value,
        base: Option<&Value>,
        etag: Option<&str>,
    ) -> Result<Value, String> {
        let mut url = endpoint(&["calendars", cal, "events"])?;
        let mut patch = events::patch(body, base);
        let method = match action {
            "create" => {
                patch["id"] = json!(id);
                Method::POST
            }
            "delete" => Method::DELETE,
            "update" | "respond" => Method::PATCH,
            _ => return Err("Invalid calendar action.".into()),
        };
        if action != "create" {
            url = endpoint(&["calendars", cal, "events", id])?;
            if etag.is_none_or(|tag| tag.is_empty() || tag == "*") {
                return Err(CONFLICT.into());
            }
        }
        url.query_pairs_mut().append_pair("sendUpdates", "all");
        if action == "respond" {
            let me = body["attendees"]
                .as_array()
                .and_then(|a| a.iter().find(|g| g["self"] == true))
                .ok_or("Invitation no longer available.")?;
            patch = json!({"attendeesOmitted":true,"attendees":[{"email":me["email"],"responseStatus":me["responseStatus"]}]});
        }
        if method == Method::PATCH && patch == json!({}) {
            return base.cloned().ok_or_else(|| CONFLICT.into());
        }
        let result = self
            .request(method, url, (action != "delete").then_some(&patch), etag)
            .await?;
        if action == "delete" {
            let mut removed = json!({"id":id,"status":"cancelled"});
            if let Some(event) = base.filter(|b| b["recurringEventId"].is_string()) {
                removed["recurringEventId"] = event["recurringEventId"].clone();
                removed["originalStartTime"] = event["originalStartTime"].clone();
            }
            return Ok(removed);
        }
        Ok(result)
    }
}

pub async fn store_sources(c: &mut Connection, sources: &[Value]) -> Result<(), String> {
    sqlx::query("UPDATE calendar_sources SET access_role='unavailable'")
        .execute(&mut *c)
        .await
        .map_err(db)?;
    for s in sources {
        let id = s["id"].as_str().ok_or("Calendar has no identifier.")?;
        sqlx::query("INSERT INTO calendar_sources(google_calendar_id,name,time_zone,access_role) VALUES(?,?,?,?)
         ON CONFLICT(account_id,google_calendar_id) DO UPDATE SET name=excluded.name,time_zone=excluded.time_zone,access_role=excluded.access_role")
        .bind(id).bind(s["summaryOverride"].as_str().or(s["summary"].as_str()).unwrap_or(id)).bind(s["timeZone"].as_str()).bind(s["accessRole"].as_str().unwrap_or("reader"))
        .execute(&mut *c).await.map_err(db)?;
    }
    Ok(())
}
