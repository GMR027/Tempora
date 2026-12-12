-- F6: recordatorios múltiples y trabajos de alarma.

CREATE TABLE IF NOT EXISTS reminders (
    id             TEXT PRIMARY KEY NOT NULL,
    user_id        TEXT NOT NULL REFERENCES users(id),
    event_id       TEXT NOT NULL REFERENCES events(id),
    minutes_before INTEGER NOT NULL CHECK (minutes_before BETWEEN 0 AND 40320),
    created_at     TEXT NOT NULL,
    updated_at     TEXT NOT NULL,
    revision       INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    deleted_at     TEXT,
    origin         TEXT NOT NULL DEFAULT 'local'
);

CREATE INDEX IF NOT EXISTS idx_reminders_event
    ON reminders(event_id) WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS alarm_jobs (
    id               TEXT PRIMARY KEY NOT NULL,
    user_id          TEXT NOT NULL REFERENCES users(id),
    reminder_id      TEXT NOT NULL REFERENCES reminders(id),
    event_id         TEXT NOT NULL REFERENCES events(id),
    occurrence_local TEXT NOT NULL,
    trigger_utc      TEXT NOT NULL,
    state            TEXT NOT NULL DEFAULT 'scheduled'
                     CHECK (state IN ('scheduled', 'fired', 'snoozed', 'dismissed', 'cancelled')),
    fired_at         TEXT,
    created_at       TEXT NOT NULL,
    updated_at       TEXT NOT NULL,
    revision         INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    origin           TEXT NOT NULL DEFAULT 'local',
    UNIQUE (reminder_id, occurrence_local)
);

CREATE INDEX IF NOT EXISTS idx_alarm_jobs_due
    ON alarm_jobs(trigger_utc)
    WHERE state IN ('scheduled', 'snoozed');

INSERT INTO app_meta (key, value)
VALUES ('schema_version', '7')
ON CONFLICT (key) DO UPDATE SET value = excluded.value;
