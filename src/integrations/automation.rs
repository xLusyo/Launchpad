use super::{database_error, notifications};
use crate::{
    crm::clean_label,
    project_management::tasks::{add_task_tag, advanced::activity},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

#[derive(Clone, Copy, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum Trigger {
    Created,
    StatusEntered,
}

#[derive(Clone, Copy, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum Action {
    Priority,
    Tag,
    Inbox,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    id: i64,
    name: String,
    enabled: bool,
    trigger: Trigger,
    status_id: Option<i64>,
    action: Action,
    action_value: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleInput {
    pub(super) id: Option<i64>,
    pub(super) name: String,
    pub(super) enabled: bool,
    pub(super) trigger: Trigger,
    pub(super) status_id: Option<i64>,
    pub(super) action: Action,
    pub(super) action_value: String,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RuleChange {
    Save { rule: RuleInput },
    Remove { id: i64 },
}

async fn require_list(connection: &mut SqliteConnection, list_id: i64) -> Result<(), String> {
    let valid: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM active_project_items WHERE id = ? AND kind = 'list')",
    )
    .bind(list_id)
    .fetch_one(connection)
    .await
    .map_err(database_error)?;
    if !valid {
        return Err("This List is unavailable or archived.".into());
    }
    Ok(())
}

async fn read(connection: &mut SqliteConnection, list_id: i64) -> Result<Vec<Rule>, String> {
    sqlx::query_as(
        "SELECT id, name, enabled, trigger, status_id, action, action_value
                    FROM project_automation_rules WHERE list_id = ? ORDER BY id",
    )
    .bind(list_id)
    .fetch_all(connection)
    .await
    .map_err(database_error)
}

async fn save(
    connection: &mut SqliteConnection,
    list_id: i64,
    rule: RuleInput,
) -> Result<(), String> {
    let name = clean_label(&rule.name, "rule name", 80)?;
    match (rule.trigger, rule.status_id) {
        (Trigger::Created, None) => {}
        (Trigger::StatusEntered, Some(status_id)) => {
            let valid: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM project_statuses WHERE list_id = ? AND id = ?)",
            )
            .bind(list_id)
            .bind(status_id)
            .fetch_one(&mut *connection)
            .await
            .map_err(database_error)?;
            if !valid {
                return Err("Choose a status from this List.".into());
            }
        }
        _ => return Err("Choose a valid trigger and status combination.".into()),
    }
    let value = match rule.action {
        Action::Priority => {
            if !matches!(
                rule.action_value.as_str(),
                "none" | "low" | "normal" | "high" | "urgent"
            ) {
                return Err("Choose a valid task priority.".into());
            }
            rule.action_value
        }
        Action::Tag => clean_label(&rule.action_value, "tag name", 40)?,
        Action::Inbox => clean_label(&rule.action_value, "alert message", 300)?,
    };
    let statement = if rule.id.is_some() {
        "UPDATE project_automation_rules SET name = ?1, enabled = ?2, trigger = ?3,
             status_id = ?4, action = ?5, action_value = ?6 WHERE list_id = ?7 AND id = ?8"
    } else {
        "INSERT INTO project_automation_rules (name, enabled, trigger, status_id, action, action_value, list_id, id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"
    };
    let result = sqlx::query(statement)
        .bind(name)
        .bind(rule.enabled)
        .bind(rule.trigger)
        .bind(rule.status_id)
        .bind(rule.action)
        .bind(value)
        .bind(list_id)
        .bind(rule.id)
        .execute(connection)
        .await
        .map_err(|failure| {
            if failure
                .as_database_error()
                .is_some_and(|error| error.is_unique_violation())
            {
                "An automation in this List already uses that name.".into()
            } else {
                database_error(failure)
            }
        })?;
    if result.rows_affected() != 1 {
        return Err("This rule no longer exists.".into());
    }
    Ok(())
}

pub(super) async fn change(
    pool: &SqlitePool,
    list_id: i64,
    update: RuleChange,
) -> Result<Vec<Rule>, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    require_list(&mut transaction, list_id).await?;
    match update {
        RuleChange::Save { rule } => save(&mut transaction, list_id, rule).await?,
        RuleChange::Remove { id } => {
            let removed =
                sqlx::query("DELETE FROM project_automation_rules WHERE list_id = ? AND id = ?")
                    .bind(list_id)
                    .bind(id)
                    .execute(&mut *transaction)
                    .await
                    .map_err(database_error)?;
            if removed.rows_affected() != 1 {
                return Err("This rule no longer exists.".into());
            }
        }
    }
    let rules = read(&mut transaction, list_id).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(rules)
}

pub(crate) async fn run(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
    event: Trigger,
    status_id: Option<i64>,
) -> Result<(), String> {
    let rules: Vec<Rule> = sqlx::query_as(
        "SELECT id, name, enabled, trigger, status_id, action, action_value FROM project_automation_rules
         WHERE list_id = ? AND trigger = ? AND status_id IS ? AND enabled = 1 ORDER BY id",
    ).bind(list_id).bind(event).bind(status_id).fetch_all(&mut *connection).await.map_err(database_error)?;
    for rule in rules {
        match rule.action {
            Action::Priority => {
                sqlx::query("UPDATE project_tasks SET priority = ? WHERE id = ?")
                    .bind(&rule.action_value)
                    .bind(task_id)
                    .execute(&mut *connection)
                    .await
                    .map_err(database_error)?;
            }
            Action::Tag => add_task_tag(connection, task_id, &rule.action_value).await?,
            Action::Inbox => {
                let title: String =
                    sqlx::query_scalar("SELECT title FROM project_tasks WHERE id = ?")
                        .bind(task_id)
                        .fetch_one(&mut *connection)
                        .await
                        .map_err(database_error)?;
                notifications::post(
                    connection,
                    task_id,
                    "automation",
                    &title,
                    &rule.action_value,
                    None,
                )
                .await?;
            }
        }
        activity::record(connection, task_id, "Automation ran", Some(&rule.name)).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_automation_rules(
    pool: State<'_, SqlitePool>,
    list_id: i64,
) -> Result<Vec<Rule>, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    require_list(&mut transaction, list_id).await?;
    let rules = read(&mut transaction, list_id).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(rules)
}

#[tauri::command]
pub async fn change_automation_rules(
    pool: State<'_, SqlitePool>,
    list_id: i64,
    update: RuleChange,
) -> Result<Vec<Rule>, String> {
    change(&pool, list_id, update).await
}
