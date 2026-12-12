//! Apertura de la base SQLite y ejecución de migraciones versionadas.
//!
//! Rust es el único dueño de la base de datos (ADR 0002). En F0 solo existe
//! `app_meta`; las tablas del dominio se añaden en F1 con nuevas migraciones.

use std::path::Path;

use rusqlite::Connection;

/// Última versión de esquema que conoce esta build.
pub const SCHEMA_VERSION: i64 = 1;

const MIGRATIONS: &[(i64, &str)] = &[(1, include_str!("../migrations/0001_init.sql"))];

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
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "busy_timeout", 5_000)?;
    apply_migrations(&mut conn, MIGRATIONS)?;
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
                supported: 1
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
