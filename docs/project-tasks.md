# Task storage

List and Board use the same SQLite records and the statuses created for each List. The tasks, checklist items, and tags in an open List are read in one transaction. Mutations and the resulting view are committed together. Each task can have one level of subtasks. A subtask has its own status and stays under its parent in List view. Board shows top-level tasks as cards with progress for their subtasks.

```mermaid
erDiagram
    PROJECT_ITEMS ||--o{ PROJECT_STATUSES : defines
    PROJECT_STATUSES ||--o{ PROJECT_TASKS : classifies
    PROJECT_TASKS o|--o{ PROJECT_TASKS : contains
    PROJECT_TASKS ||--o{ PROJECT_CHECKLIST_ITEMS : contains
    PROJECT_TASKS ||--o{ PROJECT_TASK_TAGS : uses
    PROJECT_TAGS ||--o{ PROJECT_TASK_TAGS : labels
```

## Tables and constraints

| Table                     | Columns and constraints                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `project_tasks`           | Integer primary key `id`. Required integer `list_id` and `status_id` reference a List's workflow as a pair. Nullable integer `parent_task_id` references a task in the same List. Required text `title` has 1–200 characters. Text `description` defaults to empty and has a 20,000-character limit. Text `priority` defaults to `none` and accepts `none`, `low`, `normal`, `high`, or `urgent`. Nullable ISO calendar dates `start_date` and `due_date` must be ordered when both are set. Required UTC timestamps `created_at` and `updated_at` default to the current time. Nullable UTC timestamps `completed_at` and `archived_at` track completion and archiving. |
| `project_checklist_items` | Integer primary key `id`. Required integer `task_id` references its task. Required text `title` has 1–200 characters. Integer boolean `is_checked` defaults to 0 and accepts 0 or 1.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `project_tags`            | Integer primary key `id`. Required text `name` preserves the spelling of the first label and has 1–40 characters. Required unique text `normalized_name` stores the trimmed, lowercased lookup value.                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `project_task_tags`       | Required integer `task_id` and `tag_id` reference their respective tables and form the primary key.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |

The executable DDL is in [migration 0003](../migrations/0003_project_tasks.sql). It uses the existing `project_` prefix, snake_case names, and integer row IDs. Composite foreign keys enforce List ownership. The task commands validate active Lists, enforce a single subtask level, and set `completed_at` when a task enters a done status. Moving it to another category clears the timestamp. Start and due dates use the calendar day entered. The app displays timestamps in the selected timezone.

The required integer `project_tasks.position` defaults to zero and has a nonnegative constraint. It orders top-level tasks within each status in both views. New, restored, or status-changed cards append unless a move specifies an active card to place them before. The move validates the destination List and status, then updates the order and status within one transaction. Subtasks stay in creation order under their parent.

Task archiving records a UTC timestamp. Archiving a parent hides its subtasks and preserves their independent archive state. The List archive shows explicitly archived tasks. Restoration requires any archived parent to be restored first. Foreign keys restrict deletion of referenced statuses and parent tasks. Checklist items and tag links cascade if a task is deleted through maintenance SQL.

## Indexes

- The unique `project_statuses_list_status` index supports the task-to-status foreign key.
- The task indexes cover the List and parent pair and the List and status pair for foreign-key lookups. The status index also covers the active top-level card ordering in each column. Positions can have gaps after moves or archiving. The row ID serves as a deterministic tiebreaker.
- The checklist index supports lookup by task in item order. The tag-link primary key supports lookup by task, and the reverse index supports lookup and cascades by tag.

## Migration and maintenance

SQLx applies migration 0003 at desktop startup. It adds task tables and a status index alongside the existing project tables. A backup taken with the app closed preserves the SQLite file before an upgrade. Restore a backup with the app closed and the corresponding database journal files accounted for.

[Migration 0004](../migrations/0004_project_task_positions.sql) adds the position column, backfills existing top-level tasks in creation order, and updates the status index. The connection pool serializes writes, and task changes use immediate write transactions. Moving a card before another updates positions for the cards that follow it in that column. Large Lists may eventually need selective reads or a different way to allocate positions.

## Productivity and backups

```mermaid
erDiagram
    PROJECT_ITEMS ||--o| PROJECT_FAVORITES : bookmarked_as
    PROJECT_ITEMS o|--o{ PROJECT_SAVED_VIEWS : scopes
    PROJECT_TAGS o|--o{ PROJECT_SAVED_VIEWS : filters
```

[Migration 0005](../migrations/0005_project_productivity.sql) adds two tables. `project_favorites.item_id` is the integer key and references a project item with delete cascade. Archiving an item hides its shortcut until it is restored. `project_saved_views` has an integer primary key, a unique case-insensitive text name, text search of at most 200 characters, optional List and tag IDs, optional checked status category, priority and deadline filters, and a checked sort field. A generated List kind enforces the List foreign key. The optional tag reference uses delete set null. Indexes on List ID and tag ID support foreign-key lookups. Saved views store filter definitions and read live tasks whenever they open.

