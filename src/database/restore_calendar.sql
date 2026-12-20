INSERT INTO calendar_account SELECT id, google_sub, email, 'restoring' FROM backup.calendar_account;
INSERT INTO calendar_sources SELECT id, account_id, google_calendar_id, name, time_zone,
    access_role, selected, is_default, NULL, NULL FROM backup.calendar_sources;
INSERT INTO calendar_list_settings(list_id,sync_deadlines,source_id)
    SELECT list_id,sync_deadlines,source_id FROM backup.calendar_list_settings;
INSERT INTO calendar_task_settings SELECT * FROM backup.calendar_task_settings;
INSERT INTO calendar_events SELECT * FROM backup.calendar_events;
INSERT INTO calendar_task_links SELECT * FROM backup.calendar_task_links;
INSERT INTO calendar_changes SELECT * FROM backup.calendar_changes;
UPDATE calendar_changes SET state='review', review_required=1, retry_at=NULL,
    revision=revision+1, last_error='Restored draft. Check Google before sending.';
