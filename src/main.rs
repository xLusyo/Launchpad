mod crm;
mod database;
mod integrations;
mod project_management;
mod settings;
mod startup;
#[cfg(feature = "production")]
mod updates;

fn main() {
    let context = tauri::generate_context!();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name(context.config().identifier.as_str())
                .build(),
        )
        .setup(|app| {
            startup::validate_profile(app.config().identifier.as_str())?;
            #[cfg(feature = "production")]
            updates::initialize(app)?;
            database::initialize(app)?;
            #[cfg(google_calendar)]
            integrations::calendar::worker::start(app.handle().clone());
            integrations::notifications::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(google_calendar)]
            integrations::calendar::settings::calendar_settings,
            #[cfg(google_calendar)]
            integrations::calendar::settings::calendar_events,
            #[cfg(google_calendar)]
            integrations::calendar::settings::change_calendar,
            #[cfg(google_calendar)]
            integrations::calendar::worker::connect_calendar,
            #[cfg(google_calendar)]
            integrations::calendar::worker::disconnect_calendar,
            #[cfg(google_calendar)]
            integrations::calendar::worker::refresh_calendar,
            startup::build_info,
            #[cfg(feature = "production")]
            updates::check_for_update,
            #[cfg(feature = "production")]
            updates::install_update,
            settings::get_settings,
            settings::save_settings,
            startup::get_auto_start,
            startup::set_auto_start,
            database::backups::list_backups,
            database::backups::create_backup,
            database::backups::restore_backup,
            crm::directory::get_crm,
            crm::directory::change_crm,
            crm::links::get_task_contacts,
            crm::links::set_task_contact,
            crm::links::get_company_link,
            crm::links::set_company_link,
            integrations::attachments::get_attachments,
            integrations::attachments::attach_file,
            integrations::attachments::save_attachment,
            integrations::attachments::remove_attachment,
            integrations::notifications::get_task_reminder,
            integrations::notifications::set_task_reminder,
            integrations::notifications::get_inbox,
            integrations::notifications::unread_notifications,
            integrations::notifications::mark_notifications_read,
            integrations::notifications::set_desktop_notifications,
            integrations::automation::get_automation_rules,
            integrations::automation::change_automation_rules,
            integrations::transfers::import_contacts_csv,
            integrations::transfers::export_contacts_csv,
            integrations::transfers::export_project_calendar,
            project_management::get_organization,
            project_management::change_organization,
            project_management::tasks::get_tasks,
            project_management::tasks::change_tasks,
            project_management::tasks::advanced::get_task_extras,
            project_management::tasks::advanced::fields::change_custom_fields,
            project_management::tasks::advanced::time::get_time_overview,
            project_management::tasks::advanced::time::stop_running_timer,
            project_management::tasks::advanced::templates::get_task_templates,
            project_management::tasks::advanced::templates::change_task_templates,
            project_management::tasks::catalog::get_task_catalog,
            project_management::tasks::catalog::bulk_change_tasks,
            project_management::saved_views::get_saved_views,
            project_management::saved_views::change_saved_views
        ])
        .run(context)
        .expect("Unable to run Launchpad");
}