My Work and Everything read active tasks with tags in one transaction. The workspace applies search, filters, and sorting to the returned data. For a personal workspace this keeps the controls responsive without a separate search index. Deadline buckets use the selected timezone to determine today. Bulk edits validate all selections inside one write transaction. A bulk status change uses one List’s workflow and applies the same position and completion rules as the Board.

Custom statuses use the existing List workflow table. Removing a status requires the List to have another status and no tasks referencing the one being removed. Changing its category updates the completion timestamps of affected tasks in the same transaction.

Settings creates local SQLite snapshots with `VACUUM INTO` in the application’s backups directory. Restore checks SQLite integrity and the migration versions and checksums. It creates a recovery snapshot of the current database, then [copies the backed-up user data](../src/database/restore.sql) into the current schema in a single transaction and checks foreign keys. Backups from migrations 0007 and 0008 also restore with defaults for the missing columns. Other incompatible versions require the app version that created them. When a new migration adds restorable data, update the restore script and its tests alongside the migration.

## Advanced task data

Calendar uses the existing start and due calendar days. The selected timezone determines today and the week-start preference determines the first grid column. The Home dashboard reads active task counts, open-task estimates, and tracked time from the same workspace.

```mermaid
erDiagram
    PROJECT_TASKS o|--o| PROJECT_TASKS : repeats_as
    PROJECT_TASKS ||--o{ PROJECT_TIME_ENTRIES : tracks
    PROJECT_TASKS ||--o{ PROJECT_TASK_DEPENDENCIES : needs
    PROJECT_TASKS ||--o{ PROJECT_TASK_DEPENDENCIES : unblocks
    PROJECT_ITEMS ||--o{ PROJECT_CUSTOM_FIELDS : defines
    PROJECT_CUSTOM_FIELDS ||--o{ PROJECT_CUSTOM_FIELD_VALUES : stores
    PROJECT_TASKS ||--o{ PROJECT_CUSTOM_FIELD_VALUES : sets
    PROJECT_TASKS ||--o{ PROJECT_TASK_ACTIVITY : records
    PROJECT_TASK_TEMPLATES ||--o{ PROJECT_TEMPLATE_CHECKLIST : includes
    PROJECT_TASK_TEMPLATES ||--o{ PROJECT_TEMPLATE_TAGS : includes
    PROJECT_TAGS ||--o{ PROJECT_TEMPLATE_TAGS : labels
```

[Migration 0006](../migrations/0006_project_advanced_tasks.sql) extends the task table with an optional integer estimate in minutes, optional daily, weekly, or monthly repeat rule, optional monthly anchor day, and a unique optional predecessor task ID. When a dated top-level task enters a done status, its next occurrence is created in the same transaction. It retains the estimate, priority, description, tags, custom field values, and unchecked checklist items. The next due day follows the scheduled date. Monthly repeats use the original day, or the last day of a shorter month. A recurring task needs an open or active destination status for its successor.

| Table                                                                               | Columns and constraints                                                                                                                                                                                                                                                                                         |
| ----------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `project_time_entries`                                                              | Integer primary key and task foreign key, UTC epoch seconds for start and optional end, and a manual entry flag. An end is required for manual entries and cannot precede the start. A partial unique index permits one active timer. The task and start index supports recent history.                         |
| `project_task_dependencies`                                                         | Dependent and prerequisite task foreign keys form the primary key. A recursive trigger rejects cycles. A reverse index supports referencing prerequisites. A task entering a done status must have completed its active prerequisites.                                                                          |
| `project_custom_fields` and `project_custom_field_values`                           | Definitions have an integer key, List ownership, a name unique within that List, and a text, number, date, or checkbox type. Values hold a validated textual representation keyed by task and field. Composite foreign keys enforce shared List ownership, and the List and field index supports value removal. |
| `project_task_templates`, `project_template_checklist`, and `project_template_tags` | A named template stores title, Markdown description, priority, and an optional estimate. Checklist entries have integer keys and a template foreign key. Tag links use a template and tag key pair, with a reverse tag index. Tasks created from a template select the destination List’s default status.       |
| `project_task_activity`                                                             | Integer key, task foreign key, event name, optional detail, and a UTC timestamp. The task and event ID index supports the most recent 100 entries shown in the task panel.                                                                                                                                      |

Timers persist in the database and stop when their task completes or becomes unavailable through archiving. Activity is recorded in the same transaction as the task changes. Status reclassification updates completion timestamps and recurring tasks consistently with task status edits. Backup restoration copies the new records in dependency order and validates foreign keys in the same transaction. The schema uses the existing integer key, snake_case, and project prefix conventions.

