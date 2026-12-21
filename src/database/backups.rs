use serde::Serialize;
use sqlx::{Connection, SqliteConnection, SqlitePool};
use std::{
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, State};

const PREFIX: &str = "backup-";
const SUFFIX: &str = ".sqlite3";
const CALENDAR_MIGRATION: i64 = 10;
const DISPLAY_NAME_MIGRATION: i64 = 8;
const SPACE_APPEARANCE_MIGRATION: i64 = 9;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    id: String,
    created_at: u64,
    bytes: u64,
}

#[derive(Serialize)]
pub struct BackupList {
    directory: String,
    backups: Vec<Backup>,
}

fn error(failure: impl std::fmt::Display) -> String {
    format!("Database backup or restore failed: {failure}")
}

fn created_at(id: &str) -> Option<u64> {
    let timestamp = id.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
    if timestamp.is_empty() || !timestamp.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let nanos: u128 = timestamp.parse().ok()?;
    u64::try_from(nanos / 1_000_000).ok()
}

fn directory(app: AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(error)?.join("backups"))
}

fn database_uri(path: &Path, mode: &str) -> Result<String, String> {
    let path = path
        .to_str()
        .ok_or("The backup path must be valid UTF-8.")?;
    let escaped = path
        .replace('%', "%25")
        .replace('?', "%3F")
        .replace('#', "%23");
    Ok(format!("file:{escaped}?mode={mode}"))
}

fn list(directory: &Path) -> Result<BackupList, String> {
    let mut backups = Vec::new();
    match fs::read_dir(directory) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry.map_err(error)?;
                let Ok(id) = entry.file_name().into_string() else {
                    continue;
                };
                let Some(created_at) = created_at(&id) else {
                    continue;
                };
                if !entry.file_type().map_err(error)?.is_file() {
                    continue;
                }
                let bytes = entry.metadata().map_err(error)?.len();
                backups.push(Backup {
                    id,
                    created_at,
                    bytes,
                });
            }
        }
        Err(failure) if failure.kind() == io::ErrorKind::NotFound => {}
        Err(failure) => return Err(error(failure)),
    }
    backups.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| b.id.cmp(&a.id))
    });
    Ok(BackupList {
        directory: directory.display().to_string(),
        backups,
    })
}

fn reserve_backup(directory: &Path, timestamp: u128) -> Result<(String, PathBuf, PathBuf), String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    for offset in 0..1000 {
        let id = format!("{PREFIX}{:020}{SUFFIX}", timestamp + offset);
        let destination = directory.join(&id);
        let partial = directory.join(format!(".{id}.partial"));
        match options.open(&partial) {
            Ok(_) => {}
            Err(failure) if failure.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(failure) => return Err(error(failure)),
        }
        match fs::symlink_metadata(&destination) {
            Err(failure) if failure.kind() == io::ErrorKind::NotFound => {
                return Ok((id, destination, partial));
            }
            result => {
                fs::remove_file(&partial).map_err(error)?;
                result.map_err(error)?;
            }
        }
    }
    Err("Could not reserve a unique name for the backup.".into())
}

async fn create(connection: &mut SqliteConnection, directory: &Path) -> Result<Backup, String> {
    if directory.to_str().is_none() {
        return Err("The backup directory path must be valid UTF-8.".into());
    }
    fs::create_dir_all(directory).map_err(error)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(error)?;
    let (id, destination, partial) = reserve_backup(directory, now.as_nanos())?;
    let uri = database_uri(&partial, "rw")?;
    let result = sqlx::query("VACUUM INTO ?")
        .bind(uri)
        .execute(connection)
        .await;
    if let Err(failure) = result {
        fs::remove_file(&partial).map_err(|cleanup| {
            error(format!(
                "{failure}. Could not remove the partial backup: {cleanup}"
            ))
        })?;
        return Err(error(failure));
    }
    let metadata = fs::metadata(&partial).map_err(error)?;
    if metadata.len() == 0 {
        fs::remove_file(&partial).map_err(error)?;
        return Err("SQLite produced an empty backup.".into());
    }
    fs::File::open(&partial)
        .and_then(|file| file.sync_all())
        .map_err(error)?;
    fs::rename(partial, destination).map_err(error)?;
    Ok(Backup {
        id,
        created_at: now.as_millis() as u64,
        bytes: metadata.len(),
    })
}

