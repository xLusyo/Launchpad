use super::{details::validate_label, repository::database_error, Change};
use sqlx::SqliteConnection;

pub(crate) async fn add_tag(
    connection: &mut SqliteConnection,
    task_id: i64,
    name: &str,
) -> Result<(), String> {
    validate_label(name, "Tag name", 40)?;
    let key = name.to_lowercase();
    sqlx::query(
        "INSERT INTO project_tags (name, normalized_name) VALUES (?, ?)
         ON CONFLICT (normalized_name) DO NOTHING",
    )
    .bind(name)
    .bind(&key)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    sqlx::query(
        "INSERT INTO project_task_tags (task_id, tag_id)
         SELECT ?, id FROM project_tags WHERE normalized_name = ?
         ON CONFLICT (task_id, tag_id) DO NOTHING",
    )
    .bind(task_id)
    .bind(key)
    .execute(connection)
    .await
    .map_err(database_error)?;
    Ok(())
}

pub(super) async fn update(
    connection: &mut SqliteConnection,
    task_id: i64,
    change: Change,
) -> Result<(), String> {
    let result = match change {
        Change::AddChecklistItem { title, .. } => {
            validate_label(title.trim(), "Checklist item", 200)?;
            sqlx::query("INSERT INTO project_checklist_items (task_id, title) VALUES (?, ?)")
                .bind(task_id)
                .bind(title.trim())
                .execute(connection)
                .await
        }
        Change::SetChecklistItem {
            item_id,
            is_checked,
            ..
        } => {
            sqlx::query(
                "UPDATE project_checklist_items SET is_checked = ? WHERE task_id = ? AND id = ?",
            )
            .bind(is_checked)
            .bind(task_id)
            .bind(item_id)
            .execute(connection)
            .await
        }
        Change::RenameChecklistItem { item_id, title, .. } => {
            validate_label(title.trim(), "Checklist item", 200)?;
            sqlx::query("UPDATE project_checklist_items SET title = ? WHERE task_id = ? AND id = ?")
                .bind(title.trim())
                .bind(task_id)
                .bind(item_id)
                .execute(connection)
                .await
        }
        Change::RemoveChecklistItem { item_id, .. } => {
            sqlx::query("DELETE FROM project_checklist_items WHERE task_id = ? AND id = ?")
                .bind(task_id)
                .bind(item_id)
                .execute(connection)
                .await
        }
        Change::AddTag { name, .. } => return add_tag(connection, task_id, name.trim()).await,
        Change::RemoveTag { tag_id, .. } => {
            sqlx::query("DELETE FROM project_task_tags WHERE task_id = ? AND tag_id = ?")
                .bind(task_id)
                .bind(tag_id)
                .execute(connection)
                .await
        }
        _ => unreachable!("Only checklist and tag changes are handled here"),
    }
    .map_err(database_error)?;
    if result.rows_affected() == 0 {
        return Err("This checklist item or tag is no longer attached to the task.".into());
    }
    Ok(())
}
