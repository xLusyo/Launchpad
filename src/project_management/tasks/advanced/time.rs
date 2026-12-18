use super::{activity, database_error};
use serde::Serialize;
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct TimeEntry {
    id: i64,
    started_at: i64,
    ended_at: Option<i64>,
    is_manual: bool,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct RunningTimer {
    task_id: i64,
    title: String,
    started_at: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeOverview {
    total_seconds: i64,
    running: Option<RunningTimer>,
}

pub(super) async fn entries(
    connection: &mut SqliteConnection,
    task_id: i64,
) -> Result<Vec<TimeEntry>, String> {
    sqlx::query_as(
        "SELECT id, started_at, ended_at, is_manual FROM project_time_entries
         WHERE task_id = ? ORDER BY ended_at IS NULL DESC, started_at DESC, id DESC LIMIT 50",
    )
    .bind(task_id)
    .fetch_all(connection)
    .await
    .map_err(database_error)
}

pub(super) async fn total(
    connection: &mut SqliteConnection,
    task_id: Option<i64>,
) -> Result<i64, String> {
    sqlx::query_scalar(
        "SELECT COALESCE(SUM(ended_at - started_at), 0)
         FROM project_time_entries WHERE ended_at IS NOT NULL AND (?1 IS NULL OR task_id = ?1)",
    )
    .bind(task_id)
    .fetch_one(connection)
    .await
    .map_err(database_error)
}

pub(super) async fn start(connection: &mut SqliteConnection, task_id: i64) -> Result<(), String> {
    let running: Option<(i64, String)> = sqlx::query_as(
        "SELECT task.id, task.title FROM project_time_entries AS entry
         JOIN project_tasks AS task ON task.id = entry.task_id WHERE entry.ended_at IS NULL",
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(database_error)?;
    if let Some((running_id, title)) = running {
        if running_id == task_id {
            return Ok(());
        }
        return Err(format!(
            "Stop the timer for “{title}” before starting another."
        ));
    }
    sqlx::query("INSERT INTO project_time_entries (task_id, started_at) VALUES (?, unixepoch())")
        .bind(task_id)
        .execute(&mut *connection)
        .await
        .map_err(database_error)?;
    activity::record(connection, task_id, "Timer started", None).await
}

pub(crate) async fn stop(connection: &mut SqliteConnection, task_id: i64) -> Result<(), String> {
    let result = sqlx::query(
        "UPDATE project_time_entries SET ended_at = MAX(unixepoch(), started_at)
         WHERE task_id = ? AND ended_at IS NULL",
    )
    .bind(task_id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    if result.rows_affected() > 0 {
        activity::record(connection, task_id, "Timer stopped", None).await?;
    }
    Ok(())
}

pub(super) async fn log(
    connection: &mut SqliteConnection,
    task_id: i64,
    minutes: i64,
) -> Result<(), String> {
    if !(1..=43_200).contains(&minutes) {
        return Err("Enter between 1 and 43,200 minutes.".into());
    }
    sqlx::query(
        "INSERT INTO project_time_entries (task_id, started_at, ended_at, is_manual)
         VALUES (?, unixepoch() - ?, unixepoch(), 1)",
    )
    .bind(task_id)
    .bind(minutes * 60)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    activity::record(
        connection,
        task_id,
        "Time logged",
        Some(&format!("{minutes} min")),
    )
    .await
}

pub(crate) async fn stop_unavailable(connection: &mut SqliteConnection) -> Result<(), String> {
    let id: Option<i64> = sqlx::query_scalar(
        "SELECT task_id FROM project_time_entries AS entry WHERE entry.ended_at IS NULL
         AND NOT EXISTS (
            SELECT 1 FROM project_tasks AS task
            JOIN active_project_items AS list ON list.id = task.list_id
            LEFT JOIN project_tasks AS parent ON parent.id = task.parent_task_id
            WHERE task.id = entry.task_id AND task.archived_at IS NULL AND parent.archived_at IS NULL
         )",
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(database_error)?;
    if let Some(task_id) = id {
        stop(connection, task_id).await?;
    }
    Ok(())
}

pub(crate) async fn overview(pool: &SqlitePool) -> Result<TimeOverview, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    let total_seconds = total(&mut transaction, None).await?;
    let running = sqlx::query_as(
        "SELECT entry.task_id, task.title, entry.started_at
         FROM project_time_entries AS entry JOIN project_tasks AS task ON task.id = entry.task_id
         WHERE entry.ended_at IS NULL",
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(database_error)?;
    transaction.commit().await.map_err(database_error)?;
    Ok(TimeOverview {
        total_seconds,
        running,
    })
}

#[tauri::command]
pub async fn get_time_overview(pool: State<'_, SqlitePool>) -> Result<TimeOverview, String> {
    overview(&pool).await
}

#[tauri::command]
pub async fn stop_running_timer(pool: State<'_, SqlitePool>, task_id: i64) -> Result<(), String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    stop(&mut transaction, task_id).await?;
    transaction.commit().await.map_err(database_error)
}
