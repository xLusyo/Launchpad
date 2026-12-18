ALTER TABLE project_tasks ADD COLUMN estimate_minutes INTEGER
    CHECK (estimate_minutes IS NULL OR estimate_minutes BETWEEN 1 AND 525600);
ALTER TABLE project_tasks ADD COLUMN recurrence TEXT
    CHECK (recurrence IS NULL OR (recurrence IN ('daily', 'weekly', 'monthly')
        AND parent_task_id IS NULL AND due_date IS NOT NULL));
ALTER TABLE project_tasks ADD COLUMN recurrence_anchor_day INTEGER
    CHECK ((recurrence IS 'monthly') = (recurrence_anchor_day IS NOT NULL)
        AND (recurrence_anchor_day IS NULL OR recurrence_anchor_day BETWEEN 1 AND 31));
ALTER TABLE project_tasks ADD COLUMN recurrence_source_id INTEGER
    REFERENCES project_tasks (id) ON DELETE SET NULL
    CHECK (recurrence_source_id IS NULL OR recurrence_source_id != id);
CREATE UNIQUE INDEX project_tasks_recurrence_source
    ON project_tasks (recurrence_source_id) WHERE recurrence_source_id IS NOT NULL;

CREATE TABLE project_time_entries (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES project_tasks (id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL CHECK (started_at >= 0),
    ended_at INTEGER CHECK (ended_at IS NULL OR ended_at >= started_at),
    is_manual INTEGER NOT NULL DEFAULT 0 CHECK (is_manual IN (0, 1)),
    CHECK (is_manual = 0 OR ended_at IS NOT NULL)
);
CREATE UNIQUE INDEX project_time_entries_one_running
    ON project_time_entries ((1)) WHERE ended_at IS NULL;
CREATE INDEX project_time_entries_by_task ON project_time_entries (task_id, started_at DESC, id DESC);

CREATE TABLE project_task_dependencies (
    task_id INTEGER NOT NULL REFERENCES project_tasks (id) ON DELETE CASCADE,
    prerequisite_id INTEGER NOT NULL REFERENCES project_tasks (id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, prerequisite_id),
    CHECK (task_id != prerequisite_id)
);
CREATE INDEX project_dependencies_by_prerequisite ON project_task_dependencies (prerequisite_id, task_id);
CREATE TRIGGER project_dependencies_no_cycle
BEFORE INSERT ON project_task_dependencies
WHEN EXISTS (
    WITH RECURSIVE prerequisites(id) AS (
        SELECT NEW.prerequisite_id
        UNION
        SELECT edge.prerequisite_id FROM project_task_dependencies AS edge
        JOIN prerequisites ON prerequisites.id = edge.task_id
    )
    SELECT 1 FROM prerequisites WHERE id = NEW.task_id
)
BEGIN
    SELECT RAISE(ABORT, 'Task dependency would create a cycle');
END;

CREATE TABLE project_custom_fields (
    id INTEGER PRIMARY KEY,
    list_id INTEGER NOT NULL,
    list_kind TEXT GENERATED ALWAYS AS ('list') STORED,
    name TEXT NOT NULL COLLATE NOCASE CHECK (length(name) BETWEEN 1 AND 60),
    kind TEXT NOT NULL CHECK (kind IN ('text', 'number', 'date', 'checkbox')),
    UNIQUE (list_id, id),
    UNIQUE (list_id, name),
    FOREIGN KEY (list_id, list_kind) REFERENCES project_items (id, kind)
);
CREATE TABLE project_custom_field_values (
    task_id INTEGER NOT NULL,
    field_id INTEGER NOT NULL,
    list_id INTEGER NOT NULL,
    value TEXT NOT NULL CHECK (length(value) BETWEEN 1 AND 1000),
    PRIMARY KEY (task_id, field_id),
    FOREIGN KEY (list_id, task_id) REFERENCES project_tasks (list_id, id) ON DELETE CASCADE,
    FOREIGN KEY (list_id, field_id) REFERENCES project_custom_fields (list_id, id) ON DELETE CASCADE
);
CREATE INDEX project_custom_values_by_field ON project_custom_field_values (list_id, field_id);

CREATE TABLE project_task_templates (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(name) BETWEEN 1 AND 80),
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    description TEXT NOT NULL CHECK (length(description) <= 20000),
    priority TEXT NOT NULL CHECK (priority IN ('none', 'low', 'normal', 'high', 'urgent')),
    estimate_minutes INTEGER CHECK (estimate_minutes IS NULL OR estimate_minutes BETWEEN 1 AND 525600)
);
CREATE TABLE project_template_checklist (
    id INTEGER PRIMARY KEY,
    template_id INTEGER NOT NULL REFERENCES project_task_templates (id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200)
);
CREATE INDEX project_template_checklist_by_template ON project_template_checklist (template_id, id);
CREATE TABLE project_template_tags (
    template_id INTEGER NOT NULL REFERENCES project_task_templates (id) ON DELETE CASCADE,
    tag_id INTEGER NOT NULL REFERENCES project_tags (id) ON DELETE CASCADE,
    PRIMARY KEY (template_id, tag_id)
);
CREATE INDEX project_template_tags_by_tag ON project_template_tags (tag_id, template_id);

CREATE TABLE project_task_activity (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES project_tasks (id) ON DELETE CASCADE,
    event TEXT NOT NULL CHECK (length(event) BETWEEN 1 AND 80),
    detail TEXT,
    occurred_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX project_task_activity_recent ON project_task_activity (task_id, id DESC);
