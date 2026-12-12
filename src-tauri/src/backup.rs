//! Copias de seguridad locales de SQLite.
//!
//! Se usa `VACUUM INTO`, que produce una copia consistente en un solo paso y
//! no depende de que la base esté cerrada. Las copias automáticas se rotan a
//! siete y siempre se guarda una copia previa antes de restaurar.

use std::path::{Path, PathBuf};

use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::{self, SCHEMA_VERSION};
use crate::service::ServiceError;

pub const KEEP_BACKUPS: usize = 7;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub name: String,
    pub created_at: String,
    pub size_bytes: u32,
}

pub fn backup_dir(database_path: &Path) -> PathBuf {
    database_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("backups")
}

fn timestamp_name(prefix: &str) -> String {
    let suffix = Uuid::now_v7().to_string();
    format!(
        "{prefix}-{}-{}.db",
        Utc::now().format("%Y%m%d-%H%M%S-%3f"),
        &suffix[..8]
    )
}

pub fn create_backup(
    conn: &Connection,
    directory: &Path,
    prefix: &str,
) -> Result<BackupInfo, ServiceError> {
    write_backup(conn, directory, prefix, true)
}

/// Crea la copia previa a una restauración sin rotar: la copia seleccionada
/// debe seguir existiendo hasta que el reemplazo termine.
pub fn create_pre_restore_backup(
    conn: &Connection,
    directory: &Path,
) -> Result<BackupInfo, ServiceError> {
    write_backup(conn, directory, "pre-restore", false)
}

fn write_backup(
    conn: &Connection,
    directory: &Path,
    prefix: &str,
    prune: bool,
) -> Result<BackupInfo, ServiceError> {
    std::fs::create_dir_all(directory)
        .map_err(|error| ServiceError::Backup(format!("no se pudo crear el backup: {error}")))?;
    let name = timestamp_name(prefix);
    let path = directory.join(&name);
    conn.execute("VACUUM INTO ?1", params![path.to_string_lossy()])?;
    if prune {
        prune_backups(directory)?;
    }
    backup_info(&path).ok_or(ServiceError::InvalidBackup)
}

pub fn ensure_daily_backup(
    conn: &Connection,
    directory: &Path,
) -> Result<Option<BackupInfo>, ServiceError> {
    let users: i64 = conn.query_row(
        "SELECT count(*) FROM users WHERE deleted_at IS NULL",
        [],
        |row| row.get(0),
    )?;
    if users == 0 {
        return Ok(None);
    }
    if let Some(latest) = newest_backup(directory)? {
        let modified = std::fs::metadata(&latest)
            .and_then(|metadata| metadata.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let age = Utc::now().signed_duration_since(DateTime::<Utc>::from(modified));
        if age.num_hours() < 24 {
            return Ok(None);
        }
    }
    create_backup(conn, directory, "tempora").map(Some)
}

pub fn list_backups(directory: &Path) -> Result<Vec<BackupInfo>, ServiceError> {
    let mut backups = Vec::new();
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(backups),
        Err(error) => {
            return Err(ServiceError::Backup(format!(
                "no se pudo listar backups: {error}"
            )));
        }
    };
    for entry in entries.flatten() {
        if let Some(info) = backup_info(&entry.path()) {
            backups.push(info);
        }
    }
    backups.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    Ok(backups)
}

fn backup_info(path: &Path) -> Option<BackupInfo> {
    if path.extension().and_then(|value| value.to_str()) != Some("db") {
        return None;
    }
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    let modified = metadata.modified().ok()?;
    let created_at = DateTime::<Utc>::from(modified).to_rfc3339_opts(SecondsFormat::Secs, true);
    Some(BackupInfo {
        name: path.file_name()?.to_str()?.to_string(),
        created_at,
        size_bytes: metadata.len().min(u32::MAX as u64) as u32,
    })
}