async fn restore_attached(
    connection: &mut SqliteConnection,
    directory: &Path,
) -> Result<Backup, String> {
    let integrity: String = sqlx::query_scalar("PRAGMA backup.integrity_check")
        .fetch_one(&mut *connection)
        .await
        .map_err(error)?;
    if integrity != "ok" {
        return Err("The selected backup failed SQLite’s integrity check.".into());
    }
    let (mismatched, backup_version): (bool, i64) = sqlx::query_as(
        "WITH backup_profile AS (
            SELECT COALESCE(MAX(version), 0) AS latest FROM backup._sqlx_migrations
        )
        SELECT EXISTS (
            SELECT version, checksum, success FROM main._sqlx_migrations
            WHERE version NOT IN (?1, ?2, ?3) OR version <= latest
            EXCEPT SELECT version, checksum, success FROM backup._sqlx_migrations
        ) OR EXISTS (
            SELECT version, checksum, success FROM backup._sqlx_migrations
            EXCEPT SELECT version, checksum, success FROM main._sqlx_migrations
        ), latest FROM backup_profile",
    )
    .bind(DISPLAY_NAME_MIGRATION)
    .bind(SPACE_APPEARANCE_MIGRATION)
    .bind(CALENDAR_MIGRATION)
    .fetch_one(&mut *connection)
    .await
    .map_err(error)?;
    if mismatched {
        return Err("This backup was created with a different database schema.".into());
    }

    let recovery = create(connection, directory).await?;
    let mut transaction = connection.begin().await.map_err(error)?;
    sqlx::query("PRAGMA defer_foreign_keys = ON")
        .execute(&mut *transaction)
        .await
        .map_err(error)?;
    for statement in include_str!("restore.sql")
        .split(';')
        .map(str::trim)
        .filter(|sql| !sql.is_empty())
    {
        sqlx::query(statement)
            .execute(&mut *transaction)
            .await
            .map_err(error)?;
    }
    if backup_version >= SPACE_APPEARANCE_MIGRATION {
        sqlx::query(
            "UPDATE project_items SET space_icon = source.space_icon, space_color = source.space_color
             FROM backup.project_items AS source
             WHERE project_items.id = source.id AND (source.space_icon IS NOT NULL OR source.space_color IS NOT NULL)",
        )
        .execute(&mut *transaction)
        .await
        .map_err(error)?;
    }
    let restore_settings = if backup_version >= DISPLAY_NAME_MIGRATION {
        "INSERT INTO app_settings SELECT * FROM backup.app_settings"
    } else {
        "INSERT INTO app_settings (id, timezone, date_format, time_format, first_day_of_week,
                                   theme, updated_at, desktop_notifications)
         SELECT id, timezone, date_format, time_format, first_day_of_week,
                theme, updated_at, desktop_notifications FROM backup.app_settings"
    };
    sqlx::query(restore_settings)
        .execute(&mut *transaction)
        .await
        .map_err(error)?;
    if backup_version >= CALENDAR_MIGRATION {
        for statement in include_str!("restore_calendar.sql")
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            sqlx::query(statement)
                .execute(&mut *transaction)
                .await
                .map_err(error)?;
        }
    }
    let bad_reference = sqlx::query("PRAGMA main.foreign_key_check")
        .fetch_optional(&mut *transaction)
        .await
        .map_err(error)?;
    let has_settings: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM app_settings WHERE id = 1)")
            .fetch_one(&mut *transaction)
            .await
            .map_err(error)?;
    if bad_reference.is_some() || !has_settings {
        return Err("The backup contains missing settings or invalid relationships.".into());
    }
    transaction.commit().await.map_err(error)?;
    Ok(recovery)
}

