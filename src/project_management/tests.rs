use super::{repository::change, Change, Kind, Organization};
use sqlx::SqlitePool;

async fn create(pool: &SqlitePool, kind: Kind, name: &str, parent_id: Option<i64>) -> Organization {
    change(
        pool,
        Change::Create {
            appearance: Default::default(),
            kind,
            name: name.into(),
            parent_id,
        },
    )
    .await
    .unwrap()
}

fn id(organization: &Organization, name: &str) -> i64 {
    organization
        .items
        .iter()
        .find(|item| item.name == name)
        .unwrap()
        .id
}

#[tokio::test]
async fn moves_and_reorders_lists_without_recreating_statuses() {
    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    let space = id(&create(&pool, Kind::Space, "Work", None).await, "Work");
    let folder = id(
        &create(&pool, Kind::Folder, "Clients", Some(space)).await,
        "Clients",
    );
    let first = id(
        &create(&pool, Kind::List, "First", Some(space)).await,
        "First",
    );
    let organization = create(&pool, Kind::List, "Second", Some(folder)).await;
    let second = id(&organization, "Second");
    let original_status_ids: Vec<_> = organization
        .statuses
        .iter()
        .map(|status| status.id)
        .collect();
    let organization = change(
        &pool,
        Change::Move {
            id: first,
            parent_id: Some(folder),
            before_id: Some(second),
        },
    )
    .await
    .unwrap();
    let siblings: Vec<_> = organization
        .items
        .iter()
        .filter(|item| item.parent_id == Some(folder))
        .map(|item| item.id)
        .collect();
    assert_eq!(siblings, [first, second]);
    assert_eq!(
        organization
            .statuses
            .iter()
            .map(|status| status.id)
            .collect::<Vec<_>>(),
        original_status_ids
    );
    let statuses: Vec<_> = organization
        .statuses
        .iter()
        .filter(|status| status.list_id == first)
        .map(|status| status.name.as_str())
        .collect();
    assert_eq!(statuses, ["To Do", "In Progress", "In Review", "Completed"]);
    assert!(change(
        &pool,
        Change::Move {
            id: folder,
            parent_id: Some(second),
            before_id: None
        }
    )
    .await
    .is_err());
    assert!(change(
        &pool,
        Change::Move {
            id: first,
            parent_id: Some(space),
            before_id: Some(second)
        }
    )
    .await
    .is_err());
}

#[tokio::test]
async fn restoring_parent_preserves_individually_archived_children() {
    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    let space = id(&create(&pool, Kind::Space, "Work", None).await, "Work");
    let folder = id(
        &create(&pool, Kind::Folder, "Clients", Some(space)).await,
        "Clients",
    );
    let list = id(
        &create(&pool, Kind::List, "Website", Some(folder)).await,
        "Website",
    );
    change(&pool, Change::Archive { id: folder }).await.unwrap();
    change(&pool, Change::Archive { id: space }).await.unwrap();
    assert!(change(&pool, Change::Restore { id: folder }).await.is_err());
    assert!(change(
        &pool,
        Change::Rename {
            appearance: None,
            id: list,
            name: "Hidden".into()
        }
    )
    .await
    .is_err());
    assert!(change(
        &pool,
        Change::Create {
            appearance: Default::default(),
            kind: Kind::List,
            name: "Hidden".into(),
            parent_id: Some(folder)
        }
    )
    .await
    .is_err());
    change(&pool, Change::Restore { id: space }).await.unwrap();
    let active: Vec<i64> = sqlx::query_scalar("SELECT id FROM active_project_items")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(active, [space]);
    change(&pool, Change::Restore { id: folder }).await.unwrap();
    let active: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM active_project_items")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(active, 3);
}

#[tokio::test]
async fn validates_names_and_parents_when_creating_or_renaming() {
    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    assert!(change(
        &pool,
        Change::Create {
            appearance: Default::default(),
            kind: Kind::Folder,
            name: "Orphan".into(),
            parent_id: None
        }
    )
    .await
    .is_err());
    let space = id(&create(&pool, Kind::Space, "  Work  ", None).await, "Work");
    assert!(change(
        &pool,
        Change::Rename {
            appearance: None,
            id: space,
            name: "   ".into()
        }
    )
    .await
    .is_err());
    let renamed = change(
        &pool,
        Change::Rename {
            appearance: None,
            id: space,
            name: "Personal".into(),
        },
    )
    .await
    .unwrap();
    assert_eq!(id(&renamed, "Personal"), space);
}

