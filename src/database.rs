use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    SqlitePool,
};
use std::error::Error;
use tauri::Manager;

pub async fn connect(url: &str) -> Result<SqlitePool, Box<dyn Error>> {
    let options = url
        .parse::<SqliteConnectOptions>()?
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    sqlx::migrate!().run(&pool).await?;
    Ok(pool)
}

static MAINTENANCE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn begin_maintenance() -> Result<tokio::sync::MutexGuard<'static, ()>, String> {
    MAINTENANCE.try_lock().map_err(|_| {
        "Wait for the current backup, restore or update to finish and try again.".to_owned()
    })
}

fn database_url(
    directory: &std::path::Path,
    override_url: Option<std::ffi::OsString>,
) -> Result<String, Box<dyn Error>> {
    if !cfg!(feature = "production") {
        if let Some(url) = override_url {
            return url
                .into_string()
                .map_err(|_| "DATABASE_URL is not valid UTF-8".into());
        }
    }
    std::fs::create_dir_all(directory)?;
    Ok(format!(
        "sqlite://{}",
        directory.join("all-in-one.sqlite3").display()
    ))
}

pub fn initialize(app: &mut tauri::App) -> Result<(), Box<dyn Error>> {
    let url = database_url(
        &app.path().app_data_dir()?,
        std::env::var_os("DATABASE_URL"),
    )?;
    let pool = tauri::async_runtime::block_on(connect(&url))
        .map_err(|error| format!("Database initialization failed: {error}"))?;
    app.manage(pool);
    Ok(())
}
pub mod backups;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_overlapping_maintenance() {
        let guard = begin_maintenance().unwrap();
        assert!(begin_maintenance().is_err());
        drop(guard);
        assert!(begin_maintenance().is_ok());
    }

    #[tokio::test]
    async fn production_ignores_the_development_url_and_reopens_its_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let url = database_url(dir.path(), Some("sqlite::memory:".into())).unwrap();
        if !cfg!(feature = "production") {
            assert_eq!(url, "sqlite::memory:");
            return;
        }
        let pool = connect(&url).await.unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM project_tasks")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        sqlx::query("UPDATE app_settings SET display_name='Production'")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        let pool = connect(&url).await.unwrap();
        let name: String = sqlx::query_scalar("SELECT display_name FROM app_settings")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(name, "Production");
        pool.close().await;
    }
}
