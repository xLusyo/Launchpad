use super::{repository, Change, Details, Priority, Task, TaskList};
use crate::project_management::{repository as organization, Change as OrganizationChange, Kind};
use sqlx::SqlitePool;

struct Fixture {
    pool: SqlitePool,
    space: i64,
    list: i64,
    other_list: i64,
    open: i64,
    done: i64,
    other_status: i64,
}

impl Fixture {
    async fn new() -> Self {
        let pool = crate::database::connect("sqlite::memory:").await.unwrap();
        let space = organization::change(
            &pool,
            OrganizationChange::Create {
                appearance: Default::default(),
                kind: Kind::Space,
                name: "Work".into(),
                parent_id: None,
            },
        )
        .await
        .unwrap()
        .items[0]
            .id;
        let mut lists = Vec::new();
        let mut statuses = Vec::new();
        for name in ["Website", "Newsletter"] {
            let organization = organization::change(
                &pool,
                OrganizationChange::Create {
                    appearance: Default::default(),
                    kind: Kind::List,
                    name: name.into(),
                    parent_id: Some(space),
                },
            )
            .await
            .unwrap();
            let list = organization
                .items
                .iter()
                .find(|item| item.name == name)
                .unwrap()
                .id;
            lists.push(list);
            statuses.extend(
                organization
                    .statuses
                    .into_iter()
                    .filter(|status| status.list_id == list),
            );
        }
        Self {
            pool,
            space,
            list: lists[0],
            other_list: lists[1],
            open: statuses[0].id,
            done: statuses[3].id,
            other_status: statuses[4].id,
        }
    }

    async fn change(&self, change: Change) -> Result<TaskList, String> {
        repository::change(&self.pool, self.list, change).await
    }

    async fn create(&self, title: &str, parent_task_id: Option<i64>) -> i64 {
        self.change(Change::Create {
            title: title.into(),
            parent_task_id,
            status_id: None,
        })
        .await
        .unwrap()
        .tasks
        .into_iter()
        .max_by_key(|task| task.id)
        .unwrap()
        .id
    }
}

fn task(snapshot: &TaskList, id: i64) -> &Task {
    snapshot.tasks.iter().find(|task| task.id == id).unwrap()
}

#[tokio::test]
async fn validates_dates_and_status_scope_and_tracks_completion() {
    let fixture = Fixture::new().await;
    let id = fixture.create("  Plan release  ", None).await;
    let initial = repository::get(&fixture.pool, fixture.list).await.unwrap();
    assert_eq!(task(&initial, id).title, "Plan release");
    assert_eq!(task(&initial, id).status_id, fixture.open);
    assert!(fixture
        .change(Change::SetStatus {
            task_id: id,
            status_id: fixture.other_status,
        })
        .await
        .is_err());

    let make_details = |start: &str, due: &str| Details {
        title: "Ship release".into(),
        description: "Review\nShip".into(),
        status_id: fixture.done,
        priority: Priority::High,
        start_date: Some(start.into()),
        due_date: Some(due.into()),
    };
    for (start, due) in [
        ("2026-02-29", "2026-03-01"),
        ("2026-04-31", "2026-05-02"),
        ("0000-12-31", "0001-01-01"),
        ("2026-12-25", "2026-12-24"),
        ("2026-1-01", "2026-12-24"),
    ] {
        assert!(fixture
            .change(Change::Edit {
                task_id: id,
                details: make_details(start, due),
            })
            .await
            .is_err());
    }

    let snapshot = fixture
        .change(Change::Edit {
            task_id: id,
            details: make_details("2028-02-29", "2028-02-29"),
        })
        .await
        .unwrap();
    let saved = task(&snapshot, id);
    assert_eq!(saved.title, "Ship release");
    assert_eq!(saved.description, "Review\nShip");
    assert_eq!(saved.priority, Priority::High);
    assert_eq!(saved.start_date.as_deref(), Some("2028-02-29"));
    assert_eq!(saved.due_date.as_deref(), Some("2028-02-29"));
    let completed_at = saved.completed_at.as_ref().unwrap();
    assert!(completed_at.ends_with('Z'));
    assert_eq!(
        task(
            &fixture
                .change(Change::SetStatus {
                    task_id: id,
                    status_id: fixture.done,
                })
                .await
                .unwrap(),
            id
        )
        .completed_at
        .as_ref(),
        Some(completed_at),
    );
    assert!(task(
        &fixture
            .change(Change::SetStatus {
                task_id: id,
                status_id: fixture.open,
            })
            .await
            .unwrap(),
        id
    )
    .completed_at
    .is_none());
}

