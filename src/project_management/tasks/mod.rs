pub mod advanced;
pub mod catalog;
mod details;
mod ordering;
mod related;
pub(crate) use related::add_tag as add_task_tag;
mod repository;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum Priority {
    None,
    Low,
    Normal,
    High,
    Urgent,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    title: String,
    description: String,
    status_id: i64,
    priority: Priority,
    start_date: Option<String>,
    due_date: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct Task {
    id: i64,
    list_id: i64,
    parent_task_id: Option<i64>,
    title: String,
    description: String,
    status_id: i64,
    priority: Priority,
    start_date: Option<String>,
    due_date: Option<String>,
    created_at: String,
    updated_at: String,
    completed_at: Option<String>,
    archived_at: Option<String>,
    estimate_minutes: Option<i64>,
    recurrence: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct ChecklistItem {
    id: i64,
    task_id: i64,
    title: String,
    is_checked: bool,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct TaskTag {
    task_id: i64,
    tag_id: i64,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskList {
    tasks: Vec<Task>,
    checklist_items: Vec<ChecklistItem>,
    tags: Vec<TaskTag>,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    Create {
        title: String,
        parent_task_id: Option<i64>,
        status_id: Option<i64>,
    },
    Edit {
        task_id: i64,
        details: Details,
    },
    SetStatus {
        task_id: i64,
        status_id: i64,
    },
    SetDescription {
        task_id: i64,
        description: String,
    },
    Move {
        task_id: i64,
        status_id: i64,
        before_task_id: Option<i64>,
    },
    SetPriority {
        task_id: i64,
        priority: Priority,
    },
    Archive {
        task_id: i64,
    },
    Restore {
        task_id: i64,
    },
    AddChecklistItem {
        task_id: i64,
        title: String,
    },
    SetChecklistItem {
        task_id: i64,
        item_id: i64,
        is_checked: bool,
    },
    RenameChecklistItem {
        task_id: i64,
        item_id: i64,
        title: String,
    },
    RemoveChecklistItem {
        task_id: i64,
        item_id: i64,
    },
    AddTag {
        task_id: i64,
        name: String,
    },
    RemoveTag {
        task_id: i64,
        tag_id: i64,
    },
    Advanced {
        task_id: i64,
        update: advanced::AdvancedChange,
    },
    UseTemplate {
        template_id: i64,
        title: Option<String>,
    },
}

#[tauri::command]
pub async fn get_tasks(pool: State<'_, SqlitePool>, list_id: i64) -> Result<TaskList, String> {
    repository::get(&pool, list_id).await
}

#[tauri::command]
pub async fn change_tasks(
    pool: State<'_, SqlitePool>,
    list_id: i64,
    change: Change,
) -> Result<TaskList, String> {
    repository::change(&pool, list_id, change).await
}

#[cfg(google_calendar)]
pub(crate) async fn move_deadline(
    c: &mut sqlx::SqliteConnection,
    task_id: i64,
    due: &str,
) -> Result<(), String> {
    let task: Task = sqlx::query_as("SELECT * FROM active_project_tasks WHERE id=?")
        .bind(task_id)
        .fetch_optional(&mut *c)
        .await
        .map_err(repository::database_error)?
        .ok_or("The linked task is archived.")?;
    if task.due_date.as_deref() == Some(due) {
        return Ok(());
    }
    let details = Details {
        title: task.title,
        description: task.description,
        status_id: task.status_id,
        priority: task.priority,
        start_date: task.start_date,
        due_date: Some(due.into()),
    };
    repository::update_active(c, task.list_id, Change::Edit { task_id, details }).await
}
