use super::{database_error, directory::require_active_company};
use crate::{integrations::require_active_task, project_management::tasks::advanced::activity};
use serde::Serialize;
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct Choice {
    id: i64,
    name: String,
    archived: bool,
}

#[derive(Serialize)]
pub struct ContactLinks {
    linked: Vec<Choice>,
    available: Vec<Choice>,
}

#[derive(Serialize)]
pub struct CompanyLink {
    linked: Option<Choice>,
    available: Vec<Choice>,
}

async fn contacts(connection: &mut SqliteConnection, task_id: i64) -> Result<ContactLinks, String> {
    require_active_task(connection, task_id).await?;
    let linked = sqlx::query_as(
        "SELECT contact.id, contact.name, contact.archived_at IS NOT NULL AS archived
         FROM crm_contacts AS contact JOIN crm_task_contacts AS link ON link.contact_id = contact.id
         WHERE link.task_id = ? ORDER BY contact.name COLLATE NOCASE, contact.id",
    )
    .bind(task_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(database_error)?;
    let available = sqlx::query_as(
        "SELECT id, name, 0 AS archived FROM crm_contacts AS contact WHERE archived_at IS NULL
         AND NOT EXISTS (SELECT 1 FROM crm_task_contacts WHERE task_id = ? AND contact_id = contact.id)
         ORDER BY name COLLATE NOCASE, id",
    ).bind(task_id).fetch_all(connection).await.map_err(database_error)?;
    Ok(ContactLinks { linked, available })
}

pub(super) async fn link_contact(
    pool: &SqlitePool,
    task_id: i64,
    contact_id: i64,
    linked: bool,
) -> Result<ContactLinks, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    require_active_task(&mut transaction, task_id).await?;
    let name: String = sqlx::query_scalar(
        "SELECT name FROM crm_contacts WHERE id = ? AND (NOT ? OR archived_at IS NULL)",
    )
    .bind(contact_id)
    .bind(linked)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(database_error)?
    .ok_or("This CRM contact is unavailable.")?;
    let statement = if linked {
        "INSERT INTO crm_task_contacts (task_id, contact_id) VALUES (?, ?) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM crm_task_contacts WHERE task_id = ? AND contact_id = ?"
    };
    let changed = sqlx::query(statement)
        .bind(task_id)
        .bind(contact_id)
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;
    if changed.rows_affected() > 0 {
        let event = if linked {
            "CRM contact linked"
        } else {
            "CRM contact unlinked"
        };
        activity::record(&mut transaction, task_id, event, Some(&name)).await?;
    }
    let result = contacts(&mut transaction, task_id).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(result)
}

async fn company(connection: &mut SqliteConnection, item_id: i64) -> Result<CompanyLink, String> {
    let active: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM active_project_items WHERE id = ?)")
            .bind(item_id)
            .fetch_one(&mut *connection)
            .await
            .map_err(database_error)?;
    if !active {
        return Err("This project is unavailable or archived.".into());
    }
    let linked = sqlx::query_as(
        "SELECT company.id, company.name, company.archived_at IS NOT NULL AS archived
         FROM crm_companies AS company JOIN crm_project_companies AS link ON link.company_id = company.id
         WHERE link.item_id = ?",
    ).bind(item_id).fetch_optional(&mut *connection).await.map_err(database_error)?;
    let available = sqlx::query_as(
        "SELECT id, name, 0 AS archived FROM crm_companies WHERE archived_at IS NULL ORDER BY name, id",
    ).fetch_all(connection).await.map_err(database_error)?;
    Ok(CompanyLink { linked, available })
}

pub(super) async fn link_company(
    pool: &SqlitePool,
    item_id: i64,
    company_id: Option<i64>,
) -> Result<CompanyLink, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    if let Some(id) = company_id {
        require_active_company(&mut transaction, id).await?;
        sqlx::query(
            "INSERT INTO crm_project_companies (item_id, company_id) VALUES (?, ?)
                     ON CONFLICT (item_id) DO UPDATE SET company_id = excluded.company_id",
        )
        .bind(item_id)
        .bind(id)
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;
    } else {
        sqlx::query("DELETE FROM crm_project_companies WHERE item_id = ?")
            .bind(item_id)
            .execute(&mut *transaction)
            .await
            .map_err(database_error)?;
    }
    let result = company(&mut transaction, item_id).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(result)
}

#[tauri::command]
pub async fn get_task_contacts(
    pool: State<'_, SqlitePool>,
    task_id: i64,
) -> Result<ContactLinks, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    let result = contacts(&mut transaction, task_id).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(result)
}

#[tauri::command]
pub async fn set_task_contact(
    pool: State<'_, SqlitePool>,
    task_id: i64,
    contact_id: i64,
    linked: bool,
) -> Result<ContactLinks, String> {
    link_contact(&pool, task_id, contact_id, linked).await
}

#[tauri::command]
pub async fn get_company_link(
    pool: State<'_, SqlitePool>,
    item_id: i64,
) -> Result<CompanyLink, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    let result = company(&mut transaction, item_id).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(result)
}

#[tauri::command]
pub async fn set_company_link(
    pool: State<'_, SqlitePool>,
    item_id: i64,
    company_id: Option<i64>,
) -> Result<CompanyLink, String> {
    link_company(&pool, item_id, company_id).await
}
