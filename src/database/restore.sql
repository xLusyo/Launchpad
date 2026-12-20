DELETE FROM calendar_changes;
DELETE FROM calendar_task_links;
DELETE FROM calendar_events;
DELETE FROM calendar_task_settings;
DELETE FROM calendar_list_settings;
DELETE FROM calendar_sources;
DELETE FROM calendar_account;
DELETE FROM project_automation_rules;
DELETE FROM project_notifications;
DELETE FROM project_task_reminders;
DELETE FROM project_task_attachments;
DELETE FROM crm_project_companies;
DELETE FROM crm_task_contacts;
DELETE FROM crm_contacts;
DELETE FROM crm_companies;
DELETE FROM project_task_activity;
DELETE FROM project_time_entries;
DELETE FROM project_task_dependencies;
DELETE FROM project_custom_field_values;
DELETE FROM project_custom_fields;
DELETE FROM project_template_checklist;
DELETE FROM project_template_tags;
DELETE FROM project_task_templates;
DELETE FROM project_saved_views;
DELETE FROM project_favorites;
DELETE FROM project_task_tags;
DELETE FROM project_checklist_items;
DELETE FROM project_tasks;
DELETE FROM project_tags;
DELETE FROM project_statuses;
DELETE FROM project_items;
DELETE FROM app_settings;

INSERT INTO project_items (id, kind, name, parent_id, parent_kind, position, archived_at)
    SELECT id, kind, name, parent_id, parent_kind, position, archived_at FROM backup.project_items;
INSERT INTO project_statuses (id, list_id, name, category, position)
    SELECT id, list_id, name, category, position FROM backup.project_statuses;
INSERT INTO project_tasks SELECT * FROM backup.project_tasks;
INSERT INTO project_checklist_items SELECT * FROM backup.project_checklist_items;
INSERT INTO project_tags SELECT * FROM backup.project_tags;
INSERT INTO project_task_tags SELECT * FROM backup.project_task_tags;
INSERT INTO project_favorites SELECT * FROM backup.project_favorites;
INSERT INTO project_saved_views (id, name, search, list_id, category, priority, tag_id, deadline, sort)
    SELECT id, name, search, list_id, category, priority, tag_id, deadline, sort
    FROM backup.project_saved_views;

INSERT INTO project_custom_fields (id, list_id, name, kind)
    SELECT id, list_id, name, kind FROM backup.project_custom_fields;
INSERT INTO project_custom_field_values SELECT * FROM backup.project_custom_field_values;
INSERT INTO project_task_dependencies SELECT * FROM backup.project_task_dependencies;
INSERT INTO project_time_entries SELECT * FROM backup.project_time_entries;
INSERT INTO project_task_templates SELECT * FROM backup.project_task_templates;
INSERT INTO project_template_checklist SELECT * FROM backup.project_template_checklist;
INSERT INTO project_template_tags SELECT * FROM backup.project_template_tags;
INSERT INTO project_task_activity SELECT * FROM backup.project_task_activity;

INSERT INTO crm_companies SELECT * FROM backup.crm_companies;
INSERT INTO crm_contacts SELECT * FROM backup.crm_contacts;
INSERT INTO crm_task_contacts SELECT * FROM backup.crm_task_contacts;
INSERT INTO crm_project_companies SELECT * FROM backup.crm_project_companies;
INSERT INTO project_task_attachments SELECT * FROM backup.project_task_attachments;
INSERT INTO project_task_reminders SELECT * FROM backup.project_task_reminders;
INSERT INTO project_notifications SELECT * FROM backup.project_notifications;
INSERT INTO project_automation_rules (id, list_id, name, enabled, trigger, status_id, action, action_value)
    SELECT id, list_id, name, enabled, trigger, status_id, action, action_value FROM backup.project_automation_rules;
