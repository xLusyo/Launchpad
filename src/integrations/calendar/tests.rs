use super::*;
use serde_json::json;
use sqlx::SqlitePool;

async fn workspace() -> SqlitePool {
    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    sqlx::raw_sql("INSERT INTO calendar_account VALUES(1,'subject','test@example.com','connected');
      INSERT INTO calendar_sources(id,google_calendar_id,name,selected,is_default,access_role) VALUES (1,'test','Test',1,1,'owner');
      INSERT INTO project_items(id,kind,name,position) VALUES(1,'space','Studio',0);
      INSERT INTO project_items(id,kind,name,parent_id,parent_kind,position) VALUES(2,'list','Client',1,'space',0);
      INSERT INTO project_statuses(id,list_id,name,category,position) VALUES(1,2,'Open','open',0),(2,2,'Done','done',1);
      INSERT INTO project_tasks(id,list_id,status_id,title,due_date) VALUES(1,2,1,'Proposal','2099-03-09');
      INSERT INTO calendar_list_settings(list_id,sync_deadlines) VALUES(2,1);").execute(&pool).await.unwrap();
    pool
}
async fn synced(c: &mut Connection) -> i64 {
    tasks::reconcile(c).await.unwrap();
    let mut e = events::get(c, 1).await.unwrap();
    e.body["id"] = json!(e.google_event_id);
    e.body["etag"] = json!("version1");
    let id = events::save_remote(c, 1, &e.body).await.unwrap();
    events::discard(c, id).await.unwrap();
    id
}

#[tokio::test]
async fn google_move_and_unlink_preserve_task() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    let id = synced(&mut c).await;
    let mut body = events::get(&mut c, id).await.unwrap().body;
    body["start"]["date"] = json!("2099-03-12");
    body["end"]["date"] = json!("2099-03-13");
    body["etag"] = json!("version2");
    sync::incoming(&mut c, 1, &body).await.unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    assert!(events::get(&mut c, id).await.unwrap().pending.is_none());
    body["status"] = json!("cancelled");
    sync::incoming(&mut c, 1, &body).await.unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    let task:(String,bool,i64)=sqlx::query_as("SELECT due_date,deadline_unlinked,(SELECT count(*) FROM calendar_changes) FROM project_tasks t JOIN calendar_task_settings s ON t.id=s.task_id").fetch_one(&mut *c).await.unwrap();
    assert_eq!(task, ("2099-03-12".into(), true, 0));
}

#[tokio::test]
async fn conflict_preserves_both_versions_and_rejects_stale_review() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    let id = synced(&mut c).await;
    let mut remote = events::get(&mut c, id).await.unwrap().body;
    sqlx::query("UPDATE project_tasks SET due_date='2099-03-10'")
        .execute(&mut *c)
        .await
        .unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    remote["etag"] = json!("v2");
    remote["summary"] = json!("New name");
    sync::incoming(&mut c, 1, &remote).await.unwrap();
    let e = events::get(&mut c, id).await.unwrap();
    assert_eq!(e.pending.as_deref(), Some("conflict"));
    assert_eq!(e.body["start"]["date"], "2099-03-10");
    assert_eq!(e.remote_json.unwrap()["summary"], "New name");
    assert!(edit::resolve(&mut c, id, e.revision - 1, true)
        .await
        .is_err());
    edit::resolve(&mut c, id, e.revision, true).await.unwrap();
    assert_eq!(
        events::get(&mut c, id).await.unwrap().pending.as_deref(),
        Some("queued")
    );
}

#[tokio::test]
async fn task_override_and_completion_leave_history() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    let id = synced(&mut c).await;
    sqlx::raw_sql("UPDATE calendar_list_settings SET sync_deadlines=0; INSERT INTO calendar_task_settings(task_id,sync_mode) VALUES(1,'always'); UPDATE project_tasks SET completed_at='2026-01-01';").execute(&mut *c).await.unwrap();
    let mut ids = Vec::new();
    for (key, year) in [("future", 2099), ("past", 2020)] {
        let body = json!({"id":key,"summary":"Work","etag":"etag","start":{"dateTime":format!("{year}-01-01T10:00:00Z")},"end":{"dateTime":format!("{year}-01-01T11:00:00Z")}});
        let session = events::save_remote(&mut c, 1, &body).await.unwrap();
        ids.push(session);
        tasks::link(&mut c, session, 1, "session").await.unwrap();
    }
    tasks::reconcile(&mut c).await.unwrap();
    assert_eq!(
        events::get(&mut c, id).await.unwrap().body["summary"],
        "✓ Completed · Proposal"
    );
    assert_eq!(
        events::get(&mut c, ids[0]).await.unwrap().action.as_deref(),
        Some("delete")
    );
    assert!(events::get(&mut c, ids[1]).await.unwrap().pending.is_none());
}

