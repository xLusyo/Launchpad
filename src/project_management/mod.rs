mod repository;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum Kind {
    Space,
    Folder,
    List,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: i64,
    kind: Kind,
    name: String,
    parent_id: Option<i64>,
    archived_at: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct Status {
    id: i64,
    list_id: i64,
    name: String,
    category: String,
    position: i64,
}

#[derive(Serialize)]
pub struct Organization {
    items: Vec<Item>,
    statuses: Vec<Status>,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    Create {
        kind: Kind,
        name: String,
        parent_id: Option<i64>,
    },
    Rename {
        id: i64,
        name: String,
    },
    Move {
        id: i64,
        parent_id: Option<i64>,
        before_id: Option<i64>,
    },
    Archive {
        id: i64,
    },
    Restore {
        id: i64,
    },
}

#[tauri::command]
pub async fn get_organization(pool: State<'_, SqlitePool>) -> Result<Organization, String> {
    let mut transaction = pool.begin().await.map_err(repository::database_error)?;
    let organization = repository::snapshot(&mut transaction).await?;
    transaction
        .commit()
        .await
        .map_err(repository::database_error)?;
    Ok(organization)
}

#[tauri::command]
pub async fn change_organization(
    pool: State<'_, SqlitePool>,
    change: Change,
) -> Result<Organization, String> {
    repository::change(&pool, change).await
}
