//! Reglas de negocio de calendarios, ajustes y perfil local.
//!
//! Las comandos Tauri son envoltorios finos; aquí viven validaciones,
//! transacciones y consultas para poder probarlas sin GUI.

use chrono::{SecondsFormat, Utc};
use chrono_tz::Tz;
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::db::DbError;
use crate::models::{Bootstrap, Calendar, Settings};

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("el nombre del calendario no puede estar vacío")]
    InvalidName,
    #[error("el nombre del calendario no puede superar 80 caracteres")]
    NameTooLong,
    #[error("el color debe tener el formato #RRGGBB")]
    InvalidColor,
    #[error("la zona horaria «{0}» no es válida")]
    InvalidTimezone(String),
    #[error("el primer día de la semana debe estar entre 0 y 6")]
    InvalidWeekStart,
    #[error("primero hay que completar la configuración inicial")]
    NotOnboarded,
    #[error("el calendario no existe")]
    CalendarNotFound,
    #[error("no se puede eliminar el último calendario")]
    LastCalendar,
    #[error("has alcanzado el límite de 50 calendarios")]
    TooManyCalendars,
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
}

const MAX_CALENDARS: i64 = 50;
const DEFAULT_CALENDAR_NAME: &str = "Personal";
const DEFAULT_CALENDAR_COLOR: &str = "#4f46e5";
const DEFAULT_TIMEZONE: &str = "UTC";
const DEFAULT_WEEK_START: i32 = 1;

fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, ServiceError> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
        row.get(0)
    })
    .optional()
    .map_err(Into::into)
}

fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<(), ServiceError> {
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now()],
    )?;
    Ok(())
}

fn read_settings(conn: &Connection) -> Result<Settings, ServiceError> {
    let stored_timezone = get_setting(conn, "timezone")?.unwrap_or_else(|| DEFAULT_TIMEZONE.into());
    let timezone = if stored_timezone.parse::<Tz>().is_ok() {
        stored_timezone
    } else {
        DEFAULT_TIMEZONE.into()
    };

    let week_start = get_setting(conn, "week_start")?
        .and_then(|value| value.parse::<i32>().ok())
        .filter(|value| (0..=6).contains(value))
        .unwrap_or(DEFAULT_WEEK_START);

    Ok(Settings {
        timezone,
        week_start,
    })
}