#[test]
fn rejects_invalid_ranges_and_limits_outgoing_fields() {
    assert!(events::validate(
        &json!({"summary":"bad","start":{"date":"2026-02-29"},"end":{"date":"2026-03-01"}})
    )
    .is_err());
    assert_eq!(
        events::patch(
            &json!({"id":"x","organizer":{},"summary":"Edit","_instance":{}}),
            None
        ),
        json!({"summary":"Edit"})
    );
}

#[tokio::test]
async fn refresh_recovers_expired_cursor_and_delivers_one_edit() {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;
    let pool = workspace().await;
    let mut conn = pool.acquire().await.unwrap();
    let id = synced(&mut conn).await;
    let mut item = events::get(&mut conn, id).await.unwrap().body;
    sqlx::raw_sql(
        "UPDATE calendar_sources SET sync_token='expired';UPDATE project_tasks SET title='Edited';",
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    tasks::reconcile(&mut conn).await.unwrap();
    drop(conn);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for i in 0..5 {
            let (socket, _) = listener.accept().await.unwrap();
            let mut reader = BufReader::new(socket);
            let mut line = String::new();
            let mut len = 0;
            loop {
                let size = reader.read_line(&mut line).await.unwrap();
                if size <= 2 {
                    break;
                }
                if let Some(n) = line[line.len() - size..]
                    .to_lowercase()
                    .strip_prefix("content-length: ")
                {
                    len = n.trim().parse().unwrap();
                }
            }
            let mut bytes = vec![0; len];
            reader.read_exact(&mut bytes).await.unwrap();
            let result = match i {
                0 => {
                    assert!(line.contains("/users/me/calendarList"));
                    json!({"items":[{"id":"test","summary":"Test","accessRole":"owner"}]})
                }
                1 => {
                    assert!(line.contains("syncToken=expired"));
                    json!({})
                }
                2 => {
                    assert!(!line.contains("syncToken="));
                    json!({"items":[item],"nextPageToken":"more"})
                }
                3 => {
                    assert!(line.contains("pageToken=more"));
                    json!({"items":[],"nextSyncToken":"next"})
                }
                _ => {
                    assert!(line.starts_with("PATCH "));
                    assert!(line.to_lowercase().contains("if-match: version1"));
                    assert_eq!(
                        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(),
                        json!({"summary":"Edited"})
                    );
                    item["summary"] = json!("Edited");
                    item["etag"] = json!("version2");
                    item.clone()
                }
            }
            .to_string();
            let status = if i == 1 { "410 Gone" } else { "200 OK" };
            reader.into_inner().write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",result.len(),result).as_bytes()).await.unwrap();
        }
    });
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let api = google::Google {
        client: &client,
        access: "test",
        test_server: Some(&url),
    };
    tokio::time::timeout(std::time::Duration::from_secs(4), sync::run(&pool, &api))
        .await
        .unwrap()
        .unwrap();
    server.await.unwrap();
    let state:(String,String,i64)=sqlx::query_as("SELECT sync_token,etag,(SELECT count(*) FROM calendar_changes) FROM calendar_sources,calendar_events").fetch_one(&pool).await.unwrap();
    assert_eq!(state, ("next".into(), "version2".into(), 0));
}

#[tokio::test]
async fn a_guest_edit_waits_for_review_and_a_new_edit_invalidates_approval() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    let input = json!({"sourceId":1,"scope":"event","action":"create","body":{
        "summary":"Discussion","attendees":[{"email":"guest@example.org"}],
        "start":{"date":"2099-03-03"},"end":{"date":"2099-03-04"}}});
    edit::save(&mut c, serde_json::from_value(input).unwrap())
        .await
        .unwrap();
    let e = events::get(&mut c, 1).await.unwrap();
    assert_eq!(e.pending.as_deref(), Some("review"));
    edit::resolve(&mut c, e.id, e.revision, true).await.unwrap();
    let approved = events::get(&mut c, 1).await.unwrap();
    assert_eq!(approved.pending.as_deref(), Some("queued"));
    let update = json!({"sourceId":1,"id":1,"revision":approved.revision,"scope":"event","action":"update","body":{"summary":"Updated discussion"}});
    edit::save(&mut c, serde_json::from_value(update).unwrap())
        .await
        .unwrap();
    let changed = events::get(&mut c, 1).await.unwrap();
    assert_eq!(changed.pending.as_deref(), Some("review"));
    assert_eq!(changed.action.as_deref(), Some("create"));
}