#[tokio::test]
async fn saves_and_clears_only_the_description_of_an_active_task() {
    let fixture = Fixture::new().await;
    let parent = fixture.create("Release", None).await;
    let id = fixture.create("Review", Some(parent)).await;
    let completed = fixture
        .change(Change::SetStatus {
            task_id: id,
            status_id: fixture.done,
        })
        .await
        .unwrap();
    let describe = |description: &str| Change::SetDescription {
        task_id: id,
        description: description.into(),
    };
    let text = "## Notes\n\tReview changes  ";
    fixture.change(describe(text)).await.unwrap();
    assert!(fixture.change(describe("bad\0text")).await.is_err());
    assert!(fixture.change(describe(&"a".repeat(20001))).await.is_err());
    let snapshot = repository::get(&fixture.pool, fixture.list).await.unwrap();
    let saved = task(&snapshot, id);
    assert_eq!(saved.description, text);
    assert_eq!(saved.title, "Review");
    assert_eq!(saved.status_id, fixture.done);
    assert_eq!(saved.completed_at, task(&completed, id).completed_at);
    assert_eq!(task(&snapshot, parent).description, "");

    let cleared = fixture.change(describe("")).await.unwrap();
    assert_eq!(task(&cleared, id).description, "");
    fixture
        .change(Change::Archive { task_id: id })
        .await
        .unwrap();
    assert!(fixture.change(describe("Archived")).await.is_err());
}

#[tokio::test]
async fn archives_subtrees_without_losing_independent_archive_state() {
    let fixture = Fixture::new().await;
    let parent = fixture.create("Launch", None).await;
    let child = fixture.create("Publish", Some(parent)).await;
    let archived_child = fixture.create("Prepare", Some(parent)).await;

    assert!(fixture
        .change(Change::Create {
            title: "Too deep".into(),
            parent_task_id: Some(child),
            status_id: None,
        })
        .await
        .is_err());
    assert!(repository::change(
        &fixture.pool,
        fixture.other_list,
        Change::Create {
            title: "Wrong List".into(),
            parent_task_id: Some(parent),
            status_id: None,
        }
    )
    .await
    .is_err());

    fixture
        .change(Change::Archive {
            task_id: archived_child,
        })
        .await
        .unwrap();
    fixture
        .change(Change::Archive { task_id: parent })
        .await
        .unwrap();
    assert!(fixture
        .change(Change::SetPriority {
            task_id: child,
            priority: Priority::Low
        })
        .await
        .is_err());
    assert!(fixture
        .change(Change::Restore {
            task_id: archived_child
        })
        .await
        .is_err());
    let restored = fixture
        .change(Change::Restore { task_id: parent })
        .await
        .unwrap();
    assert_eq!(task(&restored, child).parent_task_id, Some(parent));
    assert!(task(&restored, child).archived_at.is_none());
    assert!(task(&restored, archived_child).archived_at.is_some());

    organization::change(
        &fixture.pool,
        OrganizationChange::Archive { id: fixture.space },
    )
    .await
    .unwrap();
    assert!(repository::get(&fixture.pool, fixture.list).await.is_err());
    assert!(fixture
        .change(Change::Restore {
            task_id: archived_child
        })
        .await
        .is_err());
    organization::change(
        &fixture.pool,
        OrganizationChange::Restore { id: fixture.space },
    )
    .await
    .unwrap();
    assert!(fixture
        .change(Change::Restore {
            task_id: archived_child
        })
        .await
        .is_ok());
}

