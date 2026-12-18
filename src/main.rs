mod database;
mod project_management;
mod settings;

fn main() {
    tauri::Builder::default()
        .setup(database::initialize)
        .invoke_handler(tauri::generate_handler![
            settings::get_settings,
            settings::save_settings,
            project_management::get_organization,
            project_management::change_organization
        ])
        .run(tauri::generate_context!())
        .expect("Unable to run All in One");
}
