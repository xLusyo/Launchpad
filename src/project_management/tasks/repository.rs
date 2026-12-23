use super::{
    advanced::{self, activity, dependencies, recurrence, templates, time},
    details::{validate_description, validate_label},
    ordering, related, Change, Details, TaskList,
};
use crate::integrations::automation::{self, Trigger};
use sqlx::{SqliteConnection, SqlitePool};

#[derive(sqlx::FromRow)]
pub(super) struct Placement {
    parent_task_id: Option<i64>,
    status_id: i64,
    position: i64,
    completed: bool,
    recurrence: Option<String>,
}

impl Placement {
    async fn position_for_status(
        &self,
        connection: &mut SqliteConnection,
        list_id: i64,
        status_id: i64,
    ) -> Result<i64, String> {
        if self.parent_task_id.is_some() || self.status_id == status_id {
            return Ok(self.position);
        }
        ordering::next_position(connection, list_id, status_id).await
    }
}

pub(super) fn database_error(error: sqlx::Error) -> String {
    format!("Could not read or update tasks: {error}")
}

pub(super) async fn ensure_active_list(
    connection: &mut SqliteConnection,
    list_id: i64,
) -> Result<(), String> {
    let is_active: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM active_project_items WHERE id = ? AND kind = 'list')",
    )
    .bind(list_id)
    .fetch_one(connection)
    .await
    .map_err(database_error)?;
    if !is_active {
        return Err("This List is unavailable. Check whether it or its parent is archived.".into());
    }
    Ok(())
}

async fn snapshot(connection: &mut SqliteConnection, list_id: i64) -> Result<TaskList, String> {
    let tasks =
        sqlx::query_as("SELECT * FROM project_tasks WHERE list_id = ? ORDER BY position, id")
            .bind(list_id)
            .fetch_all(&mut *connection)
            .await
            .map_err(database_error)?;
    let checklist_items = sqlx::query_as(
        "SELECT item.id, item.task_id, item.title, item.is_checked
         FROM project_tasks AS task
         JOIN project_checklist_items AS item ON item.task_id = task.id
         WHERE task.list_id = ? ORDER BY item.id",
    )
    .bind(list_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(database_error)?;
    let tags = sqlx::query_as(
        "SELECT link.task_id, link.tag_id, tag.name
         FROM project_tasks AS task
         JOIN project_task_tags AS link ON link.task_id = task.id
         JOIN project_tags AS tag ON tag.id = link.tag_id
         WHERE task.list_id = ? ORDER BY tag.normalized_name",
    )
    .bind(list_id)
    .fetch_all(connection)
    .await
    .map_err(database_error)?;
    Ok(TaskList {
        tasks,
        checklist_items,
        tags,
    })
}

pub(super) async fn get(pool: &SqlitePool, list_id: i64) -> Result<TaskList, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    ensure_active_list(&mut transaction, list_id).await?;
    let tasks = snapshot(&mut transaction, list_id).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(tasks)
}

pub(super) async fn task_placement(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
    archived: bool,
) -> Result<Placement, String> {
    sqlx::query_as(
        "SELECT task.parent_task_id, task.status_id, task.position, task.recurrence,
                task.completed_at IS NOT NULL AS completed FROM project_tasks AS task
         LEFT JOIN project_tasks AS parent ON parent.id = task.parent_task_id
         WHERE task.list_id = ? AND task.id = ?
           AND (task.archived_at IS NOT NULL) = ? AND parent.archived_at IS NULL",
    )
    .bind(list_id)
    .bind(task_id)
    .bind(archived)
    .fetch_optional(connection)
    .await
    .map_err(database_error)?
    .ok_or_else(|| {
        if archived {
            "This task cannot be restored. Check whether its parent is archived.".into()
        } else {
            "This task is unavailable. Check whether it or its parent is archived.".into()
        }
    })
}

pub(super) async fn is_done(
    connection: &mut SqliteConnection,
    list_id: i64,
    status_id: i64,
) -> Result<bool, String> {
    sqlx::query_scalar(
        "SELECT category = 'done' FROM project_statuses WHERE list_id = ? AND id = ?",
    )
    .bind(list_id)
    .bind(status_id)
    .fetch_optional(connection)
    .await
    .map_err(database_error)?
    .ok_or_else(|| "Choose a status from this List.".into())
}

