-- F4: tareas con vencimiento e índice de búsqueda de texto completo.
--
-- `search_index` es una tabla FTS5 normal (no external content): guarda el
-- texto y las columnas necesarias para filtrar. Los disparadores mantienen el
-- índice sincronizado con `events` y `tasks`, incluidas las bajas lógicas.

CREATE TABLE IF NOT EXISTS tasks (
    id           TEXT PRIMARY KEY NOT NULL,
    user_id      TEXT NOT NULL REFERENCES users(id),
    calendar_id  TEXT NOT NULL REFERENCES calendars(id),
    title        TEXT NOT NULL,
    description  TEXT NOT NULL DEFAULT '',
    status       TEXT NOT NULL DEFAULT 'pending'
                 CHECK (status IN ('pending', 'completed', 'cancelled')),
    priority     INTEGER NOT NULL DEFAULT 0 CHECK (priority BETWEEN 0 AND 3),
    due_local    TEXT,
    completed_at TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    revision     INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    deleted_at   TEXT,
    origin       TEXT NOT NULL DEFAULT 'local'
);

CREATE INDEX IF NOT EXISTS idx_tasks_user_due
    ON tasks(user_id, due_local) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_tasks_calendar
    ON tasks(calendar_id) WHERE deleted_at IS NULL;

CREATE VIRTUAL TABLE IF NOT EXISTS search_index USING fts5(
    kind UNINDEXED,
    entity_id UNINDEXED,
    calendar_id UNINDEXED,
    title,
    body,
    tokenize = 'unicode61 remove_diacritics 2'
);

-- Eventos: alta, edición y borrado (físico o lógico).
CREATE TRIGGER IF NOT EXISTS search_events_ai
AFTER INSERT ON events
WHEN new.deleted_at IS NULL
BEGIN
    INSERT INTO search_index (kind, entity_id, calendar_id, title, body)
    VALUES ('event', new.id, new.calendar_id, new.title,
            new.description || ' ' || new.location);
END;

CREATE TRIGGER IF NOT EXISTS search_events_au
AFTER UPDATE OF title, description, location, calendar_id, deleted_at ON events
BEGIN
    DELETE FROM search_index WHERE kind = 'event' AND entity_id = old.id;
    INSERT INTO search_index (kind, entity_id, calendar_id, title, body)
    SELECT 'event', new.id, new.calendar_id, new.title,
           new.description || ' ' || new.location
    WHERE new.deleted_at IS NULL;
END;

CREATE TRIGGER IF NOT EXISTS search_events_ad
AFTER DELETE ON events
BEGIN
    DELETE FROM search_index WHERE kind = 'event' AND entity_id = old.id;
END;

-- Tareas: alta, edición y borrado (físico o lógico).
CREATE TRIGGER IF NOT EXISTS search_tasks_ai
AFTER INSERT ON tasks
WHEN new.deleted_at IS NULL
BEGIN
    INSERT INTO search_index (kind, entity_id, calendar_id, title, body)
    VALUES ('task', new.id, new.calendar_id, new.title, new.description);
END;

CREATE TRIGGER IF NOT EXISTS search_tasks_au
AFTER UPDATE OF title, description, calendar_id, deleted_at ON tasks
BEGIN
    DELETE FROM search_index WHERE kind = 'task' AND entity_id = old.id;
    INSERT INTO search_index (kind, entity_id, calendar_id, title, body)
    SELECT 'task', new.id, new.calendar_id, new.title, new.description
    WHERE new.deleted_at IS NULL;
END;

CREATE TRIGGER IF NOT EXISTS search_tasks_ad
AFTER DELETE ON tasks
BEGIN
    DELETE FROM search_index WHERE kind = 'task' AND entity_id = old.id;
END;

-- Rellena el índice con los eventos que ya existían antes de F4.
INSERT INTO search_index (kind, entity_id, calendar_id, title, body)
SELECT 'event', id, calendar_id, title, description || ' ' || location
FROM events
WHERE deleted_at IS NULL;

INSERT INTO app_meta (key, value)
VALUES ('schema_version', '5')
ON CONFLICT (key) DO UPDATE SET value = excluded.value;
