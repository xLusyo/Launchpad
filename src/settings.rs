use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    display_name: String,
    timezone: Option<String>,
    date_format: String,
    time_format: String,
    first_day_of_week: i32,
    theme: String,
}

impl Settings {
    fn validate(&self) -> Result<(), String> {
        let display_name = self.display_name.trim();
        if display_name.chars().count() > 120 || display_name.chars().any(char::is_control) {
            return Err("Display name must be 120 characters or fewer and fit on one line.".into());
        }
        if self
            .timezone
            .as_ref()
            .is_some_and(|name| name.parse::<chrono_tz::Tz>().is_err())
        {
            return Err("Unknown time zone".into());
        }
        if !matches!(self.date_format.as_str(), "short" | "medium" | "long")
            || !matches!(self.time_format.as_str(), "12h" | "24h")
            || !matches!(self.first_day_of_week, 0 | 1)
            || !matches!(self.theme.as_str(), "light" | "dark" | "system")
        {
            return Err("Invalid display preference".into());
        }
        Ok(())
    }
    async fn save(&self, pool: &SqlitePool) -> Result<(), String> {
        self.validate()?;
        let result = sqlx::query(
            "UPDATE app_settings
             SET display_name = ?, timezone = ?, date_format = ?, time_format = ?,
                 first_day_of_week = ?, theme = ?, updated_at = CURRENT_TIMESTAMP
             WHERE id = 1",
        )
        .bind(self.display_name.trim())
        .bind(&self.timezone)
        .bind(&self.date_format)
        .bind(&self.time_format)
        .bind(self.first_day_of_week)
        .bind(&self.theme)
        .execute(pool)
        .await
        .map_err(|error| format!("Cannot save preferences: {error}"))?;
        if result.rows_affected() != 1 {
            return Err("Missing settings record".into());
        }
        Ok(())
    }
}

async fn load(pool: &SqlitePool) -> Result<Settings, String> {
    let settings = sqlx::query_as::<_, Settings>("SELECT * FROM app_settings WHERE id=1")
        .fetch_one(pool)
        .await
        .map_err(|error| format!("Cannot read preferences: {error}"))?;
    settings.validate()?;
    Ok(settings)
}

#[tauri::command]
pub async fn get_settings(pool: State<'_, SqlitePool>) -> Result<Settings, String> {
    load(&pool).await
}

#[tauri::command]
pub async fn save_settings(pool: State<'_, SqlitePool>, settings: Settings) -> Result<(), String> {
    settings.save(&pool).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn settings_persist_and_invalid_updates_leave_them_intact() {
        let path =
            std::env::temp_dir().join(format!("aio-settings-{}.sqlite3", std::process::id()));
        std::fs::File::create_new(&path).unwrap();
        let url = format!("sqlite://{}", path.display());
        let pool = crate::database::connect(&url).await.unwrap();
        let mut settings = load(&pool).await.unwrap();
        assert_eq!(settings.timezone, None);
        assert!(settings.display_name.is_empty());
        settings.display_name = "  José 李  ".into();
        settings.timezone = Some("Asia/Manila".into());
        settings.theme = "dark".into();
        settings.save(&pool).await.unwrap();
        pool.close().await;
        let pool = crate::database::connect(&url).await.unwrap();
        settings.display_name = "José 李".into();
        assert_eq!(load(&pool).await.unwrap(), settings);
        settings.timezone = Some("Invalid/Zone".into());
        assert!(settings.save(&pool).await.is_err());
        assert_eq!(
            load(&pool).await.unwrap().timezone.as_deref(),
            Some("Asia/Manila")
        );
        settings.timezone = None;
        settings.first_day_of_week = 9;
        assert!(settings.save(&pool).await.is_err());
        pool.close().await;
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn rejects_invalid_display_names_and_allows_clearing_the_name() {
        let pool = crate::database::connect("sqlite::memory:").await.unwrap();
        let mut settings = load(&pool).await.unwrap();
        settings.display_name = "李".repeat(120);
        settings.save(&pool).await.unwrap();
        let saved_name = settings.display_name.clone();

        for invalid_name in ["a".repeat(121), "Sam\nAlex".into()] {
            settings.display_name = invalid_name;
            assert!(settings
                .save(&pool)
                .await
                .unwrap_err()
                .contains("Display name"));
            assert_eq!(load(&pool).await.unwrap().display_name, saved_name);
        }

        settings.display_name.clear();
        settings.save(&pool).await.unwrap();
        assert!(load(&pool).await.unwrap().display_name.is_empty());
    }
}