## Launchpad integrations

[Migration 0007](../migrations/0007_all_in_one_integration.sql) extends the existing SQLite workspace. A project can be a Space, Folder, or List. A project can link to one company, and a task can link to multiple contacts. CRM archives preserve established links. New links require active records.

```mermaid
erDiagram
    CRM_COMPANIES o|--o{ CRM_CONTACTS : employs
    CRM_COMPANIES ||--o{ CRM_PROJECT_COMPANIES : linked_to
    PROJECT_ITEMS ||--o| CRM_PROJECT_COMPANIES : links
    CRM_CONTACTS ||--o{ CRM_TASK_CONTACTS : participates
    PROJECT_TASKS ||--o{ CRM_TASK_CONTACTS : links
    PROJECT_TASKS ||--o{ PROJECT_TASK_ATTACHMENTS : includes
    PROJECT_TASKS ||--o| PROJECT_TASK_REMINDERS : schedules
    PROJECT_TASKS o|--o{ PROJECT_NOTIFICATIONS : generates
    PROJECT_ITEMS ||--o{ PROJECT_AUTOMATION_RULES : configures
    PROJECT_STATUSES o|--o{ PROJECT_AUTOMATION_RULES : triggers
```

| Table                                        | Columns and constraints                                                                                                                                                                                                                                                                      |
| -------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crm_companies`, `crm_contacts`              | Integer keys, required names, and nullable archive timestamps. Company names and nonempty contact email addresses are case-insensitively unique. Companies optionally store a website. Contacts optionally store an email, phone, and a company key with delete set null.                    |
| `crm_project_companies`, `crm_task_contacts` | A project link has an item key and a company key. Contact links use a task and contact key pair. Both link tables cascade when referenced records are deleted. Reverse indexes support CRM backlinks.                                                                                        |
| `project_task_attachments`                   | Integer key, task key with delete cascade, original filename, creation timestamp, and a BLOB limited to 25 MiB. The task and attachment ID index supports metadata listing. SQLite backups include file contents.                                                                            |
| `project_task_reminders`                     | Task key with delete cascade, a 0–30 day offset before the due date, and a 0–1439 minute in the selected local day.                                                                                                                                                                          |
| `project_notifications`                      | Integer key, optional task key with delete set null, kind, title, message, optional reminder key, creation and read timestamps, and a desktop dispatch state. The task and reminder key are unique for a given scheduled alert. Partial indexes support unread counts and the desktop queue. |
| `project_automation_rules`                   | Integer key, List key, List-unique name, enabled flag, trigger, optional status key constrained to the same List, and validated action and value. Trigger and status indexes support task updates and workflow edits.                                                                        |

The active task view uses the existing project archive hierarchy. Reminder times use the saved timezone or the system timezone. The app checks every 30 seconds while running and catches up on the next launch. The first valid local minute is used when clocks jump forward, and the earlier instant is used when clocks repeat. Archived and completed tasks are excluded. Repeating tasks inherit the reminder setting and contact links.

The Inbox retains every generated alert. The desktop option in app settings defaults to off. When enabled, alerts are dispatched using the [Tauri notification plugin](https://docs.rs/tauri-plugin-notification/latest/tauri_plugin_notification/). The persisted dispatch state records submission or a reported error. The operating system controls whether and when banners appear.

List automation evaluates matching rules in creation order inside the originating task transaction. The available actions update priority, add a tag, or create an Inbox message. Actions never change statuses, so they cannot trigger chains of rules. A status referenced by an automation must be removed from that rule before deleting the status.

Integrations imports and exports contact CSVs, and exports dated tasks as all-day events in [iCalendar format](https://www.rfc-editor.org/rfc/rfc5545). CSV import matches existing email addresses, or name and company when email is absent, and validates the whole file before committing. Export escapes spreadsheet formula prefixes. Calendar exports are point-in-time files. File import and export use [native dialogs](https://docs.rs/tauri-plugin-dialog/latest/tauri_plugin_dialog/struct.FileDialogBuilder.html) and a user-selected destination. As an attachment is part of the database, large or numerous files increase database and backup size.

## Space appearance

[Migration 0009](../migrations/0009_space_appearance.sql) adds two nullable `TEXT` columns to `project_items`. `space_icon` and `space_color` store preset names only for spaces. The existing primary key identifies each space, so no new index is needed. Names, icon choices and colors are written together in the organization transaction.

A null value selects the original six-item rotation for that setting, based on the space ID. Existing spaces and older compatible backups keep their original appearance. Color names resolve to light and dark theme variants. When adding presets, update the SQLite checks in a new migration, the Rust enums and the frontend picker together. Keep the automatic rotations unchanged.
