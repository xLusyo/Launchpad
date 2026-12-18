use super::tasks::advanced::{activity, dependencies, recurrence, time};
use super::{
    repository::{active_item, database_error},
    Kind,
};
use serde::Deserialize;
use sqlx::SqliteConnection;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum StatusChange {
    Add {
        name: String,
        category: String,
    },
    Edit {
        status_id: i64,
        name: String,
        category: String,
    },
    Move {
        status_id: i64,
        direction: Direction,
    },
    Remove {
        status_id: i64,
    },
}

async fn validate_status(
    connection: &mut SqliteConnection,
    list_id: i64,
    name: &str,
    category: &str,
    current: Option<i64>,
) -> Result<(), String> {
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err("Enter a status name between 1 and 60 characters.".into());
    }
    if !matches!(category, "open" | "active" | "done" | "closed") {
        return Err("Choose a status category.".into());
    }
    let names: Vec<String> =
        sqlx::query_scalar("SELECT name FROM project_statuses WHERE list_id = ? AND id IS NOT ?")
            .bind(list_id)
            .bind(current)
            .fetch_all(connection)
            .await
            .map_err(database_error)?;
    let key = name.to_lowercase();
    if names.iter().any(|other| other.to_lowercase() == key) {
        return Err("This List already has a status with that name.".into());
    }
    Ok(())
}

async fn position(
    connection: &mut SqliteConnection,
    list_id: i64,
    status_id: i64,
) -> Result<i64, String> {
    sqlx::query_scalar("SELECT position FROM project_statuses WHERE list_id = ? AND id = ?")
        .bind(list_id)
        .bind(status_id)
        .fetch_optional(connection)
        .await
        .map_err(database_error)?
        .ok_or_else(|| "This status does not belong to the List.".into())
}

async fn move_status(
    connection: &mut SqliteConnection,
    list_id: i64,
    status_id: i64,
    direction: Direction,
) -> Result<(), String> {
    let current = position(connection, list_id, status_id).await?;
    let statement = match direction {
        Direction::Up => "SELECT id, position FROM project_statuses WHERE list_id = ? AND position < ? ORDER BY position DESC LIMIT 1",
        Direction::Down => "SELECT id, position FROM project_statuses WHERE list_id = ? AND position > ? ORDER BY position LIMIT 1",
    };
    let Some((neighbor_id, neighbor_position)) = sqlx::query_as::<_, (i64, i64)>(statement)
        .bind(list_id)
        .bind(current)
        .fetch_optional(&mut *connection)
        .await
        .map_err(database_error)?
    else {
        return Ok(());
    };
    sqlx::query(
        "UPDATE project_statuses SET position =
           (SELECT MAX(position) + 1 FROM project_statuses WHERE list_id = ?) WHERE id = ?",
    )
    .bind(list_id)
    .bind(status_id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    for (id, new_position) in [(neighbor_id, current), (status_id, neighbor_position)] {
        sqlx::query("UPDATE project_statuses SET position = ? WHERE id = ?")
            .bind(new_position)
            .bind(id)
            .execute(&mut *connection)
            .await
            .map_err(database_error)?;
    }
    Ok(())
}

async fn remove_status(
    connection: &mut SqliteConnection,
    list_id: i64,
    status_id: i64,
) -> Result<(), String> {
    position(connection, list_id, status_id).await?;
    let has_other: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM project_statuses WHERE list_id = ? AND id != ?)",
    )
    .bind(list_id)
    .bind(status_id)
    .fetch_one(&mut *connection)
    .await
    .map_err(database_error)?;
    if !has_other {
        return Err("Keep at least one status in the List.".into());
    }
    let has_tasks: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM project_tasks WHERE list_id = ? AND status_id = ?)",
    )
    .bind(list_id)
    .bind(status_id)
    .fetch_one(&mut *connection)
    .await
    .map_err(database_error)?;
    if has_tasks {
        return Err(
            "Move the tasks using this status, including any archived tasks, before removing it."
                .into(),
        );
    }
    let has_rules: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM project_automation_rules WHERE list_id = ? AND status_id = ?)",
    )
    .bind(list_id)
    .bind(status_id)
    .fetch_one(&mut *connection)
    .await
    .map_err(database_error)?;
    if has_rules {
        return Err("Remove or update the automations using this status first.".into());
    }
    sqlx::query("DELETE FROM project_statuses WHERE id = ?")
        .bind(status_id)
        .execute(connection)
        .await
        .map_err(database_error)?;
    Ok(())
}

pub(super) async fn change(
    connection: &mut SqliteConnection,
    list_id: i64,
    update: StatusChange,
) -> Result<(), String> {
    if active_item(connection, list_id).await?.kind != Kind::List {
        return Err("Statuses belong to a List.".into());
    }
    match update {
        StatusChange::Add { name, category } => {
            let name = name.trim();
            validate_status(connection, list_id, name, &category, None).await?;
            sqlx::query(
                "INSERT INTO project_statuses (list_id, name, category, position)
                 SELECT ?1, ?2, ?3, COALESCE(MAX(position) + 1, 0)
                 FROM project_statuses WHERE list_id = ?1",
            )
            .bind(list_id)
            .bind(name)
            .bind(category)
            .execute(connection)
            .await
            .map_err(database_error)?;
        }
        StatusChange::Edit {
            status_id,
            name,
            category,
        } => {
            position(connection, list_id, status_id).await?;
            let name = name.trim();
            validate_status(connection, list_id, name, &category, Some(status_id)).await?;
            sqlx::query("UPDATE project_statuses SET name = ?, category = ? WHERE id = ?")
                .bind(name)
                .bind(&category)
                .bind(status_id)
                .execute(&mut *connection)
                .await
                .map_err(database_error)?;
            let changed_tasks: Vec<i64> = sqlx::query_scalar(
                "UPDATE project_tasks
                 SET completed_at = CASE WHEN ?1 THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') END,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE list_id = ?2 AND status_id = ?3 AND (completed_at IS NULL) = ?1 RETURNING id",
            )
            .bind(category == "done")
            .bind(list_id)
            .bind(status_id)
            .fetch_all(&mut *connection)
            .await
            .map_err(database_error)?;
            for task_id in changed_tasks {
                if category == "done" {
                    dependencies::ensure_ready(connection, task_id).await?;
                    time::stop(connection, task_id).await?;
                    recurrence::after_completion(connection, list_id, task_id).await?;
                }
                activity::record(
                    connection,
                    task_id,
                    "Status category changed",
                    Some(&category),
                )
                .await?;
            }
        }
        StatusChange::Move {
            status_id,
            direction,
        } => move_status(connection, list_id, status_id, direction).await?,
        StatusChange::Remove { status_id } => remove_status(connection, list_id, status_id).await?,
    }
    Ok(())
}
