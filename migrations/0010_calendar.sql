CREATE TABLE calendar_account (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    google_sub TEXT NOT NULL UNIQUE CHECK (length(google_sub) BETWEEN 1 AND 255),
    email TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('connected','paused','reauth','restoring'))
);
CREATE TABLE calendar_sources (
    id INTEGER PRIMARY KEY,
    account_id INTEGER NOT NULL DEFAULT 1 REFERENCES calendar_account(id),
    google_calendar_id TEXT NOT NULL CHECK (length(google_calendar_id)>0),
    name TEXT NOT NULL,
    time_zone TEXT,
    access_role TEXT NOT NULL,
    selected INTEGER NOT NULL DEFAULT 0 CHECK (selected IN (0,1)),
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0,1) AND is_default<=selected),
    sync_token TEXT,
    last_sync_at TEXT,
    UNIQUE(account_id,google_calendar_id)
);
CREATE UNIQUE INDEX calendar_default_source ON calendar_sources(is_default) WHERE is_default=1;

CREATE TABLE calendar_list_settings (
    list_id INTEGER PRIMARY KEY,
    list_kind TEXT GENERATED ALWAYS AS ('list') STORED,
    sync_deadlines INTEGER NOT NULL DEFAULT 0 CHECK (sync_deadlines IN (0,1)),
    source_id INTEGER REFERENCES calendar_sources(id),
    FOREIGN KEY (list_id,list_kind) REFERENCES project_items(id,kind) ON DELETE CASCADE
);
CREATE TABLE calendar_task_settings (
    task_id INTEGER PRIMARY KEY REFERENCES project_tasks(id) ON DELETE CASCADE,
    sync_mode TEXT NOT NULL DEFAULT 'inherit' CHECK (sync_mode IN ('inherit','always','never')),
    deadline_unlinked INTEGER NOT NULL DEFAULT 0 CHECK (deadline_unlinked IN (0,1))
);

CREATE TABLE calendar_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id INTEGER NOT NULL REFERENCES calendar_sources(id),
    google_event_id TEXT NOT NULL CHECK (length(google_event_id)>0),
    etag TEXT,
    remote_json TEXT CHECK (remote_json IS NULL OR json_valid(remote_json)),
    revision INTEGER NOT NULL DEFAULT 0 CHECK (revision>=0),
    state TEXT NOT NULL CHECK (state IN ('draft','active','cancelled')),
    start_day TEXT, end_day TEXT, start_utc TEXT, end_utc TEXT, time_zone TEXT,
    series_google_id TEXT, original_start TEXT,
    is_series INTEGER NOT NULL DEFAULT 0 CHECK (is_series IN (0,1)),
    UNIQUE(source_id,google_event_id),
    CHECK ((series_google_id IS NULL) = (original_start IS NULL)),
    CHECK (state <> 'active' OR (
        (start_day IS NOT NULL AND end_day IS NOT NULL AND end_day>start_day
         AND start_utc IS NULL AND end_utc IS NULL)
        OR (start_utc IS NOT NULL AND end_utc IS NOT NULL AND end_utc>start_utc
         AND start_day IS NULL AND end_day IS NULL)
    ))
);
CREATE INDEX calendar_timed_range ON calendar_events(source_id,start_utc) WHERE start_utc IS NOT NULL;
CREATE INDEX calendar_day_range ON calendar_events(source_id,start_day) WHERE start_day IS NOT NULL;
CREATE INDEX calendar_instances ON calendar_events(source_id,series_google_id,original_start);

CREATE TABLE calendar_task_links (
    event_id INTEGER PRIMARY KEY REFERENCES calendar_events(id),
    task_id INTEGER NOT NULL REFERENCES project_tasks(id),
    kind TEXT NOT NULL CHECK (kind IN ('deadline','session'))
);
CREATE UNIQUE INDEX calendar_one_deadline ON calendar_task_links(task_id) WHERE kind='deadline';
CREATE INDEX calendar_links_by_task ON calendar_task_links(task_id,kind);

CREATE TABLE calendar_changes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    operation_key TEXT NOT NULL UNIQUE,
    event_id INTEGER NOT NULL UNIQUE REFERENCES calendar_events(id),
    action TEXT NOT NULL CHECK(action IN ('create','update','delete','respond')),
    scope TEXT NOT NULL DEFAULT 'event' CHECK(scope IN ('event','occurrence','following','series')),
    occurrence_key TEXT,
    payload_json TEXT NOT NULL CHECK(json_valid(payload_json)),
    base_json TEXT CHECK(base_json IS NULL OR json_valid(base_json)),
    base_etag TEXT,
    state TEXT NOT NULL CHECK(state IN ('queued','review','sending','conflict','blocked','uncertain')),
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision>=0),
    review_required INTEGER NOT NULL CHECK(review_required IN (0,1)),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK(attempts>=0),
    retry_at TEXT, last_error TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK(scope NOT IN ('occurrence','following') OR occurrence_key IS NOT NULL)
);
CREATE INDEX calendar_ready ON calendar_changes(state,retry_at,id);

CREATE VIEW calendar_schedule AS
SELECT e.*, c.id AS change_id, c.state AS pending, c.action, c.last_error,
       COALESCE(c.payload_json,e.remote_json) AS body, l.task_id,l.kind
FROM calendar_events e LEFT JOIN calendar_changes c ON c.event_id=e.id
LEFT JOIN calendar_task_links l ON l.event_id=e.id;