fn newest_backup(directory: &Path) -> Result<Option<PathBuf>, ServiceError> {
    let read_dir = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(ServiceError::Backup(format!(
                "no se pudo leer backups: {error}"
            )));
        }
    };
    let mut entries: Vec<_> = read_dir
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("db"))
        .collect();
    entries.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
    });
    Ok(entries.pop())
}

pub fn prune_backups(directory: &Path) -> Result<(), ServiceError> {
    let mut entries: Vec<_> = std::fs::read_dir(directory)
        .map_err(|error| ServiceError::Backup(format!("no se pudo leer backups: {error}")))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("db"))
        .collect();
    entries.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
    });
    while entries.len() > KEEP_BACKUPS {
        if let Some(oldest) = entries.first().cloned() {
            let _ = std::fs::remove_file(oldest);
            entries.remove(0);
        }
    }
    Ok(())
}

pub fn resolve_backup(directory: &Path, name: &str) -> Result<PathBuf, ServiceError> {
    let candidate = Path::new(name);
    if candidate.file_name().and_then(|value| value.to_str()) != Some(name)
        || candidate.extension().and_then(|value| value.to_str()) != Some("db")
    {
        return Err(ServiceError::InvalidBackupName);
    }
    let path = directory.join(candidate);
    if !path.is_file() {
        return Err(ServiceError::BackupNotFound);
    }
    Ok(path)
}

pub fn validate_backup(path: &Path) -> Result<(), ServiceError> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| ServiceError::InvalidBackup)?;
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|_| ServiceError::InvalidBackup)?;
    if integrity != "ok" {
        return Err(ServiceError::InvalidBackup);
    }
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|_| ServiceError::InvalidBackup)?;
    if !(1..=SCHEMA_VERSION).contains(&version) {
        return Err(ServiceError::InvalidBackup);
    }
    for table in [
        "users",
        "calendars",
        "events",
        "tasks",
        "event_exdates",
        "event_overrides",
        "settings",
        "app_meta",
        "search_index",
    ] {
        let exists: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .map_err(|_| ServiceError::InvalidBackup)?;
        if exists != 1 {
            return Err(ServiceError::InvalidBackup);
        }
    }
    Ok(())
}

/// Restaura una copia sobre la ruta de la base y reabre la conexión.
pub fn restore_database(
    backup_path: &Path,
    database_path: &Path,
) -> Result<Connection, ServiceError> {
    validate_backup(backup_path)?;
    let temp = PathBuf::from(format!("{}.restore-tmp", database_path.display()));
    let previous = PathBuf::from(format!("{}.before-restore", database_path.display()));
    let _ = std::fs::remove_file(&temp);
    let _ = std::fs::remove_file(&previous);

    std::fs::copy(backup_path, &temp)
        .map_err(|error| ServiceError::Backup(format!("no se pudo restaurar: {error}")))?;

    let had_database = database_path.exists();
    if had_database {
        std::fs::rename(database_path, &previous).map_err(|error| {
            ServiceError::Backup(format!("no se pudo apartar la base actual: {error}"))
        })?;
    }
    remove_sidecars(database_path);
    if let Err(error) = std::fs::rename(&temp, database_path) {
        remove_sidecars(database_path);
        if had_database {
            let _ = std::fs::rename(&previous, database_path);
        }
        return Err(ServiceError::Backup(format!(
            "no se pudo activar la copia: {error}"
        )));
    }

    match db::open(database_path) {
        Ok(mut conn) => {
            crate::service::repair_defaults(&mut conn)?;
            let _ = std::fs::remove_file(&previous);
            Ok(conn)
        }
        Err(error) => {
            remove_sidecars(database_path);
            let _ = std::fs::remove_file(database_path);
            if had_database {
                let _ = std::fs::rename(&previous, database_path);
            }
            remove_sidecars(database_path);
            Err(error.into())
        }
    }
}