#[tokio::test]
async fn scopes_checklist_items_and_reuses_tag_names() {
    let fixture = Fixture::new().await;
    let first = fixture.create("Draft", None).await;
    let second = fixture.create("Publish", None).await;
    let snapshot = fixture
        .change(Change::AddChecklistItem {
            task_id: first,
            title: "Review copy".into(),
        })
        .await
        .unwrap();
    let id = snapshot.checklist_items[0].id;
    assert!(fixture
        .change(Change::SetChecklistItem {
            task_id: second,
            item_id: id,
            is_checked: true,
        })
        .await
        .is_err());
    fixture
        .change(Change::RenameChecklistItem {
            task_id: first,
            item_id: id,
            title: "Proofread".into(),
        })
        .await
        .unwrap();
    let snapshot = fixture
        .change(Change::SetChecklistItem {
            task_id: first,
            item_id: id,
            is_checked: true,
        })
        .await
        .unwrap();
    assert_eq!(snapshot.checklist_items[0].title, "Proofread");
    assert!(snapshot.checklist_items[0].is_checked);

    for (task_id, name) in [
        (first, " Éditorial "),
        (first, "éditorial"),
        (second, "ÉDITORIAL"),
    ] {
        fixture
            .change(Change::AddTag {
                task_id,
                name: name.into(),
            })
            .await
            .unwrap();
    }
    let snapshot = fixture
        .change(Change::RemoveChecklistItem {
            task_id: first,
            item_id: id,
        })
        .await
        .unwrap();
    assert!(snapshot.checklist_items.is_empty());
    assert_eq!(snapshot.tags.len(), 2);
    assert_eq!(snapshot.tags[0].tag_id, snapshot.tags[1].tag_id);
    assert!(snapshot.tags.iter().all(|tag| tag.name == "Éditorial"));
    let snapshot = fixture
        .change(Change::RemoveTag {
            task_id: first,
            tag_id: snapshot.tags[0].tag_id,
        })
        .await
        .unwrap();
    assert_eq!(snapshot.tags.len(), 1);
    assert_eq!(snapshot.tags[0].task_id, second);
}

#[tokio::test]
async fn sqlite_rejects_cross_list_relationships_and_invalid_calendar_dates() {
    let fixture = Fixture::new().await;
    let parent = fixture.create("Parent", None).await;
    let wrong_parent = sqlx::query(
        "INSERT INTO project_tasks (list_id, status_id, title, parent_task_id) VALUES (?, ?, 'Child', ?)",
    )
    .bind(fixture.other_list)
    .bind(fixture.other_status)
    .bind(parent)
    .execute(&fixture.pool)
    .await
    .unwrap_err();
    assert!(wrong_parent
        .as_database_error()
        .unwrap()
        .is_foreign_key_violation());
    let wrong_status = sqlx::query(
        "INSERT INTO project_tasks (list_id, status_id, title) VALUES (?, ?, 'Cross-list status')",
    )
    .bind(fixture.list)
    .bind(fixture.other_status)
    .execute(&fixture.pool)
    .await
    .unwrap_err();
    assert!(wrong_status
        .as_database_error()
        .unwrap()
        .is_foreign_key_violation());
    assert!(
        sqlx::query("UPDATE project_tasks SET due_date = '2026-02-29' WHERE id = ?")
            .bind(parent)
            .execute(&fixture.pool)
            .await
            .is_err()
    );
}

fn root_ids(snapshot: &TaskList, status_id: i64) -> Vec<i64> {
    snapshot
        .tasks
        .iter()
        .filter(|task| {
            task.parent_task_id.is_none()
                && task.status_id == status_id
                && task.archived_at.is_none()
        })
        .map(|task| task.id)
        .collect()
}