fn local_user_id(conn: &Connection) -> Result<Option<String>, ServiceError> {
    // El perfil local se identifica por su cuenta `local`, no por ser el más
    // antiguo: al importar o sincronizar pueden existir otros usuarios.
    conn.query_row(
        "SELECT u.id
         FROM users u
         JOIN accounts a ON a.user_id = u.id
         WHERE a.provider = 'local' AND a.deleted_at IS NULL AND u.deleted_at IS NULL
         ORDER BY a.created_at LIMIT 1",
        [],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

fn any_user_id(conn: &Connection) -> Result<Option<String>, ServiceError> {
    conn.query_row(
        "SELECT id FROM users WHERE deleted_at IS NULL ORDER BY created_at LIMIT 1",
        [],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

fn ensure_local_user(conn: &Connection) -> Result<String, ServiceError> {
    if let Some(id) = local_user_id(conn)? {
        return Ok(id);
    }

    // Perfil parcial sin cuenta local: se reutiliza en vez de duplicarlo.
    if let Some(id) = any_user_id(conn)? {
        return Ok(id);
    }

    let id = Uuid::now_v7().to_string();
    let timestamp = now();
    conn.execute(
        "INSERT INTO users (id, display_name, created_at, updated_at, revision, origin)
         VALUES (?1, 'Local', ?2, ?2, 1, 'local')",
        params![id, timestamp],
    )?;
    Ok(id)
}

fn ensure_local_account(conn: &Connection, user_id: &str) -> Result<(), ServiceError> {
    let exists: i64 = conn.query_row(
        "SELECT count(*) FROM accounts WHERE user_id = ?1 AND deleted_at IS NULL",
        [user_id],
        |row| row.get(0),
    )?;
    if exists > 0 {
        return Ok(());
    }

    let id = Uuid::now_v7().to_string();
    let timestamp = now();
    conn.execute(
        "INSERT INTO accounts (id, user_id, provider, display_name, created_at, updated_at, revision, origin)
         VALUES (?1, ?2, 'local', 'Local', ?3, ?3, 1, 'local')",
        params![id, user_id, timestamp],
    )?;
    Ok(())
}

fn ensure_default_calendar(conn: &Connection, user_id: &str) -> Result<(), ServiceError> {
    let count: i64 = conn.query_row(
        "SELECT count(*) FROM calendars WHERE user_id = ?1 AND deleted_at IS NULL",
        [user_id],
        |row| row.get(0),
    )?;
    if count > 0 {
        ensure_single_default(conn, user_id)?;
        return Ok(());
    }

    let id = Uuid::now_v7().to_string();
    let timestamp = now();
    conn.execute(
        "INSERT INTO calendars
            (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at, revision, origin)
         VALUES (?1, ?2, ?3, ?4, 1, 1, 0, ?5, ?5, 1, 'local')",
        params![id, user_id, DEFAULT_CALENDAR_NAME, DEFAULT_CALENDAR_COLOR, timestamp],
    )?;
    Ok(())
}

pub fn bootstrap(conn: &Connection) -> Result<Bootstrap, ServiceError> {
    let calendars = list_calendars(conn)?;
    let user_count: i64 = conn.query_row(
        "SELECT count(*) FROM users WHERE deleted_at IS NULL",
        [],
        |row| row.get(0),
    )?;
    let completed = get_setting(conn, "onboarding_completed")?.as_deref() == Some("1");

    Ok(Bootstrap {
        needs_onboarding: !completed || user_count == 0,
        calendars,
        settings: read_settings(conn)?,
    })
}

pub fn complete_onboarding(
    conn: &mut Connection,
    timezone: &str,
    week_start: i32,
) -> Result<Bootstrap, ServiceError> {
    let timezone = clean_timezone(timezone)?;
    validate_week_start(week_start)?;

    let tx = conn.transaction()?;
    let user_id = ensure_local_user(&tx)?;
    ensure_local_account(&tx, &user_id)?;
    ensure_default_calendar(&tx, &user_id)?;
    set_setting(&tx, "timezone", &timezone)?;
    set_setting(&tx, "week_start", &week_start.to_string())?;
    set_setting(&tx, "onboarding_completed", "1")?;
    tx.commit()?;

    bootstrap(conn)
}

pub fn list_calendars(conn: &Connection) -> Result<Vec<Calendar>, ServiceError> {
    let Some(user_id) = local_user_id(conn)? else {
        return Ok(Vec::new());
    };

    let mut statement = conn.prepare(
        "SELECT id, name, color, visible, is_default, sort_order
         FROM calendars
         WHERE user_id = ?1 AND deleted_at IS NULL
         ORDER BY is_default DESC, sort_order, name",
    )?;
    let rows = statement.query_map([&user_id], row_to_calendar)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(Into::into)
}

fn get_calendar(conn: &Connection, id: &str) -> Result<Option<Calendar>, ServiceError> {
    let Some(user_id) = local_user_id(conn)? else {
        return Ok(None);
    };

    conn.query_row(
        "SELECT id, name, color, visible, is_default, sort_order
         FROM calendars WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
        params![id, user_id],
        row_to_calendar,
    )
    .optional()
    .map_err(Into::into)
}

/// Repara el caso «hay calendarios pero ninguno predeterminado».
///
/// Se ejecuta al abrir la app. El índice único parcial impide que existan dos
/// predeterminados activos.
pub fn repair_defaults(conn: &mut Connection) -> Result<(), ServiceError> {
    let mut statement = conn.prepare("SELECT id FROM users WHERE deleted_at IS NULL")?;
    let users = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(statement);

    for user_id in users {
        ensure_single_default(conn, &user_id)?;
    }
    Ok(())
}

fn ensure_single_default(conn: &Connection, user_id: &str) -> Result<(), ServiceError> {
    let defaults: i64 = conn.query_row(
        "SELECT count(*) FROM calendars
         WHERE user_id = ?1 AND deleted_at IS NULL AND is_default = 1",
        [user_id],
        |row| row.get(0),
    )?;
    if defaults > 0 {
        return Ok(());
    }

    let exists: i64 = conn.query_row(
        "SELECT count(*) FROM calendars WHERE user_id = ?1 AND deleted_at IS NULL",
        [user_id],
        |row| row.get(0),
    )?;
    if exists == 0 {
        return Ok(());
    }

    let replacement: Option<String> = conn
        .query_row(
            "SELECT id FROM calendars
             WHERE user_id = ?1 AND deleted_at IS NULL
             ORDER BY sort_order, created_at LIMIT 1",
            [user_id],
            |row| row.get(0),
        )
        .optional()?;

    if let Some(replacement) = replacement {
        conn.execute(
            "UPDATE calendars
             SET is_default = 1, revision = revision + 1, updated_at = ?2
             WHERE id = ?1",
            params![replacement, now()],
        )?;
    }

    Ok(())
}

fn row_to_calendar(row: &rusqlite::Row<'_>) -> rusqlite::Result<Calendar> {
    Ok(Calendar {
        id: row.get(0)?,
        name: row.get(1)?,
        color: row.get(2)?,
        visible: row.get::<_, i64>(3)? != 0,
        is_default: row.get::<_, i64>(4)? != 0,
        sort_order: row.get(5)?,
    })
}

pub fn create_calendar(
    conn: &mut Connection,
    name: &str,
    color: &str,
) -> Result<Calendar, ServiceError> {
    let name = clean_name(name)?;
    let color = clean_color(color)?;

    let tx = conn.transaction()?;
    let user_id = local_user_id(&tx)?.ok_or(ServiceError::NotOnboarded)?;
    let count: i64 = tx.query_row(
        "SELECT count(*) FROM calendars WHERE user_id = ?1 AND deleted_at IS NULL",
        [&user_id],
        |row| row.get(0),
    )?;
    if count >= MAX_CALENDARS {
        return Err(ServiceError::TooManyCalendars);
    }

    let sort_order: i32 = tx.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1
         FROM calendars WHERE user_id = ?1 AND deleted_at IS NULL",
        [&user_id],
        |row| row.get(0),
    )?;
    let id = Uuid::now_v7().to_string();
    let timestamp = now();

    tx.execute(
        "INSERT INTO calendars
            (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at, revision, origin)
         VALUES (?1, ?2, ?3, ?4, 1, 0, ?5, ?6, ?6, 1, 'local')",
        params![id, user_id, name, color, sort_order, timestamp],
    )?;
    tx.commit()?;

    get_calendar(conn, &id)?.ok_or(ServiceError::CalendarNotFound)
}

pub fn update_calendar(
    conn: &mut Connection,
    id: &str,
    name: &str,
    color: &str,
) -> Result<Calendar, ServiceError> {
    let name = clean_name(name)?;
    let color = clean_color(color)?;
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;

    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE calendars
         SET name = ?2, color = ?3, revision = revision + 1, updated_at = ?4
         WHERE id = ?1 AND user_id = ?5 AND deleted_at IS NULL",
        params![id, name, color, now(), user_id],
    )?;
    if updated == 0 {
        return Err(ServiceError::CalendarNotFound);
    }
    tx.commit()?;

    get_calendar(conn, id)?.ok_or(ServiceError::CalendarNotFound)
}

pub fn set_calendar_visible(
    conn: &Connection,
    id: &str,
    visible: bool,
) -> Result<Calendar, ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let updated = conn.execute(
        "UPDATE calendars
         SET visible = ?2, revision = revision + 1, updated_at = ?3
         WHERE id = ?1 AND user_id = ?4 AND deleted_at IS NULL",
        params![id, i64::from(visible), now(), user_id],
    )?;
    if updated == 0 {
        return Err(ServiceError::CalendarNotFound);
    }

    get_calendar(conn, id)?.ok_or(ServiceError::CalendarNotFound)
}

pub fn delete_calendar(conn: &mut Connection, id: &str) -> Result<(), ServiceError> {
    let tx = conn.transaction()?;
    let user_id = local_user_id(&tx)?.ok_or(ServiceError::NotOnboarded)?;

    let is_default: Option<bool> = tx
        .query_row(
            "SELECT is_default FROM calendars
             WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
            params![id, user_id],
            |row| Ok(row.get::<_, i64>(0)? != 0),
        )
        .optional()?;
    let is_default = is_default.ok_or(ServiceError::CalendarNotFound)?;

    let count: i64 = tx.query_row(
        "SELECT count(*) FROM calendars WHERE user_id = ?1 AND deleted_at IS NULL",
        [&user_id],
        |row| row.get(0),
    )?;
    if count <= 1 {
        return Err(ServiceError::LastCalendar);
    }

    let timestamp = now();
    tx.execute(
        "UPDATE calendars
         SET deleted_at = ?2, is_default = 0, revision = revision + 1, updated_at = ?2
         WHERE id = ?1 AND user_id = ?3",
        params![id, timestamp, user_id],
    )?;

    if is_default {
        let replacement: Option<String> = tx
            .query_row(
                "SELECT id FROM calendars
                 WHERE user_id = ?1 AND deleted_at IS NULL
                 ORDER BY sort_order, created_at LIMIT 1",
                [&user_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(replacement) = replacement {
            tx.execute(
                "UPDATE calendars
                 SET is_default = 1, revision = revision + 1, updated_at = ?2
                 WHERE id = ?1",
                params![replacement, timestamp],
            )?;
        }
    }

    tx.commit()?;
    Ok(())
}

pub fn update_settings(
    conn: &mut Connection,
    timezone: &str,
    week_start: i32,
) -> Result<Settings, ServiceError> {
    let timezone = clean_timezone(timezone)?;
    validate_week_start(week_start)?;

    let tx = conn.transaction()?;
    set_setting(&tx, "timezone", &timezone)?;
    set_setting(&tx, "week_start", &week_start.to_string())?;
    tx.commit()?;

    read_settings(conn)
}

fn clean_name(name: &str) -> Result<String, ServiceError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ServiceError::InvalidName);
    }
    if name.chars().count() > 80 {
        return Err(ServiceError::NameTooLong);
    }
    if name.chars().any(char::is_control) {
        return Err(ServiceError::InvalidName);
    }
    Ok(name.to_string())
}

