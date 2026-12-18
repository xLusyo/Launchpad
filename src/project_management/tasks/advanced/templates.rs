use super::super::{
    details::validate_label,
    repository::{create, ensure_active_list, task_placement},
};
use super::{activity, database_error};
use crate::integrations::automation::{self, Trigger};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

#[derive(Serialize, sqlx::FromRow)]
pub struct Template {
    id: i64,
    name: String,
    title: String,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum TemplateChange {
    Capture {
        list_id: i64,
        task_id: i64,
        name: String,
    },
    Remove {
        template_id: i64,
    },
}

pub(in crate::project_management::tasks) async fn capture(
    connection: &mut SqliteConnection,
    task_id: i64,
    name: &str,
) -> Result<(), String> {
    let name = name.trim();
    validate_label(name, "Template name", 80)?;
    let new_id: i64 = sqlx::query_scalar(
        "INSERT INTO project_task_templates (name, title, description, priority, estimate_minutes)
         SELECT ?, title, description, priority, estimate_minutes FROM project_tasks WHERE id = ?
         RETURNING id",
    )
    .bind(name)
    .bind(task_id)
    .fetch_one(&mut *connection)
    .await
    .map_err(|failure| match failure.as_database_error() {
        Some(constraint) if constraint.is_unique_violation() => {
            "A template already uses that name.".into()
        }
        _ => database_error(failure),
    })?;
    for statement in [
        "INSERT INTO project_template_checklist (template_id, title)
         SELECT ?, title FROM project_checklist_items WHERE task_id = ? ORDER BY id",
        "INSERT INTO project_template_tags (template_id, tag_id)
         SELECT ?, tag_id FROM project_task_tags WHERE task_id = ?",
    ] {
        sqlx::query(statement)
            .bind(new_id)
            .bind(task_id)
            .execute(&mut *connection)
            .await
            .map_err(database_error)?;
    }
    activity::record(connection, task_id, "Template saved", Some(name)).await
}

pub(crate) async fn use_template(
    connection: &mut SqliteConnection,
    list_id: i64,
    template_id: i64,
    title: Option<&str>,
) -> Result<(), String> {
    let template: Template =
        sqlx::query_as("SELECT id, name, title FROM project_task_templates WHERE id = ?")
            .bind(template_id)
            .fetch_optional(&mut *connection)
            .await
            .map_err(database_error)?
            .ok_or("This template no longer exists.")?;
    let id = create(
        connection,
        list_id,
        title.unwrap_or(&template.title),
        None,
        None,
    )
    .await?;
    sqlx::query(
        "UPDATE project_tasks SET (description, priority, estimate_minutes) =
         (SELECT description, priority, estimate_minutes FROM project_task_templates WHERE id = ?) WHERE id = ?",
    )
    .bind(template_id)
    .bind(id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    for statement in [
        "INSERT INTO project_checklist_items (task_id, title)
         SELECT ?, title FROM project_template_checklist WHERE template_id = ? ORDER BY id",
        "INSERT INTO project_task_tags (task_id, tag_id)
         SELECT ?, tag_id FROM project_template_tags WHERE template_id = ?",
    ] {
        sqlx::query(statement)
            .bind(id)
            .bind(template_id)
            .execute(&mut *connection)
            .await
            .map_err(database_error)?;
    }
    activity::record(connection, id, "Template applied", Some(&template.name)).await?;
    automation::run(connection, list_id, id, Trigger::Created, None).await
}

async fn read(connection: &mut SqliteConnection) -> Result<Vec<Template>, String> {
    sqlx::query_as("SELECT id, name, title FROM project_task_templates ORDER BY name, id")
        .fetch_all(connection)
        .await
        .map_err(database_error)
}

#[tauri::command]
pub async fn get_task_templates(pool: State<'_, SqlitePool>) -> Result<Vec<Template>, String> {
    let mut connection = pool.acquire().await.map_err(database_error)?;
    read(&mut connection).await
}

#[tauri::command]
pub async fn change_task_templates(
    pool: State<'_, SqlitePool>,
    update: TemplateChange,
) -> Result<Vec<Template>, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    match update {
        TemplateChange::Capture {
            list_id,
            task_id,
            name,
        } => {
            ensure_active_list(&mut transaction, list_id).await?;
            task_placement(&mut transaction, list_id, task_id, false).await?;
            capture(&mut transaction, task_id, &name).await?;
        }
        TemplateChange::Remove { template_id } => {
            let result = sqlx::query("DELETE FROM project_task_templates WHERE id = ?")
                .bind(template_id)
                .execute(&mut *transaction)
                .await
                .map_err(database_error)?;
            if result.rows_affected() == 0 {
                return Err("This template no longer exists.".into());
            }
        }
    }
    let templates = read(&mut transaction).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(templates)
}
