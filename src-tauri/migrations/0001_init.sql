-- Migración inicial de F0: metadatos del esquema.
-- Las tablas del dominio (users, calendars, events, ...) llegan en F1.

CREATE TABLE IF NOT EXISTS app_meta (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

INSERT INTO app_meta (key, value)
VALUES ('schema_version', '1')
ON CONFLICT (key) DO UPDATE SET value = excluded.value;
