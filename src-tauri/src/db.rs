//! Apertura de la base SQLite y ejecución de migraciones versionadas.
//!
//! Rust es el único dueño de la base de datos (ADR 0002). Las tablas del
//! dominio se crean y evolucionan con migraciones versionadas.

use std::path::Path;

use rusqlite::Connection;

/// Última versión de esquema que conoce esta build.
pub const SCHEMA_VERSION: i64 = 8;

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_init.sql")),
    (2, include_str!("../migrations/0002_calendars.sql")),
    (3, include_str!("../migrations/0003_events.sql")),
    (4, include_str!("../migrations/0004_recurrence.sql")),
    (5, include_str!("../migrations/0005_tasks_search.sql")),
    (6, include_str!("../migrations/0006_portability.sql")),
    (7, include_str!("../migrations/0007_reminders.sql")),
    (8, include_str!("../migrations/0008_alarm_hardening.sql")),
];

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("error de SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("error de E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("la base de datos es más nueva (versión {found}) que esta build (versión {supported})")]
    DatabaseNewer { found: i64, supported: i64 },
    #[error("falló la migración {version}: {source}")]
    Migration {
        version: i64,
        #[source]
        source: rusqlite::Error,
    },
}

/// Aplica las migraciones pendientes sobre una conexión.
///
/// - Cada migración se ejecuta dentro de una transacción.
/// - `PRAGMA user_version` se actualiza en la misma transacción.
/// - Si la base ya es más nueva que esta build, se aborta sin tocarla.
fn apply_migrations(conn: &mut Connection, migrations: &[(i64, &str)]) -> Result<(), DbError> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let latest = migrations.last().map(|(version, _)| *version).unwrap_or(0);

    if current > latest {
        return Err(DbError::DatabaseNewer {
            found: current,
            supported: latest,
        });
    }

    for (version, sql) in migrations {
        if *version <= current {
            continue;
        }

        let tx = conn.transaction()?;
        tx.execute_batch(sql).map_err(|source| DbError::Migration {
            version: *version,
            source,
        })?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }

    Ok(())
}

/// Aplica las migraciones pendientes con la lista de producción.
pub fn migrate(conn: &mut Connection) -> Result<(), DbError> {
    apply_migrations(conn, MIGRATIONS)
}

/// Abre (o crea) la base de datos en `path` y aplica las migraciones.
///
/// Los pragmas de SQLite son por conexión: por eso `AppState` conserva esta
/// conexión en lugar de reabrirla en cada comando.
pub fn open(path: &Path) -> Result<Connection, DbError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
        restrict_dir_permissions(dir)?;
    }

    let mut conn = Connection::open(path)?;

    // Comprobar la versión antes de cualquier pragma de escritura: una build
    // antigua debe rechazar una base futura sin modificarla.
    let current: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if current > SCHEMA_VERSION {
        return Err(DbError::DatabaseNewer {
            found: current,
            supported: SCHEMA_VERSION,
        });
    }

    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "busy_timeout", 5_000)?;
    migrate(&mut conn)?;
    restrict_file_permissions(path)?;

    debug_assert_eq!(
        MIGRATIONS.last().map(|(v, _)| *v).unwrap_or(0),
        SCHEMA_VERSION,
        "SCHEMA_VERSION debe coincidir con la última migración"
    );

    Ok(conn)
}

