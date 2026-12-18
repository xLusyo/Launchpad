use super::repository::{active_item, database_error};
use super::Kind;
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

#[derive(Deserialize, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Filters {
    search: String,
    list_id: Option<i64>,
    category: Option<String>,
    priority: Option<String>,
    tag_id: Option<i64>,
    deadline: Option<String>,
    sort: String,
}

impl Filters {
    async fn validate(&self, connection: &mut SqliteConnection) -> Result<(), String> {
        if self.search.chars().count() > 200 || self.search.chars().any(char::is_control) {
            return Err("Enter up to 200 searchable characters.".into());
        }
        if self
            .category
            .as_deref()
            .is_some_and(|value| !matches!(value, "open" | "active" | "done" | "closed"))
            || self.priority.as_deref().is_some_and(|value| {
                !matches!(value, "none" | "low" | "normal" | "high" | "urgent")
            })
            || self.deadline.as_deref().is_some_and(|value| {
                !matches!(value, "today" | "overdue" | "upcoming" | "unscheduled")
            })
            || !matches!(self.sort.as_str(), "due" | "priority" | "title" | "updated")
        {
            return Err("Choose valid filters and a sort order.".into());
        }
        if let Some(list_id) = self.list_id {
            if active_item(connection, list_id).await?.kind != Kind::List {
                return Err("Choose an active List.".into());
            }
        }
        if let Some(tag_id) = self.tag_id {
            let exists: bool =
                sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM project_tags WHERE id = ?)")
                    .bind(tag_id)
                    .fetch_one(connection)
                    .await
                    .map_err(database_error)?;
            if !exists {
                return Err("Choose an existing tag.".into());
            }
        }
        Ok(())
    }
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SavedView {
    id: i64,
    name: String,
    #[sqlx(flatten)]
    #[serde(flatten)]
    filters: Filters,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum SavedViewChange {
    Save {
        id: Option<i64>,
        name: String,
        filters: Filters,
    },
    Remove {
        id: i64,
    },
}

async fn read(connection: &mut SqliteConnection) -> Result<Vec<SavedView>, String> {
    sqlx::query_as(
        "SELECT id, name, search, list_id, category, priority, tag_id, deadline, sort
         FROM project_saved_views ORDER BY name, id",
    )
    .fetch_all(connection)
    .await
    .map_err(database_error)
}

async fn save(
    connection: &mut SqliteConnection,
    id: Option<i64>,
    name: &str,
    filters: Filters,
) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err("Enter a saved view name between 1 and 80 characters.".into());
    }
    filters.validate(connection).await?;
    let duplicate: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM project_saved_views WHERE name = ? AND id IS NOT ?)",
    )
    .bind(name)
    .bind(id)
    .fetch_one(&mut *connection)
    .await
    .map_err(database_error)?;
    if duplicate {
        return Err("A saved view already uses that name.".into());
    }
    let statement = if id.is_some() {
        "UPDATE project_saved_views
         SET name = ?1, search = ?2, list_id = ?3, category = ?4, priority = ?5,
             tag_id = ?6, deadline = ?7, sort = ?8 WHERE id = ?9"
    } else {
        "INSERT INTO project_saved_views (name, search, list_id, category, priority, tag_id, deadline, sort, id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"
    };
    let result = sqlx::query(statement)
        .bind(name)
        .bind(filters.search.trim())
        .bind(filters.list_id)
        .bind(filters.category)
        .bind(filters.priority)
        .bind(filters.tag_id)
        .bind(filters.deadline)
        .bind(filters.sort)
        .bind(id)
        .execute(connection)
        .await
        .map_err(database_error)?;
    if result.rows_affected() == 0 {
        return Err("This saved view no longer exists.".into());
    }
    Ok(())
}

async fn change(pool: &SqlitePool, change: SavedViewChange) -> Result<Vec<SavedView>, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    match change {
        SavedViewChange::Save { id, name, filters } => {
            save(&mut transaction, id, &name, filters).await?
        }
        SavedViewChange::Remove { id } => {
            let result = sqlx::query("DELETE FROM project_saved_views WHERE id = ?")
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(database_error)?;
            if result.rows_affected() == 0 {
                return Err("This saved view no longer exists.".into());
            }
        }
    }
    let views = read(&mut transaction).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(views)
}

#[tauri::command]
pub async fn get_saved_views(pool: State<'_, SqlitePool>) -> Result<Vec<SavedView>, String> {
    let mut connection = pool.acquire().await.map_err(database_error)?;
    read(&mut connection).await
}

#[tauri::command]
pub async fn change_saved_views(
    pool: State<'_, SqlitePool>,
    update: SavedViewChange,
) -> Result<Vec<SavedView>, String> {
    change(&pool, update).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filters(search: &str) -> Filters {
        Filters {
            search: search.into(),
            list_id: None,
            category: Some("active".into()),
            priority: Some("urgent".into()),
            tag_id: None,
            deadline: Some("upcoming".into()),
            sort: "priority".into(),
        }
    }

    #[tokio::test]
    async fn saves_and_updates_filters_and_rejects_duplicate_names() {
        let pool = crate::database::connect("sqlite::memory:").await.unwrap();
        let saved = change(
            &pool,
            SavedViewChange::Save {
                id: None,
                name: "This week".into(),
                filters: filters("  release  "),
            },
        )
        .await
        .unwrap();
        let id = saved[0].id;
        assert_eq!(saved[0].filters.search, "release");
        assert_eq!(saved[0].filters.deadline.as_deref(), Some("upcoming"));
        assert!(change(
            &pool,
            SavedViewChange::Save {
                id: None,
                name: "THIS WEEK".into(),
                filters: filters("duplicate"),
            }
        )
        .await
        .is_err());
        let updated = change(
            &pool,
            SavedViewChange::Save {
                id: Some(id),
                name: "Launch".into(),
                filters: filters("launch"),
            },
        )
        .await
        .unwrap();
        assert_eq!(updated[0].name, "Launch");
        assert_eq!(updated[0].filters.search, "launch");
        assert!(change(&pool, SavedViewChange::Remove { id })
            .await
            .unwrap()
            .is_empty());
    }
}
