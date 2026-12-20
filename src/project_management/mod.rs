mod appearance;
mod repository;
pub mod saved_views;
pub mod tasks;
#[cfg(test)]
mod tests;
mod workflow;

use appearance::SpaceAppearance;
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
    #[sqlx(flatten)]
    appearance: SpaceAppearance,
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

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct ProjectCompany {
    item_id: i64,
    company_id: i64,
    name: String,
    archived: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Organization {
    items: Vec<Item>,
    statuses: Vec<Status>,
    favorite_ids: Vec<i64>,
    company_links: Vec<ProjectCompany>,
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
        #[serde(default)]
        appearance: SpaceAppearance,
    },
    Rename {
        id: i64,
        name: String,
        appearance: Option<SpaceAppearance>,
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
    Favorite {
        id: i64,
        is_favorite: bool,
    },
    CustomizeStatus {
        list_id: i64,
        update: workflow::StatusChange,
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
