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

pub fn initialize(app: &mut tauri::App) -> Result<(), Box<dyn Error>> {
    let url = match std::env::var("DATABASE_URL") {
        Ok(url) => url,
        Err(std::env::VarError::NotPresent) => {
            let path = app.path().app_data_dir()?;
            std::fs::create_dir_all(&path)?;
            format!("sqlite://{}", path.join("all-in-one.sqlite3").display())
        }
        Err(error) => return Err(error.into()),
    };
    let pool = tauri::async_runtime::block_on(connect(&url))
        .map_err(|error| format!("Database initialization failed: {error}"))?;
    app.manage(pool);
    Ok(())
}
pub mod backups;