#[tokio::test]
async fn reorders_and_moves_cards_using_the_saved_column_order() {
    let fixture = Fixture::new().await;
    let first = fixture.create("First", None).await;
    let second = fixture.create("Second", None).await;
    let third = fixture.create("Third", None).await;
    let child = fixture.create("Subtask", Some(second)).await;

    let reordered = fixture
        .change(Change::Move {
            task_id: third,
            status_id: fixture.open,
            before_task_id: Some(first),
        })
        .await
        .unwrap();
    assert_eq!(root_ids(&reordered, fixture.open), [third, first, second]);

    let done = fixture
        .change(Change::Move {
            task_id: second,
            status_id: fixture.done,
            before_task_id: None,
        })
        .await
        .unwrap();
    assert_eq!(root_ids(&done, fixture.open), [third, first]);
    assert_eq!(root_ids(&done, fixture.done), [second]);
    assert!(task(&done, second).completed_at.is_some());
    assert_eq!(task(&done, child).status_id, fixture.open);
    assert_eq!(task(&done, child).parent_task_id, Some(second));

    fixture
        .change(Change::SetStatus {
            task_id: first,
            status_id: fixture.done,
        })
        .await
        .unwrap();
    let saved = fixture
        .change(Change::Move {
            task_id: third,
            status_id: fixture.done,
            before_task_id: Some(first),
        })
        .await
        .unwrap();
    assert_eq!(root_ids(&saved, fixture.done), [second, third, first]);

    let saved = fixture
        .change(Change::Move {
            task_id: second,
            status_id: fixture.done,
            before_task_id: None,
        })
        .await
        .unwrap();
    assert_eq!(root_ids(&saved, fixture.done), [third, first, second]);
    assert_eq!(
        task(&saved, second).completed_at,
        task(&done, second).completed_at
    );

    fixture
        .change(Change::SetStatus {
            task_id: third,
            status_id: fixture.open,
        })
        .await
        .unwrap();
    let reloaded = repository::get(&fixture.pool, fixture.list).await.unwrap();
    assert_eq!(root_ids(&reloaded, fixture.open), [third]);
    assert_eq!(root_ids(&reloaded, fixture.done), [first, second]);
    assert!(task(&reloaded, third).completed_at.is_none());
}

#[tokio::test]
async fn invalid_anchors_leave_status_and_order_intact_and_restored_cards_append() {
    let fixture = Fixture::new().await;
    let first = fixture.create("First", None).await;
    let second = fixture.create("Second", None).await;
    let child = fixture.create("Child", Some(first)).await;
    let archived = fixture.create("Archived", None).await;
    fixture
        .change(Change::Archive { task_id: archived })
        .await
        .unwrap();
    let cross_list = repository::change(
        &fixture.pool,
        fixture.other_list,
        Change::Create {
            title: "Other List".into(),
            parent_task_id: None,
            status_id: None,
        },
    )
    .await
    .unwrap()
    .tasks[0]
        .id;
    for anchor in [first, child, archived, cross_list] {
        assert!(fixture
            .change(Change::Move {
                task_id: first,
                status_id: fixture.open,
                before_task_id: Some(anchor),
            })
            .await
            .is_err());
    }
    assert!(fixture
        .change(Change::Move {
            task_id: first,
            status_id: fixture.done,
            before_task_id: Some(second),
        })
        .await
        .is_err());
    assert!(fixture
        .change(Change::Move {
            task_id: first,
            status_id: fixture.other_status,
            before_task_id: None,
        })
        .await
        .is_err());
    assert!(fixture
        .change(Change::Move {
            task_id: child,
            status_id: fixture.done,
            before_task_id: None,
        })
        .await
        .is_err());

    let restored = fixture
        .change(Change::Restore { task_id: archived })
        .await
        .unwrap();
    assert_eq!(root_ids(&restored, fixture.open), [first, second, archived]);
    assert!(root_ids(&restored, fixture.done).is_empty());
}

#[tokio::test]
async fn saving_details_keeps_card_order_unless_the_status_changes() {
    let fixture = Fixture::new().await;
    let first = fixture.create("First", None).await;
    let second = fixture.create("Second", None).await;
    let done = fixture.create("Done", None).await;
    fixture
        .change(Change::SetStatus {
            task_id: done,
            status_id: fixture.done,
        })
        .await
        .unwrap();
    let details = |status_id| Details {
        title: "Updated".into(),
        description: String::new(),
        status_id,
        priority: Priority::None,
        start_date: None,
        due_date: None,
    };

    let saved = fixture
        .change(Change::Edit {
            task_id: first,
            details: details(fixture.open),
        })
        .await
        .unwrap();
    assert_eq!(root_ids(&saved, fixture.open), [first, second]);

    let saved = fixture
        .change(Change::Edit {
            task_id: first,
            details: details(fixture.done),
        })
        .await
        .unwrap();
    assert_eq!(root_ids(&saved, fixture.done), [done, first]);
    assert_eq!(root_ids(&saved, fixture.open), [second]);
}

