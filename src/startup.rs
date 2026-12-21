use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn get_auto_start(app: AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|error| format!("Could not check startup settings: {error}"))
}

#[tauri::command]
pub fn set_auto_start(app: AppHandle, enabled: bool) -> Result<(), String> {
    let startup = app.autolaunch();
    let result = if enabled {
        startup.enable()
    } else {
        startup.disable()
    };
    result.map_err(|error| format!("Could not change startup settings: {error}"))
}

const PRODUCTION_ID: &str = "com.xlusyo.launchpad";

pub fn validate_profile(identifier: &str) -> Result<(), &'static str> {
    if cfg!(feature = "production") != (identifier == PRODUCTION_ID) {
        return Err("The build profile and application identifier do not match.");
    }
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildInfo {
    release_version: Option<String>,
    google_calendar: bool,
}

#[tauri::command]
pub fn build_info(app: AppHandle) -> BuildInfo {
    BuildInfo {
        release_version: cfg!(feature = "production")
            .then(|| app.package_info().version.to_string()),
        google_calendar: cfg!(google_calendar),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_must_use_the_matching_data_directory() {
        let production: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.production.conf.json")).unwrap();
        let development: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(production["identifier"], PRODUCTION_ID);
        assert_eq!(
            validate_profile(PRODUCTION_ID).is_ok(),
            cfg!(feature = "production")
        );
        assert_eq!(
            validate_profile(development["identifier"].as_str().unwrap()).is_ok(),
            !cfg!(feature = "production")
        );
    }
}
