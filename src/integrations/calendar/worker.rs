use super::{
    db,
    google::{self, auth, Google},
    sync, SYNC, WAKE,
};
use sqlx::SqlitePool;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Mutex;

static SESSION: Mutex<Option<auth::Session>> = Mutex::const_new(None);
pub(super) static ERROR: Mutex<Option<String>> = Mutex::const_new(None);

#[tauri::command]
pub async fn connect_calendar(pool: State<'_, SqlitePool>) -> Result<(), String> {
    let _guard = SYNC.lock().await;
    let sub: Option<String> = sqlx::query_scalar("SELECT google_sub FROM calendar_account")
        .fetch_optional(pool.inner())
        .await
        .map_err(db)?;
    let client = google::http()?;
    let (user, session) = auth::connect(&client, sub.as_deref()).await?;
    let api = Google {
        client: &client,
        #[cfg(test)]
        test_server: None,
        access: &session.access,
    };
    let sources = api.sources().await?;
    let mut tx = pool.begin().await.map_err(db)?;
    sqlx::query("INSERT INTO calendar_account(id,google_sub,email,state) VALUES(1,?,?,'connected')
        ON CONFLICT(id) DO UPDATE SET state='connected',email=excluded.email WHERE google_sub=excluded.google_sub")
        .bind(&user.sub).bind(user.email).execute(&mut *tx).await.map_err(db)?;
    google::store_sources(&mut tx, &sources).await?;
    tx.commit().await.map_err(db)?;
    *SESSION.lock().await = Some(session);
    WAKE.notify_one();
    Ok(())
}

#[tauri::command]
pub async fn disconnect_calendar(pool: State<'_, SqlitePool>, remove: bool) -> Result<(), String> {
    let _guard = SYNC.lock().await;
    let sub: String = sqlx::query_scalar("SELECT google_sub FROM calendar_account")
        .fetch_one(pool.inner())
        .await
        .map_err(db)?;
    if remove
        && sqlx::query_scalar::<_, String>("SELECT state FROM calendar_account")
            .fetch_one(pool.inner())
            .await
            .map_err(db)?
            == "connected"
    {
        return Err("Disconnect Google Calendar before removing saved events.".into());
    }
    auth::forget(&sub)?;
    *SESSION.lock().await = None;
    let mut tx = pool.begin().await.map_err(db)?;
    if remove {
        let pending: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM calendar_changes)")
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        if pending {
            return Err(
                "Resolve or discard pending calendar edits before removing this account.".into(),
            );
        }
        for statement in [
            "DELETE FROM calendar_task_links",
            "DELETE FROM calendar_events",
            "DELETE FROM calendar_task_settings",
            "DELETE FROM calendar_list_settings",
            "DELETE FROM calendar_sources",
            "DELETE FROM calendar_account",
        ] {
            sqlx::query(statement).execute(&mut *tx).await.map_err(db)?;
        }
    } else {
        sqlx::query("UPDATE calendar_changes SET state='review',review_required=1,last_error='Disconnected. Review before sending.' WHERE state='queued'")
            .execute(&mut *tx).await.map_err(db)?;
        sqlx::query("UPDATE calendar_account SET state='paused'")
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    tx.commit().await.map_err(db)?;
    *ERROR.lock().await = None;
    Ok(())
}

async fn tick(pool: &SqlitePool) -> Result<(), String> {
    let _guard = SYNC.lock().await;
    let Some(sub): Option<String> =
        sqlx::query_scalar("SELECT google_sub FROM calendar_account WHERE state='connected'")
            .fetch_optional(pool)
            .await
            .map_err(db)?
    else {
        return Ok(());
    };
    let client = google::http()?;
    let mut session = SESSION.lock().await;
    if !session.as_ref().is_some_and(|s| s.valid(&sub)) {
        *session = Some(auth::renew(&client, &sub).await?);
    }
    let access = &session.as_ref().ok_or(google::AUTH)?.access;
    let result = sync::run(
        pool,
        &Google {
            client: &client,
            #[cfg(test)]
            test_server: None,
            access,
        },
    )
    .await;
    if result.as_ref().err().map(String::as_str) == Some(google::AUTH) {
        *session = None;
    }
    result
}

#[tauri::command]
pub fn refresh_calendar() {
    WAKE.notify_one();
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let pool = app.state::<SqlitePool>();
        loop {
            let result = tick(&pool).await;
            let wait = if result.is_err() {
                60
            } else {
                295 + (uuid::Uuid::new_v4().as_bytes()[0] % 11) as u64
            };
            *ERROR.lock().await = result.err();
            if let Err(e) = app.emit("calendar-refreshed", ()) {
                eprintln!("Cannot refresh calendar view: {e}");
            }
            tokio::select! {
                _=tokio::time::sleep(Duration::from_secs(wait))=>{},
                _=WAKE.notified()=>tokio::time::sleep(Duration::from_millis(350)).await,
            }
        }
    });
}
