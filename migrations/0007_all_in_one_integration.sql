CREATE TABLE crm_companies (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(name) BETWEEN 1 AND 120),
    website TEXT CHECK (website IS NULL OR length(website) BETWEEN 1 AND 500),
    archived_at TEXT
);
CREATE TABLE crm_contacts (
    id INTEGER PRIMARY KEY,
    company_id INTEGER REFERENCES crm_companies (id) ON DELETE SET NULL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    email TEXT COLLATE NOCASE UNIQUE CHECK (email IS NULL OR length(email) BETWEEN 1 AND 254),
    phone TEXT CHECK (phone IS NULL OR length(phone) BETWEEN 1 AND 60),
    archived_at TEXT
);
CREATE INDEX crm_contacts_by_company ON crm_contacts (company_id, name, id);

CREATE TABLE crm_task_contacts (
    task_id INTEGER NOT NULL REFERENCES project_tasks (id) ON DELETE CASCADE,
    contact_id INTEGER NOT NULL REFERENCES crm_contacts (id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, contact_id)
);
CREATE INDEX crm_task_contacts_by_contact ON crm_task_contacts (contact_id, task_id);
CREATE TABLE crm_project_companies (
    item_id INTEGER PRIMARY KEY REFERENCES project_items (id) ON DELETE CASCADE,
    company_id INTEGER NOT NULL REFERENCES crm_companies (id) ON DELETE CASCADE
);
CREATE INDEX crm_project_companies_by_company ON crm_project_companies (company_id, item_id);

CREATE VIEW active_project_tasks AS
SELECT task.*
FROM project_tasks AS task
JOIN active_project_items AS list ON list.id = task.list_id
LEFT JOIN project_tasks AS parent ON parent.id = task.parent_task_id
WHERE task.archived_at IS NULL AND parent.archived_at IS NULL;

CREATE TABLE project_task_attachments (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES project_tasks (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 255),
    contents BLOB NOT NULL CHECK (typeof(contents) = 'blob' AND length(contents) <= 26214400),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX project_attachments_by_task ON project_task_attachments (task_id, id DESC);

CREATE TABLE project_task_reminders (
    task_id INTEGER PRIMARY KEY REFERENCES project_tasks (id) ON DELETE CASCADE,
    days_before INTEGER NOT NULL CHECK (days_before BETWEEN 0 AND 30),
    local_minute INTEGER NOT NULL CHECK (local_minute BETWEEN 0 AND 1439)
);
ALTER TABLE app_settings ADD COLUMN desktop_notifications INTEGER NOT NULL DEFAULT 0
    CHECK (desktop_notifications IN (0, 1));

CREATE TABLE project_notifications (
    id INTEGER PRIMARY KEY,
    task_id INTEGER REFERENCES project_tasks (id) ON DELETE SET NULL,
    kind TEXT NOT NULL CHECK (kind IN ('reminder', 'automation')),
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    message TEXT NOT NULL CHECK (length(message) BETWEEN 1 AND 300),
    reminder_key TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    read_at TEXT,
    desktop_state TEXT NOT NULL DEFAULT 'inbox' CHECK (desktop_state IN ('inbox', 'pending', 'attempted', 'sent', 'failed')),
    UNIQUE (task_id, reminder_key),
    CHECK ((kind = 'reminder') = (reminder_key IS NOT NULL))
);
CREATE INDEX project_notifications_unread ON project_notifications (id DESC) WHERE read_at IS NULL;
CREATE INDEX project_notifications_desktop_queue ON project_notifications (id) WHERE desktop_state = 'pending';

CREATE TABLE project_automation_rules (
    id INTEGER PRIMARY KEY,
    list_id INTEGER NOT NULL,
    list_kind TEXT GENERATED ALWAYS AS ('list') STORED,
    name TEXT NOT NULL COLLATE NOCASE CHECK (length(name) BETWEEN 1 AND 80),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    trigger TEXT NOT NULL CHECK (trigger IN ('created', 'status_entered')),
    status_id INTEGER,
    action TEXT NOT NULL CHECK (action IN ('priority', 'tag', 'inbox')),
    action_value TEXT NOT NULL CHECK (
        (action = 'priority' AND action_value IN ('none', 'low', 'normal', 'high', 'urgent')) OR
        (action = 'tag' AND length(action_value) BETWEEN 1 AND 40) OR
        (action = 'inbox' AND length(action_value) BETWEEN 1 AND 300)
    ),
    UNIQUE (list_id, name),
    FOREIGN KEY (list_id, list_kind) REFERENCES project_items (id, kind),
    FOREIGN KEY (list_id, status_id) REFERENCES project_statuses (list_id, id),
    CHECK ((trigger = 'status_entered') = (status_id IS NOT NULL))
);
CREATE INDEX project_automation_by_trigger ON project_automation_rules (list_id, trigger, status_id, enabled, id);
CREATE INDEX project_automation_by_status ON project_automation_rules (list_id, status_id);
