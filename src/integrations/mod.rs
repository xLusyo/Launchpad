pub mod attachments;
pub mod automation;
#[cfg(google_calendar)]
pub mod calendar;
pub mod files;
pub mod notifications;
#[cfg(test)]
mod tests;
pub mod transfers;

use sqlx::SqliteConnection;

pub(super) fn database_error(failure: sqlx::Error) -> String {
    format!("Could not read or update workspace integrations: {failure}")
}

pub(crate) async fn require_active_task(
    connection: &mut SqliteConnection,
    task_id: i64,
) -> Result<(), String> {
    let active: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM active_project_tasks WHERE id = ?)")
            .bind(task_id)
            .fetch_one(connection)
            .await
            .map_err(database_error)?;
    if !active {
        return Err("This task is unavailable or archived.".into());
    }
    Ok(())
}
