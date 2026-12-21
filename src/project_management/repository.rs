use super::{workflow, Change, Item, Kind, Organization, SpaceAppearance};
use sqlx::{SqliteConnection, SqlitePool};

pub(super) fn database_error(error: sqlx::Error) -> String {
    format!("Could not update or read project organization: {error}")
}

pub(super) async fn snapshot(connection: &mut SqliteConnection) -> Result<Organization, String> {
    let items = sqlx::query_as(
        "SELECT id, kind, name, parent_id, archived_at, space_icon, space_color
         FROM project_items ORDER BY position, id",
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(database_error)?;
    let statuses = sqlx::query_as(
        "SELECT id, list_id, name, category, position FROM project_statuses ORDER BY list_id, position",
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(database_error)?;
    let favorite_ids = sqlx::query_scalar("SELECT item_id FROM project_favorites ORDER BY item_id")
        .fetch_all(&mut *connection)
        .await
        .map_err(database_error)?;
    let company_links = sqlx::query_as(
        "SELECT link.item_id, link.company_id, company.name, company.archived_at IS NOT NULL AS archived
         FROM crm_project_companies AS link JOIN crm_companies AS company ON company.id = link.company_id
         ORDER BY link.item_id",
    )
    .fetch_all(connection)
    .await
    .map_err(database_error)?;
    Ok(Organization {
        items,
        statuses,
        favorite_ids,
        company_links,
    })
}

pub(super) async fn active_item(
    connection: &mut SqliteConnection,
    id: i64,
) -> Result<Item, String> {
    sqlx::query_as(
        "SELECT id, kind, name, parent_id, archived_at, space_icon, space_color
         FROM active_project_items WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(connection)
    .await
    .map_err(database_error)?
    .ok_or_else(|| "This item is unavailable. Check whether it or its parent is archived.".into())
}

async fn validate_parent(
    connection: &mut SqliteConnection,
    kind: Kind,
    parent_id: Option<i64>,
) -> Result<Option<Kind>, String> {
    let parent = match parent_id {
        Some(id) => Some(active_item(connection, id).await?.kind),
        None => None,
    };
    match (kind, parent) {
        (Kind::Space, None)
        | (Kind::Folder, Some(Kind::Space))
        | (Kind::List, Some(Kind::Space | Kind::Folder)) => Ok(parent),
        _ => Err("Spaces belong at the top level, Folders belong in Spaces, and Lists belong in Spaces or Folders.".into()),
    }
}

fn validate_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err("Enter a name between 1 and 120 characters without control characters.".into());
    }
    Ok(name)
}

async fn next_position(
    connection: &mut SqliteConnection,
    parent_id: Option<i64>,
) -> Result<i64, String> {
    sqlx::query_scalar(
        "SELECT COALESCE(MAX(position) + 1, 0) FROM active_project_items WHERE parent_id IS ?",
    )
    .bind(parent_id)
    .fetch_one(connection)
    .await
    .map_err(database_error)
}

async fn create(
    connection: &mut SqliteConnection,
    kind: Kind,
    name: &str,
    parent_id: Option<i64>,
    appearance: SpaceAppearance,
) -> Result<(), String> {
    let name = validate_name(name)?;
    appearance.validate(kind)?;
    let parent_kind = validate_parent(connection, kind, parent_id).await?;
    let position = next_position(connection, parent_id).await?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO project_items (kind, name, parent_id, parent_kind, position, space_icon, space_color)
         VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(kind)
    .bind(name)
    .bind(parent_id)
    .bind(parent_kind)
    .bind(position)
    .bind(appearance.icon)
    .bind(appearance.color)
    .fetch_one(&mut *connection)
    .await
    .map_err(database_error)?;
    if kind == Kind::List {
        sqlx::query(
            "INSERT INTO project_statuses (list_id, name, category, position)
            VALUES (?1, 'To Do', 'open', 0), (?1, 'In Progress', 'active', 1),
            (?1, 'In Review', 'active', 2), (?1, 'Completed', 'done', 3)",
        )
        .bind(id)
        .execute(connection)
        .await
        .map_err(database_error)?;
    }
    Ok(())
}

async fn move_item(
    connection: &mut SqliteConnection,
    id: i64,
    parent_id: Option<i64>,
    before_id: Option<i64>,
) -> Result<(), String> {
    let item = active_item(connection, id).await?;
    let parent_kind = validate_parent(connection, item.kind, parent_id).await?;
    let mut siblings = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM active_project_items WHERE parent_id IS ? AND id != ? ORDER BY position, id",
    )
    .bind(parent_id)
    .bind(id)
    .fetch_all(&mut *connection)
    .await
    .map_err(database_error)?;
    let placement = match before_id {
        Some(before) => siblings
            .iter()
            .position(|sibling| *sibling == before)
            .ok_or("Choose an active item in the destination.")?,
        None => siblings.len(),
    };
    siblings.insert(placement, id);
    sqlx::query("UPDATE project_items SET parent_id = ?, parent_kind = ? WHERE id = ?")
        .bind(parent_id)
        .bind(parent_kind)
        .bind(id)
        .execute(&mut *connection)
        .await
        .map_err(database_error)?;
    for (position, sibling) in siblings.into_iter().enumerate() {
        sqlx::query("UPDATE project_items SET position = ? WHERE id = ? AND position != ?")
            .bind(position as i64)
            .bind(sibling)
            .bind(position as i64)
            .execute(&mut *connection)
            .await
            .map_err(database_error)?;
    }
    Ok(())
}

