use super::{
    directory::{change, CrmChange},
    import_contacts, links, ContactRecord,
};

#[tokio::test]
async fn crm_links_preserve_archived_relationships_and_reject_new_archived_links() {
    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO project_items (id, kind, name, position) VALUES (1, 'space', 'Client work', 0);
         INSERT INTO project_items (id, kind, name, parent_id, parent_kind, position)
             VALUES (2, 'list', 'Launch', 1, 'space', 0);
         INSERT INTO project_statuses (id, list_id, name, category, position) VALUES (1, 2, 'Open', 'open', 0);
         INSERT INTO project_tasks (id, list_id, status_id, title, position) VALUES (1, 2, 1, 'Design', 0);",
    ).execute(&pool).await.unwrap();
    change(
        &pool,
        CrmChange::SaveCompany {
            id: None,
            name: "Studio".into(),
            website: Some("https://example.org".into()),
        },
    )
    .await
    .unwrap();
    change(
        &pool,
        CrmChange::SaveContact {
            id: None,
            name: "Pat".into(),
            email: Some("pat@example.org".into()),
            phone: None,
            company_id: Some(1),
        },
    )
    .await
    .unwrap();
    links::link_company(&pool, 2, Some(1)).await.unwrap();
    links::link_contact(&pool, 1, 1, true).await.unwrap();
    change(
        &pool,
        CrmChange::SetContactArchived {
            id: 1,
            archived: true,
        },
    )
    .await
    .unwrap();
    change(
        &pool,
        CrmChange::SetCompanyArchived {
            id: 1,
            archived: true,
        },
    )
    .await
    .unwrap();
    assert!(links::link_contact(&pool, 1, 1, true).await.is_err());
    assert!(links::link_company(&pool, 1, Some(1)).await.is_err());
    let count: (i64, i64) = sqlx::query_as("SELECT (SELECT COUNT(*) FROM crm_task_contacts), (SELECT COUNT(*) FROM crm_project_companies)")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(count, (1, 1));
    links::link_contact(&pool, 1, 1, false).await.unwrap();
    links::link_company(&pool, 2, None).await.unwrap();
}

#[tokio::test]
async fn contact_import_is_atomic_and_skips_existing_email_addresses() {
    let pool = crate::database::connect("sqlite::memory:").await.unwrap();
    let first = || ContactRecord {
        name: "Mina".into(),
        email: Some("Mina@example.org".into()),
        phone: None,
        company: Some("Studio".into()),
    };
    let invalid = ContactRecord {
        name: "Pat".into(),
        email: Some("invalid".into()),
        phone: None,
        company: None,
    };
    let result = import_contacts(&pool, vec![first(), invalid])
        .await
        .unwrap_err();
    assert!(result.contains("CSV row 3"));
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM crm_companies")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let summary = import_contacts(
        &pool,
        vec![
            first(),
            ContactRecord {
                email: Some("mina@example.org".into()),
                ..first()
            },
        ],
    )
    .await
    .unwrap();
    assert_eq!((summary.imported, summary.skipped), (1, 1));
}
