use super::{activity, database_error};
use serde::Serialize;
use sqlx::SqliteConnection;

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct Dependency {
    id: i64,
    list_id: i64,
    title: String,
    resolved: bool,
    active: bool,
}

pub(super) async fn read(
    connection: &mut SqliteConnection,
    task_id: i64,
) -> Result<Vec<Dependency>, String> {
    sqlx::query_as(
        "SELECT required.id, required.list_id, required.title,
            status.category = 'done' AS resolved,
            list.id IS NOT NULL AND required.archived_at IS NULL AND parent.archived_at IS NULL AS active
         FROM project_task_dependencies AS edge
         JOIN project_tasks AS required ON required.id = edge.prerequisite_id
         JOIN project_statuses AS status ON status.id = required.status_id
         LEFT JOIN active_project_items AS list ON list.id = required.list_id
         LEFT JOIN project_tasks AS parent ON parent.id = required.parent_task_id
         WHERE edge.task_id = ? ORDER BY required.title COLLATE NOCASE, required.id",
    )
    .bind(task_id)
    .fetch_all(connection)
    .await
    .map_err(database_error)
}

pub(crate) async fn ensure_ready(
    connection: &mut SqliteConnection,
    task_id: i64,
) -> Result<(), String> {
    let blocker: Option<String> = sqlx::query_scalar(
        "SELECT required.title FROM project_task_dependencies AS edge
         JOIN project_tasks AS required ON required.id = edge.prerequisite_id
         JOIN project_statuses AS status ON status.id = required.status_id
         JOIN active_project_items AS list ON list.id = required.list_id
         LEFT JOIN project_tasks AS parent ON parent.id = required.parent_task_id
         WHERE edge.task_id = ? AND status.category != 'done'
           AND required.archived_at IS NULL AND parent.archived_at IS NULL
           AND EXISTS (
               SELECT 1 FROM project_tasks AS dependent
               JOIN active_project_items AS dependent_list ON dependent_list.id = dependent.list_id
               LEFT JOIN project_tasks AS dependent_parent ON dependent_parent.id = dependent.parent_task_id
               WHERE dependent.id = edge.task_id AND dependent.archived_at IS NULL
                 AND dependent_parent.archived_at IS NULL
           )
         ORDER BY required.id LIMIT 1",
    )
    .bind(task_id)
    .fetch_optional(connection)
    .await
    .map_err(database_error)?;
    match blocker {
        Some(title) => Err(format!("Complete the prerequisite “{title}” first.")),
        None => Ok(()),
    }
}

pub(super) async fn add(
    connection: &mut SqliteConnection,
    task_id: i64,
    prerequisite_id: i64,
) -> Result<(), String> {
    if task_id == prerequisite_id {
        return Err("Choose another task as the prerequisite.".into());
    }
    let title: String = sqlx::query_scalar(
        "SELECT task.title FROM project_tasks AS task
         JOIN active_project_items AS list ON list.id = task.list_id
         LEFT JOIN project_tasks AS parent ON parent.id = task.parent_task_id
         WHERE task.id = ? AND task.archived_at IS NULL AND parent.archived_at IS NULL",
    )
    .bind(prerequisite_id)
    .fetch_optional(&mut *connection)
    .await
    .map_err(database_error)?
    .ok_or("The selected prerequisite is unavailable.")?;
    let result = sqlx::query(
        "INSERT INTO project_task_dependencies (task_id, prerequisite_id) VALUES (?, ?)
         ON CONFLICT DO NOTHING",
    )
    .bind(task_id)
    .bind(prerequisite_id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    if result.rows_affected() > 0 {
        activity::record(connection, task_id, "Prerequisite added", Some(&title)).await?;
    }
    Ok(())
}

pub(super) async fn remove(
    connection: &mut SqliteConnection,
    task_id: i64,
    prerequisite_id: i64,
) -> Result<(), String> {
    let removed = sqlx::query(
        "DELETE FROM project_task_dependencies WHERE task_id = ? AND prerequisite_id = ?",
    )
    .bind(task_id)
    .bind(prerequisite_id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    if removed.rows_affected() > 0 {
        activity::record(connection, task_id, "Prerequisite removed", None).await?;
    }
    Ok(())
}