#[tokio::test]
async fn catalog_excludes_archived_ancestors_and_bulk_updates_are_atomic() {
    use super::catalog::{bulk, read, BulkChange};
    let fixture = Fixture::new().await;
    let first = fixture.create("Parent", None).await;
    let child = fixture.create("Child", Some(first)).await;
    let other = repository::change(
        &fixture.pool,
        fixture.other_list,
        Change::Create {
            title: "Other List".into(),
            parent_task_id: None,
            status_id: None,
        },
    )
    .await
    .unwrap()
    .tasks[0]
        .id;
    assert_eq!(read(&fixture.pool).await.unwrap().tasks.len(), 3);

    assert!(bulk(
        &fixture.pool,
        vec![first, other],
        BulkChange::SetStatus {
            status_id: fixture.done,
        }
    )
    .await
    .is_err());
    let catalog = read(&fixture.pool).await.unwrap();
    assert_eq!(
        catalog
            .tasks
            .iter()
            .find(|task| task.id == first)
            .unwrap()
            .status_id,
        fixture.open
    );

    bulk(
        &fixture.pool,
        vec![first, other],
        BulkChange::SetPriority {
            priority: Priority::Urgent,
        },
    )
    .await
    .unwrap();
    let catalog = read(&fixture.pool).await.unwrap();
    assert!(catalog
        .tasks
        .iter()
        .filter(|task| [first, other].contains(&task.id))
        .all(|task| task.priority == Priority::Urgent));

    bulk(&fixture.pool, vec![first, child], BulkChange::Archive)
        .await
        .unwrap();
    assert_eq!(
        read(&fixture.pool)
            .await
            .unwrap()
            .tasks
            .iter()
            .map(|task| task.id)
            .collect::<Vec<_>>(),
        [other]
    );
    fixture
        .change(Change::Restore { task_id: first })
        .await
        .unwrap();
    assert!(read(&fixture.pool)
        .await
        .unwrap()
        .tasks
        .iter()
        .all(|task| task.id != child));
    organization::change(
        &fixture.pool,
        OrganizationChange::Archive { id: fixture.space },
    )
    .await
    .unwrap();
    assert!(read(&fixture.pool).await.unwrap().tasks.is_empty());
}

#[tokio::test]
async fn custom_statuses_reorder_and_update_task_completion_category() {
    use crate::project_management::workflow::{Direction, StatusChange};
    let fixture = Fixture::new().await;
    let update = |update| OrganizationChange::CustomizeStatus {
        list_id: fixture.list,
        update,
    };
    let added = organization::change(
        &fixture.pool,
        update(StatusChange::Add {
            name: "Client approval".into(),
            category: "active".into(),
        }),
    )
    .await
    .unwrap();
    let status_id = added
        .statuses
        .iter()
        .find(|status| status.name == "Client approval")
        .unwrap()
        .id;
    assert!(organization::change(
        &fixture.pool,
        update(StatusChange::Add {
            name: "CLIENT APPROVAL".into(),
            category: "open".into(),
        })
    )
    .await
    .is_err());

    let moved = organization::change(
        &fixture.pool,
        update(StatusChange::Move {
            status_id,
            direction: Direction::Up,
        }),
    )
    .await
    .unwrap();
    let positions: Vec<_> = moved
        .statuses
        .iter()
        .filter(|status| status.list_id == fixture.list)
        .map(|status| status.id)
        .collect();
    assert_eq!(&positions[3..], &[status_id, fixture.done]);

    let id = fixture.create("Review deliverables", None).await;
    fixture
        .change(Change::SetStatus {
            task_id: id,
            status_id,
        })
        .await
        .unwrap();
    organization::change(
        &fixture.pool,
        update(StatusChange::Edit {
            status_id,
            name: "Approved".into(),
            category: "done".into(),
        }),
    )
    .await
    .unwrap();
    assert!(task(
        &repository::get(&fixture.pool, fixture.list).await.unwrap(),
        id
    )
    .completed_at
    .is_some());
    fixture
        .change(Change::Archive { task_id: id })
        .await
        .unwrap();
    assert!(
        organization::change(&fixture.pool, update(StatusChange::Remove { status_id }))
            .await
            .is_err()
    );
    organization::change(
        &fixture.pool,
        update(StatusChange::Edit {
            status_id,
            name: "Needs follow-up".into(),
            category: "active".into(),
        }),
    )
    .await
    .unwrap();
    let reopened = fixture
        .change(Change::Restore { task_id: id })
        .await
        .unwrap();
    assert!(task(&reopened, id).completed_at.is_none());
}

