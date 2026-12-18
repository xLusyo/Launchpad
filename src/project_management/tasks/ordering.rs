use super::repository::database_error;
use sqlx::SqliteConnection;

pub(super) async fn next_position(
    connection: &mut SqliteConnection,
    list_id: i64,
    status_id: i64,
) -> Result<i64, String> {
    sqlx::query_scalar(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM project_tasks
         WHERE list_id = ? AND status_id = ? AND parent_task_id IS NULL AND archived_at IS NULL",
    )
    .bind(list_id)
    .bind(status_id)
    .fetch_one(connection)
    .await
    .map_err(database_error)
}

pub(super) async fn position_before(
    connection: &mut SqliteConnection,
    list_id: i64,
    status_id: i64,
    task_id: i64,
    before_task_id: i64,
) -> Result<i64, String> {
    let position: i64 = sqlx::query_scalar(
        "SELECT position FROM project_tasks
         WHERE list_id = ? AND status_id = ? AND parent_task_id IS NULL
           AND archived_at IS NULL AND id = ? AND id != ?",
    )
    .bind(list_id)
    .bind(status_id)
    .bind(before_task_id)
    .bind(task_id)
    .fetch_optional(&mut *connection)
    .await
    .map_err(database_error)?
    .ok_or("Choose an active card in the destination column.")?;

    sqlx::query(
        "UPDATE project_tasks SET position = position + 1
         WHERE list_id = ? AND status_id = ? AND parent_task_id IS NULL
           AND archived_at IS NULL AND position >= ? AND id != ?",
    )
    .bind(list_id)
    .bind(status_id)
    .bind(position)
    .bind(task_id)
    .execute(connection)
    .await
    .map_err(database_error)?;
    Ok(position)
}
