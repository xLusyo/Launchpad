use super::{database_error, require_active_task};
use chrono::{Days, Local, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub(super) days_before: i64,
    pub(super) local_minute: u32,
}

#[derive(sqlx::FromRow)]
struct DueTask {
    id: i64,
    title: String,
    due_date: String,
    days_before: i64,
    local_minute: u32,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct InboxItem {
    id: i64,
    task_id: Option<i64>,
    list_id: Option<i64>,
    kind: String,
    title: String,
    message: String,
    created_at: String,
    read_at: Option<String>,
    desktop_state: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inbox {
    items: Vec<InboxItem>,
    unread: i64,
    desktop_enabled: bool,
}

#[derive(sqlx::FromRow)]
struct Delivery {
    id: i64,
    title: String,
    message: String,
}

fn local_timestamp<T: TimeZone>(zone: &T, mut time: NaiveDateTime) -> Option<i64> {
    for _ in 0..=1440 {
        if let Some(resolved) = zone.from_local_datetime(&time).earliest() {
            return Some(resolved.timestamp());
        }
        time = time.checked_add_signed(TimeDelta::minutes(1))?;
    }
    None
}

fn schedule(date: &str, reminder: Reminder, zone: Option<Tz>) -> Result<i64, String> {
    let date = date
        .parse::<NaiveDate>()
        .map_err(|failure| format!("Could not read the reminder due date: {failure}"))?;
    let day = date
        .checked_sub_days(Days::new(reminder.days_before as u64))
        .ok_or("The reminder date is outside the supported range.")?;
    let minute = reminder.local_minute;
    let wall_time = day
        .and_hms_opt(minute / 60, minute % 60, 0)
        .ok_or("Invalid reminder time.")?;
    let timestamp = match zone {
        Some(zone) => local_timestamp(&zone, wall_time),
        None => local_timestamp(&Local, wall_time),
    };
    timestamp
        .ok_or_else(|| "The reminder time could not be resolved in the selected timezone.".into())
}

pub(super) async fn post(
    connection: &mut SqliteConnection,
    task_id: i64,
    kind: &str,
    title: &str,
    message: &str,
    reminder_key: Option<&str>,
) -> Result<(), String> {
    sqlx::query(
        "INSERT INTO project_notifications (task_id, kind, title, message, reminder_key, desktop_state)
         VALUES (?, ?, ?, ?, ?, CASE WHEN (SELECT desktop_notifications FROM app_settings WHERE id = 1)
                                     THEN 'pending' ELSE 'inbox' END)
         ON CONFLICT (task_id, reminder_key) DO NOTHING",
    )
    .bind(task_id).bind(kind).bind(title).bind(message).bind(reminder_key)
    .execute(connection).await.map_err(database_error)?;
    Ok(())
}

pub(super) async fn collect(pool: &SqlitePool, now: i64) -> Result<(), String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    let zone: Option<String> = sqlx::query_scalar("SELECT timezone FROM app_settings WHERE id = 1")
        .fetch_one(&mut *transaction)
        .await
        .map_err(database_error)?;
    let zone: Option<Tz> = zone
        .map(|value| {
            value
                .parse()
                .map_err(|_| format!("Unknown reminder timezone: {value}"))
        })
        .transpose()?;
    let now_date = chrono::DateTime::from_timestamp(now, 0)
        .ok_or("The current time is outside the supported range.")?;
    let today = match zone {
        Some(zone) => now_date.with_timezone(&zone).date_naive(),
        None => now_date.with_timezone(&Local).date_naive(),
    };
    let tasks: Vec<DueTask> = sqlx::query_as(
        "SELECT task.id, task.title, task.due_date, reminder.days_before, reminder.local_minute
         FROM project_task_reminders AS reminder
         JOIN active_project_tasks AS task ON task.id = reminder.task_id
         JOIN project_statuses AS status ON status.id = task.status_id
         WHERE task.due_date IS NOT NULL AND status.category NOT IN ('done', 'closed')
           AND task.due_date <= date(?1, printf('+%d days', reminder.days_before))
           AND NOT EXISTS (
             SELECT 1 FROM project_notifications AS notification WHERE notification.task_id = task.id
             AND notification.reminder_key = task.due_date || '/' || reminder.days_before || '/' || reminder.local_minute
           )
         ORDER BY task.due_date, task.id",
    ).bind(today.to_string()).fetch_all(&mut *transaction).await.map_err(database_error)?;
    for task in tasks {
        let reminder = Reminder {
            days_before: task.days_before,
            local_minute: task.local_minute,
        };
        if schedule(&task.due_date, reminder, zone)? <= now {
            let key = format!(
                "{}/{}/{}",
                task.due_date, task.days_before, task.local_minute
            );
            post(
                &mut transaction,
                task.id,
                "reminder",
                &task.title,
                &format!("Due {}", task.due_date),
                Some(&key),
            )
            .await?;
        }
    }
    transaction.commit().await.map_err(database_error)
}

async fn deliver(app: &AppHandle, pool: &SqlitePool) -> Result<(), String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    sqlx::query(
        "UPDATE project_notifications SET desktop_state = 'inbox'
         WHERE desktop_state = 'pending' AND NOT EXISTS (
             SELECT 1 FROM active_project_tasks AS task
             JOIN project_statuses AS status ON status.id = task.status_id
             LEFT JOIN project_task_reminders AS reminder ON reminder.task_id = task.id
             WHERE task.id = project_notifications.task_id
               AND (project_notifications.kind = 'automation' OR (
                 status.category NOT IN ('done', 'closed')
                 AND project_notifications.reminder_key = task.due_date || '/' || reminder.days_before || '/' || reminder.local_minute
               ))
         )",
    ).execute(&mut *transaction).await.map_err(database_error)?;
    let pending: Vec<Delivery> = sqlx::query_as(
        "UPDATE project_notifications SET desktop_state = 'attempted'
         WHERE id IN (
             SELECT id FROM project_notifications WHERE desktop_state = 'pending'
               AND (SELECT desktop_notifications FROM app_settings WHERE id = 1)
             ORDER BY id LIMIT 20
         ) RETURNING id, title, message",
    )
    .fetch_all(&mut *transaction)
    .await
    .map_err(database_error)?;
    transaction.commit().await.map_err(database_error)?;
    for item in pending {
        let result = app
            .notification()
            .builder()
            .title(item.title)
            .body(item.message)
            .show();
        let state = match result {
            Ok(()) => "sent",
            Err(failure) => {
                eprintln!("Could not send desktop notification {}: {failure}", item.id);
                "failed"
            }
        };
        sqlx::query("UPDATE project_notifications SET desktop_state = ? WHERE id = ? AND desktop_state = 'attempted'")
            .bind(state).bind(item.id).execute(pool).await.map_err(database_error)?;
    }
    Ok(())
}

