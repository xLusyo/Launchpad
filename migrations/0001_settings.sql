CREATE TABLE app_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    timezone TEXT,
    date_format TEXT NOT NULL DEFAULT 'medium' CHECK (date_format IN ('short','medium','long')),
    time_format TEXT NOT NULL DEFAULT '24h' CHECK (time_format IN ('12h','24h')),
    first_day_of_week INTEGER NOT NULL DEFAULT 1 CHECK (first_day_of_week IN (0,1)),
    theme TEXT NOT NULL DEFAULT 'system' CHECK (theme IN ('light','dark','system')),
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
INSERT INTO app_settings (id) VALUES (1);
