-- F3: reglas de recurrencia, fechas excluidas y excepciones por instancia.

ALTER TABLE events ADD COLUMN rrule TEXT;

CREATE TABLE IF NOT EXISTS event_exdates (
    event_id         TEXT NOT NULL REFERENCES events(id),
    user_id          TEXT NOT NULL REFERENCES users(id),
    occurrence_local TEXT NOT NULL,
    created_at       TEXT NOT NULL,
    PRIMARY KEY (event_id, occurrence_local)
);

CREATE TABLE IF NOT EXISTS event_overrides (
    id               TEXT PRIMARY KEY NOT NULL,
    event_id         TEXT NOT NULL REFERENCES events(id),
    user_id          TEXT NOT NULL REFERENCES users(id),
    calendar_id      TEXT NOT NULL REFERENCES calendars(id),
    occurrence_local TEXT NOT NULL,
    title            TEXT NOT NULL,
    description      TEXT NOT NULL DEFAULT '',
    location         TEXT NOT NULL DEFAULT '',
    url              TEXT NOT NULL DEFAULT '',
    start_utc        TEXT NOT NULL,
    end_utc          TEXT NOT NULL,
    start_local      TEXT NOT NULL,
    end_local        TEXT NOT NULL,
    timezone         TEXT NOT NULL,
    all_day          INTEGER NOT NULL DEFAULT 0 CHECK (all_day IN (0, 1)),
    status           TEXT NOT NULL DEFAULT 'confirmed',
    created_at       TEXT NOT NULL,
    updated_at       TEXT NOT NULL,
    revision         INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    deleted_at       TEXT,
    origin           TEXT NOT NULL DEFAULT 'local',
    UNIQUE (event_id, occurrence_local)
);

CREATE INDEX IF NOT EXISTS idx_exdates_event
    ON event_exdates(event_id);
CREATE INDEX IF NOT EXISTS idx_overrides_event
    ON event_overrides(event_id) WHERE deleted_at IS NULL;

INSERT INTO app_meta (key, value)
VALUES ('schema_version', '4')
ON CONFLICT (key) DO UPDATE SET value = excluded.value;
