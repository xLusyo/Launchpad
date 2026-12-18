CREATE TABLE project_items (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('space', 'folder', 'list')),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    parent_id INTEGER,
    parent_kind TEXT,
    position INTEGER NOT NULL CHECK (position >= 0),
    archived_at TEXT,
    UNIQUE (id, kind),
    FOREIGN KEY (parent_id, parent_kind) REFERENCES project_items (id, kind),
    CHECK (
        (kind = 'space' AND parent_id IS NULL AND parent_kind IS NULL)
        OR (
            parent_id IS NOT NULL AND parent_kind IS NOT NULL
            AND (
                (kind = 'folder' AND parent_kind = 'space')
                OR (kind = 'list' AND parent_kind IN ('space', 'folder'))
            )
        )
    )
);
CREATE INDEX project_items_siblings ON project_items (parent_id, position, id);

CREATE VIEW active_project_items AS
WITH RECURSIVE active(id) AS (
    SELECT id FROM project_items WHERE parent_id IS NULL AND archived_at IS NULL
    UNION ALL
    SELECT child.id
    FROM project_items AS child JOIN active ON child.parent_id = active.id
    WHERE child.archived_at IS NULL
)
SELECT project_items.* FROM project_items JOIN active USING (id);

CREATE TABLE project_statuses (
    id INTEGER PRIMARY KEY,
    list_id INTEGER NOT NULL,
    list_kind TEXT GENERATED ALWAYS AS ('list') STORED,
    name TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('open', 'active', 'done', 'closed')),
    position INTEGER NOT NULL CHECK (position >= 0),
    UNIQUE (list_id, name),
    UNIQUE (list_id, position),
    FOREIGN KEY (list_id, list_kind) REFERENCES project_items (id, kind)
);
