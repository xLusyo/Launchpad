use super::{database_error, files, require_active_task};
use crate::{crm::clean_label, project_management::tasks::advanced::activity};
use serde::Serialize;
use sqlx::{SqliteConnection, SqlitePool};
use tauri::{AppHandle, State};

const MAX_BYTES: usize = 25 * 1024 * 1024;

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    id: i64,
    name: String,
    bytes: i64,
    created_at: String,
}

async fn list(connection: &mut SqliteConnection, task_id: i64) -> Result<Vec<Attachment>, String> {
    require_active_task(connection, task_id).await?;
    sqlx::query_as(
        "SELECT id, name, length(contents) AS bytes, created_at
                    FROM project_task_attachments WHERE task_id = ? ORDER BY id DESC",
    )
    .bind(task_id)
    .fetch_all(connection)
    .await
    .map_err(database_error)
}

pub(super) async fn insert(
    pool: &SqlitePool,
    task_id: i64,
    name: &str,
    contents: Vec<u8>,
) -> Result<Vec<Attachment>, String> {
    let name = clean_label(name, "filename", 255)?;
    if name.contains(['/', '\\']) || matches!(name.as_str(), "." | "..") {
        return Err("The attachment name is not a plain filename.".into());
    }
    if contents.len() > MAX_BYTES {
        return Err("Attachments must be 25 MB or smaller.".into());
    }
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    require_active_task(&mut transaction, task_id).await?;
    sqlx::query("INSERT INTO project_task_attachments (task_id, name, contents) VALUES (?, ?, ?)")
        .bind(task_id)
        .bind(&name)
        .bind(contents)
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;
    activity::record(&mut transaction, task_id, "File attached", Some(&name)).await?;
    let attachments = list(&mut transaction, task_id).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(attachments)
}

async fn bytes(
    pool: &SqlitePool,
    task_id: i64,
    attachment_id: i64,
) -> Result<(String, Vec<u8>), String> {
    sqlx::query_as(
        "SELECT attachment.name, attachment.contents FROM project_task_attachments AS attachment
         JOIN active_project_tasks AS task ON task.id = attachment.task_id
         WHERE task.id = ? AND attachment.id = ?",
    )
    .bind(task_id)
    .bind(attachment_id)
    .fetch_optional(pool)
    .await
    .map_err(database_error)?
    .ok_or_else(|| "This attachment is unavailable.".into())
}

pub(super) async fn remove(
    pool: &SqlitePool,
    task_id: i64,
    attachment_id: i64,
) -> Result<Vec<Attachment>, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    require_active_task(&mut transaction, task_id).await?;
    let name: String = sqlx::query_scalar(
        "DELETE FROM project_task_attachments WHERE task_id = ? AND id = ? RETURNING name",
    )
    .bind(task_id)
    .bind(attachment_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(database_error)?
    .ok_or("This attachment is unavailable.")?;
    activity::record(&mut transaction, task_id, "Attachment removed", Some(&name)).await?;
    let attachments = list(&mut transaction, task_id).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(attachments)
}

#[tauri::command]
pub async fn get_attachments(
    pool: State<'_, SqlitePool>,
    task_id: i64,
) -> Result<Vec<Attachment>, String> {
    let mut connection = pool.acquire().await.map_err(database_error)?;
    list(&mut connection, task_id).await
}

#[tauri::command]
pub async fn attach_file(
    app: AppHandle,
    pool: State<'_, SqlitePool>,
    task_id: i64,
) -> Result<Option<Vec<Attachment>>, String> {
    let Some((path, contents)) =
        files::pick_and_read(app, "Attach a file", None, MAX_BYTES).await?
    else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("The file needs a valid filename.")?;
    insert(&pool, task_id, name, contents).await.map(Some)
}

#[tauri::command]
pub async fn save_attachment(
    app: AppHandle,
    pool: State<'_, SqlitePool>,
    task_id: i64,
    attachment_id: i64,
) -> Result<bool, String> {
    let (name, contents) = bytes(&pool, task_id, attachment_id).await?;
    files::pick_and_write(app, &name, contents).await
}

#[tauri::command]
pub async fn remove_attachment(
    pool: State<'_, SqlitePool>,
    task_id: i64,
    attachment_id: i64,
) -> Result<Vec<Attachment>, String> {
    remove(&pool, task_id, attachment_id).await
}