async fn tick(app: &AppHandle, pool: &SqlitePool) -> Result<(), String> {
    collect(pool, Utc::now().timestamp()).await?;
    deliver(app, pool).await
}

pub(crate) fn start(app: AppHandle) {
    let pool = app.state::<SqlitePool>().inner().clone();
    tauri::async_runtime::spawn(async move {
        loop {
            if let Err(failure) = tick(&app, &pool).await {
                eprintln!("Could not check task reminders: {failure}");
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

async fn snapshot(pool: &SqlitePool) -> Result<Inbox, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    let items = sqlx::query_as(
        "SELECT notification.id, task.id AS task_id, task.list_id, notification.kind,
                notification.title, notification.message, notification.created_at,
                notification.read_at, notification.desktop_state
         FROM project_notifications AS notification
         LEFT JOIN active_project_tasks AS task ON task.id = notification.task_id
         ORDER BY notification.read_at IS NOT NULL, notification.id DESC LIMIT 200",
    )
    .fetch_all(&mut *transaction)
    .await
    .map_err(database_error)?;
    let unread =
        sqlx::query_scalar("SELECT COUNT(*) FROM project_notifications WHERE read_at IS NULL")
            .fetch_one(&mut *transaction)
            .await
            .map_err(database_error)?;
    let desktop_enabled =
        sqlx::query_scalar("SELECT desktop_notifications FROM app_settings WHERE id = 1")
            .fetch_one(&mut *transaction)
            .await
            .map_err(database_error)?;
    transaction.commit().await.map_err(database_error)?;
    Ok(Inbox {
        items,
        unread,
        desktop_enabled,
    })
}

pub(super) async fn save_reminder(
    pool: &SqlitePool,
    task_id: i64,
    reminder: Option<Reminder>,
) -> Result<Option<Reminder>, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    require_active_task(&mut transaction, task_id).await?;
    if let Some(reminder) = reminder {
        if !(0..=30).contains(&reminder.days_before) || reminder.local_minute >= 1440 {
            return Err("Choose a time and a lead time between 0 and 30 days.".into());
        }
        let due: bool =
            sqlx::query_scalar("SELECT due_date IS NOT NULL FROM project_tasks WHERE id = ?")
                .bind(task_id)
                .fetch_one(&mut *transaction)
                .await
                .map_err(database_error)?;
        if !due {
            return Err("Give this task a due date before setting a reminder.".into());
        }
        sqlx::query(
            "INSERT INTO project_task_reminders (task_id, days_before, local_minute) VALUES (?, ?, ?)
             ON CONFLICT (task_id) DO UPDATE SET days_before = excluded.days_before, local_minute = excluded.local_minute",
        ).bind(task_id).bind(reminder.days_before).bind(reminder.local_minute)
            .execute(&mut *transaction).await.map_err(database_error)?;
    } else {
        sqlx::query("DELETE FROM project_task_reminders WHERE task_id = ?")
            .bind(task_id)
            .execute(&mut *transaction)
            .await
            .map_err(database_error)?;
    }
    transaction.commit().await.map_err(database_error)?;
    Ok(reminder)
}

#[tauri::command]
pub async fn get_task_reminder(
    pool: State<'_, SqlitePool>,
    task_id: i64,
) -> Result<Option<Reminder>, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    require_active_task(&mut transaction, task_id).await?;
    let reminder = sqlx::query_as(
        "SELECT days_before, local_minute FROM project_task_reminders WHERE task_id = ?",
    )
    .bind(task_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(database_error)?;
    transaction.commit().await.map_err(database_error)?;
    Ok(reminder)
}

#[tauri::command]
pub async fn set_task_reminder(
    pool: State<'_, SqlitePool>,
    task_id: i64,
    reminder: Option<Reminder>,
) -> Result<Option<Reminder>, String> {
    save_reminder(&pool, task_id, reminder).await
}

#[tauri::command]
pub async fn get_inbox(app: AppHandle, pool: State<'_, SqlitePool>) -> Result<Inbox, String> {
    tick(&app, &pool).await?;
    snapshot(&pool).await
}

#[tauri::command]
pub async fn unread_notifications(pool: State<'_, SqlitePool>) -> Result<i64, String> {
    sqlx::query_scalar("SELECT COUNT(*) FROM project_notifications WHERE read_at IS NULL")
        .fetch_one(&*pool)
        .await
        .map_err(database_error)
}

#[tauri::command]
pub async fn mark_notifications_read(
    pool: State<'_, SqlitePool>,
    id: Option<i64>,
) -> Result<Inbox, String> {
    sqlx::query("UPDATE project_notifications SET read_at = CURRENT_TIMESTAMP WHERE read_at IS NULL AND (?1 IS NULL OR id = ?1)")
        .bind(id).execute(&*pool).await.map_err(database_error)?;
    snapshot(&pool).await
}

#[tauri::command]
pub async fn set_desktop_notifications(
    app: AppHandle,
    pool: State<'_, SqlitePool>,
    enabled: bool,
) -> Result<Inbox, String> {
    if enabled {
        let permission = app
            .notification()
            .request_permission()
            .map_err(|failure| format!("Could not enable desktop notifications: {failure}"))?;
        if !matches!(permission, tauri::plugin::PermissionState::Granted) {
            return Err(
                "Allow notifications in your system settings before enabling desktop alerts."
                    .into(),
            );
        }
    }
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    sqlx::query("UPDATE app_settings SET desktop_notifications = ? WHERE id = 1")
        .bind(enabled)
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;
    if !enabled {
        sqlx::query("UPDATE project_notifications SET desktop_state = 'inbox' WHERE desktop_state = 'pending'")
            .execute(&mut *transaction).await.map_err(database_error)?;
    }
    transaction.commit().await.map_err(database_error)?;
    snapshot(&pool).await
}
