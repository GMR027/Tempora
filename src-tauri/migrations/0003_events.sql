-- F2: eventos con rango UTC, hora local, todo el día y borrado lógico.

CREATE TABLE IF NOT EXISTS events (
    id          TEXT PRIMARY KEY NOT NULL,
    user_id     TEXT NOT NULL REFERENCES users(id),
    calendar_id TEXT NOT NULL REFERENCES calendars(id),
    title       TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    location    TEXT NOT NULL DEFAULT '',
    url         TEXT NOT NULL DEFAULT '',
    start_utc   TEXT NOT NULL,
    end_utc     TEXT NOT NULL,
    start_local TEXT NOT NULL,
    end_local   TEXT NOT NULL,
    timezone    TEXT NOT NULL,
    all_day     INTEGER NOT NULL DEFAULT 0 CHECK (all_day IN (0, 1)),
    status      TEXT NOT NULL DEFAULT 'confirmed',
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    revision    INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    deleted_at  TEXT,
    origin      TEXT NOT NULL DEFAULT 'local'
);

CREATE INDEX IF NOT EXISTS idx_events_user_range
    ON events(user_id, start_utc, end_utc) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_events_calendar
    ON events(calendar_id) WHERE deleted_at IS NULL;

INSERT INTO app_meta (key, value)
VALUES ('schema_version', '3')
ON CONFLICT (key) DO UPDATE SET value = excluded.value;
