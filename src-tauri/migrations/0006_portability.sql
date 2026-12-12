-- F5: portabilidad iCalendar (UID) y preparación de backups.
--
-- `uid` guarda el UID del archivo .ics para deduplicar importaciones. Los
-- registros locales pueden dejarlo NULL.

ALTER TABLE events ADD COLUMN uid TEXT;
ALTER TABLE tasks ADD COLUMN uid TEXT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_events_uid
    ON events(user_id, uid)
    WHERE uid IS NOT NULL AND deleted_at IS NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_tasks_uid
    ON tasks(user_id, uid)
    WHERE uid IS NOT NULL AND deleted_at IS NULL;

INSERT INTO app_meta (key, value)
VALUES ('schema_version', '6')
ON CONFLICT (key) DO UPDATE SET value = excluded.value;