#[tokio::test]
async fn favorites_survive_archive_and_are_idempotent() {
    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    let space = id(&create(&pool, Kind::Space, "Work", None).await, "Work");
    let list = id(
        &create(&pool, Kind::List, "Website", Some(space)).await,
        "Website",
    );
    for _ in 0..2 {
        let saved = change(
            &pool,
            Change::Favorite {
                id: list,
                is_favorite: true,
            },
        )
        .await
        .unwrap();
        assert_eq!(saved.favorite_ids, [list]);
    }
    change(&pool, Change::Archive { id: space }).await.unwrap();
    assert!(change(
        &pool,
        Change::Favorite {
            id: list,
            is_favorite: false
        }
    )
    .await
    .is_err());
    let restored = change(&pool, Change::Restore { id: space }).await.unwrap();
    assert_eq!(restored.favorite_ids, [list]);
    assert!(change(
        &pool,
        Change::Favorite {
            id: list,
            is_favorite: false
        }
    )
    .await
    .unwrap()
    .favorite_ids
    .is_empty());
}

#[tokio::test]
async fn space_appearance_survives_renames_and_archive_until_reset() {
    use super::appearance::{SpaceAppearance, SpaceColor, SpaceIcon};

    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    let created = change(
        &pool,
        Change::Create {
            kind: Kind::Space,
            name: "Studio".into(),
            parent_id: None,
            appearance: SpaceAppearance {
                icon: Some(SpaceIcon::Rocket),
                color: Some(SpaceColor::Cyan),
            },
        },
    )
    .await
    .unwrap();
    let id = created.items[0].id;
    assert_eq!(created.items[0].appearance.icon, Some(SpaceIcon::Rocket));
    assert_eq!(created.items[0].appearance.color, Some(SpaceColor::Cyan));

    change(
        &pool,
        Change::Rename {
            id,
            name: "Design".into(),
            appearance: None,
        },
    )
    .await
    .unwrap();
    change(&pool, Change::Archive { id }).await.unwrap();
    let restored = change(&pool, Change::Restore { id }).await.unwrap();
    assert_eq!(restored.items[0].appearance.icon, Some(SpaceIcon::Rocket));
    assert_eq!(restored.items[0].appearance.color, Some(SpaceColor::Cyan));

    let edited = change(
        &pool,
        Change::Rename {
            id,
            name: "Work".into(),
            appearance: Some(SpaceAppearance {
                icon: None,
                color: Some(SpaceColor::Indigo),
            }),
        },
    )
    .await
    .unwrap();
    assert_eq!(edited.items[0].name, "Work");
    assert_eq!(edited.items[0].appearance.icon, None);
    assert_eq!(edited.items[0].appearance.color, Some(SpaceColor::Indigo));

    let reset = change(
        &pool,
        Change::Rename {
            id,
            name: "Work".into(),
            appearance: Some(Default::default()),
        },
    )
    .await
    .unwrap();
    assert_eq!(reset.items[0].appearance.icon, None);
    assert_eq!(reset.items[0].appearance.color, None);
}

#[tokio::test]
async fn rejects_invalid_presets_and_appearance_on_non_spaces() {
    use super::appearance::{SpaceAppearance, SpaceIcon};

    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    let space = id(&create(&pool, Kind::Space, "Work", None).await, "Work");
    let folder = id(
        &create(&pool, Kind::Folder, "Clients", Some(space)).await,
        "Clients",
    );
    let result = change(
        &pool,
        Change::Rename {
            id: folder,
            name: "Changed".into(),
            appearance: Some(SpaceAppearance {
                icon: Some(SpaceIcon::Box),
                color: None,
            }),
        },
    )
    .await;
    assert!(result.is_err());
    for sql in [
        "UPDATE project_items SET space_color = 'green' WHERE kind = 'folder'",
        "UPDATE project_items SET space_icon = 'invalid' WHERE kind = 'space'",
        "UPDATE project_items SET space_color = 'invalid' WHERE kind = 'space'",
    ] {
        assert!(sqlx::query(sql).execute(&pool).await.is_err());
    }
    let name: String = sqlx::query_scalar("SELECT name FROM project_items WHERE id = ?")
        .bind(folder)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "Clients");
}