#[tokio::test]
async fn split_series_tracks_both_parts_without_changing_the_original_start() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    let event = json!({"id":"master","etag":"one","summary":"Weekly","start":{"date":"2099-01-01"},"end":{"date":"2099-01-02"},"recurrence":["RRULE:FREQ=WEEKLY"]});
    let id = events::save_remote(&mut c, 1, &event).await.unwrap();
    let request = json!({"sourceId":1,"id":id,"revision":0,"action":"update","scope":"following","original":"2099-01-08","cutoff":"20990107","body":{"summary":"Updated","start":{"date":"2099-01-08"},"end":{"date":"2099-01-09"}}});
    edit::save(&mut c, serde_json::from_value(request).unwrap())
        .await
        .unwrap();
    let first = events::get(&mut c, id).await.unwrap();
    assert_eq!(first.body["start"], event["start"]);
    assert_eq!(
        first.body["recurrence"][0],
        "RRULE:FREQ=WEEKLY;UNTIL=20990107"
    );
    let next: serde_json::Value =
        sqlx::query_scalar("SELECT payload_json FROM calendar_changes WHERE action='create'")
            .fetch_one(&mut *c)
            .await
            .unwrap();
    assert_eq!(next["summary"], "Updated");
    assert!(next["_depends"].is_string());
}

#[tokio::test]
async fn completion_copies_the_preference_but_not_the_unlinked_flag() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    sqlx::raw_sql("UPDATE project_tasks SET recurrence='weekly' WHERE id=1;
        INSERT INTO calendar_task_settings(task_id,sync_mode,deadline_unlinked) VALUES(1,'always',1);
        UPDATE calendar_list_settings SET sync_deadlines=0;").execute(&mut *c).await.unwrap();
    sqlx::query("UPDATE project_tasks SET status_id=2,completed_at='2099-03-08' WHERE id=1")
        .execute(&mut *c)
        .await
        .unwrap();
    crate::project_management::tasks::advanced::recurrence::after_completion(&mut c, 2, 1)
        .await
        .unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    drop(c);
    let row: (String, bool, String) = sqlx::query_as(
        "SELECT settings.sync_mode, settings.deadline_unlinked,
      json_extract(e.body,'$.start.date') FROM project_tasks t
      JOIN calendar_task_settings settings ON t.id=settings.task_id
      JOIN calendar_schedule e ON e.task_id=t.id
      WHERE t.recurrence_source_id=1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row, ("always".into(), false, "2099-03-16".into()));
}

#[tokio::test]
async fn archiving_a_space_requires_review_and_restoring_keeps_sessions_unscheduled() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    let deadline = synced(&mut c).await;
    let item = json!({"id":"related","etag":"v1","summary":"Plan","start":{"dateTime":"2099-03-01T11:00:00Z"},"end":{"dateTime":"2099-03-01T12:00:00Z"}});
    let session = events::save_remote(&mut c, 1, &item).await.unwrap();
    tasks::link(&mut c, session, 1, "session").await.unwrap();
    sqlx::query("UPDATE project_items SET archived_at='2026-01-01' WHERE id=1")
        .execute(&mut *c)
        .await
        .unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    for id in [deadline, session] {
        let e = events::get(&mut c, id).await.unwrap();
        assert_eq!(e.action.as_deref(), Some("delete"));
        assert_eq!(e.pending.as_deref(), Some("review"));
    }
    sqlx::query("UPDATE project_items SET archived_at=NULL")
        .execute(&mut *c)
        .await
        .unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    assert!(events::get(&mut c, deadline)
        .await
        .unwrap()
        .pending
        .is_none());
    assert_eq!(
        events::get(&mut c, session)
            .await
            .unwrap()
            .action
            .as_deref(),
        Some("delete")
    );
}