#[cfg(unix)]
fn restrict_dir_permissions(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn restrict_dir_permissions(_dir: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn restrict_file_permissions(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict_file_permissions(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Connection {
        Connection::open_in_memory().expect("abrir SQLite en memoria")
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir()
            .join(format!("tempora-test-{}-{name}", std::process::id()))
            .join("tempora.db")
    }

    #[test]
    fn migracion_crea_metadatos_y_version() {
        let mut conn = memory();
        apply_migrations(&mut conn, MIGRATIONS).expect("migrar");

        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("leer user_version");
        assert_eq!(version, SCHEMA_VERSION);

        let value: String = conn
            .query_row(
                "SELECT value FROM app_meta WHERE key = 'schema_version'",
                [],
                |row| row.get(0),
            )
            .expect("leer schema_version");
        assert_eq!(value, SCHEMA_VERSION.to_string());
        assert_eq!(value, "8");
    }

    #[test]
    fn migracion_crea_tablas_de_dominio() {
        let mut conn = memory();
        migrate(&mut conn).expect("migrar");

        for table in [
            "users",
            "accounts",
            "calendars",
            "events",
            "event_exdates",
            "event_overrides",
            "settings",
            "tasks",
            "search_index",
            "reminders",
            "alarm_jobs",
        ] {
            let existe: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |row| row.get(0),
                )
                .expect("consultar esquema");
            assert_eq!(existe, 1, "falta la tabla {table}");
        }
    }

    #[test]
    fn migracion_v1_a_v5_conserva_la_base() {
        let mut conn = memory();
        apply_migrations(&mut conn, &MIGRATIONS[..1]).expect("migrar a v1");

        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("versión v1");
        assert_eq!(version, 1);

        apply_migrations(&mut conn, MIGRATIONS).expect("migrar a la última");

        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("versión v2");
        assert_eq!(version, 8);
        for table in ["calendars", "events", "tasks"] {
            let exists: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |row| row.get(0),
                )
                .expect("tabla de dominio");
            assert_eq!(exists, 1, "falta {table}");
        }

        let range_index: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master
                 WHERE type = 'index' AND name = 'idx_events_user_range'",
                [],
                |row| row.get(0),
            )
            .expect("índice de rango");
        assert_eq!(range_index, 1);
    }

    #[test]
    fn migracion_v3_a_v4_conserva_eventos() {
        let mut conn = memory();
        apply_migrations(&mut conn, &MIGRATIONS[..3]).expect("migrar a v3");
        conn.execute(
            "INSERT INTO users (id, display_name, created_at, updated_at)
             VALUES ('u1', 'Local', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("usuario");
        conn.execute(
            "INSERT INTO calendars
                (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at)
             VALUES ('c1', 'u1', 'Personal', '#4f46e5', 1, 1, 0,
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("calendario");
        conn.execute(
            "INSERT INTO events
                (id, user_id, calendar_id, title, start_utc, end_utc, start_local, end_local,
                 timezone, all_day, status, created_at, updated_at)
             VALUES ('e1', 'u1', 'c1', 'Evento F2',
                     '2026-12-14T16:00:00Z', '2026-12-14T17:00:00Z',
                     '2026-12-14T10:00:00', '2026-12-14T11:00:00',
                     'America/Mexico_City', 0, 'confirmed',
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("evento");

        apply_migrations(&mut conn, MIGRATIONS).expect("migrar a v4");

        let events: i64 = conn
            .query_row("SELECT count(*) FROM events", [], |row| row.get(0))
            .expect("contar eventos");
        assert_eq!(events, 1);
        let rrule: Option<String> = conn
            .query_row("SELECT rrule FROM events WHERE id = 'e1'", [], |row| {
                row.get(0)
            })
            .expect("rrule");
        assert!(rrule.is_none());
    }

    #[test]
    fn migracion_v4_a_v5_indexa_eventos_existentes() {
        let mut conn = memory();
        apply_migrations(&mut conn, &MIGRATIONS[..4]).expect("migrar a v4");
        conn.execute(
            "INSERT INTO users (id, display_name, created_at, updated_at)
             VALUES ('u1', 'Local', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("usuario");
        conn.execute(
            "INSERT INTO calendars
                (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at)
             VALUES ('c1', 'u1', 'Personal', '#4f46e5', 1, 1, 0,
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("calendario");
        conn.execute(
            "INSERT INTO events
                (id, user_id, calendar_id, title, description, start_utc, end_utc,
                 start_local, end_local, timezone, all_day, status, created_at, updated_at)
             VALUES ('e1', 'u1', 'c1', 'Café existente', 'Sala de juntas',
                     '2026-12-14T16:00:00Z', '2026-12-14T17:00:00Z',
                     '2026-12-14T10:00:00', '2026-12-14T11:00:00',
                     'America/Mexico_City', 0, 'confirmed',
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("evento");

        apply_migrations(&mut conn, MIGRATIONS).expect("migrar a v5");

        let tasks: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'tasks'",
                [],
                |row| row.get(0),
            )
            .expect("tabla tasks");
        assert_eq!(tasks, 1);

        let matches: i64 = conn
            .query_row(
                "SELECT count(*) FROM search_index
                 WHERE search_index MATCH 'cafe' AND kind = 'event'",
                [],
                |row| row.get(0),
            )
            .expect("buscar evento indexado");
        assert_eq!(matches, 1);

        conn.execute(
            "UPDATE events SET deleted_at = '2026-01-02T00:00:00Z' WHERE id = 'e1'",
            [],
        )
        .expect("borrado lógico");
        let matches: i64 = conn
            .query_row(
                "SELECT count(*) FROM search_index
                 WHERE search_index MATCH 'cafe' AND kind = 'event'",
                [],
                |row| row.get(0),
            )
            .expect("buscar tras borrar");
        assert_eq!(matches, 0);
    }

    #[test]
    fn migracion_v5_a_v6_conserva_eventos_y_tareas() {
        let mut conn = memory();
        apply_migrations(&mut conn, &MIGRATIONS[..5]).expect("migrar a v5");
        conn.execute(
            "INSERT INTO users (id, display_name, created_at, updated_at)
             VALUES ('u1', 'Local', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("usuario");
        conn.execute(
            "INSERT INTO calendars
                (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at)
             VALUES ('c1', 'u1', 'Personal', '#4f46e5', 1, 1, 0,
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("calendario");
        conn.execute(
            "INSERT INTO events
                (id, user_id, calendar_id, title, start_utc, end_utc, start_local, end_local,
                 timezone, all_day, status, created_at, updated_at)
             VALUES ('e1', 'u1', 'c1', 'Evento F4',
                     '2026-12-14T16:00:00Z', '2026-12-14T17:00:00Z',
                     '2026-12-14T10:00:00', '2026-12-14T11:00:00',
                     'America/Mexico_City', 0, 'confirmed',
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("evento");
        conn.execute(
            "INSERT INTO tasks
                (id, user_id, calendar_id, title, description, status, priority,
                 due_local, created_at, updated_at)
             VALUES ('t1', 'u1', 'c1', 'Tarea F4', '', 'pending', 1, '2026-12-20',
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("tarea");

        apply_migrations(&mut conn, MIGRATIONS).expect("migrar a v6");

        let events: i64 = conn
            .query_row("SELECT count(*) FROM events", [], |row| row.get(0))
            .expect("eventos");
        let tasks: i64 = conn
            .query_row("SELECT count(*) FROM tasks", [], |row| row.get(0))
            .expect("tareas");
        assert_eq!(events, 1);
        assert_eq!(tasks, 1);
        let uid: Option<String> = conn
            .query_row("SELECT uid FROM events WHERE id = 'e1'", [], |row| {
                row.get(0)
            })
            .expect("uid evento");
        assert!(uid.is_none());
        for index in ["idx_events_uid", "idx_tasks_uid"] {
            let exists: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
                    [index],
                    |row| row.get(0),
                )
                .expect("índice uid");
            assert_eq!(exists, 1, "falta {index}");
        }
    }

    #[test]
    fn migracion_v6_a_v8_conserva_eventos_y_crea_alarmas() {
        let mut conn = memory();
        apply_migrations(&mut conn, &MIGRATIONS[..6]).expect("migrar a v6");
        conn.execute(
            "INSERT INTO users (id, display_name, created_at, updated_at)
             VALUES ('u1', 'Local', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("usuario");
        conn.execute(
            "INSERT INTO calendars
                (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at)
             VALUES ('c1', 'u1', 'Personal', '#4f46e5', 1, 1, 0,
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("calendario");
        conn.execute(
            "INSERT INTO events
                (id, user_id, calendar_id, title, start_utc, end_utc, start_local, end_local,
                 timezone, all_day, status, created_at, updated_at)
             VALUES ('e1', 'u1', 'c1', 'Evento F5',
                     '2026-12-14T16:00:00Z', '2026-12-14T17:00:00Z',
                     '2026-12-14T10:00:00', '2026-12-14T11:00:00',
                     'America/Mexico_City', 0, 'confirmed',
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("evento");

        apply_migrations(&mut conn, MIGRATIONS).expect("migrar a v7");

        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("versión");
        assert_eq!(version, 8);
        let title: String = conn
            .query_row("SELECT title FROM events WHERE id = 'e1'", [], |row| {
                row.get(0)
            })
            .expect("evento conservado");
        assert_eq!(title, "Evento F5");
        for table in ["reminders", "alarm_jobs"] {
            let exists: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |row| row.get(0),
                )
                .expect("tabla de alarmas");
            assert_eq!(exists, 1, "falta {table}");
        }
        let index: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master
                 WHERE type = 'index' AND name = 'idx_alarm_jobs_event'",
                [],
                |row| row.get(0),
            )
            .expect("índice de evento");
        assert_eq!(index, 1);
    }

    #[test]
    fn migracion_v2_a_v4_conserva_calendarios() {
        let mut conn = memory();
        apply_migrations(&mut conn, &MIGRATIONS[..2]).expect("migrar a v2");

        conn.execute(
            "INSERT INTO users (id, display_name, created_at, updated_at)
             VALUES ('u1', 'Local', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("usuario");
        conn.execute(
            "INSERT INTO calendars
                (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at)
             VALUES ('c1', 'u1', 'Personal', '#4f46e5', 1, 1, 0,
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("calendario");

        apply_migrations(&mut conn, MIGRATIONS).expect("migrar a v3");

        let calendars: i64 = conn
            .query_row("SELECT count(*) FROM calendars", [], |row| row.get(0))
            .expect("contar calendarios");
        assert_eq!(calendars, 1);

        let events: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'events'",
                [],
                |row| row.get(0),
            )
            .expect("tabla events");
        assert_eq!(events, 1);
    }

    #[test]
    fn claves_foraneas_e_indices_estan_activos() {
        let path = temp_path("fk");
        let dir = path.parent().expect("directorio");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("crear directorio");

        let conn = open(&path).expect("abrir base");

        let foreign_keys: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .expect("leer FK");
        assert_eq!(foreign_keys, 1);

        let invalid = conn.execute(
            "INSERT INTO calendars
                (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at)
             VALUES ('c1', 'no-existe', 'X', '#000000', 1, 0, 0, '2026-01-01', '2026-01-01')",
            [],
        );
        assert!(
            invalid.is_err(),
            "la FK debe rechazar un usuario inexistente"
        );

        for index in [
            "idx_accounts_user",
            "idx_calendars_user",
            "idx_calendars_one_default",
        ] {
            let exists: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
                    [index],
                    |row| row.get(0),
                )
                .expect("consultar índice");
            assert_eq!(exists, 1, "falta el índice {index}");
        }

        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn open_rechaza_base_futura_sin_tocar_el_journal() {
        let path = temp_path("futura");
        let dir = path.parent().expect("directorio");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("crear directorio");

        let conn = Connection::open(&path).expect("crear base");
        conn.pragma_update(None, "user_version", 99)
            .expect("versión futura");
        conn.pragma_update(None, "journal_mode", "DELETE")
            .expect("journal delete");
        drop(conn);

        let error = match open(&path) {
            Ok(_) => panic!("la base futura debe rechazarse"),
            Err(error) => error,
        };
        assert!(matches!(
            error,
            DbError::DatabaseNewer {
                found: 99,
                supported: 8
            }
        ));

        let conn = Connection::open(&path).expect("reabrir base");
        let journal: String = conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .expect("journal mode");
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("versión");
        assert_eq!(journal, "delete", "no debe cambiarse el journal");
        assert_eq!(version, 99, "no debe tocarse la versión");
    }

    #[test]
    fn migracion_es_idempotente() {
        let mut conn = memory();
        apply_migrations(&mut conn, MIGRATIONS).expect("primera migración");
        apply_migrations(&mut conn, MIGRATIONS).expect("segunda migración");

        let count: i64 = conn
            .query_row("SELECT count(*) FROM app_meta", [], |row| row.get(0))
            .expect("contar metadatos");
        assert_eq!(count, 1);
    }

    #[test]
    fn base_mas_nueva_se_rechaza() {
        let mut conn = memory();
        conn.pragma_update(None, "user_version", 99)
            .expect("simular base futura");

        let error = apply_migrations(&mut conn, MIGRATIONS).expect_err("debe rechazarse");
        assert!(matches!(
            error,
            DbError::DatabaseNewer {
                found: 99,
                supported: 8
            }
        ));
    }

    #[test]
    fn migracion_fallida_no_deja_esquema_parcial() {
        let mut conn = memory();
        let migrations: &[(i64, &str)] = &[
            (1, "CREATE TABLE uno (id INTEGER PRIMARY KEY);"),
            (2, "CREATE TABLE mal ("),
        ];

        let error = apply_migrations(&mut conn, migrations).expect_err("debe fallar");
        assert!(matches!(error, DbError::Migration { version: 2, .. }));

        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("leer versión");
        assert_eq!(version, 1, "la migración 1 debe seguir confirmada");

        let existe: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'uno'",
                [],
                |row| row.get(0),
            )
            .expect("consultar esquema");
        assert_eq!(existe, 1);
    }

    #[test]
    fn open_aplica_pragmas_y_permisos() {
        let path = temp_path("open");
        let _ = std::fs::remove_dir_all(path.parent().expect("directorio padre"));

        let conn = open(&path).expect("abrir base");
        let journal: String = conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .expect("leer journal_mode");
        let foreign_keys: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .expect("leer foreign_keys");
        let busy_timeout: i64 = conn
            .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
            .expect("leer busy_timeout");
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("leer versión");
        drop(conn);

        assert_eq!(journal, "wal");
        assert_eq!(foreign_keys, 1);
        assert_eq!(busy_timeout, 5_000);
        assert_eq!(version, SCHEMA_VERSION);
        assert!(path.exists(), "la base debe existir en disco");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir_mode = std::fs::metadata(path.parent().expect("directorio"))
                .expect("metadata del directorio")
                .permissions()
                .mode()
                & 0o777;
            let file_mode = std::fs::metadata(&path)
                .expect("metadata del archivo")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(dir_mode, 0o700);
            assert_eq!(file_mode, 0o600);
        }

        let _ = std::fs::remove_dir_all(path.parent().expect("directorio padre"));
    }
}