pub(super) async fn create(
    connection: &mut SqliteConnection,
    list_id: i64,
    title: &str,
    parent_task_id: Option<i64>,
    status_id: Option<i64>,
) -> Result<i64, String> {
    let title = title.trim();
    validate_label(title, "Task title", 200)?;
    if let Some(parent) = parent_task_id {
        if task_placement(connection, list_id, parent, false)
            .await?
            .parent_task_id
            .is_some()
        {
            return Err("A subtask cannot have subtasks of its own.".into());
        }
    }
    let status_id = match status_id {
        Some(id) => id,
        None => sqlx::query_scalar(
            "SELECT id FROM project_statuses WHERE list_id = ? ORDER BY position LIMIT 1",
        )
        .bind(list_id)
        .fetch_optional(&mut *connection)
        .await
        .map_err(database_error)?
        .ok_or("This List has no statuses.")?,
    };
    let done = is_done(connection, list_id, status_id).await?;
    let position = if parent_task_id.is_none() {
        ordering::next_position(connection, list_id, status_id).await?
    } else {
        0
    };
    let id = sqlx::query_scalar(
        "INSERT INTO project_tasks (list_id, parent_task_id, title, status_id, position, completed_at)
         VALUES (?, ?, ?, ?, ?, CASE WHEN ? THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') END)
         RETURNING id",
    )
    .bind(list_id)
    .bind(parent_task_id)
    .bind(title)
    .bind(status_id)
    .bind(position)
    .bind(done)
    .fetch_one(&mut *connection)
    .await
    .map_err(database_error)?;
    activity::record(connection, id, "Task created", None).await?;
    Ok(id)
}

async fn edit(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
    placement: Placement,
    details: &Details,
) -> Result<(), String> {
    details.validate()?;
    if placement.recurrence.is_some() && details.due_date.is_none() {
        return Err("Turn off the repeat schedule before clearing the due date.".into());
    }
    let done = is_done(connection, list_id, details.status_id).await?;
    if done && !placement.completed {
        dependencies::ensure_ready(connection, task_id).await?;
    }
    let position = placement
        .position_for_status(connection, list_id, details.status_id)
        .await?;
    sqlx::query(
        "UPDATE project_tasks
         SET title = ?1, description = ?2, status_id = ?3, priority = ?4, start_date = ?5, due_date = ?6, position = ?7,
             recurrence_anchor_day = CASE WHEN recurrence = 'monthly' AND due_date IS NOT ?6
                 THEN CAST(strftime('%d', ?6) AS INTEGER) ELSE recurrence_anchor_day END,
             completed_at = CASE WHEN ?8 THEN COALESCE(completed_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) END
         WHERE id = ?9",
    )
    .bind(details.title.trim())
    .bind(&details.description)
    .bind(details.status_id)
    .bind(details.priority)
    .bind(&details.start_date)
    .bind(&details.due_date)
    .bind(position)
    .bind(done)
    .bind(task_id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    activity::record(connection, task_id, "Task details edited", None).await?;
    record_status_change(
        connection,
        list_id,
        task_id,
        details.status_id,
        &placement,
        done,
    )
    .await
}

async fn restore(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
) -> Result<(), String> {
    let placement = task_placement(connection, list_id, task_id, true).await?;
    let position = if placement.parent_task_id.is_none() {
        ordering::next_position(connection, list_id, placement.status_id).await?
    } else {
        placement.position
    };
    sqlx::query(
        "UPDATE project_tasks
         SET archived_at = NULL, position = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?",
    )
    .bind(position)
    .bind(task_id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    activity::record(connection, task_id, "Task restored", None).await
}

async fn record_status_change(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
    status_id: i64,
    placement: &Placement,
    done: bool,
) -> Result<(), String> {
    if status_id != placement.status_id {
        let status: String = sqlx::query_scalar("SELECT name FROM project_statuses WHERE id = ?")
            .bind(status_id)
            .fetch_one(&mut *connection)
            .await
            .map_err(database_error)?;
        activity::record(connection, task_id, "Status changed", Some(&status)).await?;
        automation::run(
            connection,
            list_id,
            task_id,
            Trigger::StatusEntered,
            Some(status_id),
        )
        .await?;
    }
    if done && !placement.completed {
        time::stop(connection, task_id).await?;
        recurrence::after_completion(connection, list_id, task_id).await?;
    }
    Ok(())
}

async fn set_status(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
    status_id: i64,
    position: i64,
    placement: &Placement,
) -> Result<(), String> {
    let done = is_done(connection, list_id, status_id).await?;
    if done && !placement.completed {
        dependencies::ensure_ready(connection, task_id).await?;
    }
    sqlx::query(
        "UPDATE project_tasks SET status_id = ?, position = ?,
         completed_at = CASE WHEN ? THEN COALESCE(completed_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) END
         WHERE id = ?",
    )
    .bind(status_id)
    .bind(position)
    .bind(done)
    .bind(task_id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    record_status_change(connection, list_id, task_id, status_id, placement, done).await
}

pub(super) async fn update_active(
    connection: &mut SqliteConnection,
    list_id: i64,
    change: Change,
) -> Result<(), String> {
    let task_id = match &change {
        Change::Edit { task_id, .. }
        | Change::SetDescription { task_id, .. }
        | Change::SetStatus { task_id, .. }
        | Change::Move { task_id, .. }
        | Change::SetPriority { task_id, .. }
        | Change::Archive { task_id }
        | Change::AddChecklistItem { task_id, .. }
        | Change::SetChecklistItem { task_id, .. }
        | Change::RenameChecklistItem { task_id, .. }
        | Change::RemoveChecklistItem { task_id, .. }
        | Change::AddTag { task_id, .. }
        | Change::RemoveTag { task_id, .. }
        | Change::Advanced { task_id, .. } => *task_id,
        Change::Create { .. } | Change::Restore { .. } | Change::UseTemplate { .. } => {
            unreachable!("Create and restore are handled separately")
        }
    };
    let placement = task_placement(connection, list_id, task_id, false).await?;
    match change {
        Change::Edit { details, .. } => {
            edit(connection, list_id, task_id, placement, &details).await?
        }
        Change::SetDescription { description, .. } => {
            validate_description(&description)?;
            sqlx::query("UPDATE project_tasks SET description = ? WHERE id = ?")
                .bind(description)
                .bind(task_id)
                .execute(&mut *connection)
                .await
                .map_err(database_error)?;
            activity::record(connection, task_id, "Description edited", None).await?;
        }
        Change::SetStatus { status_id, .. } => {
            let position = placement
                .position_for_status(connection, list_id, status_id)
                .await?;
            set_status(
                connection, list_id, task_id, status_id, position, &placement,
            )
            .await?;
        }
        Change::Move {
            status_id,
            before_task_id,
            ..
        } => {
            if placement.parent_task_id.is_some() {
                return Err("Only top-level tasks can be moved on the Board.".into());
            }
            let position = match before_task_id {
                Some(before) => {
                    ordering::position_before(connection, list_id, status_id, task_id, before)
                        .await?
                }
                None => ordering::next_position(connection, list_id, status_id).await?,
            };
            set_status(
                connection, list_id, task_id, status_id, position, &placement,
            )
            .await?;
            if status_id == placement.status_id && position != placement.position {
                activity::record(connection, task_id, "Board card reordered", None).await?;
            }
        }
        Change::SetPriority { priority, .. } => {
            sqlx::query("UPDATE project_tasks SET priority = ? WHERE id = ?")
                .bind(priority)
                .bind(task_id)
                .execute(&mut *connection)
                .await
                .map_err(database_error)?;
            activity::record(
                connection,
                task_id,
                "Priority changed",
                Some(&format!("{priority:?}")),
            )
            .await?;
        }
        Change::Archive { .. } => {
            sqlx::query(
                "UPDATE project_tasks SET archived_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?",
            )
            .bind(task_id)
            .execute(&mut *connection)
            .await
            .map_err(database_error)?;
            activity::record(connection, task_id, "Task archived", None).await?;
            time::stop_unavailable(connection).await?;
        }
        Change::Advanced { update, .. } => {
            advanced::update(connection, list_id, task_id, update).await?
        }
        related_change => {
            let event = match &related_change {
                Change::AddTag { .. } => "Tag added",
                Change::RemoveTag { .. } => "Tag removed",
                Change::AddChecklistItem { .. } => "Checklist item added",
                Change::RemoveChecklistItem { .. } => "Checklist item removed",
                _ => "Checklist updated",
            };
            related::update(connection, task_id, related_change).await?;
            activity::record(connection, task_id, event, None).await?;
        }
    }
    sqlx::query(
        "UPDATE project_tasks SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?",
    )
    .bind(task_id)
    .execute(connection)
    .await
    .map_err(database_error)?;
    Ok(())
}

pub(super) async fn change(
    pool: &SqlitePool,
    list_id: i64,
    change: Change,
) -> Result<TaskList, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    ensure_active_list(&mut transaction, list_id).await?;
    match change {
        Change::Create {
            title,
            parent_task_id,
            status_id,
        } => {
            let task_id =
                create(&mut transaction, list_id, &title, parent_task_id, status_id).await?;
            automation::run(&mut transaction, list_id, task_id, Trigger::Created, None).await?;
        }
        Change::Restore { task_id } => restore(&mut transaction, list_id, task_id).await?,
        Change::UseTemplate { template_id, title } => {
            templates::use_template(&mut transaction, list_id, template_id, title.as_deref())
                .await?;
        }
        active_change => update_active(&mut transaction, list_id, active_change).await?,
    }
    let tasks = snapshot(&mut transaction, list_id).await?;
    #[cfg(google_calendar)]
    crate::integrations::calendar::tasks::reconcile(&mut transaction).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(tasks)
}