#[tokio::test]
async fn an_acknowledged_write_with_a_lost_response_is_not_sent_again() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    let draft = events::get(&mut c, 1).await.unwrap();
    sync::review(&mut c, 1, "uncertain", "offline")
        .await
        .unwrap();
    let mut body = draft.body;
    body["id"] = json!(draft.google_event_id);
    body["etag"] = json!("saved");
    sync::incoming(&mut c, 1, &body).await.unwrap();
    let item = events::get(&mut c, 1).await.unwrap();
    assert_eq!(item.task_id, Some(1));
    assert!(item.pending.is_none());
}

#[tokio::test]
async fn rejects_a_google_deadline_before_task_start_and_keeps_the_local_date() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    sqlx::query("UPDATE project_tasks SET start_date='2099-03-05'")
        .execute(&mut *c)
        .await
        .unwrap();
    let id = synced(&mut c).await;
    let mut remote = events::get(&mut c, id).await.unwrap().body;
    remote["etag"] = json!("v2");
    remote["start"]["date"] = json!("2099-03-01");
    remote["end"]["date"] = json!("2099-03-02");
    sync::incoming(&mut c, 1, &remote).await.unwrap();
    let event = events::get(&mut c, id).await.unwrap();
    assert_eq!(event.pending.as_deref(), Some("conflict"));
    assert_eq!(event.body["start"]["date"], "2099-03-09");
    let due: String = sqlx::query_scalar("SELECT due_date FROM project_tasks WHERE id=1")
        .fetch_one(&mut *c)
        .await
        .unwrap();
    assert_eq!(due, "2099-03-09");
}

#[tokio::test]
async fn replying_to_an_occurrence_keeps_the_series_response_unchanged() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    let meeting = json!({
        "id": "weekly", "etag":"version1", "summary":"Review",
        "organizer":{"self":false},
        "attendees":[{"self":true,"email":"test@example.com","responseStatus":"needsAction"}],
        "start":{"date":"2099-01-01"}, "end":{"date":"2099-01-02"},
        "recurrence":["RRULE:FREQ=WEEKLY"]
    });
    let id = events::save_remote(&mut c, 1, &meeting).await.unwrap();
    let reply = json!({"sourceId":1, "id":id, "revision":0, "action":"respond",
        "response":"declined", "scope":"occurrence", "original":"2099-01-08",
        "body":{"start":{"date":"2099-01-08"}, "end":{"date":"2099-01-09"}}});
    edit::save(&mut c, serde_json::from_value(reply).unwrap())
        .await
        .unwrap();
    let master = events::get(&mut c, id).await.unwrap();
    assert_eq!(master.body, meeting);
    assert!(master.pending.is_none());
    let pending: events::Event =
        sqlx::query_as("SELECT * FROM calendar_schedule WHERE pending IS NOT NULL")
            .fetch_one(&mut *c)
            .await
            .unwrap();
    assert_eq!(pending.action.as_deref(), Some("respond"));
    assert_eq!(pending.pending.as_deref(), Some("review"));
    assert_eq!(pending.body["attendees"][0]["responseStatus"], "declined");
    assert_eq!(pending.body["_instance"]["original"], "2099-01-08");
    assert!(pending.body.get("recurrence").is_none());
}

#[tokio::test]
async fn only_selected_writable_destinations_get_new_deadlines_and_paused_edits_wait() {
    let pool = workspace().await;
    let mut c = pool.acquire().await.unwrap();
    sqlx::raw_sql(
        "UPDATE calendar_sources SET access_role='reader';
        UPDATE calendar_account SET state='paused';",
    )
    .execute(&mut *c)
    .await
    .unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    sqlx::raw_sql(
        "UPDATE calendar_list_settings SET source_id=1;
        UPDATE calendar_sources SET selected=0,is_default=0,access_role='owner';",
    )
    .execute(&mut *c)
    .await
    .unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM calendar_changes")
            .fetch_one(&mut *c)
            .await
            .unwrap(),
        0
    );
    sqlx::query("UPDATE calendar_sources SET selected=1")
        .execute(&mut *c)
        .await
        .unwrap();
    tasks::reconcile(&mut c).await.unwrap();
    let draft = events::get(&mut c, 1).await.unwrap();
    assert_eq!(draft.pending.as_deref(), Some("review"));
    assert!(edit::resolve(&mut c, draft.id, draft.revision, true)
        .await
        .is_err());
}
