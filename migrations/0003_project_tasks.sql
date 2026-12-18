CREATE UNIQUE INDEX project_statuses_list_status ON project_statuses (list_id, id);

CREATE TABLE project_tasks (
    id INTEGER PRIMARY KEY,
    list_id INTEGER NOT NULL,
    parent_task_id INTEGER,
    status_id INTEGER NOT NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 20000),
    priority TEXT NOT NULL DEFAULT 'none'
        CHECK (priority IN ('none', 'low', 'normal', 'high', 'urgent')),
    start_date TEXT CHECK (
        start_date IS NULL OR (
            date(start_date, '+0 days') IS start_date AND start_date > '0000-12-31'
        )
    ),
    due_date TEXT CHECK (
        due_date IS NULL OR (
            date(due_date, '+0 days') IS due_date AND due_date > '0000-12-31'
        )
    ),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    completed_at TEXT,
    archived_at TEXT,
    UNIQUE (list_id, id),
    FOREIGN KEY (list_id, status_id) REFERENCES project_statuses (list_id, id),
    FOREIGN KEY (list_id, parent_task_id) REFERENCES project_tasks (list_id, id),
    CHECK (parent_task_id IS NULL OR parent_task_id != id),
    CHECK (start_date IS NULL OR due_date IS NULL OR start_date <= due_date)
);
CREATE INDEX project_tasks_by_status ON project_tasks (list_id, status_id, id);
CREATE INDEX project_tasks_by_parent ON project_tasks (list_id, parent_task_id, id);

CREATE TABLE project_checklist_items (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES project_tasks (id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    is_checked INTEGER NOT NULL DEFAULT 0 CHECK (is_checked IN (0, 1))
);
CREATE INDEX project_checklist_items_by_task ON project_checklist_items (task_id, id);

CREATE TABLE project_tags (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 40),
    normalized_name TEXT NOT NULL UNIQUE
);

CREATE TABLE project_task_tags (
    task_id INTEGER NOT NULL REFERENCES project_tasks (id) ON DELETE CASCADE,
    tag_id INTEGER NOT NULL REFERENCES project_tags (id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, tag_id)
);
CREATE INDEX project_task_tags_by_tag ON project_task_tags (tag_id, task_id);