async fn restore(pool: &SqlitePool, directory: &Path, id: &str) -> Result<Backup, String> {
    if created_at(id).is_none() {
        return Err("Choose a local backup from the list.".into());
    }
    let path = directory.join(id);
    if !fs::symlink_metadata(&path)
        .map_err(error)?
        .file_type()
        .is_file()
    {
        return Err("The selected backup is not a regular file.".into());
    }
    let uri = database_uri(&path, "ro")?;
    let mut connection = pool.acquire().await.map_err(error)?;
    sqlx::query("ATTACH DATABASE ? AS backup")
        .bind(uri)
        .execute(&mut *connection)
        .await
        .map_err(error)?;
    let result = restore_attached(&mut connection, directory).await;
    if let Err(detach) = sqlx::query("DETACH DATABASE backup")
        .execute(&mut *connection)
        .await
    {
        connection.close_on_drop();
        let message = match &result {
            Ok(_) => format!(
                "The restore completed, but the backup connection could not detach: {detach}"
            ),
            Err(failure) => format!("{failure}. The backup connection could not detach: {detach}"),
        };
        return Err(message);
    }
    result
}

#[tauri::command]
pub fn list_backups(app: AppHandle) -> Result<BackupList, String> {
    list(&directory(app)?)
}

#[tauri::command]
pub async fn create_backup(app: AppHandle, pool: State<'_, SqlitePool>) -> Result<Backup, String> {
    let _operation = super::begin_maintenance()?;
    let mut connection = pool.acquire().await.map_err(error)?;
    create(&mut connection, &directory(app)?).await
}