#[tokio::test]
async fn completion_generates_one_dated_successor_and_resets_its_checklist() {
    use super::advanced::AdvancedChange;
    let fixture = Fixture::new().await;
    let id = fixture.create("Renew a contract", None).await;
    fixture
        .change(Change::Edit {
            task_id: id,
            details: Details {
                title: "Renew a contract".into(),
                description: "Review the draft".into(),
                status_id: fixture.open,
                priority: Priority::High,
                start_date: Some("2028-01-25".into()),
                due_date: Some("2028-01-31".into()),
            },
        })
        .await
        .unwrap();
    fixture
        .change(Change::Advanced {
            task_id: id,
            update: AdvancedChange::Schedule {
                estimate_minutes: Some(45),
                recurrence: Some("monthly".into()),
            },
        })
        .await
        .unwrap();
    let checklist = fixture
        .change(Change::AddChecklistItem {
            task_id: id,
            title: "Ask for approval".into(),
        })
        .await
        .unwrap()
        .checklist_items[0]
        .id;
    fixture
        .change(Change::SetChecklistItem {
            task_id: id,
            item_id: checklist,
            is_checked: true,
        })
        .await
        .unwrap();
    let completed = fixture
        .change(Change::SetStatus {
            task_id: id,
            status_id: fixture.done,
        })
        .await
        .unwrap();
    let successor = completed
        .tasks
        .iter()
        .find(|candidate| candidate.id != id)
        .unwrap();
    assert_eq!(successor.status_id, fixture.open);
    assert_eq!(successor.start_date.as_deref(), Some("2028-02-23"));
    assert_eq!(successor.due_date.as_deref(), Some("2028-02-29"));
    assert_eq!(successor.estimate_minutes, Some(45));
    assert!(completed
        .checklist_items
        .iter()
        .any(|entry| entry.task_id == successor.id && !entry.is_checked));
    for status_id in [fixture.open, fixture.done] {
        fixture
            .change(Change::SetStatus {
                task_id: id,
                status_id,
            })
            .await
            .unwrap();
    }
    let reloaded = repository::get(&fixture.pool, fixture.list).await.unwrap();
    assert_eq!(reloaded.tasks.len(), 2);
    assert!(task(&reloaded, id).completed_at.is_some());
    let events: Vec<String> =
        sqlx::query_scalar("SELECT event FROM project_task_activity WHERE task_id = ? ORDER BY id")
            .bind(id)
            .fetch_all(&fixture.pool)
            .await
            .unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|event| *event == "Next occurrence created")
            .count(),
        1
    );
}

#[tokio::test]
async fn dependency_cycles_are_rejected_and_bulk_completion_respects_prerequisites() {
    use super::{
        advanced::AdvancedChange,
        catalog::{bulk, BulkChange},
    };
    let fixture = Fixture::new().await;
    let waiting = fixture.create("Publish", None).await;
    let checking = fixture.create("Review", None).await;
    let writing = fixture.create("Draft", None).await;
    for (task_id, prerequisite_id) in [(waiting, checking), (checking, writing)] {
        fixture
            .change(Change::Advanced {
                task_id,
                update: AdvancedChange::AddDependency { prerequisite_id },
            })
            .await
            .unwrap();
    }
    let cycle = fixture
        .change(Change::Advanced {
            task_id: writing,
            update: AdvancedChange::AddDependency {
                prerequisite_id: waiting,
            },
        })
        .await
        .err()
        .unwrap();
    assert!(cycle.contains("cycle"));
    let blocked = fixture
        .change(Change::SetStatus {
            task_id: waiting,
            status_id: fixture.done,
        })
        .await
        .err()
        .unwrap();
    assert!(blocked.contains("Review"));
    assert!(bulk(
        &fixture.pool,
        vec![waiting, checking],
        BulkChange::SetStatus {
            status_id: fixture.done
        }
    )
    .await
    .is_err());
    bulk(
        &fixture.pool,
        vec![waiting, checking, writing],
        BulkChange::SetStatus {
            status_id: fixture.done,
        },
    )
    .await
    .unwrap();
    let loaded = repository::get(&fixture.pool, fixture.list).await.unwrap();
    assert_eq!(
        root_ids(&loaded, fixture.done),
        [writing, checking, waiting]
    );
}

