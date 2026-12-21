use super::{
    advanced::time,
    repository::{database_error, is_done, update_active},
    Change, Priority, Task, TaskTag,
};
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};
use tauri::State;

const ACTIVE_TASKS: &str = "FROM project_tasks AS task
    JOIN active_project_items AS list ON list.id = task.list_id
    LEFT JOIN project_tasks AS parent ON parent.id = task.parent_task_id";

#[derive(Serialize, sqlx::FromRow)]
struct Tag {
    id: i64,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub(super) tasks: Vec<Task>,
    task_tags: Vec<TaskTag>,
    tags: Vec<Tag>,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum BulkChange {
    Archive,
    SetPriority { priority: Priority },
    SetStatus { status_id: i64 },
}

pub(super) async fn read(pool: &SqlitePool) -> Result<Catalog, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    let tasks = sqlx::query_as(&format!(
        "SELECT task.* {ACTIVE_TASKS} WHERE task.archived_at IS NULL AND parent.archived_at IS NULL ORDER BY task.id"
    ))
    .fetch_all(&mut *transaction)
    .await
    .map_err(database_error)?;
    let task_tags = sqlx::query_as(&format!(
        "SELECT link.task_id, link.tag_id, tag.name {ACTIVE_TASKS}
         JOIN project_task_tags AS link ON link.task_id = task.id
         JOIN project_tags AS tag ON tag.id = link.tag_id
         WHERE task.archived_at IS NULL AND parent.archived_at IS NULL
         ORDER BY tag.normalized_name"
    ))
    .fetch_all(&mut *transaction)
    .await
    .map_err(database_error)?;
    let tags = sqlx::query_as("SELECT id, name FROM project_tags ORDER BY normalized_name")
        .fetch_all(&mut *transaction)
        .await
        .map_err(database_error)?;
    transaction.commit().await.map_err(database_error)?;
    Ok(Catalog {
        tasks,
        task_tags,
        tags,
    })
}

fn bind_ids(query: &mut QueryBuilder<'_, Sqlite>, task_ids: &[i64]) {
    let mut ids = query.separated(", ");
    for id in task_ids {
        ids.push_bind(*id);
    }
    ids.push_unseparated(")");
}

pub(super) async fn bulk(
    pool: &SqlitePool,
    mut task_ids: Vec<i64>,
    update: BulkChange,
) -> Result<(), String> {
    if task_ids.is_empty() || task_ids.len() > 500 {
        return Err("Select between 1 and 500 tasks.".into());
    }
    task_ids.sort_unstable();
    task_ids.dedup();

    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    let mut query = QueryBuilder::new(format!(
        "SELECT task.id, task.list_id {ACTIVE_TASKS}
         WHERE task.archived_at IS NULL AND parent.archived_at IS NULL AND task.id IN ("
    ));
    bind_ids(&mut query, &task_ids);
    let tasks = query
        .build_query_as::<(i64, i64)>()
        .fetch_all(&mut *transaction)
        .await
        .map_err(database_error)?;
    if tasks.len() != task_ids.len() {
        return Err("Some selected tasks are unavailable. Refresh and try again.".into());
    }

    match update {
        BulkChange::SetStatus { status_id } => {
            let list_id = tasks[0].1;
            if tasks.iter().any(|&(_, other_list)| other_list != list_id) {
                return Err("Select tasks from one List to change their status together.".into());
            }
            let done = is_done(&mut transaction, list_id, status_id).await?;
            let mut ordered = if done {
                QueryBuilder::new(
                    "WITH RECURSIVE selected AS (
                    SELECT id, position FROM project_tasks WHERE id IN (",
                )
            } else {
                QueryBuilder::new("SELECT id FROM project_tasks WHERE id IN (")
            };
            bind_ids(&mut ordered, &task_ids);
            if done {
                // A prerequisite has fewer ancestors than any task it blocks.
                ordered.push("), prerequisites(task_id, prerequisite_id) AS (
                    SELECT edge.task_id, edge.prerequisite_id FROM project_task_dependencies AS edge
                    JOIN selected ON selected.id = edge.task_id
                    UNION
                    SELECT prerequisites.task_id, edge.prerequisite_id FROM prerequisites
                    JOIN project_task_dependencies AS edge ON edge.task_id = prerequisites.prerequisite_id
                ) SELECT selected.id FROM selected ORDER BY
                  (SELECT COUNT(*) FROM prerequisites WHERE task_id = selected.id), position, id");
            } else {
                ordered.push(" ORDER BY position, id");
            }
            let ordered_ids = ordered
                .build_query_scalar::<i64>()
                .fetch_all(&mut *transaction)
                .await
                .map_err(database_error)?;
            for task_id in ordered_ids {
                update_active(
                    &mut transaction,
                    list_id,
                    Change::SetStatus { task_id, status_id },
                )
                .await?;
            }
        }
        change => {
            let mut update = QueryBuilder::<Sqlite>::new("UPDATE project_tasks SET ");
            let (event, detail) = match change {
                BulkChange::Archive => {
                    update.push("archived_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')");
                    ("Task archived", None)
                }
                BulkChange::SetPriority { priority } => {
                    update.push("priority = ").push_bind(priority);
                    ("Priority changed", Some(format!("{priority:?}")))
                }
                BulkChange::SetStatus { .. } => {
                    unreachable!("Status changes update the board order")
                }
            };
            update.push(", updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id IN (");
            bind_ids(&mut update, &task_ids);
            update
                .build()
                .execute(&mut *transaction)
                .await
                .map_err(database_error)?;
            let mut log = QueryBuilder::<Sqlite>::new(
                "INSERT INTO project_task_activity (task_id, event, detail) SELECT id, ",
            );
            log.push_bind(event)
                .push(", ")
                .push_bind(detail)
                .push(" FROM project_tasks WHERE id IN (");
            bind_ids(&mut log, &task_ids);
            log.build()
                .execute(&mut *transaction)
                .await
                .map_err(database_error)?;
            if matches!(change, BulkChange::Archive) {
                time::stop_unavailable(&mut transaction).await?;
            }
        }
    }
    #[cfg(google_calendar)]
    crate::integrations::calendar::tasks::reconcile(&mut transaction).await?;
    transaction.commit().await.map_err(database_error)
}

#[tauri::command]
pub async fn get_task_catalog(pool: State<'_, SqlitePool>) -> Result<Catalog, String> {
    read(&pool).await
}

#[tauri::command]
pub async fn bulk_change_tasks(
    pool: State<'_, SqlitePool>,
    task_ids: Vec<i64>,
    update: BulkChange,
) -> Result<(), String> {
    bulk(&pool, task_ids, update).await
}
