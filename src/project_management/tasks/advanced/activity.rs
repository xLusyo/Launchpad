use super::super::repository::database_error;
use serde::Serialize;
use sqlx::SqliteConnection;

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct Activity {
    id: i64,
    event: String,
    detail: Option<String>,
    occurred_at: String,
}

pub(crate) async fn record(
    connection: &mut SqliteConnection,
    task_id: i64,
    event: &str,
    detail: Option<&str>,
) -> Result<(), String> {
    sqlx::query("INSERT INTO project_task_activity (task_id, event, detail) VALUES (?, ?, ?)")
        .bind(task_id)
        .bind(event)
        .bind(detail)
        .execute(connection)
        .await
        .map_err(database_error)?;
    Ok(())
}

pub(super) async fn recent(
    connection: &mut SqliteConnection,
    task_id: i64,
) -> Result<Vec<Activity>, String> {
    sqlx::query_as(
        "SELECT id, event, detail, occurred_at FROM project_task_activity
         WHERE task_id = ? ORDER BY id DESC LIMIT 100",
    )
    .bind(task_id)
    .fetch_all(connection)
    .await
    .map_err(database_error)
}