fn clean_color(color: &str) -> Result<String, ServiceError> {
    let color = color.trim().to_ascii_lowercase();
    let valid = color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if !valid {
        return Err(ServiceError::InvalidColor);
    }
    Ok(color)
}

fn clean_timezone(timezone: &str) -> Result<String, ServiceError> {
    let timezone = timezone.trim();
    if timezone.is_empty() || timezone.chars().count() > 64 {
        return Err(ServiceError::InvalidTimezone(timezone.to_string()));
    }
    timezone
        .parse::<Tz>()
        .map_err(|_| ServiceError::InvalidTimezone(timezone.to_string()))?;
    Ok(timezone.to_string())
}

fn validate_week_start(week_start: i32) -> Result<(), ServiceError> {
    if (0..=6).contains(&week_start) {
        Ok(())
    } else {
        Err(ServiceError::InvalidWeekStart)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connection() -> Connection {
        let mut conn = Connection::open_in_memory().expect("abrir SQLite");
        conn.pragma_update(None, "foreign_keys", "ON")
            .expect("activar FK");
        crate::db::migrate(&mut conn).expect("migrar");
        conn
    }

    fn onboarded() -> Connection {
        let mut conn = connection();
        complete_onboarding(&mut conn, "America/Mexico_City", 1).expect("onboarding");
        conn
    }

    #[test]
    fn bootstrap_pide_onboarding_en_base_vacia() {
        let conn = connection();
        let state = bootstrap(&conn).expect("bootstrap");

        assert!(state.needs_onboarding);
        assert!(state.calendars.is_empty());
        assert_eq!(state.settings.timezone, "UTC");
        assert_eq!(state.settings.week_start, 1);
    }

    #[test]
    fn onboarding_crea_perfil_y_calendario_por_defecto() {
        let mut conn = connection();
        let state = complete_onboarding(&mut conn, "America/Mexico_City", 1).expect("onboarding");

        assert!(!state.needs_onboarding);
        assert_eq!(state.calendars.len(), 1);
        assert_eq!(state.calendars[0].name, "Personal");
        assert_eq!(state.calendars[0].color, DEFAULT_CALENDAR_COLOR);
        assert!(state.calendars[0].is_default);
        assert!(state.calendars[0].visible);
        assert_eq!(state.settings.timezone, "America/Mexico_City");
        assert_eq!(state.settings.week_start, 1);
    }

    #[test]
    fn onboarding_es_idempotente() {
        let mut conn = onboarded();
        let state = complete_onboarding(&mut conn, "Europe/Madrid", 0).expect("segundo onboarding");

        assert_eq!(state.calendars.len(), 1);
        let users: i64 = conn
            .query_row("SELECT count(*) FROM users", [], |row| row.get(0))
            .expect("contar usuarios");
        assert_eq!(users, 1);
        assert_eq!(state.settings.timezone, "Europe/Madrid");
        assert_eq!(state.settings.week_start, 0);
    }

    #[test]
    fn crear_calendario_lo_persiste_y_ordena() {
        let mut conn = onboarded();
        let calendar = create_calendar(&mut conn, "  Trabajo  ", "#FF8800").expect("crear");

        assert_eq!(calendar.name, "Trabajo");
        assert_eq!(calendar.color, "#ff8800");
        assert_eq!(calendar.sort_order, 1);
        assert!(!calendar.is_default);

        let calendars = list_calendars(&conn).expect("listar");
        assert_eq!(calendars.len(), 2);
        assert_eq!(calendars[0].name, "Personal");
        assert_eq!(calendars[1].name, "Trabajo");
    }

    #[test]
    fn crear_calendario_requiere_onboarding() {
        let mut conn = connection();
        let error = create_calendar(&mut conn, "Trabajo", "#ff8800").expect_err("debe fallar");
        assert!(matches!(error, ServiceError::NotOnboarded));
    }

    #[test]
    fn valida_nombre_color_zona_y_semana() {
        let mut conn = onboarded();

        assert!(matches!(
            create_calendar(&mut conn, "   ", "#ff8800"),
            Err(ServiceError::InvalidName)
        ));
        assert!(matches!(
            create_calendar(&mut conn, "Largo", "rojo"),
            Err(ServiceError::InvalidColor)
        ));
        assert!(matches!(
            update_settings(&mut conn, "Marte/Olympus", 1),
            Err(ServiceError::InvalidTimezone(_))
        ));
        assert!(matches!(
            update_settings(&mut conn, "UTC", 9),
            Err(ServiceError::InvalidWeekStart)
        ));

        let long_name = "a".repeat(81);
        assert!(matches!(
            create_calendar(&mut conn, &long_name, "#ff8800"),
            Err(ServiceError::NameTooLong)
        ));
    }

    #[test]
    fn actualizar_calendario_y_visibilidad() {
        let mut conn = onboarded();
        let calendar = create_calendar(&mut conn, "Trabajo", "#ff8800").expect("crear");

        let updated = update_calendar(&mut conn, &calendar.id, "Trabajo remoto", "#0088ff")
            .expect("actualizar");
        assert_eq!(updated.name, "Trabajo remoto");
        assert_eq!(updated.color, "#0088ff");
        assert!(updated.visible, "editar metadatos no toca la visibilidad");

        let hidden = set_calendar_visible(&conn, &calendar.id, false).expect("ocultar");
        assert!(!hidden.visible);
        let visible = set_calendar_visible(&conn, &calendar.id, true).expect("mostrar");
        assert!(visible.visible);

        let missing = update_calendar(&mut conn, "no-existe", "X", "#000000");
        assert!(matches!(missing, Err(ServiceError::CalendarNotFound)));
    }

    #[test]
    fn no_se_puede_eliminar_el_ultimo_calendario() {
        let mut conn = onboarded();
        let calendars = list_calendars(&conn).expect("listar");
        let error = delete_calendar(&mut conn, &calendars[0].id).expect_err("debe fallar");
        assert!(matches!(error, ServiceError::LastCalendar));
    }

    #[test]
    fn eliminar_el_predeterminado_reasigna_el_rol() {
        let mut conn = onboarded();
        let default = list_calendars(&conn).expect("listar")[0].clone();
        let second = create_calendar(&mut conn, "Trabajo", "#ff8800").expect("crear");

        delete_calendar(&mut conn, &default.id).expect("eliminar");

        let calendars = list_calendars(&conn).expect("listar");
        assert_eq!(calendars.len(), 1);
        assert_eq!(calendars[0].id, second.id);
        assert!(calendars[0].is_default);
    }

    #[test]
    fn actualizar_ajustes() {
        let mut conn = onboarded();
        let settings = update_settings(&mut conn, "Europe/Madrid", 0).expect("ajustes");

        assert_eq!(settings.timezone, "Europe/Madrid");
        assert_eq!(settings.week_start, 0);
    }

    #[test]
    fn los_datos_persisten_al_reabrir_la_base() {
        let path = std::env::temp_dir()
            .join(format!("tempora-f1-{}", std::process::id()))
            .join("tempora.db");
        let dir = path.parent().expect("directorio");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("crear directorio");

        let mut conn = Connection::open(&path).expect("abrir");
        crate::db::migrate(&mut conn).expect("migrar");
        complete_onboarding(&mut conn, "America/Mexico_City", 1).expect("onboarding");
        create_calendar(&mut conn, "Trabajo", "#ff8800").expect("crear");
        drop(conn);

        let mut conn = Connection::open(&path).expect("reabrir");
        crate::db::migrate(&mut conn).expect("migrar de nuevo");
        let calendars = list_calendars(&conn).expect("listar");
        assert_eq!(calendars.len(), 2);
        drop(conn);

        let _ = std::fs::remove_dir_all(path.parent().expect("directorio"));
    }

    #[test]
    fn onboarding_crea_cuenta_local() {
        let conn = onboarded();
        let accounts: i64 = conn
            .query_row(
                "SELECT count(*) FROM accounts WHERE provider = 'local'",
                [],
                |row| row.get(0),
            )
            .expect("contar cuentas");
        assert_eq!(accounts, 1);
    }

    #[test]
    fn respeta_el_limite_de_cincuenta_calendarios() {
        let mut conn = onboarded();
        for index in 0..49 {
            create_calendar(&mut conn, &format!("C{index}"), "#112233").expect("crear");
        }

        let error = create_calendar(&mut conn, "Extra", "#112233").expect_err("límite");
        assert!(matches!(error, ServiceError::TooManyCalendars));
    }

    #[test]
    fn eliminar_un_calendario_secundario_mantiene_el_predeterminado() {
        let mut conn = onboarded();
        let second = create_calendar(&mut conn, "Trabajo", "#ff8800").expect("crear");

        delete_calendar(&mut conn, &second.id).expect("eliminar");

        let calendars = list_calendars(&conn).expect("listar");
        assert_eq!(calendars.len(), 1);
        assert!(calendars[0].is_default);
    }

    #[test]
    fn eliminar_el_predeterminado_limpia_el_tombstone_y_revisa_el_reemplazo() {
        let mut conn = onboarded();
        let default = list_calendars(&conn).expect("listar")[0].clone();
        let second = create_calendar(&mut conn, "Trabajo", "#ff8800").expect("crear");

        delete_calendar(&mut conn, &default.id).expect("eliminar");

        let (deleted_at, is_default): (Option<String>, i64) = conn
            .query_row(
                "SELECT deleted_at, is_default FROM calendars WHERE id = ?1",
                [&default.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("tombstone");
        assert!(deleted_at.is_some());
        assert_eq!(is_default, 0, "el tombstone no debe conservar is_default");

        let (replacement_default, revision, updated_at): (i64, i64, String) = conn
            .query_row(
                "SELECT is_default, revision, updated_at FROM calendars WHERE id = ?1",
                [&second.id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("reemplazo");
        assert_eq!(replacement_default, 1);
        assert!(revision >= 2, "el reemplazo debe incrementar la revisión");
        assert!(!updated_at.is_empty());
    }

    #[test]
    fn repara_calendarios_sin_predeterminado() {
        let mut conn = onboarded();
        conn.execute("UPDATE calendars SET is_default = 0", [])
            .expect("quitar predeterminado");

        repair_defaults(&mut conn).expect("reparar");

        let calendars = list_calendars(&conn).expect("listar");
        assert_eq!(
            calendars
                .iter()
                .filter(|calendar| calendar.is_default)
                .count(),
            1
        );
    }

    #[test]
    fn el_indice_unico_rechaza_dos_predeterminados() {
        let mut conn = onboarded();
        let second = create_calendar(&mut conn, "Trabajo", "#ff8800").expect("crear");

        let duplicate = conn.execute(
            "UPDATE calendars SET is_default = 1 WHERE id = ?1",
            [&second.id],
        );
        assert!(duplicate.is_err(), "no puede haber dos predeterminados");
    }

    #[test]
    fn no_expone_calendarios_de_otro_usuario() {
        let mut conn = onboarded();
        conn.execute(
            "INSERT INTO users (id, display_name, created_at, updated_at)
             VALUES ('otro', 'Otro', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("usuario ajeno");
        conn.execute(
            "INSERT INTO calendars
                (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at)
             VALUES ('ajeno', 'otro', 'Ajeno', '#000000', 1, 1, 0,
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("calendario ajeno");

        let calendars = list_calendars(&conn).expect("listar");
        assert_eq!(calendars.len(), 1);
        assert_ne!(calendars[0].id, "ajeno");
        assert!(get_calendar(&conn, "ajeno").expect("buscar").is_none());
        assert!(matches!(
            set_calendar_visible(&conn, "ajeno", false),
            Err(ServiceError::CalendarNotFound)
        ));
        assert!(matches!(
            delete_calendar(&mut conn, "ajeno"),
            Err(ServiceError::CalendarNotFound)
        ));
    }

    #[test]
    fn valida_el_onboarding_antes_de_escribir() {
        let mut conn = connection();

        assert!(matches!(
            complete_onboarding(&mut conn, "Marte/Olympus", 1),
            Err(ServiceError::InvalidTimezone(_))
        ));
        assert!(matches!(
            complete_onboarding(&mut conn, "UTC", 9),
            Err(ServiceError::InvalidWeekStart)
        ));

        let users: i64 = conn
            .query_row("SELECT count(*) FROM users", [], |row| row.get(0))
            .expect("contar usuarios");
        assert_eq!(users, 0);
    }

    #[test]
    fn ids_inexistentes_devuelven_no_encontrado() {
        let mut conn = onboarded();

        assert!(matches!(
            set_calendar_visible(&conn, "no-existe", false),
            Err(ServiceError::CalendarNotFound)
        ));
        assert!(matches!(
            delete_calendar(&mut conn, "no-existe"),
            Err(ServiceError::CalendarNotFound)
        ));
    }

    #[test]
    fn los_ajustes_persisten_al_reabrir() {
        let path = std::env::temp_dir()
            .join(format!("tempora-f1-settings-{}", std::process::id()))
            .join("tempora.db");
        let dir = path.parent().expect("directorio");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("crear directorio");

        {
            let mut conn = crate::db::open(&path).expect("abrir");
            complete_onboarding(&mut conn, "America/Mexico_City", 1).expect("onboarding");
            update_settings(&mut conn, "Europe/Madrid", 0).expect("ajustes");
        }

        let conn = crate::db::open(&path).expect("reabrir");
        let state = bootstrap(&conn).expect("bootstrap");
        assert_eq!(state.settings.timezone, "Europe/Madrid");
        assert_eq!(state.settings.week_start, 0);

        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }
}
