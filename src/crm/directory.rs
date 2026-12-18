use super::{clean_label, database_error, optional_text};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct Company {
    id: i64,
    name: String,
    website: Option<String>,
    archived_at: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct Contact {
    id: i64,
    company_id: Option<i64>,
    name: String,
    email: Option<String>,
    phone: Option<String>,
    archived_at: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct LinkedTask {
    contact_id: i64,
    task_id: i64,
    list_id: i64,
    title: String,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct LinkedProject {
    company_id: i64,
    item_id: i64,
    name: String,
    kind: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrmWorkspace {
    companies: Vec<Company>,
    contacts: Vec<Contact>,
    linked_tasks: Vec<LinkedTask>,
    linked_projects: Vec<LinkedProject>,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum CrmChange {
    SaveCompany {
        id: Option<i64>,
        name: String,
        website: Option<String>,
    },
    SaveContact {
        id: Option<i64>,
        name: String,
        email: Option<String>,
        phone: Option<String>,
        company_id: Option<i64>,
    },
    SetCompanyArchived {
        id: i64,
        archived: bool,
    },
    SetContactArchived {
        id: i64,
        archived: bool,
    },
}

#[derive(Deserialize, Serialize, sqlx::FromRow)]
pub(crate) struct ContactRecord {
    pub(crate) name: String,
    pub(crate) email: Option<String>,
    pub(crate) phone: Option<String>,
    pub(crate) company: Option<String>,
}

async fn snapshot(connection: &mut SqliteConnection) -> Result<CrmWorkspace, String> {
    let companies = sqlx::query_as("SELECT * FROM crm_companies ORDER BY name, id")
        .fetch_all(&mut *connection)
        .await
        .map_err(database_error)?;
    let contacts = sqlx::query_as("SELECT * FROM crm_contacts ORDER BY name COLLATE NOCASE, id")
        .fetch_all(&mut *connection)
        .await
        .map_err(database_error)?;
    let linked_tasks = sqlx::query_as(
        "SELECT link.contact_id, task.id AS task_id, task.list_id, task.title
         FROM crm_task_contacts AS link JOIN active_project_tasks AS task ON task.id = link.task_id
         ORDER BY task.title COLLATE NOCASE, task.id",
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(database_error)?;
    let linked_projects = sqlx::query_as(
        "SELECT link.company_id, item.id AS item_id, item.name, item.kind
         FROM crm_project_companies AS link JOIN active_project_items AS item ON item.id = link.item_id
         ORDER BY item.name COLLATE NOCASE, item.id",
    ).fetch_all(connection).await.map_err(database_error)?;
    Ok(CrmWorkspace {
        companies,
        contacts,
        linked_tasks,
        linked_projects,
    })
}

pub(super) async fn require_active_company(
    connection: &mut SqliteConnection,
    id: i64,
) -> Result<(), String> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM crm_companies WHERE id = ? AND archived_at IS NULL)",
    )
    .bind(id)
    .fetch_one(connection)
    .await
    .map_err(database_error)?;
    if !exists {
        return Err("Choose an active CRM company.".into());
    }
    Ok(())
}

async fn save_company(
    connection: &mut SqliteConnection,
    id: Option<i64>,
    name: &str,
    website: Option<&str>,
) -> Result<i64, String> {
    let name = clean_label(name, "company name", 120)?;
    let website = optional_text(website, "website", 500)?;
    if website.as_deref().is_some_and(|value| {
        !matches!(tauri::Url::parse(value), Ok(url) if matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some() && url.username().is_empty() && url.password().is_none())
    }) {
        return Err("Enter a valid HTTP or HTTPS website.".into());
    }
    let statement = if id.is_some() {
        "UPDATE crm_companies SET name = ?1, website = ?2 WHERE id = ?3 AND archived_at IS NULL RETURNING id"
    } else {
        "INSERT INTO crm_companies (name, website, id) VALUES (?1, ?2, ?3) RETURNING id"
    };
    sqlx::query_scalar(statement)
        .bind(name)
        .bind(website)
        .bind(id)
        .fetch_optional(connection)
        .await
        .map_err(|failure| unique_error(failure, "A company already uses that name."))?
        .ok_or_else(|| "This company is unavailable or archived.".into())
}

fn clean_email(value: Option<&str>) -> Result<Option<String>, String> {
    let email = optional_text(value, "email address", 254)?;
    if let Some(value) = &email {
        let Some((local, domain)) = value.split_once('@') else {
            return Err("Enter a valid email address.".into());
        };
        if local.is_empty()
            || domain.is_empty()
            || domain.contains('@')
            || value.chars().any(char::is_whitespace)
        {
            return Err("Enter a valid email address.".into());
        }
    }
    Ok(email)
}

fn unique_error(failure: sqlx::Error, message: &str) -> String {
    if failure
        .as_database_error()
        .is_some_and(|error| error.is_unique_violation())
    {
        message.into()
    } else {
        database_error(failure)
    }
}

async fn save_contact(
    connection: &mut SqliteConnection,
    id: Option<i64>,
    name: &str,
    email: Option<&str>,
    phone: Option<&str>,
    company_id: Option<i64>,
) -> Result<(), String> {
    let name = clean_label(name, "contact name", 120)?;
    let email = clean_email(email)?;
    let phone = optional_text(phone, "phone number", 60)?;
    if let Some(company) = company_id {
        let unchanged: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM crm_contacts WHERE id = ? AND company_id = ?)",
        )
        .bind(id)
        .bind(company)
        .fetch_one(&mut *connection)
        .await
        .map_err(database_error)?;
        if !unchanged {
            require_active_company(connection, company).await?;
        }
    }
    let statement = if id.is_some() {
        "UPDATE crm_contacts SET name = ?1, email = ?2, phone = ?3, company_id = ?4
         WHERE id = ?5 AND archived_at IS NULL"
    } else {
        "INSERT INTO crm_contacts (name, email, phone, company_id, id) VALUES (?1, ?2, ?3, ?4, ?5)"
    };
    let result = sqlx::query(statement)
        .bind(name)
        .bind(email)
        .bind(phone)
        .bind(company_id)
        .bind(id)
        .execute(connection)
        .await
        .map_err(|failure| unique_error(failure, "A contact already uses that email address."))?;
    if result.rows_affected() != 1 {
        return Err("This contact is unavailable or archived.".into());
    }
    Ok(())
}

pub(super) async fn change(pool: &SqlitePool, update: CrmChange) -> Result<CrmWorkspace, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    match update {
        CrmChange::SaveCompany { id, name, website } => {
            save_company(&mut transaction, id, &name, website.as_deref()).await?;
        }
        CrmChange::SaveContact {
            id,
            name,
            email,
            phone,
            company_id,
        } => {
            save_contact(
                &mut transaction,
                id,
                &name,
                email.as_deref(),
                phone.as_deref(),
                company_id,
            )
            .await?;
        }
        CrmChange::SetCompanyArchived { id, archived } => {
            let result = sqlx::query("UPDATE crm_companies SET archived_at = CASE WHEN ? THEN COALESCE(archived_at, CURRENT_TIMESTAMP) END WHERE id = ?")
                .bind(archived).bind(id).execute(&mut *transaction).await.map_err(database_error)?;
            if result.rows_affected() != 1 {
                return Err("This company no longer exists.".into());
            }
        }
        CrmChange::SetContactArchived { id, archived } => {
            let result = sqlx::query("UPDATE crm_contacts SET archived_at = CASE WHEN ? THEN COALESCE(archived_at, CURRENT_TIMESTAMP) END WHERE id = ?")
                .bind(archived).bind(id).execute(&mut *transaction).await.map_err(database_error)?;
            if result.rows_affected() != 1 {
                return Err("This contact no longer exists.".into());
            }
        }
    }
    let crm = snapshot(&mut transaction).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(crm)
}