async fn restore(connection: &mut SqliteConnection, id: i64) -> Result<(), String> {
    let item: Item = sqlx::query_as(
        "SELECT id, kind, name, parent_id, archived_at, space_icon, space_color
         FROM project_items WHERE id = ? AND archived_at IS NOT NULL",
    )
    .bind(id)
    .fetch_optional(&mut *connection)
    .await
    .map_err(database_error)?
    .ok_or("This item is no longer in the archive.")?;
    validate_parent(connection, item.kind, item.parent_id).await?;
    let position = next_position(connection, item.parent_id).await?;
    sqlx::query("UPDATE project_items SET archived_at = NULL, position = ? WHERE id = ?")
        .bind(position)
        .bind(id)
        .execute(connection)
        .await
        .map_err(database_error)?;
    Ok(())
}

pub(super) async fn change(pool: &SqlitePool, change: Change) -> Result<Organization, String> {
    let mut transaction = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(database_error)?;
    match change {
        Change::Create {
            kind,
            name,
            parent_id,
            appearance,
        } => create(&mut transaction, kind, &name, parent_id, appearance).await?,
        Change::Move {
            id,
            parent_id,
            before_id,
        } => move_item(&mut transaction, id, parent_id, before_id).await?,
        Change::Restore { id } => restore(&mut transaction, id).await?,
        Change::Favorite { id, is_favorite } => {
            active_item(&mut transaction, id).await?;
            let statement = if is_favorite {
                "INSERT INTO project_favorites (item_id) VALUES (?) ON CONFLICT DO NOTHING"
            } else {
                "DELETE FROM project_favorites WHERE item_id = ?"
            };
            sqlx::query(statement)
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(database_error)?;
        }
        Change::CustomizeStatus { list_id, update } => {
            workflow::change(&mut transaction, list_id, update).await?;
        }
        Change::Rename {
            id,
            name,
            appearance,
        } => {
            let item = active_item(&mut transaction, id).await?;
            let appearance = appearance.unwrap_or(item.appearance);
            appearance.validate(item.kind)?;
            sqlx::query(
                "UPDATE project_items SET name = ?, space_icon = ?, space_color = ? WHERE id = ?",
            )
            .bind(validate_name(&name)?)
            .bind(appearance.icon)
            .bind(appearance.color)
            .bind(id)
            .execute(&mut *transaction)
            .await
            .map_err(database_error)?;
        }
        Change::Archive { id } => {
            active_item(&mut transaction, id).await?;
            sqlx::query("UPDATE project_items SET archived_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(database_error)?;
            super::tasks::advanced::time::stop_unavailable(&mut transaction).await?;
        }
    }
    let organization = snapshot(&mut transaction).await?;
    #[cfg(google_calendar)]
    crate::integrations::calendar::tasks::reconcile(&mut transaction).await?;
    transaction.commit().await.map_err(database_error)?;
    Ok(organization)
}