#[tauri::command]
pub async fn restore_backup(
    app: AppHandle,
    pool: State<'_, SqlitePool>,
    id: String,
) -> Result<Backup, String> {
    let _operation = super::begin_maintenance()?;
    #[cfg(google_calendar)]
    let _guard = crate::integrations::calendar::SYNC.lock().await;
    restore(&pool, &directory(app)?, &id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn test_directory() -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "aio-backup-{}-{time}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&directory).unwrap();
        directory
    }

    #[test]
    fn backup_reservation_avoids_existing_snapshots_and_partial_files() {
        let directory = test_directory();
        let (first, destination, partial) = reserve_backup(&directory, 42).unwrap();
        let (second, _, _) = reserve_backup(&directory, 42).unwrap();
        assert_ne!(first, second);
        fs::rename(partial, destination).unwrap();
        let (third, _, _) = reserve_backup(&directory, 42).unwrap();
        assert_ne!(third, first);
        assert_ne!(third, second);
        fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn restores_preferences_and_workspaces_and_keeps_the_recovery_snapshot() {
        let directory = test_directory();
        let backups = directory.join("backups");
        let database = directory.join("workspace.sqlite3");
        let pool = crate::database::connect(&format!("sqlite://{}", database.display()))
            .await
            .unwrap();
        sqlx::raw_sql(
            "UPDATE app_settings SET timezone = 'Asia/Manila', display_name = 'Sam';
             INSERT INTO project_items (kind, name, position, space_icon, space_color)
                 VALUES ('space', 'Work', 0, 'rocket', 'indigo');
             INSERT INTO project_favorites (item_id) SELECT id FROM project_items;
             INSERT INTO project_saved_views (name, search) VALUES ('Launch work', 'launch');",
        )
        .execute(&pool)
        .await
        .unwrap();
        let original = create(&mut pool.acquire().await.unwrap(), &backups)
            .await
            .unwrap();
        sqlx::raw_sql(
            "UPDATE app_settings SET timezone = 'UTC', display_name = 'Alex';
             UPDATE project_items SET name = 'Renamed', space_icon = NULL, space_color = NULL;
             DELETE FROM project_favorites;
             DELETE FROM project_saved_views;",
        )
        .execute(&pool)
        .await
        .unwrap();

        let recovery = restore(&pool, &backups, &original.id).await.unwrap();
        assert_eq!(list(&backups).unwrap().backups.len(), 2);
        assert_ne!(recovery.id, original.id);
        let installed: (String, String, String, i64, i64) = sqlx::query_as(
            "SELECT (SELECT timezone FROM app_settings), (SELECT display_name FROM app_settings),
              (SELECT name FROM project_items),
              (SELECT COUNT(*) FROM project_favorites), (SELECT COUNT(*) FROM project_saved_views)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            installed,
            ("Asia/Manila".into(), "Sam".into(), "Work".into(), 1, 1)
        );
        let restored_appearance: (String, String) =
            sqlx::query_as("SELECT space_icon, space_color FROM project_items")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(restored_appearance, ("rocket".into(), "indigo".into()));
        let recovery_pool =
            crate::database::connect(&format!("sqlite://{}", backups.join(recovery.id).display()))
                .await
                .unwrap();
        let preserved: String = sqlx::query_scalar("SELECT name FROM project_items")
            .fetch_one(&recovery_pool)
            .await
            .unwrap();
        assert_eq!(preserved, "Renamed");
        recovery_pool.close().await;
        pool.close().await;
        fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn restores_a_backup_created_before_display_names() {
        restore_legacy_backup(7).await;
    }

    #[tokio::test]
    async fn restores_existing_spaces_with_automatic_appearance() {
        restore_legacy_backup(8).await;
    }

    #[tokio::test]
    async fn restores_a_workspace_created_before_calendars() {
        restore_legacy_backup(9).await;
    }

    #[tokio::test]
    async fn restored_calendar_requires_reconnection_and_guest_review() {
        let directory = test_directory();
        let pool = crate::database::connect("sqlite::memory:").await.unwrap();
        sqlx::raw_sql(r#"
          INSERT INTO calendar_account VALUES (1,'subject','user@example.org','connected');
          INSERT INTO calendar_sources(id,google_calendar_id,name,access_role,selected,sync_token)
          VALUES (1,'first','Work','owner',1,'cursor');
          INSERT INTO calendar_events(id,source_id,google_event_id,state) VALUES(1,1,'draft','draft');
          INSERT INTO calendar_changes(operation_key,event_id,action,payload_json,state,review_required)
          VALUES('first',1,'create','{"attendees":[{"email":"guest@example.org"}]}','sending',1);
        "#).execute(&pool).await.unwrap();
        let snapshot = create(&mut pool.acquire().await.unwrap(), &directory)
            .await
            .unwrap();
        sqlx::query("UPDATE calendar_account SET google_sub='other'")
            .execute(&pool)
            .await
            .unwrap();
        restore(&pool, &directory, &snapshot.id).await.unwrap();
        let row:(String,String,Option<String>,String,String)=sqlx::query_as(
          "SELECT a.google_sub,a.state,s.sync_token,c.state,json_extract(c.payload_json,'$.attendees[0].email')
           FROM calendar_account a,calendar_sources s,calendar_changes c")
          .fetch_one(&pool).await.unwrap();
        assert_eq!(
            row,
            (
                "subject".into(),
                "restoring".into(),
                None,
                "review".into(),
                "guest@example.org".into()
            )
        );
        pool.close().await;
        fs::remove_dir_all(directory).unwrap();
    }

    async fn restore_legacy_backup(version: i64) {
        let directory = test_directory();
        let pool = crate::database::connect("sqlite::memory:").await.unwrap();
        sqlx::query("UPDATE app_settings SET timezone = 'Asia/Manila'")
            .execute(&pool)
            .await
            .unwrap();
        let backup = create(&mut pool.acquire().await.unwrap(), &directory)
            .await
            .unwrap();
        let previous = crate::database::connect(&format!(
            "sqlite://{}",
            directory.join(&backup.id).display()
        ))
        .await
        .unwrap();
        sqlx::raw_sql(
            "DROP VIEW calendar_schedule;
            DROP TABLE calendar_changes;
            DROP TABLE calendar_task_links;
            DROP TABLE calendar_events;
            DROP TABLE calendar_list_settings;
            DROP TABLE calendar_task_settings;
            DROP TABLE calendar_sources;
            DROP TABLE calendar_account;",
        )
        .execute(&previous)
        .await
        .unwrap();
        if version < SPACE_APPEARANCE_MIGRATION {
            sqlx::raw_sql(
                "ALTER TABLE project_items DROP COLUMN space_icon;
                  ALTER TABLE project_items DROP COLUMN space_color;",
            )
            .execute(&previous)
            .await
            .unwrap();
        }
        sqlx::raw_sql(
            "INSERT INTO project_items (kind, name, position) VALUES ('space', 'Work', 0);
             UPDATE app_settings SET display_name = 'Alex';",
        )
        .execute(&previous)
        .await
        .unwrap();
        if version < DISPLAY_NAME_MIGRATION {
            sqlx::query("ALTER TABLE app_settings DROP COLUMN display_name")
                .execute(&previous)
                .await
                .unwrap();
        }
        sqlx::query("DELETE FROM _sqlx_migrations WHERE version > ?")
            .bind(version)
            .execute(&previous)
            .await
            .unwrap();
        previous.close().await;

        sqlx::query("UPDATE app_settings SET timezone = 'UTC', display_name = 'Sam'")
            .execute(&pool)
            .await
            .unwrap();
        restore(&pool, &directory, &backup.id).await.unwrap();

        let settings: (String, String) =
            sqlx::query_as("SELECT timezone, display_name FROM app_settings")
                .fetch_one(&pool)
                .await
                .unwrap();
        let name = if version < DISPLAY_NAME_MIGRATION {
            ""
        } else {
            "Alex"
        };
        assert_eq!(settings, ("Asia/Manila".into(), name.into()));
        let automatic: bool = sqlx::query_scalar(
            "SELECT space_icon IS NULL AND space_color IS NULL FROM project_items WHERE name = 'Work'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(automatic);
        pool.close().await;
        fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn invalid_backups_leave_the_current_database_available() {
        let directory = test_directory();
        let backups = directory.join("backups");
        let pool = crate::database::connect("sqlite::memory:").await.unwrap();
        let file = create(&mut pool.acquire().await.unwrap(), &backups)
            .await
            .unwrap();
        let damaged =
            crate::database::connect(&format!("sqlite://{}", backups.join(&file.id).display()))
                .await
                .unwrap();
        sqlx::query("DELETE FROM app_settings")
            .execute(&damaged)
            .await
            .unwrap();
        damaged.close().await;
        assert!(restore(&pool, &backups, "../workspace.sqlite3")
            .await
            .is_err());
        assert!(restore(&pool, &backups, &file.id)
            .await
            .unwrap_err()
            .contains("missing settings"));
        let settings: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM app_settings")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(settings, 1);
        pool.close().await;
        fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn restores_linked_advanced_task_data() {
        let directory = test_directory();
        let backups = directory.join("backups");
        let pool = crate::database::connect("sqlite::memory:").await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO project_items (id, kind, name, position) VALUES (1, 'space', 'Work', 0);
             INSERT INTO project_items (id, kind, name, parent_id, parent_kind, position)
                VALUES (2, 'list', 'Launch', 1, 'space', 0);
             INSERT INTO project_statuses (id, list_id, name, category, position) VALUES (1, 2, 'To Do', 'open', 0);
             INSERT INTO project_tasks (id, list_id, status_id, title, due_date, position, recurrence)
                VALUES (1, 2, 1, 'Original', '2028-02-28', 0, 'daily');
             INSERT INTO project_tasks (id, list_id, status_id, title, due_date, position, recurrence, recurrence_source_id)
                VALUES (2, 2, 1, 'Next', '2028-02-29', 1, 'daily', 1);
             INSERT INTO project_task_dependencies VALUES (2, 1);
             INSERT INTO project_time_entries (task_id, started_at, ended_at, is_manual)
                VALUES (1, 100, 700, 1);
             INSERT INTO project_custom_fields (id, list_id, name, kind)
                VALUES (1, 2, 'Budget', 'number');
             INSERT INTO project_custom_field_values VALUES (2, 1, 2, '100');
             INSERT INTO project_task_templates (id, name, title, description, priority)
                VALUES (1, 'Launch task', 'Original', '## Launch', 'high');
             INSERT INTO project_template_checklist (template_id, title) VALUES (1, 'Confirm');
             INSERT INTO project_task_activity (task_id, event) VALUES (2, 'Task created');
             INSERT INTO crm_companies (id, name) VALUES (1, 'Studio');
             INSERT INTO crm_contacts (id, company_id, name) VALUES (1, 1, 'Pat');
             INSERT INTO crm_project_companies VALUES (2, 1);
             INSERT INTO crm_task_contacts VALUES (2, 1);
             INSERT INTO project_task_attachments (task_id, name, contents) VALUES (2, 'notes', X'aced');
             INSERT INTO project_task_reminders VALUES (2, 1, 540);
             INSERT INTO project_notifications (task_id, kind, title, message) VALUES (2, 'automation', 'Next', 'Ready');
             INSERT INTO project_automation_rules (list_id, name, trigger, action, action_value)
                 VALUES (2, 'Tag', 'created', 'tag', 'Launch');
             UPDATE app_settings SET desktop_notifications = 1;",
        ).execute(&pool).await.unwrap();
        let backup = create(&mut pool.acquire().await.unwrap(), &backups)
            .await
            .unwrap();
        sqlx::raw_sql("DELETE FROM project_task_templates; DELETE FROM project_tasks; DELETE FROM crm_companies; DELETE FROM project_automation_rules; UPDATE app_settings SET desktop_notifications = 0;")
            .execute(&pool)
            .await
            .unwrap();
        restore(&pool, &backups, &backup.id).await.unwrap();
        let restored: (i64, i64, i64, String, String, String) = sqlx::query_as(
            "SELECT (SELECT recurrence_source_id FROM project_tasks WHERE id = 2),
                (SELECT prerequisite_id FROM project_task_dependencies WHERE task_id = 2),
                (SELECT ended_at - started_at FROM project_time_entries WHERE task_id = 1),
                (SELECT value FROM project_custom_field_values WHERE task_id = 2),
                (SELECT title FROM project_template_checklist WHERE template_id = 1),
                (SELECT event FROM project_task_activity WHERE task_id = 2)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            restored,
            (
                1,
                1,
                600,
                "100".into(),
                "Confirm".into(),
                "Task created".into()
            )
        );
        let integrations: (String, String, Vec<u8>, i64, String, String, bool) = sqlx::query_as(
            "SELECT (SELECT name FROM crm_companies JOIN crm_project_companies ON company_id = id WHERE item_id = 2),
                (SELECT name FROM crm_contacts JOIN crm_task_contacts ON contact_id = id WHERE task_id = 2),
                (SELECT contents FROM project_task_attachments WHERE task_id = 2),
                (SELECT local_minute FROM project_task_reminders WHERE task_id = 2),
                (SELECT message FROM project_notifications WHERE task_id = 2),
                (SELECT action_value FROM project_automation_rules WHERE list_id = 2),
                (SELECT desktop_notifications FROM app_settings)",
        ).fetch_one(&pool).await.unwrap();
        assert_eq!(
            integrations,
            (
                "Studio".into(),
                "Pat".into(),
                vec![0xac, 0xed],
                540,
                "Ready".into(),
                "Launch".into(),
                true
            )
        );
        pool.close().await;
        fs::remove_dir_all(directory).unwrap();
    }
}
