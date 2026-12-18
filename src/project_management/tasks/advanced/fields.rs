use super::super::{
    details::{is_calendar_date, validate_label},
    repository::ensure_active_list,
};
use super::{activity, database_error};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

#[derive(Clone, Copy, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    Number,
    Date,
    Checkbox,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct FieldValue {
    id: i64,
    name: String,
    kind: FieldKind,
    value: Option<String>,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum FieldChange {
    Add { name: String, kind: FieldKind },
    Rename { field_id: i64, name: String },
    Remove { field_id: i64 },
}

pub(super) async fn read(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
) -> Result<Vec<FieldValue>, String> {
    sqlx::query_as(
        "SELECT field.id, field.name, field.kind, entry.value FROM project_custom_fields AS field
         LEFT JOIN project_custom_field_values AS entry ON entry.field_id = field.id AND entry.task_id = ?
         WHERE field.list_id = ? ORDER BY field.id",
    )
    .bind(task_id)
    .bind(list_id)
    .fetch_all(connection)
    .await
    .map_err(database_error)
}

fn validate_value(kind: FieldKind, value: &str) -> Result<(), String> {
    match kind {
        FieldKind::Text => validate_label(value, "Field value", 1000),
        FieldKind::Number
            if value.len() <= 64 && value.parse::<f64>().is_ok_and(f64::is_finite) =>
        {
            Ok(())
        }
        FieldKind::Date if is_calendar_date(value) => Ok(()),
        FieldKind::Checkbox if matches!(value, "true" | "false") => Ok(()),
        _ => Err("Enter a value that matches the custom field type.".into()),
    }
}

pub(super) async fn write(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
    field_id: i64,
    value: Option<String>,
) -> Result<(), String> {
    let (name, kind): (String, FieldKind) =
        sqlx::query_as("SELECT name, kind FROM project_custom_fields WHERE id = ? AND list_id = ?")
            .bind(field_id)
            .bind(list_id)
            .fetch_optional(&mut *connection)
            .await
            .map_err(database_error)?
            .ok_or("This custom field does not belong to the List.")?;
    let value = value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let result = if let Some(value) = value {
        validate_value(kind, value)?;
        sqlx::query(
            "INSERT INTO project_custom_field_values (task_id, field_id, list_id, value) VALUES (?, ?, ?, ?)
             ON CONFLICT (task_id, field_id) DO UPDATE SET value = excluded.value WHERE value != excluded.value",
        )
        .bind(task_id)
        .bind(field_id)
        .bind(list_id)
        .bind(value)
        .execute(&mut *connection)
        .await
        .map_err(database_error)?
    } else {
        sqlx::query("DELETE FROM project_custom_field_values WHERE task_id = ? AND field_id = ?")
            .bind(task_id)
            .bind(field_id)
            .execute(&mut *connection)
            .await
            .map_err(database_error)?
    };
    if result.rows_affected() > 0 {
        activity::record(connection, task_id, "Custom field updated", Some(&name)).await?;
    }
    Ok(())
}

pub(in crate::project_management::tasks) async fn change(
    pool: &SqlitePool,
    list_id: i64,
    update: FieldChange,
) -> Result<(), String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    ensure_active_list(&mut transaction, list_id).await?;
    let result = match update {
        FieldChange::Add { name, kind } => {
            validate_label(name.trim(), "Field name", 60)?;
            sqlx::query("INSERT INTO project_custom_fields (list_id, name, kind) VALUES (?, ?, ?)")
                .bind(list_id)
                .bind(name.trim())
                .bind(kind)
                .execute(&mut *transaction)
                .await
        }
        FieldChange::Rename { field_id, name } => {
            validate_label(name.trim(), "Field name", 60)?;
            sqlx::query("UPDATE project_custom_fields SET name = ? WHERE list_id = ? AND id = ?")
                .bind(name.trim())
                .bind(list_id)
                .bind(field_id)
                .execute(&mut *transaction)
                .await
        }
        FieldChange::Remove { field_id } => {
            sqlx::query("DELETE FROM project_custom_fields WHERE list_id = ? AND id = ?")
                .bind(list_id)
                .bind(field_id)
                .execute(&mut *transaction)
                .await
        }
    }
    .map_err(|failure| match failure.as_database_error() {
        Some(constraint) if constraint.is_unique_violation() => {
            "A field in this List already uses that name.".into()
        }
        _ => database_error(failure),
    })?;
    if result.rows_affected() != 1 {
        return Err("This custom field no longer exists.".into());
    }
    transaction.commit().await.map_err(database_error)
}

#[tauri::command]
pub async fn change_custom_fields(
    pool: State<'_, SqlitePool>,
    list_id: i64,
    update: FieldChange,
) -> Result<(), String> {
    change(&pool, list_id, update).await
}
