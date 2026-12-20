use super::{
    db, edit,
    events::{self, Event},
    google, tasks, worker, WAKE,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
struct Source {
    id: i64,
    name: String,
    access_role: String,
    selected: bool,
    is_default: bool,
    last_sync_at: Option<String>,
}
#[derive(Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ListSetting {
    list_id: i64,
    sync_deadlines: bool,
    source_id: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    configured: bool,
    email: Option<String>,
    state: Option<String>,
    sources: Vec<Source>,
    lists: Vec<ListSetting>,
    mode: Option<String>,
    unlinked: bool,
    error: Option<String>,
    pending: Vec<Event>,
}
#[tauri::command]
pub async fn calendar_settings(
    pool: State<'_, SqlitePool>,
    task_id: Option<i64>,
) -> Result<Settings, String> {
    let mut conn = pool.acquire().await.map_err(db)?;
    let (email, state): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT email,state FROM calendar_account")
            .fetch_optional(&mut *conn)
            .await
            .map_err(db)?
            .unwrap_or_default();
    let sources = sqlx::query_as("SELECT * FROM calendar_sources ORDER BY name,id")
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
    let lists = sqlx::query_as("SELECT * FROM calendar_list_settings")
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
    let (mode, unlinked) = sqlx::query_as(
        "SELECT sync_mode,deadline_unlinked FROM calendar_task_settings WHERE task_id=?",
    )
    .bind(task_id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db)?
    .unwrap_or_default();
    let pending = if task_id.is_none() {
        sqlx::query_as(
            "SELECT * FROM calendar_schedule WHERE pending IS NOT NULL ORDER BY change_id",
        )
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?
    } else {
        vec![]
    };
    drop(conn);
    Ok(Settings {
        configured: google::auth::configured(),
        email,
        state,
        sources,
        lists,
        mode,
        unlinked,
        error: worker::ERROR.lock().await.clone(),
        pending,
    })
}

#[tauri::command]
pub async fn calendar_events(
    pool: State<'_, SqlitePool>,
    start: String,
    end: String,
) -> Result<Vec<Event>, String> {
    let a = events::day(&start)?;
    let b = events::day(&end)?;
    if b <= a || (b - a).num_days() > 400 {
        return Err("Choose a shorter calendar range.".into());
    }
    sqlx::query_as("SELECT e.* FROM calendar_schedule e JOIN calendar_sources s ON e.source_id=s.id
       WHERE s.selected AND s.access_role!='unavailable' AND (e.state!='cancelled' OR e.pending IS NOT NULL OR e.series_google_id IS NOT NULL)
       AND (e.pending IS NOT NULL OR e.is_series OR e.series_google_id IS NOT NULL
        OR (e.start_day<? AND e.end_day>?) OR (e.start_utc<date(?,'+1 day') AND e.end_utc>date(?,'-1 day')))")
       .bind(&end).bind(&start).bind(&end).bind(&start).fetch_all(pool.inner()).await.map_err(db)
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    Sources {
        selected: Vec<i64>,
        default_id: Option<i64>,
    },
    List {
        setting: ListSetting,
    },
    Task {
        task_id: i64,
        mode: String,
    },
    Event {
        edit: edit::Edit,
    },
    Resolve {
        id: i64,
        revision: i64,
        local: bool,
    },
}

#[tauri::command]
pub async fn change_calendar(pool: State<'_, SqlitePool>, change: Change) -> Result<(), String> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.map_err(db)?;
    let c = &mut *tx;
    let mut reconcile = true;
    match change {
        Change::Sources {
            selected,
            default_id,
        } => {
            sqlx::query("UPDATE calendar_sources SET selected=0,is_default=0")
                .execute(&mut *c)
                .await
                .map_err(db)?;
            for id in selected {
                let role:String=sqlx::query_scalar("UPDATE calendar_sources SET selected=1,is_default=? WHERE id=? AND access_role!='unavailable' RETURNING access_role")
                    .bind(Some(id)==default_id).bind(id).fetch_one(&mut *c).await.map_err(db)?;
                if default_id == Some(id) && !events::writable(&role) {
                    return Err("Choose an editable default calendar.".into());
                }
            }
            if default_id.is_some()
                && !sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(SELECT 1 FROM calendar_sources WHERE is_default)",
                )
                .fetch_one(&mut *c)
                .await
                .map_err(db)?
            {
                return Err("Select the default calendar first.".into());
            }
        }
        Change::List { setting } => {
            if let Some(id) = setting.source_id {
                let role: String = sqlx::query_scalar(
                    "SELECT access_role FROM calendar_sources WHERE id=? AND selected",
                )
                .bind(id)
                .fetch_one(&mut *c)
                .await
                .map_err(db)?;
                if !events::writable(&role) {
                    return Err("Select a writable calendar.".into());
                }
            }
            sqlx::query("INSERT INTO calendar_list_settings(list_id,sync_deadlines,source_id) VALUES(?,?,?)
             ON CONFLICT(list_id) DO UPDATE SET sync_deadlines=excluded.sync_deadlines,source_id=excluded.source_id")
            .bind(setting.list_id).bind(setting.sync_deadlines).bind(setting.source_id).execute(&mut *c).await.map_err(db)?;
        }
        Change::Task { task_id, mode } => {
            crate::integrations::require_active_task(c, task_id).await?;
            sqlx::query("INSERT INTO calendar_task_settings(task_id,sync_mode) VALUES(?,?) ON CONFLICT(task_id)
              DO UPDATE SET sync_mode=excluded.sync_mode,deadline_unlinked=0").bind(task_id).bind(mode).execute(&mut *c).await.map_err(db)?;
        }
        Change::Event { edit: input } => {
            edit::save(c, input).await?;
            reconcile = false;
        }
        Change::Resolve {
            id,
            revision,
            local,
        } => {
            edit::resolve(c, id, revision, local).await?;
            reconcile = false;
        }
    }
    if reconcile {
        tasks::reconcile(c).await?;
    }
    tx.commit().await.map_err(db)?;
    WAKE.notify_one();
    Ok(())
}