#[tokio::test]
async fn running_timer_is_unique_and_stops_when_its_parent_is_archived() {
    use super::advanced::AdvancedChange;
    let fixture = Fixture::new().await;
    let parent = fixture.create("Prepare", None).await;
    let child = fixture.create("Proofread", Some(parent)).await;
    let other = fixture.create("Other work", None).await;
    fixture
        .change(Change::Advanced {
            task_id: child,
            update: AdvancedChange::StartTimer,
        })
        .await
        .unwrap();
    fixture
        .change(Change::Advanced {
            task_id: child,
            update: AdvancedChange::StartTimer,
        })
        .await
        .unwrap();
    assert!(fixture
        .change(Change::Advanced {
            task_id: other,
            update: AdvancedChange::StartTimer
        })
        .await
        .is_err());
    fixture
        .change(Change::Archive { task_id: parent })
        .await
        .unwrap();
    let stopped: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM project_time_entries WHERE task_id = ? AND ended_at IS NOT NULL",
    )
    .bind(child)
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(stopped, 1);
    fixture
        .change(Change::Advanced {
            task_id: other,
            update: AdvancedChange::LogTime { minutes: 30 },
        })
        .await
        .unwrap();
    let seconds: i64 = sqlx::query_scalar(
        "SELECT ended_at - started_at FROM project_time_entries WHERE task_id = ?",
    )
    .bind(other)
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(seconds, 1800);
}

#[tokio::test]
async fn custom_field_values_are_validated_and_scoped_to_their_list() {
    use super::advanced::{
        fields::{change, FieldChange, FieldKind},
        AdvancedChange,
    };
    let fixture = Fixture::new().await;
    let id = fixture.create("Forecast", None).await;
    change(
        &fixture.pool,
        fixture.list,
        FieldChange::Add {
            name: "Budget".into(),
            kind: FieldKind::Number,
        },
    )
    .await
    .unwrap();
    change(
        &fixture.pool,
        fixture.other_list,
        FieldChange::Add {
            name: "Internal note".into(),
            kind: FieldKind::Text,
        },
    )
    .await
    .unwrap();
    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM project_custom_fields ORDER BY id")
        .fetch_all(&fixture.pool)
        .await
        .unwrap();
    for (field_id, value) in [(ids[0], "NaN"), (ids[1], "Other List")] {
        assert!(fixture
            .change(Change::Advanced {
                task_id: id,
                update: AdvancedChange::SetField {
                    field_id,
                    value: Some(value.into())
                },
            })
            .await
            .is_err());
    }
    fixture
        .change(Change::Advanced {
            task_id: id,
            update: AdvancedChange::SetField {
                field_id: ids[0],
                value: Some("13.5".into()),
            },
        })
        .await
        .unwrap();
    let value: String =
        sqlx::query_scalar("SELECT value FROM project_custom_field_values WHERE task_id = ?")
            .bind(id)
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
    assert_eq!(value, "13.5");
    change(
        &fixture.pool,
        fixture.list,
        FieldChange::Remove { field_id: ids[0] },
    )
    .await
    .unwrap();
    let values: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM project_custom_field_values")
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
    assert_eq!(values, 0);
}

#[tokio::test]
async fn templates_use_the_destination_workflow_and_copy_reusable_content() {
    use super::advanced::templates::capture;
    let fixture = Fixture::new().await;
    let id = fixture.create("Send update", None).await;
    fixture
        .change(Change::Edit {
            task_id: id,
            details: Details {
                title: "Send update".into(),
                description: "## Draft".into(),
                status_id: fixture.open,
                priority: Priority::High,
                start_date: None,
                due_date: Some("2027-01-05".into()),
            },
        })
        .await
        .unwrap();
    fixture
        .change(Change::AddChecklistItem {
            task_id: id,
            title: "Proofread".into(),
        })
        .await
        .unwrap();
    fixture
        .change(Change::AddTag {
            task_id: id,
            name: "Updates".into(),
        })
        .await
        .unwrap();
    let mut transaction = fixture.pool.begin().await.unwrap();
    capture(&mut transaction, id, "Newsletter update")
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let template_id: i64 = sqlx::query_scalar("SELECT id FROM project_task_templates")
        .fetch_one(&fixture.pool)
        .await
        .unwrap();
    let created = repository::change(
        &fixture.pool,
        fixture.other_list,
        Change::UseTemplate {
            template_id,
            title: Some("Send January update".into()),
        },
    )
    .await
    .unwrap();
    assert_eq!(created.tasks[0].title, "Send January update");
    assert_eq!(created.tasks[0].description, "## Draft");
    assert_eq!(created.tasks[0].priority, Priority::High);
    assert_eq!(created.tasks[0].status_id, fixture.other_status);
    assert!(created.tasks[0].due_date.is_none());
    assert_eq!(created.checklist_items[0].title, "Proofread");
    assert_eq!(created.tags[0].name, "Updates");
}

