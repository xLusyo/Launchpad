use super::{attachments, automation, notifications};
use chrono::{TimeZone, Utc};
use sqlx::SqlitePool;

async fn workspace() -> SqlitePool {
    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO project_items (id, kind, name, position) VALUES (1, 'space', 'Work', 0);
         INSERT INTO project_items (id, kind, name, parent_id, parent_kind, position)
             VALUES (2, 'list', 'Launch', 1, 'space', 0), (3, 'list', 'Follow-up', 1, 'space', 1);
         INSERT INTO project_statuses (id, list_id, name, category, position)
             VALUES (1, 2, 'Open', 'open', 0), (2, 2, 'Ready', 'active', 1),
                    (3, 2, 'Done', 'done', 2), (4, 3, 'Open', 'open', 0);
         INSERT INTO project_tasks (id, list_id, status_id, title, due_date, position)
             VALUES (1, 2, 1, 'Ship', '2028-03-12', 0), (2, 3, 4, 'Follow-up', NULL, 0);
         UPDATE app_settings SET timezone = 'America/Los_Angeles' WHERE id = 1;",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool
}

#[tokio::test]
async fn reminders_resolve_a_dst_gap_and_deduplicate_across_polling() {
    let pool = workspace().await;
    let reminder = |days_before, local_minute| notifications::Reminder {
        days_before,
        local_minute,
    };
    notifications::save_reminder(&pool, 1, Some(reminder(0, 150)))
        .await
        .unwrap();
    assert!(
        notifications::save_reminder(&pool, 2, Some(reminder(0, 540)))
            .await
            .is_err()
    );
    let before = Utc
        .with_ymd_and_hms(2028, 3, 12, 9, 59, 59)
        .unwrap()
        .timestamp();
    notifications::collect(&pool, before).await.unwrap();
    let messages = || sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM project_notifications");
    assert_eq!(messages().fetch_one(&pool).await.unwrap(), 0);
    for _ in 0..2 {
        notifications::collect(&pool, before + 1).await.unwrap();
    }
    assert_eq!(messages().fetch_one(&pool).await.unwrap(), 1);
    sqlx::query("UPDATE project_tasks SET status_id = 3, due_date = '2028-03-13' WHERE id = 1")
        .execute(&pool)
        .await
        .unwrap();
    notifications::collect(&pool, before + 3 * 86_400)
        .await
        .unwrap();
    assert_eq!(messages().fetch_one(&pool).await.unwrap(), 1);
}

#[tokio::test]
async fn attachment_content_is_scoped_to_the_task_and_records_activity() {
    let pool = workspace().await;
    attachments::insert(&pool, 1, "plan.txt", b"launch".to_vec())
        .await
        .unwrap();
    let (id, content): (i64, Vec<u8>) =
        sqlx::query_as("SELECT id, contents FROM project_task_attachments")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(content, b"launch");
    assert!(attachments::remove(&pool, 2, id).await.is_err());
    attachments::remove(&pool, 1, id).await.unwrap();
    let events: Vec<String> =
        sqlx::query_scalar("SELECT event FROM project_task_activity ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(events, ["File attached", "Attachment removed"]);
}

#[tokio::test]
async fn list_rules_match_their_trigger_and_reject_cross_list_statuses() {
    use automation::{Action, RuleChange, RuleInput, Trigger};
    let pool = workspace().await;
    let make_rule =
        |name: &str, trigger, status_id, action, action_value: &str, enabled| RuleInput {
            id: None,
            name: name.into(),
            enabled,
            trigger,
            status_id,
            action,
            action_value: action_value.into(),
        };
    let priority = make_rule(
        "Raise priority",
        Trigger::Created,
        None,
        Action::Priority,
        "urgent",
        true,
    );
    let alert = make_rule(
        "Flag Ready",
        Trigger::StatusEntered,
        Some(2),
        Action::Inbox,
        "Ready to publish",
        true,
    );
    let disabled = make_rule(
        "Disabled",
        Trigger::Created,
        None,
        Action::Tag,
        "disabled",
        false,
    );
    automation::change(&pool, 2, RuleChange::Save { rule: priority })
        .await
        .unwrap();
    automation::change(&pool, 2, RuleChange::Save { rule: alert })
        .await
        .unwrap();
    automation::change(&pool, 2, RuleChange::Save { rule: disabled })
        .await
        .unwrap();
    assert!(automation::change(
        &pool,
        3,
        RuleChange::Save {
            rule: make_rule(
                "Wrong List",
                Trigger::StatusEntered,
                Some(2),
                Action::Tag,
                "bad",
                true
            ),
        }
    )
    .await
    .is_err());
    let mut transaction = pool.begin().await.unwrap();
    automation::run(&mut transaction, 2, 1, Trigger::Created, None)
        .await
        .unwrap();
    automation::run(&mut transaction, 2, 1, Trigger::StatusEntered, Some(2))
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let state: (String, String, i64) = sqlx::query_as(
        "SELECT (SELECT priority FROM project_tasks WHERE id = 1),
         (SELECT message FROM project_notifications), (SELECT COUNT(*) FROM project_task_tags)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(state, ("urgent".into(), "Ready to publish".into(), 0));
}