fn remove_sidecars(database_path: &Path) {
    for suffix in ["-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", database_path.display()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tempora-backup-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("crear directorio");
        dir
    }

    #[test]
    fn crea_lista_y_rota_backups() {
        let mut conn = Connection::open_in_memory().expect("memoria");
        db::migrate(&mut conn).expect("migrar");
        let dir = temp_dir("rotacion");

        for _ in 0..9 {
            create_backup(&conn, &dir, "tempora").expect("backup");
        }
        let backups = list_backups(&dir).expect("listar");
        assert_eq!(backups.len(), KEEP_BACKUPS);
        assert!(backups.iter().all(|backup| backup.size_bytes > 0));
        assert!(validate_backup(&dir.join(&backups[0].name)).is_ok());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn restaura_una_copia_y_conserva_los_datos() {
        let dir = temp_dir("restaurar");
        let database = dir.join("tempora.db");
        let mut conn = db::open(&database).expect("abrir");
        service::complete_onboarding(&mut conn, "America/Mexico_City", 1).expect("onboarding");
        let backup = create_backup(&conn, &dir.join("backups"), "pre").expect("backup");
        conn.execute("UPDATE calendars SET name = 'Mutado'", [])
            .expect("mutar");
        drop(conn);

        let restored =
            restore_database(&dir.join("backups").join(backup.name), &database).expect("restaurar");
        let name: String = restored
            .query_row("SELECT name FROM calendars LIMIT 1", [], |row| row.get(0))
            .expect("calendario");
        assert_eq!(name, "Personal");
        drop(restored);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn la_copia_previa_no_rota_la_seleccionada() {
        let mut conn = Connection::open_in_memory().expect("memoria");
        db::migrate(&mut conn).expect("migrar");
        crate::service::complete_onboarding(&mut conn, "UTC", 1).expect("onboarding");
        let dir = temp_dir("pre-restore");
        for _ in 0..9 {
            create_backup(&conn, &dir, "tempora").expect("backup");
        }
        let backups = list_backups(&dir).expect("listar");
        assert_eq!(backups.len(), KEEP_BACKUPS);
        let selected = dir.join(backups.last().expect("más antigua").name.clone());
        assert!(selected.is_file());

        create_pre_restore_backup(&conn, &dir).expect("pre-restore");
        assert!(selected.is_file(), "la copia elegida no debe rotarse");
        assert_eq!(list_backups(&dir).expect("listar").len(), KEEP_BACKUPS + 1);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rechaza_backups_sin_tablas_requeridas() {
        let dir = temp_dir("incompleto");
        let path = dir.join("incompleto.db");
        let conn = Connection::open(&path).expect("crear");
        conn.execute_batch(
            "CREATE TABLE users (id TEXT PRIMARY KEY);
             CREATE TABLE app_meta (key TEXT PRIMARY KEY, value TEXT);
             PRAGMA user_version = 6;",
        )
        .expect("esquema incompleto");
        drop(conn);
        assert!(matches!(
            validate_backup(&path),
            Err(ServiceError::InvalidBackup)
        ));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rechaza_backups_corruptos_y_nombres_invalidos() {
        let dir = temp_dir("corrupto");
        let corrupt = dir.join("corrupto.db");
        std::fs::write(&corrupt, "esto no es SQLite").expect("escribir");
        assert!(matches!(
            validate_backup(&corrupt),
            Err(ServiceError::InvalidBackup)
        ));
        assert!(matches!(
            resolve_backup(&dir, "../corrupto.db"),
            Err(ServiceError::InvalidBackupName)
        ));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn crea_backup_diario_solo_con_datos_y_una_vez() {
        let mut conn = Connection::open_in_memory().expect("memoria");
        db::migrate(&mut conn).expect("migrar");
        let dir = temp_dir("diario").join("backups");

        assert!(ensure_daily_backup(&conn, &dir).expect("vacío").is_none());
        crate::service::complete_onboarding(&mut conn, "UTC", 1).expect("onboarding");
        assert!(ensure_daily_backup(&conn, &dir).expect("primero").is_some());
        assert!(ensure_daily_backup(&conn, &dir).expect("segundo").is_none());

        let _ = std::fs::remove_dir_all(dir);
    }
}