#[tokio::test]
async fn task_commands_fire_created_and_status_rules_only_on_matching_events() {
    let fixture = Fixture::new().await;
    sqlx::query(
        "INSERT INTO project_automation_rules (list_id, name, trigger, status_id, action, action_value)
         VALUES (?1, 'Raise priority', 'created', NULL, 'priority', 'high'),
                (?1, 'Completion alert', 'status_entered', ?2, 'inbox', 'Ready for the next step')",
    ).bind(fixture.list).bind(fixture.done).execute(&fixture.pool).await.unwrap();
    let id = fixture.create("Publish the release", None).await;
    let loaded = repository::get(&fixture.pool, fixture.list).await.unwrap();
    assert_eq!(task(&loaded, id).priority, Priority::High);
    fixture
        .change(Change::SetStatus {
            task_id: id,
            status_id: fixture.done,
        })
        .await
        .unwrap();
    fixture
        .change(Change::SetStatus {
            task_id: id,
            status_id: fixture.done,
        })
        .await
        .unwrap();
    let notification: (i64, String, String) = sqlx::query_as(
        "SELECT COUNT(*), message, desktop_state FROM project_notifications WHERE task_id = ?",
    )
    .bind(id)
    .fetch_one(&fixture.pool)
    .await
    .unwrap();
    assert_eq!(
        notification,
        (1, "Ready for the next step".into(), "inbox".into())
    );
}

#[tokio::test]
async fn a_recurring_successor_keeps_its_reminder_and_crm_contact_links() {
    use super::advanced::AdvancedChange;
    let fixture = Fixture::new().await;
    let id = fixture.create("Check in", None).await;
    fixture
        .change(Change::Edit {
            task_id: id,
            details: Details {
                title: "Check in".into(),
                description: String::new(),
                status_id: fixture.open,
                priority: Priority::None,
                start_date: None,
                due_date: Some("2028-05-31".into()),
            },
        })
        .await
        .unwrap();
    fixture
        .change(Change::Advanced {
            task_id: id,
            update: AdvancedChange::Schedule {
                estimate_minutes: None,
                recurrence: Some("monthly".into()),
            },
        })
        .await
        .unwrap();
    sqlx::query("INSERT INTO project_task_reminders VALUES (?, 1, 540)")
        .bind(id)
        .execute(&fixture.pool)
        .await
        .unwrap();
    let contact_id: i64 =
        sqlx::query_scalar("INSERT INTO crm_contacts (name) VALUES ('Pat') RETURNING id")
            .fetch_one(&fixture.pool)
            .await
            .unwrap();
    sqlx::query("INSERT INTO crm_task_contacts VALUES (?, ?)")
        .bind(id)
        .bind(contact_id)
        .execute(&fixture.pool)
        .await
        .unwrap();
    fixture
        .change(Change::SetStatus {
            task_id: id,
            status_id: fixture.done,
        })
        .await
        .unwrap();
    let linked: (String, i64, i64) = sqlx::query_as(
        "SELECT task.due_date, reminder.days_before, contact.contact_id FROM project_tasks AS task
         JOIN project_task_reminders AS reminder ON reminder.task_id = task.id
         JOIN crm_task_contacts AS contact ON contact.task_id = task.id WHERE task.recurrence_source_id = ?",
    ).bind(id).fetch_one(&fixture.pool).await.unwrap();
    assert_eq!(linked, ("2028-06-30".into(), 1, contact_id));
}