pub(crate) async fn export_contacts(pool: &SqlitePool) -> Result<Vec<ContactRecord>, String> {
    sqlx::query_as(
        "SELECT contact.name, contact.email, contact.phone, company.name AS company
         FROM crm_contacts AS contact LEFT JOIN crm_companies AS company ON company.id = contact.company_id
         WHERE contact.archived_at IS NULL ORDER BY contact.name COLLATE NOCASE, contact.id",
    ).fetch_all(pool).await.map_err(database_error)
}

#[derive(Debug, Serialize)]
pub struct ImportSummary {
    pub(crate) imported: usize,
    pub(crate) skipped: usize,
}

pub(crate) async fn import_contacts(
    pool: &SqlitePool,
    records: Vec<ContactRecord>,
) -> Result<ImportSummary, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    let mut summary = ImportSummary {
        imported: 0,
        skipped: 0,
    };
    for (index, record) in records.into_iter().enumerate() {
        if import_row(&mut transaction, record)
            .await
            .map_err(|failure| format!("CSV row {}: {failure}", index + 2))?
        {
            summary.imported += 1;
        } else {
            summary.skipped += 1;
        }
    }
    transaction.commit().await.map_err(database_error)?;
    Ok(summary)
}

async fn import_row(
    connection: &mut SqliteConnection,
    record: ContactRecord,
) -> Result<bool, String> {
    let name = clean_label(&record.name, "contact name", 120)?;
    let email = clean_email(record.email.as_deref())?;
    let phone = optional_text(record.phone.as_deref(), "phone number", 60)?;
    let company = optional_text(record.company.as_deref(), "company name", 120)?;
    if let Some(email) = &email {
        let duplicate: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM crm_contacts WHERE email = ?)")
                .bind(email)
                .fetch_one(&mut *connection)
                .await
                .map_err(database_error)?;
        if duplicate {
            return Ok(false);
        }
    }
    let company_id = if let Some(company) = &company {
        let existing: Option<(i64, bool)> =
            sqlx::query_as("SELECT id, archived_at IS NOT NULL FROM crm_companies WHERE name = ?")
                .bind(company)
                .fetch_optional(&mut *connection)
                .await
                .map_err(database_error)?;
        Some(match existing {
            Some((_, true)) => {
                return Err(format!(
                    "Restore the company “{company}” before importing its contact."
                ))
            }
            Some((id, false)) => id,
            None => save_company(connection, None, company, None).await?,
        })
    } else {
        None
    };
    if email.is_none() {
        let duplicate: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM crm_contacts WHERE name = ? COLLATE NOCASE AND company_id IS ?)",
        ).bind(&name).bind(company_id).fetch_one(&mut *connection).await.map_err(database_error)?;
        if duplicate {
            return Ok(false);
        }
    }
    save_contact(
        connection,
        None,
        &name,
        email.as_deref(),
        phone.as_deref(),
        company_id,
    )
    .await?;
    Ok(true)
}

#[tauri::command]
pub async fn get_crm(pool: State<'_, SqlitePool>) -> Result<CrmWorkspace, String> {
    let mut transaction = pool.begin().await.map_err(database_error)?;
    let result = snapshot(&mut transaction).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(result)
}

#[tauri::command]
pub async fn change_crm(
    pool: State<'_, SqlitePool>,
    update: CrmChange,
) -> Result<CrmWorkspace, String> {
    change(&pool, update).await
}
