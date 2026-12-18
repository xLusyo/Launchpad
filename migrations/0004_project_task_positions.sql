ALTER TABLE project_tasks ADD COLUMN position INTEGER NOT NULL DEFAULT 0 CHECK (position >= 0);

UPDATE project_tasks SET position = id WHERE parent_task_id IS NULL;

DROP INDEX project_tasks_by_status;
CREATE INDEX project_tasks_by_status
    ON project_tasks (list_id, status_id, parent_task_id, archived_at, position, id);
