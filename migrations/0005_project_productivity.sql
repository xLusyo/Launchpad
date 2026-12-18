CREATE TABLE project_favorites (
    item_id INTEGER PRIMARY KEY REFERENCES project_items (id) ON DELETE CASCADE
);

CREATE TABLE project_saved_views (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(name) BETWEEN 1 AND 80),
    search TEXT NOT NULL DEFAULT '' CHECK (length(search) <= 200),
    list_id INTEGER,
    list_kind TEXT GENERATED ALWAYS AS ('list') STORED,
    category TEXT CHECK (category IN ('open', 'active', 'done', 'closed')),
    priority TEXT CHECK (priority IN ('none', 'low', 'normal', 'high', 'urgent')),
    tag_id INTEGER REFERENCES project_tags (id) ON DELETE SET NULL,
    deadline TEXT CHECK (deadline IN ('today', 'overdue', 'upcoming', 'unscheduled')),
    sort TEXT NOT NULL DEFAULT 'due' CHECK (sort IN ('due', 'priority', 'title', 'updated')),
    FOREIGN KEY (list_id, list_kind) REFERENCES project_items (id, kind)
);
CREATE INDEX project_saved_views_by_list ON project_saved_views (list_id);
CREATE INDEX project_saved_views_by_tag ON project_saved_views (tag_id);
