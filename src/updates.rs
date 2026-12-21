use serde::Serialize;
use std::time::Duration;
use tauri::{ipc::Channel, AppHandle, Manager, State};
use tauri_plugin_updater::{Config, Update, UpdaterExt};
use tokio::sync::Mutex;

pub struct Updates {
    releases: String,
    candidate: Mutex<Option<Update>>,
}

#[derive(Serialize)]
pub struct Offer {
    version: String,
    notes: Option<String>,
}

pub fn initialize(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let settings = app
        .config()
        .plugins
        .0
        .get("updater")
        .ok_or("Missing production updater configuration")?;
    let config: Config = serde_json::from_value(settings.clone())?;
    let [endpoint] = config.endpoints.as_slice() else {
        return Err("Configure exactly one release feed.".into());
    };
    if endpoint.scheme() != "https"
        || config.pubkey.trim().is_empty()
        || !config.require_signed_version
        || config.allow_downgrades
        || config.dangerous_accept_invalid_certs
        || config.dangerous_accept_invalid_hostnames
    {
        return Err("Invalid production updater security settings.".into());
    }
    let releases = endpoint
        .as_str()
        .strip_suffix("/latest/download/latest.json")
        .ok_or("Unexpected release feed path.")?
        .to_owned();
    app.handle()
        .plugin(tauri_plugin_updater::Builder::new().build())?;
    app.manage(Updates {
        releases,
        candidate: Mutex::new(None),
    });
    Ok(())
}

fn validate_package(releases: &str, version: &str, url: &str) -> Result<(), String> {
    if url != format!("{releases}/download/v{version}/Launchpad.app.tar.gz") {
        return Err("The update link does not match the announced release.".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
    updates: State<'_, Updates>,
) -> Result<Option<Offer>, String> {
    let mut slot = updates
        .candidate
        .try_lock()
        .map_err(|_| "An update operation is already running.")?;
    *slot = None;
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("Could not initialize the updater: {e}"))?;
    let Some(mut update) = updater.check().await.map_err(|e| {
        eprintln!("Release check failed: {e}");
        "Could not check GitHub for updates. Check your connection and try again."
    })?
    else {
        return Ok(None);
    };
    validate_package(
        &updates.releases,
        &update.version,
        update.download_url.as_str(),
    )?;
    update.timeout = Some(Duration::from_secs(300));
    let offer = Offer {
        version: update.version.clone(),
        notes: update.body.clone(),
    };
    *slot = Some(update);
    Ok(Some(offer))
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    updates: State<'_, Updates>,
    version: String,
    progress: Channel<u64>,
) -> Result<(), String> {
    let slot = updates
        .candidate
        .try_lock()
        .map_err(|_| "An update operation is already running.")?;
    let update = slot
        .as_ref()
        .filter(|u| u.version == version)
        .ok_or("This update offer has expired. Check for updates again.")?;
    let _guard = crate::database::begin_maintenance()?;
    let mut received = 0;
    let mut last = 0;
    update
        .download_and_install(
            |chunk, total| {
                received += chunk as u64;
                if let Some(size) = total.filter(|size| *size > 0) {
                    let percent = (received * 100 / size).min(100);
                    if percent > last {
                        last = percent;
                        if let Err(error) = progress.send(percent) {
                            eprintln!("Could not report download progress: {error}");
                        }
                    }
                }
            },
            || {},
        )
        .await
        .map_err(|e| format!("Could not install the update: {e}"))?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_the_announced_version_from_the_release_feed() {
        let base = "https://github.com/xLusyo/Launchpad/releases";
        let url = format!("{base}/download/v1.1.0/Launchpad.app.tar.gz");
        assert!(validate_package(base, "1.1.0", &url).is_ok());
        assert!(validate_package(base, "1.2.0", &url).is_err());
        assert!(
            validate_package(base, "1.1.0", &url.replace("github.com", "example.com")).is_err()
        );
        assert!(validate_package(base, "1.1.0", &url.replace("https:", "http:")).is_err());
    }
}
