pub(crate) mod activity;
pub(crate) mod dependencies;
pub mod fields;
pub(crate) mod recurrence;
pub mod templates;
pub mod time;

use super::repository::{database_error, ensure_active_list, task_placement};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum AdvancedChange {
    Schedule {
        estimate_minutes: Option<i64>,
        recurrence: Option<String>,
    },
    StartTimer,
    StopTimer,
    LogTime {
        minutes: i64,
    },
    AddDependency {
        prerequisite_id: i64,
    },
    RemoveDependency {
        prerequisite_id: i64,
    },
    SetField {
        field_id: i64,
        value: Option<String>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskExtras {
    entries: Vec<time::TimeEntry>,
    tracked_seconds: i64,
    dependencies: Vec<dependencies::Dependency>,
    fields: Vec<fields::FieldValue>,
    activity: Vec<activity::Activity>,
}

pub(super) async fn update(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
    update: AdvancedChange,
) -> Result<(), String> {
    match update {
        AdvancedChange::Schedule {
            estimate_minutes,
            recurrence,
        } => recurrence::schedule(connection, task_id, estimate_minutes, recurrence).await,
        AdvancedChange::StartTimer => time::start(connection, task_id).await,
        AdvancedChange::StopTimer => time::stop(connection, task_id).await,
        AdvancedChange::LogTime { minutes } => time::log(connection, task_id, minutes).await,
        AdvancedChange::AddDependency { prerequisite_id } => {
            dependencies::add(connection, task_id, prerequisite_id).await
        }
        AdvancedChange::RemoveDependency { prerequisite_id } => {
            dependencies::remove(connection, task_id, prerequisite_id).await
        }
        AdvancedChange::SetField { field_id, value } => {
            fields::write(connection, list_id, task_id, field_id, value).await
        }
    }
}

#[tauri::command]
pub async fn get_task_extras(
    pool: State<'_, SqlitePool>,
    list_id: i64,
    task_id: i64,
) -> Result<TaskExtras, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    ensure_active_list(&mut transaction, list_id).await?;
    task_placement(&mut transaction, list_id, task_id, false).await?;
    let result = TaskExtras {
        entries: time::entries(&mut transaction, task_id).await?,
        tracked_seconds: time::total(&mut transaction, Some(task_id)).await?,
        dependencies: dependencies::read(&mut transaction, task_id).await?,
        fields: fields::read(&mut transaction, list_id, task_id).await?,
        activity: activity::recent(&mut transaction, task_id).await?,
    };
    transaction.commit().await.map_err(database_error)?;
    Ok(result)
}
