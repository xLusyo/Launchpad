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
