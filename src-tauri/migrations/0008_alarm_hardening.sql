-- F6: reintentos acotados e índice de eventos para alarmas.

ALTER TABLE alarm_jobs
    ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_alarm_jobs_event
    ON alarm_jobs(event_id);

INSERT INTO app_meta (key, value)
VALUES ('schema_version', '8')
ON CONFLICT (key) DO UPDATE SET value = excluded.value;
