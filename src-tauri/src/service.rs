//! Reglas de negocio de calendarios, ajustes y perfil local.
//!
//! Las comandos Tauri son envoltorios finos; aquí viven validaciones,
//! transacciones y consultas para poder probarlas sin GUI.

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, SecondsFormat, TimeZone, Utc};
use chrono_tz::Tz;
use rrule::{RRule, RRuleSet, Unvalidated};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::db::DbError;
use crate::models::{
    AlarmNotification, Bootstrap, Calendar, Event, EventInput, Reminder, SearchResults, Settings,
    Task, TaskInput,
};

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
    #[error("el formato de hora debe ser 12h o 24h")]
    InvalidTimeFormat,
    #[error("el tema debe ser dark, light o system")]
    InvalidTheme,
    #[error("el idioma debe ser es o en")]
    InvalidLanguage,
    #[error("primero hay que completar la configuración inicial")]
    NotOnboarded,
    #[error("el calendario no existe")]
    CalendarNotFound,
    #[error("no se puede eliminar el último calendario")]
    LastCalendar,
    #[error("no se puede eliminar un calendario con eventos o tareas")]
    CalendarHasEvents,
    #[error("has alcanzado el límite de 50 calendarios")]
    TooManyCalendars,
    #[error("el título del evento no puede estar vacío")]
    InvalidEventTitle,
    #[error("el título del evento no puede superar 200 caracteres")]
    EventTitleTooLong,
    #[error("{0} es demasiado largo")]
    EventTextTooLong(&'static str),
    #[error("{0} contiene caracteres no permitidos")]
    InvalidEventText(&'static str),
    #[error("las fechas del evento no son válidas")]
    InvalidEventTime,
    #[error("el estado del evento no es válido")]
    InvalidEventStatus,
    #[error("la URL del evento no es válida")]
    InvalidEventUrl,
    #[error("el evento no existe")]
    EventNotFound,
    #[error("la regla de recurrencia no es válida: {0}")]
    InvalidRecurrence(String),
    #[error("la recurrencia genera demasiadas instancias; acota el rango o la regla")]
    RecurrenceTooLarge,
    #[error("la ocurrencia no es válida")]
    InvalidOccurrence,
    #[error("el título de la tarea no puede estar vacío")]
    InvalidTaskTitle,
    #[error("el título de la tarea no puede superar 200 caracteres")]
    TaskTitleTooLong,
    #[error("el estado de la tarea no es válido")]
    InvalidTaskStatus,
    #[error("la prioridad de la tarea debe estar entre 0 y 3")]
    InvalidTaskPriority,
    #[error("la fecha de vencimiento no es válida")]
    InvalidTaskDue,
    #[error("la tarea no existe")]
    TaskNotFound,
    #[error("el rango de fechas de la búsqueda no es válido; indica desde y hasta")]
    InvalidSearchDate,
    #[error("el archivo iCalendar no es válido: {0}")]
    InvalidIcs(String),
    #[error("el archivo iCalendar es demasiado grande")]
    IcsTooLarge,
    #[error("el nombre del backup no es válido")]
    InvalidBackupName,
    #[error("el backup no existe")]
    BackupNotFound,
    #[error("el backup está dañado o es incompatible")]
    InvalidBackup,
    #[error("error de backup: {0}")]
    Backup(String),
    #[error("el recordatorio no es válido")]
    InvalidReminder,
    #[error("la alarma no existe")]
    AlarmNotFound,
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
const DEFAULT_TIME_FORMAT: &str = "24h";
const DEFAULT_THEME: &str = "dark";
const DEFAULT_LANGUAGE: &str = "es";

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

pub(crate) fn read_settings(conn: &Connection) -> Result<Settings, ServiceError> {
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

    let time_format = get_setting(conn, "time_format")?
        .filter(|value| matches!(value.as_str(), "12h" | "24h"))
        .unwrap_or_else(|| DEFAULT_TIME_FORMAT.into());
    let theme = get_setting(conn, "theme")?
        .filter(|value| matches!(value.as_str(), "dark" | "light" | "system"))
        .unwrap_or_else(|| DEFAULT_THEME.into());
    let language = get_setting(conn, "language")?
        .filter(|value| matches!(value.as_str(), "es" | "en"))
        .unwrap_or_else(|| DEFAULT_LANGUAGE.into());

    let run_in_background = get_setting(conn, "run_in_background")?.as_deref() == Some("1");

    let default_calendar_id = match get_setting(conn, "default_calendar_id")? {
        Some(id) => {
            let exists: i64 = conn.query_row(
                "SELECT count(*) FROM calendars
                 WHERE id = ?1 AND deleted_at IS NULL",
                [&id],
                |row| row.get(0),
            )?;
            (exists > 0).then_some(id)
        }
        None => None,
    }
    .or_else(|| {
        local_user_id(conn)
            .ok()
            .flatten()
            .and_then(|user_id| default_calendar_for_user(conn, &user_id).ok().flatten())
    });

    Ok(Settings {
        timezone,
        week_start,
        time_format,
        theme,
        language,
        default_calendar_id,
        run_in_background,
    })
}

fn default_calendar_for_user(
    conn: &Connection,
    user_id: &str,
) -> Result<Option<String>, ServiceError> {
    conn.query_row(
        "SELECT id FROM calendars
         WHERE user_id = ?1 AND deleted_at IS NULL
         ORDER BY is_default DESC, sort_order, created_at LIMIT 1",
        [user_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(Into::into)
}

pub(crate) fn local_user_id(conn: &Connection) -> Result<Option<String>, ServiceError> {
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
    for (key, default) in [
        ("time_format", DEFAULT_TIME_FORMAT),
        ("theme", DEFAULT_THEME),
        ("language", DEFAULT_LANGUAGE),
    ] {
        if get_setting(&tx, key)?.is_none() {
            set_setting(&tx, key, default)?;
        }
    }
    if let Some(default_calendar) = default_calendar_for_user(&tx, &user_id)? {
        set_setting(&tx, "default_calendar_id", &default_calendar)?;
    }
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

    let events: i64 = tx.query_row(
        "SELECT count(*) FROM events WHERE calendar_id = ?1 AND deleted_at IS NULL",
        [id],
        |row| row.get(0),
    )?;
    let overrides: i64 = tx.query_row(
        "SELECT count(*) FROM event_overrides
         WHERE calendar_id = ?1 AND deleted_at IS NULL",
        [id],
        |row| row.get(0),
    )?;
    let tasks: i64 = tx.query_row(
        "SELECT count(*) FROM tasks WHERE calendar_id = ?1 AND deleted_at IS NULL",
        [id],
        |row| row.get(0),
    )?;
    if events > 0 || overrides > 0 || tasks > 0 {
        return Err(ServiceError::CalendarHasEvents);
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

pub fn run_in_background(conn: &Connection) -> Result<bool, ServiceError> {
    Ok(get_setting(conn, "run_in_background")?.as_deref() == Some("1"))
}

#[allow(clippy::too_many_arguments)]
pub fn update_settings(
    conn: &mut Connection,
    timezone: &str,
    week_start: i32,
    time_format: &str,
    theme: &str,
    language: &str,
    default_calendar_id: Option<&str>,
    run_in_background: bool,
) -> Result<Settings, ServiceError> {
    let timezone = clean_timezone(timezone)?;
    validate_week_start(week_start)?;

    let time_format = time_format.trim();
    if !matches!(time_format, "12h" | "24h") {
        return Err(ServiceError::InvalidTimeFormat);
    }
    let theme = theme.trim();
    if !matches!(theme, "dark" | "light" | "system") {
        return Err(ServiceError::InvalidTheme);
    }
    let language = language.trim();
    if !matches!(language, "es" | "en") {
        return Err(ServiceError::InvalidLanguage);
    }

    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let default_calendar_id = match default_calendar_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        Some(id) => {
            let exists: i64 = conn.query_row(
                "SELECT count(*) FROM calendars
                 WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
                params![id, user_id],
                |row| row.get(0),
            )?;
            if exists == 0 {
                return Err(ServiceError::CalendarNotFound);
            }
            id.to_string()
        }
        None => default_calendar_for_user(conn, &user_id)?.ok_or(ServiceError::CalendarNotFound)?,
    };

    let tx = conn.transaction()?;
    set_setting(&tx, "timezone", &timezone)?;
    set_setting(&tx, "week_start", &week_start.to_string())?;
    set_setting(&tx, "time_format", time_format)?;
    set_setting(&tx, "theme", theme)?;
    set_setting(&tx, "language", language)?;
    set_setting(&tx, "default_calendar_id", &default_calendar_id)?;
    set_setting(
        &tx,
        "run_in_background",
        if run_in_background { "1" } else { "0" },
    )?;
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

struct StoredEvent {
    rrule: Option<String>,
    uid: Option<String>,
    title: String,
    description: String,
    location: String,
    url: String,
    start_utc: String,
    end_utc: String,
    start_local: String,
    end_local: String,
    timezone: String,
    all_day: bool,
    status: String,
}

fn format_utc(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn format_local(value: NaiveDateTime) -> String {
    value.format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn parse_local_datetime(value: &str) -> Result<NaiveDateTime, ServiceError> {
    for format in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"] {
        if let Ok(parsed) = NaiveDateTime::parse_from_str(value, format) {
            return Ok(parsed);
        }
    }
    Err(ServiceError::InvalidEventTime)
}

fn parse_date(value: &str) -> Result<NaiveDate, ServiceError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| ServiceError::InvalidEventTime)
}

fn to_utc(timezone: Tz, local: NaiveDateTime) -> Option<DateTime<Utc>> {
    use chrono::LocalResult;
    match timezone.from_local_datetime(&local) {
        LocalResult::Single(value) => Some(value.with_timezone(&Utc)),
        // En el cambio de horario, elegir la primera ocurrencia. F3 refinará
        // la semántica de zonas y recurrencia.
        LocalResult::Ambiguous(first, _) => Some(first.with_timezone(&Utc)),
        LocalResult::None => None,
    }
}

fn to_rrule_tz(timezone: Tz, local: NaiveDateTime) -> Option<DateTime<rrule::Tz>> {
    use chrono::LocalResult;
    let zone: rrule::Tz = timezone.into();
    match zone.from_local_datetime(&local) {
        LocalResult::Single(value) => Some(value),
        LocalResult::Ambiguous(first, _) => Some(first),
        LocalResult::None => None,
    }
}

fn recurrence_for_event(
    value: Option<&str>,
    timezone: Tz,
    local_start: NaiveDateTime,
) -> Result<Option<String>, ServiceError> {
    let Some(raw) = value.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    let dt_start = to_rrule_tz(timezone, local_start).ok_or(ServiceError::InvalidEventTime)?;
    validate_recurrence(Some(raw), dt_start)
}

fn validate_recurrence(
    value: Option<&str>,
    dt_start: DateTime<rrule::Tz>,
) -> Result<Option<String>, ServiceError> {
    let Some(raw) = value else {
        return Ok(None);
    };
    let normalized = raw.trim().to_ascii_uppercase();
    if normalized.is_empty() {
        return Ok(None);
    }
    if normalized.len() > 500
        || normalized
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(ServiceError::InvalidRecurrence(
            "la regla contiene caracteres no válidos".into(),
        ));
    }

    let mut has_frequency = false;
    let mut has_count = false;
    let mut has_until = false;

    for part in normalized.split(';') {
        let Some((key, value)) = part.split_once('=') else {
            return Err(ServiceError::InvalidRecurrence(format!(
                "parte inválida: {part}"
            )));
        };

        match key {
            "FREQ" => {
                has_frequency = true;
                if !matches!(value, "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY") {
                    return Err(ServiceError::InvalidRecurrence(format!(
                        "frecuencia no soportada: {value}"
                    )));
                }
            }
            "COUNT" => {
                has_count = true;
                let count: i64 = value.parse().map_err(|_| {
                    ServiceError::InvalidRecurrence("COUNT debe ser un entero".into())
                })?;
                if !(1..=MAX_OCCURRENCES as i64).contains(&count) {
                    return Err(ServiceError::InvalidRecurrence(format!(
                        "COUNT debe estar entre 1 y {MAX_OCCURRENCES}"
                    )));
                }
            }
            "UNTIL" => has_until = true,
            "INTERVAL" => {
                let interval: i64 = value.parse().map_err(|_| {
                    ServiceError::InvalidRecurrence("INTERVAL debe ser un entero".into())
                })?;
                if !(1..=100).contains(&interval) {
                    return Err(ServiceError::InvalidRecurrence(
                        "INTERVAL debe estar entre 1 y 100".into(),
                    ));
                }
            }
            "BYHOUR" | "BYMINUTE" | "BYSECOND" => {
                return Err(ServiceError::InvalidRecurrence(
                    "las reglas por hora/minuto/segundo no están soportadas".into(),
                ));
            }
            "BYMONTHDAY" | "BYYEARDAY" | "BYWEEKNO" | "BYSETPOS"
                if value.split(',').any(|item| {
                    item.parse::<i64>()
                        .map(|number| number == 0)
                        .unwrap_or(false)
                }) =>
            {
                return Err(ServiceError::InvalidRecurrence(format!(
                    "{key} no puede contener 0"
                )));
            }
            "BYMONTHDAY" | "BYYEARDAY" | "BYWEEKNO" | "BYSETPOS" => {}
            _ => {}
        }
    }

    if !has_frequency {
        return Err(ServiceError::InvalidRecurrence(
            "falta la frecuencia".into(),
        ));
    }
    if has_count && has_until {
        return Err(ServiceError::InvalidRecurrence(
            "COUNT y UNTIL son mutuamente excluyentes".into(),
        ));
    }

    let unvalidated: RRule<Unvalidated> = normalized
        .parse()
        .map_err(|error: rrule::RRuleError| ServiceError::InvalidRecurrence(error.to_string()))?;
    unvalidated
        .validate(dt_start)
        .map_err(|error| ServiceError::InvalidRecurrence(error.to_string()))?;

    Ok(Some(normalized))
}

fn clean_event_text(
    value: &str,
    max: usize,
    label: &'static str,
    allow_newlines: bool,
) -> Result<String, ServiceError> {
    // Normalizar CRLF/CR a LF para que la descripción sea estable.
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    let value = normalized.trim();
    if value.chars().count() > max {
        return Err(ServiceError::EventTextTooLong(label));
    }

    let invalid_control = value.chars().any(|character| {
        character.is_control() && !(allow_newlines && (character == '\n' || character == '\t'))
    });
    if invalid_control {
        return Err(ServiceError::InvalidEventText(label));
    }

    Ok(value.to_string())
}

fn clean_uid(value: Option<&str>) -> Result<Option<String>, ServiceError> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if value.chars().count() > 1024 || value.chars().any(char::is_control) {
        return Err(ServiceError::InvalidEventText("el UID"));
    }
    Ok(Some(value.to_string()))
}

fn clean_event_title(value: &str) -> Result<String, ServiceError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(ServiceError::InvalidEventTitle);
    }
    if value.chars().count() > 200 {
        return Err(ServiceError::EventTitleTooLong);
    }
    if value.chars().any(char::is_control) {
        return Err(ServiceError::InvalidEventTitle);
    }
    Ok(value.to_string())
}

fn normalize_event(
    conn: &Connection,
    user_id: &str,
    input: &EventInput,
) -> Result<StoredEvent, ServiceError> {
    let title = clean_event_title(&input.title)?;
    let uid = clean_uid(input.uid.as_deref())?;
    let description = clean_event_text(&input.description, 4000, "la descripción", true)?;
    let location = clean_event_text(&input.location, 500, "la ubicación", false)?;
    let url = input.url.trim().to_string();
    let url_lower = url.to_ascii_lowercase();
    let invalid_url = url.chars().count() > 2048
        || url
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
        || (!url.is_empty()
            && !(url_lower.starts_with("http://") || url_lower.starts_with("https://")));
    if invalid_url {
        return Err(ServiceError::InvalidEventUrl);
    }

    let status = input.status.trim();
    if !matches!(status, "confirmed" | "tentative" | "cancelled") {
        return Err(ServiceError::InvalidEventStatus);
    }

    let calendar_exists: i64 = conn.query_row(
        "SELECT count(*) FROM calendars
         WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
        params![input.calendar_id, user_id],
        |row| row.get(0),
    )?;
    if calendar_exists == 0 {
        return Err(ServiceError::CalendarNotFound);
    }

    let timezone_text = input.timezone.trim();
    let timezone: Tz = timezone_text
        .parse()
        .map_err(|_| ServiceError::InvalidTimezone(timezone_text.to_string()))?;

    if input.all_day {
        let start = parse_date(&input.start)?;
        let end = parse_date(&input.end)?;
        if end <= start {
            return Err(ServiceError::InvalidEventTime);
        }

        let start_dt = start
            .and_hms_opt(0, 0, 0)
            .ok_or(ServiceError::InvalidEventTime)?;
        let end_dt = end
            .and_hms_opt(0, 0, 0)
            .ok_or(ServiceError::InvalidEventTime)?;
        let rrule = recurrence_for_event(
            input.rrule.as_deref(),
            timezone,
            start_dt + chrono::Duration::hours(12),
        )?;

        return Ok(StoredEvent {
            rrule,
            uid,
            title,
            description,
            location,
            url,
            start_utc: format_utc(Utc.from_utc_datetime(&start_dt)),
            end_utc: format_utc(Utc.from_utc_datetime(&end_dt)),
            start_local: start.format("%Y-%m-%d").to_string(),
            end_local: end.format("%Y-%m-%d").to_string(),
            timezone: timezone_text.to_string(),
            all_day: true,
            status: status.to_string(),
        });
    }

    let start_local = parse_local_datetime(&input.start)?;
    let end_local = parse_local_datetime(&input.end)?;
    if end_local <= start_local {
        return Err(ServiceError::InvalidEventTime);
    }

    let start_utc = to_utc(timezone, start_local).ok_or(ServiceError::InvalidEventTime)?;
    let end_utc = to_utc(timezone, end_local).ok_or(ServiceError::InvalidEventTime)?;
    if end_utc <= start_utc {
        return Err(ServiceError::InvalidEventTime);
    }
    let rrule = recurrence_for_event(input.rrule.as_deref(), timezone, start_local)?;

    Ok(StoredEvent {
        rrule,
        uid,
        title,
        description,
        location,
        url,
        start_utc: format_utc(start_utc),
        end_utc: format_utc(end_utc),
        start_local: format_local(start_local),
        end_local: format_local(end_local),
        timezone: timezone_text.to_string(),
        all_day: false,
        status: status.to_string(),
    })
}

fn row_to_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<Event> {
    let all_day = row.get::<_, i64>(10)? != 0;
    let start_utc: String = row.get(6)?;
    let end_utc: String = row.get(7)?;
    let start_local: String = row.get(8)?;
    let end_local: String = row.get(9)?;
    let timezone: String = row.get(11)?;
    let calendar_id: String = row.get(1)?;
    let title: String = row.get(2)?;
    let description: String = row.get(3)?;
    let location: String = row.get(4)?;
    let url: String = row.get(5)?;
    let status: String = row.get(12)?;
    let rrule: Option<String> = row.get(13)?;

    Ok(Event {
        id: row.get(0)?,
        occurrence_id: String::new(),
        recurring: rrule.is_some(),
        rrule,
        calendar_id: calendar_id.clone(),
        title: title.clone(),
        description: description.clone(),
        location: location.clone(),
        url: url.clone(),
        start: if all_day {
            start_local.clone()
        } else {
            start_utc
        },
        end: if all_day { end_local.clone() } else { end_utc },
        start_local: start_local.clone(),
        end_local: end_local.clone(),
        all_day,
        timezone: timezone.clone(),
        status: status.clone(),
        series_calendar_id: calendar_id,
        series_timezone: timezone,
        series_all_day: all_day,
        series_start_local: start_local,
        series_end_local: end_local,
        series_title: title,
        series_description: description,
        series_location: location,
        series_url: url,
        series_status: status,
    })
}

const MAX_OCCURRENCES: u16 = 5_000;

pub fn list_events(
    conn: &Connection,
    range_start: &str,
    range_end: &str,
    timezone: &str,
) -> Result<Vec<Event>, ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let start = DateTime::parse_from_rfc3339(range_start)
        .map_err(|_| ServiceError::InvalidEventTime)?
        .with_timezone(&Utc);
    let end = DateTime::parse_from_rfc3339(range_end)
        .map_err(|_| ServiceError::InvalidEventTime)?
        .with_timezone(&Utc);
    if end <= start {
        return Err(ServiceError::InvalidEventTime);
    }

    let display_timezone: Tz = timezone
        .trim()
        .parse()
        .map_err(|_| ServiceError::InvalidTimezone(timezone.to_string()))?;
    let start_date = start
        .with_timezone(&display_timezone)
        .date_naive()
        .format("%Y-%m-%d")
        .to_string();
    let end_date = end
        .with_timezone(&display_timezone)
        .date_naive()
        .format("%Y-%m-%d")
        .to_string();

    let mut events = Vec::new();

    // Eventos simples: rango por instantes y fechas locales para todo el día.
    let mut statement = conn.prepare(
        "SELECT id, calendar_id, title, description, location, url,
                start_utc, end_utc, start_local, end_local, all_day, timezone, status, rrule
         FROM events
         WHERE user_id = ?1 AND deleted_at IS NULL AND rrule IS NULL
           AND (
             (all_day = 0 AND start_utc < ?3 AND end_utc > ?2)
             OR (all_day = 1 AND start_local < ?5 AND end_local > ?4)
           )
         ORDER BY start_utc, title",
    )?;
    let rows = statement.query_map(
        params![
            user_id,
            format_utc(start),
            format_utc(end),
            start_date,
            end_date
        ],
        row_to_event,
    )?;
    events.extend(rows.collect::<rusqlite::Result<Vec<_>>>()?);

    // Eventos recurrentes: se expanden por la zona del evento y se aplican
    // EXDATE y excepciones por instancia.
    let mut recurring_statement = conn.prepare(
        "SELECT id, calendar_id, title, description, location, url,
                start_utc, end_utc, start_local, end_local, all_day, timezone, status, rrule
         FROM events
         WHERE user_id = ?1 AND deleted_at IS NULL AND rrule IS NOT NULL
         ORDER BY start_utc, title",
    )?;
    let recurring = recurring_statement
        .query_map([&user_id], row_to_event)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    for master in recurring {
        let exdates = load_exdates(conn, &user_id, &master.id)?;
        let overrides = load_overrides(conn, &user_id, &master)?;
        events.extend(expand_recurring(
            &master,
            start,
            end,
            &start_date,
            &end_date,
            &exdates,
            &overrides,
        )?);
    }

    events.sort_by(|left, right| {
        left.start
            .cmp(&right.start)
            .then_with(|| left.title.cmp(&right.title))
    });
    Ok(events)
}

fn load_exdates(
    conn: &Connection,
    user_id: &str,
    event_id: &str,
) -> Result<std::collections::HashSet<String>, ServiceError> {
    let mut statement = conn.prepare(
        "SELECT occurrence_local FROM event_exdates
         WHERE event_id = ?1 AND user_id = ?2",
    )?;
    let rows = statement.query_map(params![event_id, user_id], |row| row.get::<_, String>(0))?;
    Ok(rows.collect::<rusqlite::Result<std::collections::HashSet<_>>>()?)
}

fn load_overrides(
    conn: &Connection,
    user_id: &str,
    master: &Event,
) -> Result<std::collections::HashMap<String, Event>, ServiceError> {
    let mut statement = conn.prepare(
        "SELECT occurrence_local, calendar_id, title, description, location, url,
                start_utc, end_utc, start_local, end_local, all_day, timezone, status
         FROM event_overrides
         WHERE event_id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
    )?;
    let rows = statement.query_map(params![master.id, user_id], |row| {
        let occurrence_local: String = row.get(0)?;
        Ok((
            occurrence_local.clone(),
            Event {
                id: master.id.clone(),
                occurrence_id: occurrence_local,
                recurring: true,
                rrule: master.rrule.clone(),
                calendar_id: row.get(1)?,
                title: row.get(2)?,
                description: row.get(3)?,
                location: row.get(4)?,
                url: row.get(5)?,
                start: if row.get::<_, i64>(10)? != 0 {
                    row.get::<_, String>(8)?
                } else {
                    row.get::<_, String>(6)?
                },
                end: if row.get::<_, i64>(10)? != 0 {
                    row.get::<_, String>(9)?
                } else {
                    row.get::<_, String>(7)?
                },
                start_local: row.get(8)?,
                end_local: row.get(9)?,
                all_day: row.get::<_, i64>(10)? != 0,
                timezone: row.get(11)?,
                status: row.get(12)?,
                series_calendar_id: master.series_calendar_id.clone(),
                series_timezone: master.series_timezone.clone(),
                series_all_day: master.series_all_day,
                series_start_local: master.series_start_local.clone(),
                series_end_local: master.series_end_local.clone(),
                series_title: master.series_title.clone(),
                series_description: master.series_description.clone(),
                series_location: master.series_location.clone(),
                series_url: master.series_url.clone(),
                series_status: master.series_status.clone(),
            },
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<std::collections::HashMap<_, _>>>()?)
}

fn event_bounds(event: &Event) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    if event.all_day {
        let start = parse_date(&event.start_local).ok()?.and_hms_opt(0, 0, 0)?;
        let end = parse_date(&event.end_local).ok()?.and_hms_opt(0, 0, 0)?;
        Some((Utc.from_utc_datetime(&start), Utc.from_utc_datetime(&end)))
    } else {
        let start = DateTime::parse_from_rfc3339(&event.start)
            .ok()?
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339(&event.end)
            .ok()?
            .with_timezone(&Utc);
        Some((start, end))
    }
}

fn event_overlaps(
    event: &Event,
    range_start: DateTime<Utc>,
    range_end: DateTime<Utc>,
    range_start_date: &str,
    range_end_date: &str,
) -> bool {
    if event.all_day {
        event.start_local.as_str() < range_end_date && event.end_local.as_str() > range_start_date
    } else {
        event_bounds(event)
            .map(|(start, end)| start < range_end && end > range_start)
            .unwrap_or(false)
    }
}

fn expand_recurring(
    master: &Event,
    range_start: DateTime<Utc>,
    range_end: DateTime<Utc>,
    range_start_date: &str,
    range_end_date: &str,
    exdates: &std::collections::HashSet<String>,
    overrides: &std::collections::HashMap<String, Event>,
) -> Result<Vec<Event>, ServiceError> {
    let timezone: Tz = master
        .timezone
        .parse()
        .map_err(|_| ServiceError::InvalidTimezone(master.timezone.clone()))?;

    let start_local = if master.all_day {
        parse_date(&master.start_local)?
            .and_hms_opt(0, 0, 0)
            .ok_or(ServiceError::InvalidEventTime)?
    } else {
        parse_local_datetime(&master.start_local)?
    };
    let end_local = if master.all_day {
        parse_date(&master.end_local)?
            .and_hms_opt(0, 0, 0)
            .ok_or(ServiceError::InvalidEventTime)?
    } else {
        parse_local_datetime(&master.end_local)?
    };
    let duration = end_local - start_local;
    let duration_days = duration.num_days().max(0) + 1;
    let base_duration_utc = if master.all_day {
        chrono::Duration::zero()
    } else {
        let base_start = DateTime::parse_from_rfc3339(&master.start)
            .map_err(|_| ServiceError::InvalidEventTime)?
            .with_timezone(&Utc);
        let base_end = DateTime::parse_from_rfc3339(&master.end)
            .map_err(|_| ServiceError::InvalidEventTime)?
            .with_timezone(&Utc);
        base_end - base_start
    };

    // Para todo el día se ancla a mediodía: la medianoche local puede no
    // existir en zonas con cambio de hora a las 00:00.
    let rule_anchor = if master.all_day {
        start_local + chrono::Duration::hours(12)
    } else {
        start_local
    };
    let dt_start = to_rrule_tz(timezone, rule_anchor).ok_or(ServiceError::InvalidEventTime)?;
    let rule_text = master
        .rrule
        .as_deref()
        .ok_or_else(|| ServiceError::InvalidRecurrence("falta la regla".into()))?;
    let unvalidated: RRule<Unvalidated> = rule_text
        .parse()
        .map_err(|error: rrule::RRuleError| ServiceError::InvalidRecurrence(error.to_string()))?;
    let validated = unvalidated
        .validate(dt_start)
        .map_err(|error| ServiceError::InvalidRecurrence(error.to_string()))?;

    let padding = chrono::Duration::days(duration_days);
    let rule_timezone: rrule::Tz = timezone.into();
    let search_start = range_start.with_timezone(&rule_timezone) - padding;
    let search_end = range_end.with_timezone(&rule_timezone) + padding;
    let result = RRuleSet::new(dt_start)
        .rrule(validated)
        .after(search_start)
        .before(search_end)
        .all(MAX_OCCURRENCES + 1);

    if result.dates.len() > MAX_OCCURRENCES as usize {
        return Err(ServiceError::RecurrenceTooLarge);
    }

    let mut output = Vec::new();
    let mut generated = std::collections::HashSet::new();

    for occurrence in &result.dates {
        let local = occurrence.naive_local();
        let key = if master.all_day {
            local.date().format("%Y-%m-%d").to_string()
        } else {
            format_local(local)
        };
        generated.insert(key.clone());
        if exdates.contains(&key) {
            continue;
        }

        let event = if let Some(override_event) = overrides.get(&key) {
            let mut value = override_event.clone();
            value.occurrence_id = key.clone();
            value.recurring = true;
            value.rrule = master.rrule.clone();
            value
        } else {
            let (start_utc, end_utc, start_display, end_display) = if master.all_day {
                let start_date = local.date();
                let end_date = start_date + chrono::Duration::days(duration.num_days());
                let start_midnight = start_date
                    .and_hms_opt(0, 0, 0)
                    .ok_or(ServiceError::InvalidEventTime)?;
                let end_midnight = end_date
                    .and_hms_opt(0, 0, 0)
                    .ok_or(ServiceError::InvalidEventTime)?;
                (
                    format_utc(Utc.from_utc_datetime(&start_midnight)),
                    format_utc(Utc.from_utc_datetime(&end_midnight)),
                    start_date.format("%Y-%m-%d").to_string(),
                    end_date.format("%Y-%m-%d").to_string(),
                )
            } else {
                let occurrence_end = local + duration;
                let Some(start_utc) = to_utc(timezone, local) else {
                    // La hora de inicio cae en un hueco de DST: se omite esta
                    // ocurrencia en lugar de romper toda la consulta.
                    continue;
                };
                // Si el fin cae en el hueco, se conserva la duración real y el
                // valor local se deriva del instante UTC resultante.
                let end_utc =
                    to_utc(timezone, occurrence_end).unwrap_or(start_utc + base_duration_utc);
                let start_display = format_local(start_utc.with_timezone(&timezone).naive_local());
                let end_display = format_local(end_utc.with_timezone(&timezone).naive_local());
                (
                    format_utc(start_utc),
                    format_utc(end_utc),
                    start_display,
                    end_display,
                )
            };

            Event {
                id: master.id.clone(),
                occurrence_id: key.clone(),
                recurring: true,
                rrule: master.rrule.clone(),
                calendar_id: master.calendar_id.clone(),
                title: master.title.clone(),
                description: master.description.clone(),
                location: master.location.clone(),
                url: master.url.clone(),
                start: if master.all_day {
                    start_display.clone()
                } else {
                    start_utc
                },
                end: if master.all_day {
                    end_display.clone()
                } else {
                    end_utc
                },
                start_local: start_display,
                end_local: end_display,
                all_day: master.all_day,
                timezone: master.timezone.clone(),
                status: master.status.clone(),
                series_calendar_id: master.series_calendar_id.clone(),
                series_timezone: master.series_timezone.clone(),
                series_all_day: master.series_all_day,
                series_start_local: master.series_start_local.clone(),
                series_end_local: master.series_end_local.clone(),
                series_title: master.series_title.clone(),
                series_description: master.series_description.clone(),
                series_location: master.series_location.clone(),
                series_url: master.series_url.clone(),
                series_status: master.series_status.clone(),
            }
        };

        if event_overlaps(
            &event,
            range_start,
            range_end,
            range_start_date,
            range_end_date,
        ) {
            output.push(event);
        }
    }

    // Una excepción puede mover una instancia desde fuera del rango hacia
    // dentro. Se añaden las que no se generaron en esta expansión.
    for (key, override_event) in overrides {
        if generated.contains(key) || exdates.contains(key) {
            continue;
        }
        if event_overlaps(
            override_event,
            range_start,
            range_end,
            range_start_date,
            range_end_date,
        ) {
            let mut value = override_event.clone();
            value.occurrence_id = key.clone();
            value.recurring = true;
            value.rrule = master.rrule.clone();
            output.push(value);
        }
    }

    Ok(output)
}

fn get_event_for_user(
    conn: &Connection,
    user_id: &str,
    id: &str,
) -> Result<Option<Event>, ServiceError> {
    conn.query_row(
        "SELECT id, calendar_id, title, description, location, url,
                start_utc, end_utc, start_local, end_local, all_day, timezone, status, rrule
         FROM events WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
        params![id, user_id],
        row_to_event,
    )
    .optional()
    .map_err(Into::into)
}

fn get_event(conn: &Connection, id: &str) -> Result<Option<Event>, ServiceError> {
    let Some(user_id) = local_user_id(conn)? else {
        return Ok(None);
    };
    get_event_for_user(conn, &user_id, id)
}

pub fn create_event(conn: &mut Connection, input: &EventInput) -> Result<Event, ServiceError> {
    let tx = conn.transaction()?;
    let user_id = local_user_id(&tx)?.ok_or(ServiceError::NotOnboarded)?;
    let stored = normalize_event(&tx, &user_id, input)?;
    let id = Uuid::now_v7().to_string();
    let timestamp = now();

    tx.execute(
        "INSERT INTO events
            (id, user_id, calendar_id, title, description, location, url,
             start_utc, end_utc, start_local, end_local, timezone, all_day, status, rrule, uid,
             created_at, updated_at, revision, origin)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?17, 1, 'local')",
        params![
            id,
            user_id,
            input.calendar_id,
            stored.title,
            stored.description,
            stored.location,
            stored.url,
            stored.start_utc,
            stored.end_utc,
            stored.start_local,
            stored.end_local,
            stored.timezone,
            i64::from(stored.all_day),
            stored.status,
            stored.rrule,
            stored.uid,
            timestamp
        ],
    )?;
    tx.commit()?;

    get_event(conn, &id)?.ok_or(ServiceError::EventNotFound)
}

pub fn update_event(
    conn: &mut Connection,
    id: &str,
    input: &EventInput,
) -> Result<Event, ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let previous = get_event(conn, id)?.ok_or(ServiceError::EventNotFound)?;
    let stored = normalize_event(conn, &user_id, input)?;
    let recurrence_changed = previous.rrule != stored.rrule
        || previous.start_local != stored.start_local
        || previous.end_local != stored.end_local
        || previous.timezone != stored.timezone
        || previous.all_day != stored.all_day;

    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE events
         SET calendar_id = ?2, title = ?3, description = ?4, location = ?5, url = ?6,
             start_utc = ?7, end_utc = ?8, start_local = ?9, end_local = ?10,
             timezone = ?11, all_day = ?12, status = ?13, rrule = ?14,
             uid = COALESCE(?15, uid),
             revision = revision + 1, updated_at = ?16
         WHERE id = ?1 AND user_id = ?17 AND deleted_at IS NULL",
        params![
            id,
            input.calendar_id,
            stored.title,
            stored.description,
            stored.location,
            stored.url,
            stored.start_utc,
            stored.end_utc,
            stored.start_local,
            stored.end_local,
            stored.timezone,
            i64::from(stored.all_day),
            stored.status,
            stored.rrule,
            stored.uid,
            now(),
            user_id
        ],
    )?;
    if updated == 0 {
        return Err(ServiceError::EventNotFound);
    }

    // Si cambia la regla o el ancla temporal, las claves de ocurrencia dejan
    // de ser válidas y las excepciones quedarían huérfanas. Si solo cambian
    // título/textos, se conservan.
    if recurrence_changed {
        tx.execute("DELETE FROM event_overrides WHERE event_id = ?1", [id])?;
        tx.execute("DELETE FROM event_exdates WHERE event_id = ?1", [id])?;
    }

    tx.commit()?;

    get_event(conn, id)?.ok_or(ServiceError::EventNotFound)
}

fn stored_to_event(
    master: &Event,
    occurrence_id: &str,
    calendar_id: &str,
    stored: StoredEvent,
) -> Event {
    Event {
        id: master.id.clone(),
        occurrence_id: occurrence_id.to_string(),
        recurring: master.recurring,
        rrule: master.rrule.clone(),
        calendar_id: calendar_id.to_string(),
        title: stored.title,
        description: stored.description,
        location: stored.location,
        url: stored.url,
        start: if stored.all_day {
            stored.start_local.clone()
        } else {
            stored.start_utc.clone()
        },
        end: if stored.all_day {
            stored.end_local.clone()
        } else {
            stored.end_utc.clone()
        },
        start_local: stored.start_local,
        end_local: stored.end_local,
        all_day: stored.all_day,
        timezone: stored.timezone,
        status: stored.status,
        series_calendar_id: master.series_calendar_id.clone(),
        series_timezone: master.series_timezone.clone(),
        series_all_day: master.series_all_day,
        series_start_local: master.series_start_local.clone(),
        series_end_local: master.series_end_local.clone(),
        series_title: master.series_title.clone(),
        series_description: master.series_description.clone(),
        series_location: master.series_location.clone(),
        series_url: master.series_url.clone(),
        series_status: master.series_status.clone(),
    }
}

fn occurrence_exists(master: &Event, occurrence_id: &str) -> bool {
    let timezone: Tz = match master.timezone.parse() {
        Ok(value) => value,
        Err(_) => return false,
    };
    let local = if master.all_day {
        match parse_date(occurrence_id) {
            Ok(date) => match date.and_hms_opt(0, 0, 0) {
                Some(value) => value,
                None => return false,
            },
            Err(_) => return false,
        }
    } else {
        match parse_local_datetime(occurrence_id) {
            Ok(value) => value,
            Err(_) => return false,
        }
    };

    let search_start = match to_utc(timezone, local - chrono::Duration::days(1)) {
        Some(value) => value,
        None => return false,
    };
    let search_end = match to_utc(timezone, local + chrono::Duration::days(2)) {
        Some(value) => value,
        None => return false,
    };

    let search_start_date = (local - chrono::Duration::days(1))
        .date()
        .format("%Y-%m-%d")
        .to_string();
    let search_end_date = (local + chrono::Duration::days(2))
        .date()
        .format("%Y-%m-%d")
        .to_string();

    expand_recurring(
        master,
        search_start,
        search_end,
        &search_start_date,
        &search_end_date,
        &std::collections::HashSet::new(),
        &std::collections::HashMap::new(),
    )
    .map(|events| {
        events
            .iter()
            .any(|event| event.occurrence_id == occurrence_id)
    })
    .unwrap_or(false)
}

pub fn update_event_occurrence(
    conn: &mut Connection,
    event_id: &str,
    occurrence_id: &str,
    input: &EventInput,
) -> Result<Event, ServiceError> {
    let occurrence_id = occurrence_id.trim();
    if occurrence_id.is_empty() {
        return Err(ServiceError::InvalidOccurrence);
    }

    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let master = get_event(conn, event_id)?.ok_or(ServiceError::EventNotFound)?;
    if !master.recurring || !occurrence_exists(&master, occurrence_id) {
        return Err(ServiceError::InvalidOccurrence);
    }

    // Una excepción no modifica la regla: no se valida el RRULE del maestro
    // contra la nueva fecha de la instancia (rompería UNTIL/COUNT).
    let mut override_input = input.clone();
    override_input.rrule = None;
    let stored = normalize_event(conn, &user_id, &override_input)?;
    let previous: Option<(String, String, i64, String, String)> = conn
        .query_row(
            "SELECT start_local, end_local, all_day, timezone, status
             FROM event_overrides
             WHERE event_id = ?1 AND occurrence_local = ?2 AND deleted_at IS NULL",
            params![event_id, occurrence_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    let timing_changed = match previous {
        Some((start, end, all_day, timezone, status)) => {
            start != stored.start_local
                || end != stored.end_local
                || all_day != i64::from(stored.all_day)
                || timezone != stored.timezone
                || status == "cancelled"
                || stored.status == "cancelled"
        }
        None => {
            let current =
                get_event_occurrence(conn, event_id, occurrence_id, "", &master.timezone)?;
            current.start_local != stored.start_local
                || current.end_local != stored.end_local
                || current.all_day != stored.all_day
                || current.timezone != stored.timezone
                || stored.status == "cancelled"
        }
    };
    let timestamp = now();
    let override_id = Uuid::now_v7().to_string();

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO event_overrides
            (id, event_id, user_id, calendar_id, occurrence_local, title, description, location, url,
             start_utc, end_utc, start_local, end_local, timezone, all_day, status,
             created_at, updated_at, revision, origin)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?17, 1, 'local')
         ON CONFLICT (event_id, occurrence_local) DO UPDATE SET
             calendar_id = excluded.calendar_id,
             title = excluded.title,
             description = excluded.description,
             location = excluded.location,
             url = excluded.url,
             start_utc = excluded.start_utc,
             end_utc = excluded.end_utc,
             start_local = excluded.start_local,
             end_local = excluded.end_local,
             timezone = excluded.timezone,
             all_day = excluded.all_day,
             status = excluded.status,
             revision = revision + 1,
             updated_at = excluded.updated_at,
             deleted_at = NULL",
        params![
            override_id,
            event_id,
            user_id,
            input.calendar_id,
            occurrence_id,
            stored.title,
            stored.description,
            stored.location,
            stored.url,
            stored.start_utc,
            stored.end_utc,
            stored.start_local,
            stored.end_local,
            stored.timezone,
            i64::from(stored.all_day),
            stored.status,
            timestamp
        ],
    )?;
    tx.execute(
        "DELETE FROM event_exdates WHERE event_id = ?1 AND occurrence_local = ?2",
        params![event_id, occurrence_id],
    )?;
    if stored.status == "cancelled" {
        tx.execute(
            "DELETE FROM alarm_jobs
             WHERE event_id = ?1 AND occurrence_local = ?2
               AND state IN ('scheduled', 'snoozed')",
            params![event_id, occurrence_id],
        )?;
    } else if timing_changed {
        tx.execute(
            "DELETE FROM alarm_jobs
             WHERE event_id = ?1 AND occurrence_local = ?2 AND state = 'scheduled'",
            params![event_id, occurrence_id],
        )?;
    }
    tx.commit()?;

    Ok(stored_to_event(
        &master,
        occurrence_id,
        &input.calendar_id,
        stored,
    ))
}

pub fn delete_event_occurrence(
    conn: &mut Connection,
    event_id: &str,
    occurrence_id: &str,
) -> Result<(), ServiceError> {
    let occurrence_id = occurrence_id.trim();
    if occurrence_id.is_empty() {
        return Err(ServiceError::InvalidOccurrence);
    }

    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let master = get_event(conn, event_id)?.ok_or(ServiceError::EventNotFound)?;
    if !master.recurring || !occurrence_exists(&master, occurrence_id) {
        return Err(ServiceError::InvalidOccurrence);
    }

    let timestamp = now();
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO event_exdates (event_id, user_id, occurrence_local, created_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (event_id, occurrence_local) DO NOTHING",
        params![event_id, user_id, occurrence_id, timestamp],
    )?;
    tx.execute(
        "UPDATE event_overrides
         SET deleted_at = ?3, revision = revision + 1, updated_at = ?3
         WHERE event_id = ?1 AND occurrence_local = ?2 AND deleted_at IS NULL",
        params![event_id, occurrence_id, timestamp],
    )?;
    tx.execute(
        "DELETE FROM alarm_jobs WHERE event_id = ?1 AND occurrence_local = ?2",
        params![event_id, occurrence_id],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn delete_event(conn: &mut Connection, id: &str) -> Result<(), ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let timestamp = now();
    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE events
         SET deleted_at = ?2, revision = revision + 1, updated_at = ?2
         WHERE id = ?1 AND user_id = ?3 AND deleted_at IS NULL",
        params![id, timestamp, user_id],
    )?;
    if updated == 0 {
        return Err(ServiceError::EventNotFound);
    }
    tx.execute(
        "UPDATE event_overrides
         SET deleted_at = ?2, revision = revision + 1, updated_at = ?2
         WHERE event_id = ?1 AND deleted_at IS NULL",
        params![id, timestamp],
    )?;
    tx.execute("DELETE FROM event_exdates WHERE event_id = ?1", [id])?;
    tx.execute(
        "UPDATE reminders
         SET deleted_at = ?2, revision = revision + 1, updated_at = ?2
         WHERE event_id = ?1 AND deleted_at IS NULL",
        params![id, timestamp],
    )?;
    tx.execute("DELETE FROM alarm_jobs WHERE event_id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Tareas (F4)
// ---------------------------------------------------------------------------

struct StoredTask {
    uid: Option<String>,
    title: String,
    description: String,
    status: String,
    priority: i32,
    due_local: Option<String>,
}

fn clean_task_title(value: &str) -> Result<String, ServiceError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(ServiceError::InvalidTaskTitle);
    }
    if value.chars().count() > 200 {
        return Err(ServiceError::TaskTitleTooLong);
    }
    if value.chars().any(char::is_control) {
        return Err(ServiceError::InvalidTaskTitle);
    }
    Ok(value.to_string())
}

fn validate_task_status(status: &str) -> Result<&str, ServiceError> {
    match status.trim() {
        "pending" | "completed" | "cancelled" => Ok(status.trim()),
        _ => Err(ServiceError::InvalidTaskStatus),
    }
}

fn normalize_task(
    conn: &Connection,
    user_id: &str,
    input: &TaskInput,
) -> Result<StoredTask, ServiceError> {
    let title = clean_task_title(&input.title)?;
    let uid = clean_uid(input.uid.as_deref())?;
    let description = clean_event_text(&input.description, 4000, "la descripción", true)?;
    let status = validate_task_status(&input.status)?.to_string();
    if !(0..=3).contains(&input.priority) {
        return Err(ServiceError::InvalidTaskPriority);
    }

    let due_local = match input.due_local.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(raw) => {
            let date = NaiveDate::parse_from_str(raw, "%Y-%m-%d")
                .map_err(|_| ServiceError::InvalidTaskDue)?;
            if !(1900..=2200).contains(&date.year()) {
                return Err(ServiceError::InvalidTaskDue);
            }
            Some(date.format("%Y-%m-%d").to_string())
        }
    };

    let calendar_exists: i64 = conn.query_row(
        "SELECT count(*) FROM calendars
         WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
        params![input.calendar_id, user_id],
        |row| row.get(0),
    )?;
    if calendar_exists == 0 {
        return Err(ServiceError::CalendarNotFound);
    }

    Ok(StoredTask {
        uid,
        title,
        description,
        status,
        priority: input.priority,
        due_local,
    })
}

fn row_to_task(row: &rusqlite::Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        calendar_id: row.get(1)?,
        title: row.get(2)?,
        description: row.get(3)?,
        status: row.get(4)?,
        priority: row.get(5)?,
        due_local: row.get(6)?,
        completed_at: row.get(7)?,
    })
}

const TASK_COLUMNS: &str =
    "id, calendar_id, title, description, status, priority, due_local, completed_at";

pub fn list_tasks(conn: &Connection) -> Result<Vec<Task>, ServiceError> {
    let Some(user_id) = local_user_id(conn)? else {
        return Ok(Vec::new());
    };

    let mut statement = conn.prepare(&format!(
        "SELECT {TASK_COLUMNS}
         FROM tasks
         WHERE user_id = ?1 AND deleted_at IS NULL
         ORDER BY CASE status WHEN 'pending' THEN 0 WHEN 'cancelled' THEN 1 ELSE 2 END,
                  CASE WHEN due_local IS NULL THEN 1 ELSE 0 END,
                  due_local, priority DESC, title"
    ))?;
    let rows = statement.query_map([&user_id], row_to_task)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(Into::into)
}

fn get_task(conn: &Connection, id: &str) -> Result<Option<Task>, ServiceError> {
    let Some(user_id) = local_user_id(conn)? else {
        return Ok(None);
    };

    conn.query_row(
        &format!(
            "SELECT {TASK_COLUMNS}
             FROM tasks WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL"
        ),
        params![id, user_id],
        row_to_task,
    )
    .optional()
    .map_err(Into::into)
}

pub fn create_task(conn: &mut Connection, input: &TaskInput) -> Result<Task, ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let stored = normalize_task(conn, &user_id, input)?;
    let id = Uuid::now_v7().to_string();
    let timestamp = now();
    let completed_at = (stored.status == "completed").then(|| timestamp.clone());

    conn.execute(
        "INSERT INTO tasks
            (id, user_id, calendar_id, title, description, status, priority, due_local,
             completed_at, uid, created_at, updated_at, revision, origin)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, 1, 'local')",
        params![
            id,
            user_id,
            input.calendar_id,
            stored.title,
            stored.description,
            stored.status,
            stored.priority,
            stored.due_local,
            completed_at,
            stored.uid,
            timestamp
        ],
    )?;

    get_task(conn, &id)?.ok_or(ServiceError::TaskNotFound)
}

pub fn update_task(
    conn: &mut Connection,
    id: &str,
    input: &TaskInput,
) -> Result<Task, ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let stored = normalize_task(conn, &user_id, input)?;
    let timestamp = now();

    let updated = conn.execute(
        "UPDATE tasks
         SET calendar_id = ?2, title = ?3, description = ?4, status = ?5, priority = ?6,
             due_local = ?7,
             completed_at = CASE WHEN ?5 = 'completed' THEN COALESCE(completed_at, ?8)
                                 ELSE NULL END,
             uid = COALESCE(?10, uid),
             revision = revision + 1, updated_at = ?8
         WHERE id = ?1 AND user_id = ?9 AND deleted_at IS NULL",
        params![
            id,
            input.calendar_id,
            stored.title,
            stored.description,
            stored.status,
            stored.priority,
            stored.due_local,
            timestamp,
            user_id,
            stored.uid
        ],
    )?;
    if updated == 0 {
        return Err(ServiceError::TaskNotFound);
    }

    get_task(conn, id)?.ok_or(ServiceError::TaskNotFound)
}

pub fn set_task_status(
    conn: &mut Connection,
    id: &str,
    status: &str,
) -> Result<Task, ServiceError> {
    let status = validate_task_status(status)?;
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let timestamp = now();

    let updated = conn.execute(
        "UPDATE tasks
         SET status = ?2,
             completed_at = CASE WHEN ?2 = 'completed' THEN COALESCE(completed_at, ?3)
                                 ELSE NULL END,
             revision = revision + 1, updated_at = ?3
         WHERE id = ?1 AND user_id = ?4 AND deleted_at IS NULL",
        params![id, status, timestamp, user_id],
    )?;
    if updated == 0 {
        return Err(ServiceError::TaskNotFound);
    }

    get_task(conn, id)?.ok_or(ServiceError::TaskNotFound)
}

pub fn delete_task(conn: &mut Connection, id: &str) -> Result<(), ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let updated = conn.execute(
        "UPDATE tasks
         SET deleted_at = ?2, revision = revision + 1, updated_at = ?2
         WHERE id = ?1 AND user_id = ?3 AND deleted_at IS NULL",
        params![id, now(), user_id],
    )?;
    if updated == 0 {
        return Err(ServiceError::TaskNotFound);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Recordatorios y alarmas (F6)
// ---------------------------------------------------------------------------

const MAX_REMINDER_MINUTES: i32 = 40_320;
const ALARM_HORIZON_DAYS: i64 = 30;
const ALARM_CATCHUP_DAYS: i64 = 7;
const ALARM_RETENTION_DAYS: i64 = 90;

fn validate_reminder_minutes(minutes: i32) -> Result<(), ServiceError> {
    if !(0..=MAX_REMINDER_MINUTES).contains(&minutes) {
        return Err(ServiceError::InvalidReminder);
    }
    Ok(())
}

/// Devuelve la ocurrencia que corresponde a una alarma; si el evento no se
/// repite o no se indica ocurrencia, devuelve el maestro.
pub fn get_event_occurrence(
    conn: &Connection,
    event_id: &str,
    occurrence_local: &str,
    start_local: &str,
    timezone: &str,
) -> Result<Event, ServiceError> {
    let master = get_event(conn, event_id)?.ok_or(ServiceError::EventNotFound)?;
    let occurrence_local = occurrence_local.trim();
    if !master.recurring || occurrence_local.is_empty() {
        return Ok(master);
    }
    let key_date = parse_date(&occurrence_local[..10.min(occurrence_local.len())])?;
    let start_local = start_local.trim();
    let start_date = if start_local.len() >= 10 {
        parse_date(&start_local[..10]).unwrap_or(key_date)
    } else {
        key_date
    };
    let first = key_date.min(start_date);
    let last = key_date.max(start_date);
    let tz: Tz = timezone
        .parse()
        .map_err(|_| ServiceError::InvalidTimezone(timezone.to_string()))?;
    let range_start = first
        .and_hms_opt(0, 0, 0)
        .and_then(|local| to_utc(tz, local))
        .ok_or(ServiceError::InvalidEventTime)?
        - chrono::Duration::days(1);
    let range_end = last
        .and_hms_opt(0, 0, 0)
        .and_then(|local| to_utc(tz, local))
        .ok_or(ServiceError::InvalidEventTime)?
        + chrono::Duration::days(2);
    let events = list_events(
        conn,
        &format_utc(range_start),
        &format_utc(range_end),
        timezone,
    )?;
    let found = events.into_iter().find(|event| {
        event.id == event_id
            && (event.occurrence_id == occurrence_local
                || (!start_local.is_empty() && event.start_local.starts_with(start_local)))
    });
    match found {
        Some(event) => Ok(event),
        None if !start_local.is_empty() => Ok(master),
        None => Err(ServiceError::EventNotFound),
    }
}

pub fn list_event_reminders(
    conn: &Connection,
    event_id: &str,
) -> Result<Vec<Reminder>, ServiceError> {
    let Some(user_id) = local_user_id(conn)? else {
        return Ok(Vec::new());
    };
    let exists: i64 = conn.query_row(
        "SELECT count(*) FROM events
         WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
        params![event_id, user_id],
        |row| row.get(0),
    )?;
    if exists == 0 {
        return Err(ServiceError::EventNotFound);
    }
    reminder_rows(conn, &user_id, event_id)
}

fn reminder_rows(
    conn: &Connection,
    user_id: &str,
    event_id: &str,
) -> Result<Vec<Reminder>, ServiceError> {
    let mut statement = conn.prepare(
        "SELECT id, event_id, minutes_before FROM reminders
         WHERE user_id = ?1 AND event_id = ?2 AND deleted_at IS NULL
         ORDER BY minutes_before, created_at, id",
    )?;
    let rows = statement.query_map(params![user_id, event_id], |row| {
        Ok(Reminder {
            id: row.get(0)?,
            event_id: row.get(1)?,
            minutes_before: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn set_event_reminders(
    conn: &mut Connection,
    event_id: &str,
    minutes: &[i32],
) -> Result<Vec<Reminder>, ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let event_exists: i64 = conn.query_row(
        "SELECT count(*) FROM events
         WHERE id = ?1 AND user_id = ?2 AND deleted_at IS NULL",
        params![event_id, user_id],
        |row| row.get(0),
    )?;
    if event_exists == 0 {
        return Err(ServiceError::EventNotFound);
    }

    let mut unique = std::collections::BTreeSet::new();
    for value in minutes {
        validate_reminder_minutes(*value)?;
        unique.insert(*value);
    }

    let existing = reminder_rows(conn, &user_id, event_id)?;
    let current: std::collections::BTreeMap<i32, Reminder> = existing
        .iter()
        .map(|reminder| (reminder.minutes_before, reminder.clone()))
        .collect();
    if existing.len() == unique.len() && unique.iter().all(|value| current.contains_key(value)) {
        return Ok(existing);
    }

    let timestamp = now();
    let tx = conn.transaction()?;
    let removed: Vec<String> = existing
        .iter()
        .filter(|reminder| {
            !unique.contains(&reminder.minutes_before)
                || current
                    .get(&reminder.minutes_before)
                    .is_some_and(|kept| kept.id != reminder.id)
        })
        .map(|reminder| reminder.id.clone())
        .collect();
    for reminder_id in &removed {
        tx.execute(
            "UPDATE reminders
             SET deleted_at = ?2, revision = revision + 1, updated_at = ?2
             WHERE id = ?1 AND user_id = ?3 AND deleted_at IS NULL",
            params![reminder_id, timestamp, user_id],
        )?;
        tx.execute(
            "DELETE FROM alarm_jobs WHERE reminder_id = ?1",
            [reminder_id],
        )?;
    }
    for value in &unique {
        if current.contains_key(value) {
            continue;
        }
        tx.execute(
            "INSERT INTO reminders
                (id, user_id, event_id, minutes_before, created_at, updated_at, revision, origin)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, 1, 'local')",
            params![
                Uuid::now_v7().to_string(),
                user_id,
                event_id,
                value,
                timestamp
            ],
        )?;
    }
    tx.commit()?;

    reminder_rows(conn, &user_id, event_id)
}

fn event_start_utc(event: &Event) -> Result<DateTime<Utc>, ServiceError> {
    if event.all_day {
        let timezone: Tz = event
            .timezone
            .parse()
            .map_err(|_| ServiceError::InvalidTimezone(event.timezone.clone()))?;
        let date = parse_date(&event.start_local)?;
        let local = date
            .and_hms_opt(0, 0, 0)
            .ok_or(ServiceError::InvalidEventTime)?;
        to_utc(timezone, local).ok_or(ServiceError::InvalidEventTime)
    } else {
        DateTime::parse_from_rfc3339(&event.start)
            .map(|value| value.with_timezone(&Utc))
            .map_err(|_| ServiceError::InvalidEventTime)
    }
}

/// Sincroniza los trabajos de los próximos 30 días y una semana de margen
/// para recuperar avisos tras suspensión. Solo crea trabajos nuevos si su
/// disparo es futuro o el recordatorio existía antes del disparo; los
/// trabajos ya existentes conservan su estado para no repetir notificaciones.
pub fn sync_alarm_jobs(conn: &mut Connection, now: DateTime<Utc>) -> Result<usize, ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let settings = read_settings(conn)?;
    let horizon = now + chrono::Duration::days(ALARM_HORIZON_DAYS);
    let range_start = now - chrono::Duration::days(ALARM_CATCHUP_DAYS);

    let mut reminders_by_event: std::collections::HashMap<String, Vec<(Reminder, DateTime<Utc>)>> =
        std::collections::HashMap::new();
    {
        let mut statement = conn.prepare(
            "SELECT id, event_id, minutes_before, created_at FROM reminders
             WHERE user_id = ?1 AND deleted_at IS NULL",
        )?;
        let rows = statement.query_map([&user_id], |row| {
            let created_at: String = row.get(3)?;
            Ok((
                Reminder {
                    id: row.get(0)?,
                    event_id: row.get(1)?,
                    minutes_before: row.get(2)?,
                },
                DateTime::parse_from_rfc3339(&created_at)
                    .map(|value| value.with_timezone(&Utc))
                    .unwrap_or(now),
            ))
        })?;
        for row in rows {
            let (reminder, created_at) = row?;
            reminders_by_event
                .entry(reminder.event_id.clone())
                .or_default()
                .push((reminder, created_at));
        }
    }

    if reminders_by_event.is_empty() {
        let tx = conn.transaction()?;
        cleanup_alarm_jobs(&tx, &user_id, now)?;
        tx.commit()?;
        return Ok(0);
    }

    let events = list_events(
        conn,
        &format_utc(range_start),
        &format_utc(horizon),
        &settings.timezone,
    )?;
    let mut desired: std::collections::HashMap<(String, String), (DateTime<Utc>, DateTime<Utc>)> =
        std::collections::HashMap::new();
    for event in events {
        if event.status == "cancelled" {
            continue;
        }
        let Some(reminders) = reminders_by_event.get(&event.id) else {
            continue;
        };
        let start = event_start_utc(&event)?;
        let occurrence = if event.recurring {
            event.occurrence_id.clone()
        } else {
            event.start_local.clone()
        };
        for (reminder, created_at) in reminders {
            let trigger = start - chrono::Duration::minutes(i64::from(reminder.minutes_before));
            desired.insert(
                (reminder.id.clone(), occurrence.clone()),
                (trigger, *created_at),
            );
        }
    }

    let existing = {
        let mut statement = conn.prepare(
            "SELECT id, reminder_id, occurrence_local, trigger_utc, state
             FROM alarm_jobs WHERE user_id = ?1",
        )?;
        let rows = statement.query_map([&user_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let existing_keys: std::collections::HashSet<(String, String)> = existing
        .iter()
        .map(|(_, reminder_id, occurrence, _, _)| (reminder_id.clone(), occurrence.clone()))
        .collect();

    let timestamp = format_utc(now);
    let tx = conn.transaction()?;
    let mut changed = 0;

    for (id, reminder_id, occurrence, trigger_utc, state) in &existing {
        let key = (reminder_id.clone(), occurrence.clone());
        match state.as_str() {
            "scheduled" => match desired.get(&key) {
                Some((trigger, _)) => {
                    let value = format_utc(*trigger);
                    if value != *trigger_utc {
                        tx.execute(
                            "UPDATE alarm_jobs
                             SET trigger_utc = ?2, updated_at = ?3,
                                 revision = revision + 1
                             WHERE id = ?1 AND state = 'scheduled'",
                            params![id, value, timestamp],
                        )?;
                        changed += 1;
                    }
                }
                None => {
                    tx.execute("DELETE FROM alarm_jobs WHERE id = ?1", [id])?;
                    changed += 1;
                }
            },
            "snoozed" if !desired.contains_key(&key) => {
                tx.execute("DELETE FROM alarm_jobs WHERE id = ?1", [id])?;
                changed += 1;
            }
            _ => {}
        }
    }

    for ((reminder_id, occurrence), (trigger, created_at)) in &desired {
        if existing_keys.contains(&(reminder_id.clone(), occurrence.clone())) {
            continue;
        }
        if *trigger < now && *created_at > *trigger {
            continue;
        }
        tx.execute(
            "INSERT INTO alarm_jobs
                (id, user_id, reminder_id, event_id, occurrence_local, trigger_utc,
                 state, created_at, updated_at, revision, origin)
             VALUES (?1, ?2, ?3,
                     (SELECT event_id FROM reminders WHERE id = ?3),
                     ?4, ?5, 'scheduled', ?6, ?6, 1, 'local')",
            params![
                Uuid::now_v7().to_string(),
                user_id,
                reminder_id,
                occurrence,
                format_utc(*trigger),
                timestamp
            ],
        )?;
        changed += 1;
    }

    cleanup_alarm_jobs(&tx, &user_id, now)?;
    tx.commit()?;
    Ok(changed)
}

fn cleanup_alarm_jobs(
    conn: &Connection,
    user_id: &str,
    now: DateTime<Utc>,
) -> Result<(), ServiceError> {
    conn.execute(
        "DELETE FROM alarm_jobs
         WHERE user_id = ?1 AND state IN ('scheduled', 'snoozed')
           AND (
             reminder_id NOT IN (SELECT id FROM reminders WHERE deleted_at IS NULL)
             OR event_id NOT IN (SELECT id FROM events WHERE deleted_at IS NULL)
           )",
        [user_id],
    )?;
    conn.execute(
        "DELETE FROM alarm_jobs
         WHERE user_id = ?1 AND state IN ('fired', 'dismissed', 'cancelled')
           AND updated_at < ?2",
        params![
            user_id,
            format_utc(now - chrono::Duration::days(ALARM_RETENTION_DAYS))
        ],
    )?;
    Ok(())
}

pub fn take_due_alarms(
    conn: &mut Connection,
    now: DateTime<Utc>,
) -> Result<Vec<AlarmNotification>, ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let timestamp = format_utc(now);
    let mut statement = conn.prepare(
        "SELECT a.id, a.event_id,
                COALESCE(o.title, e.title),
                COALESCE(o.start_local, a.occurrence_local),
                a.trigger_utc, a.occurrence_local
         FROM alarm_jobs a
         JOIN reminders r ON r.id = a.reminder_id
         JOIN events e ON e.id = a.event_id
         LEFT JOIN event_overrides o
           ON o.event_id = a.event_id
          AND o.occurrence_local = a.occurrence_local
          AND o.deleted_at IS NULL
         WHERE a.user_id = ?1 AND a.state IN ('scheduled', 'snoozed')
           AND a.trigger_utc <= ?2
           AND r.deleted_at IS NULL AND e.deleted_at IS NULL
           AND COALESCE(o.status, e.status) <> 'cancelled'
         ORDER BY a.trigger_utc, a.id
         LIMIT 20",
    )?;
    let rows = statement.query_map(params![user_id, timestamp], |row| {
        Ok(AlarmNotification {
            id: row.get(0)?,
            event_id: row.get(1)?,
            title: row.get(2)?,
            start_local: row.get(3)?,
            trigger_utc: row.get(4)?,
            occurrence_id: row.get(5)?,
        })
    })?;
    let alarms = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    drop(statement);

    if !alarms.is_empty() {
        let tx = conn.transaction()?;
        for alarm in &alarms {
            tx.execute(
                "UPDATE alarm_jobs
                 SET state = 'fired', fired_at = ?2, revision = revision + 1, updated_at = ?2
                 WHERE id = ?1 AND state IN ('scheduled', 'snoozed')",
                params![alarm.id, timestamp],
            )?;
        }
        tx.commit()?;
    }
    Ok(alarms)
}

pub fn snooze_alarm(conn: &mut Connection, id: &str, minutes: i32) -> Result<(), ServiceError> {
    snooze_alarm_at(conn, id, minutes, Utc::now())
}

pub(crate) fn snooze_alarm_at(
    conn: &mut Connection,
    id: &str,
    minutes: i32,
    now: DateTime<Utc>,
) -> Result<(), ServiceError> {
    if !(1..=1_440).contains(&minutes) {
        return Err(ServiceError::InvalidReminder);
    }
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let trigger = now + chrono::Duration::minutes(i64::from(minutes));
    let updated = conn.execute(
        "UPDATE alarm_jobs
         SET state = 'snoozed', trigger_utc = ?3, fired_at = NULL, attempts = 0,
             revision = revision + 1, updated_at = ?4
         WHERE id = ?1 AND user_id = ?2 AND state IN ('fired', 'scheduled', 'snoozed')",
        params![id, user_id, format_utc(trigger), format_utc(now)],
    )?;
    if updated == 0 {
        return Err(ServiceError::AlarmNotFound);
    }
    Ok(())
}

/// Reinicia el contador de fallos tras una notificación mostrada correctamente.
pub(crate) fn reset_alarm_attempts(conn: &Connection, id: &str) -> Result<(), ServiceError> {
    conn.execute("UPDATE alarm_jobs SET attempts = 0 WHERE id = ?1", [id])?;
    Ok(())
}

/// Reintenta una alarma cuya notificación no se pudo mostrar.
pub(crate) fn retry_alarm_at(
    conn: &mut Connection,
    id: &str,
    minutes: i32,
    now: DateTime<Utc>,
) -> Result<(), ServiceError> {
    if !(1..=1_440).contains(&minutes) {
        return Err(ServiceError::InvalidReminder);
    }
    let trigger = now + chrono::Duration::minutes(i64::from(minutes));
    conn.execute(
        "UPDATE alarm_jobs
         SET state = CASE WHEN attempts >= 2 THEN 'dismissed' ELSE 'snoozed' END,
             trigger_utc = ?2, fired_at = NULL, attempts = attempts + 1,
             revision = revision + 1, updated_at = ?3
         WHERE id = ?1 AND state = 'fired'",
        params![id, format_utc(trigger), format_utc(now)],
    )?;
    Ok(())
}

pub fn dismiss_alarm(conn: &mut Connection, id: &str) -> Result<(), ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let updated = conn.execute(
        "UPDATE alarm_jobs
         SET state = 'dismissed', revision = revision + 1, updated_at = ?3
         WHERE id = ?1 AND user_id = ?2 AND state IN ('fired', 'scheduled', 'snoozed')",
        params![id, user_id, now()],
    )?;
    if updated == 0 {
        return Err(ServiceError::AlarmNotFound);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Búsqueda (F4)
// ---------------------------------------------------------------------------

const MAX_SEARCH_RESULTS: usize = 50;
const MAX_SEARCH_MATCHES: usize = 10_000;

struct EventSearchWindow<'a> {
    user_id: &'a str,
    calendar_filter: Option<&'a str>,
    date_filter: Option<(NaiveDate, NaiveDate)>,
    range_start: Option<DateTime<Utc>>,
    range_end: Option<DateTime<Utc>>,
    range_start_date: &'a str,
    range_end_date: &'a str,
}

fn parse_search_date(value: Option<&str>) -> Result<Option<NaiveDate>, ServiceError> {
    let Some(raw) = value.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| ServiceError::InvalidSearchDate)
}

/// Convierte el texto libre en una consulta FTS5 segura.
///
/// Cada palabra se busca como prefijo y todas deben aparecer. Los signos de
/// puntuación y las comillas del usuario se descartan, así que la sintaxis
/// interna de FTS5 nunca llega a ejecutarse.
fn fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split(|character: char| !character.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| format!("\"{}\"*", token.to_lowercase()))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

/// IDs de eventos que coinciden con FTS y ya cumplen los filtros que se
/// pueden evaluar en SQL (calendario y fechas de eventos simples).
fn fts_event_ids(
    conn: &Connection,
    matcher: &str,
    window: &EventSearchWindow<'_>,
) -> Result<Vec<String>, ServiceError> {
    let mut statement = conn.prepare(
        "SELECT search_index.entity_id
         FROM search_index
         JOIN events e ON e.id = search_index.entity_id
         WHERE search_index MATCH ?1 AND search_index.kind = 'event'
           AND e.user_id = ?2 AND e.deleted_at IS NULL
           AND (
             ?3 IS NULL
             OR e.calendar_id = ?3
             OR (?4 = 1 AND EXISTS (
                   SELECT 1 FROM event_overrides o
                   WHERE o.event_id = e.id AND o.calendar_id = ?3
                     AND o.deleted_at IS NULL
                 ))
           )
           AND (
             ?4 = 0
             OR e.rrule IS NOT NULL
             OR (e.all_day = 0 AND e.start_utc < ?6 AND e.end_utc > ?5)
             OR (e.all_day = 1 AND e.start_local < ?8 AND e.end_local > ?7)
           )
         ORDER BY rank
         LIMIT ?9",
    )?;
    let rows = statement.query_map(
        params![
            matcher,
            window.user_id,
            window.calendar_filter,
            i64::from(window.date_filter.is_some()),
            window.range_start.map(format_utc),
            window.range_end.map(format_utc),
            window.range_start_date,
            window.range_end_date,
            MAX_SEARCH_MATCHES as i64
        ],
        |row| row.get::<_, String>(0),
    )?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// IDs de tareas que coinciden con FTS y ya cumplen calendario y vencimiento.
fn fts_task_ids(
    conn: &Connection,
    matcher: &str,
    user_id: &str,
    calendar_filter: Option<&str>,
    date_filter: Option<(NaiveDate, NaiveDate)>,
) -> Result<Vec<String>, ServiceError> {
    let (start_date, end_date) = match date_filter {
        Some((start, end)) => (
            Some(start.format("%Y-%m-%d").to_string()),
            Some(end.format("%Y-%m-%d").to_string()),
        ),
        None => (None, None),
    };
    let mut statement = conn.prepare(
        "SELECT search_index.entity_id
         FROM search_index
         JOIN tasks t ON t.id = search_index.entity_id
         WHERE search_index MATCH ?1 AND search_index.kind = 'task'
           AND t.user_id = ?2 AND t.deleted_at IS NULL
           AND (?3 IS NULL OR t.calendar_id = ?3)
           AND (
             ?4 = 0
             OR (t.due_local IS NOT NULL AND t.due_local >= ?5 AND t.due_local <= ?6)
           )
         ORDER BY rank
         LIMIT ?7",
    )?;
    let rows = statement.query_map(
        params![
            matcher,
            user_id,
            calendar_filter,
            i64::from(date_filter.is_some()),
            start_date,
            end_date,
            MAX_SEARCH_MATCHES as i64
        ],
        |row| row.get::<_, String>(0),
    )?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// Determina si una serie finita terminó antes del inicio del rango.
///
/// Es una cota segura: solo se descarta cuando la regla tiene `UNTIL` o un
/// `COUNT` con frecuencia simple y sin componentes `BY*`. En los demás casos
/// se devuelve `false` y la serie se expande como siempre.
fn rule_ended_before(master: &Event, range_start: DateTime<Utc>, range_start_date: &str) -> bool {
    let Some(rule) = master.rrule.as_deref() else {
        return false;
    };
    let Ok(timezone) = master.timezone.parse::<Tz>() else {
        return false;
    };
    let range_local = range_start.with_timezone(&timezone).naive_local();

    let start_local = if master.all_day {
        let Ok(date) = parse_date(&master.start_local) else {
            return false;
        };
        let Some(start) = date.and_hms_opt(0, 0, 0) else {
            return false;
        };
        start
    } else {
        match parse_local_datetime(&master.start_local) {
            Ok(start) => start,
            Err(_) => return false,
        }
    };
    let end_local = if master.all_day {
        match parse_date(&master.end_local) {
            Ok(date) => date.and_hms_opt(0, 0, 0).unwrap_or(start_local),
            Err(_) => return false,
        }
    } else {
        match parse_local_datetime(&master.end_local) {
            Ok(end) => end,
            Err(_) => return false,
        }
    };
    let duration = end_local - start_local;

    let mut properties = std::collections::HashMap::new();
    for part in rule.split(';') {
        if let Some((key, value)) = part.split_once('=') {
            properties.insert(key.to_ascii_uppercase(), value.to_string());
        }
    }

    // UNTIL: la última ocurrencia no puede empezar después de ese instante.
    if let Some(until) = properties.get("UNTIL") {
        let Some(bound) = parse_rule_until(until, &timezone) else {
            return false;
        };
        let last_end = bound + duration;
        return if master.all_day {
            let last_date = last_end.format("%Y-%m-%d").to_string();
            last_date.as_str() <= range_start_date
        } else {
            last_end < range_local
        };
    }

    let Some(count) = properties
        .get("COUNT")
        .and_then(|value| value.parse::<i64>().ok())
    else {
        return false;
    };
    if count < 1 || properties.keys().any(|key| key.starts_with("BY")) {
        return false;
    }
    let Some(frequency) = properties.get("FREQ").map(String::as_str) else {
        return false;
    };
    let interval = properties
        .get("INTERVAL")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1)
        .max(1);
    let steps = (count.saturating_sub(1)).saturating_mul(i64::from(interval));
    let last_start = match frequency {
        "DAILY" => start_local.checked_add_signed(chrono::Duration::days(steps)),
        "WEEKLY" => start_local.checked_add_signed(chrono::Duration::weeks(steps)),
        // Mensual/anual no se optimizan con aritmética de meses: COUNT puede
        // saltar meses sin el día (31 de enero → 31 de marzo).
        _ => None,
    };
    let Some(last_start) = last_start else {
        return false;
    };
    let last_end = last_start + duration;
    if master.all_day {
        let last_date = last_end.format("%Y-%m-%d").to_string();
        last_date.as_str() <= range_start_date
    } else {
        last_end < range_local
    }
}

fn parse_rule_until(value: &str, timezone: &Tz) -> Option<NaiveDateTime> {
    if let Ok(utc) = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%SZ") {
        return Some(utc.and_utc().with_timezone(timezone).naive_local());
    }
    for format in ["%Y%m%dT%H%M%S", "%Y%m%dT%H%M"] {
        if let Ok(local) = NaiveDateTime::parse_from_str(value, format) {
            return Some(local);
        }
    }
    NaiveDate::parse_from_str(value, "%Y%m%d")
        .ok()
        .and_then(|date| date.and_hms_opt(23, 59, 59))
}

fn local_day_start_utc(timezone: Tz, date: NaiveDate) -> Option<DateTime<Utc>> {
    (0..4).find_map(|hour| {
        let local = date.and_hms_opt(hour, 0, 0)?;
        to_utc(timezone, local)
    })
}

fn sort_event_results(events: &mut [Event]) {
    events.sort_by(|left, right| {
        left.start
            .cmp(&right.start)
            .then_with(|| left.title.cmp(&right.title))
    });
}

fn sort_task_results(tasks: &mut [Task]) {
    use std::cmp::Ordering;

    fn status_rank(status: &str) -> i32 {
        match status {
            "pending" => 0,
            "cancelled" => 1,
            _ => 2,
        }
    }

    tasks.sort_by(|left, right| {
        status_rank(&left.status)
            .cmp(&status_rank(&right.status))
            .then_with(|| match (&left.due_local, &right.due_local) {
                (Some(left), Some(right)) => left.cmp(right),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            })
            .then_with(|| right.priority.cmp(&left.priority))
            .then_with(|| left.title.cmp(&right.title))
    });
}

fn task_is_in_filters(
    task: &Task,
    calendar_filter: Option<&str>,
    date_filter: Option<(NaiveDate, NaiveDate)>,
) -> bool {
    if let Some(calendar_id) = calendar_filter
        && task.calendar_id != calendar_id
    {
        return false;
    }
    match (&task.due_local, date_filter) {
        (_, None) => true,
        (None, Some(_)) => false,
        (Some(due), Some((start, end))) => {
            let due = due.as_str();
            due >= start.format("%Y-%m-%d").to_string().as_str()
                && due <= end.format("%Y-%m-%d").to_string().as_str()
        }
    }
}

pub fn search(
    conn: &Connection,
    query: &str,
    calendar_id: Option<&str>,
    start: Option<&str>,
    end: Option<&str>,
    timezone: &str,
) -> Result<SearchResults, ServiceError> {
    let user_id = local_user_id(conn)?.ok_or(ServiceError::NotOnboarded)?;
    let timezone_text = clean_timezone(timezone)?;
    let timezone: Tz = timezone_text
        .parse()
        .map_err(|_| ServiceError::InvalidTimezone(timezone_text.clone()))?;
    let calendar_filter = calendar_id.map(str::trim).filter(|value| !value.is_empty());
    let start_date = parse_search_date(start)?;
    let end_date = parse_search_date(end)?;
    if start_date.is_some() != end_date.is_some() {
        return Err(ServiceError::InvalidSearchDate);
    }
    let date_filter = match (start_date, end_date) {
        (Some(start), Some(end)) if start <= end => Some((start, end)),
        (Some(_), Some(_)) => return Err(ServiceError::InvalidSearchDate),
        _ => None,
    };

    let matcher = fts_query(query);
    if matcher.is_none() && calendar_filter.is_none() && date_filter.is_none() {
        return Ok(SearchResults {
            events: Vec::new(),
            tasks: Vec::new(),
        });
    }

    let (range_start, range_end, range_start_date, range_end_date) =
        if let Some((start, end)) = date_filter {
            let range_start =
                local_day_start_utc(timezone, start).ok_or(ServiceError::InvalidSearchDate)?;
            let exclusive_end = end.succ_opt().ok_or(ServiceError::InvalidSearchDate)?;
            let range_end = local_day_start_utc(timezone, exclusive_end)
                .ok_or(ServiceError::InvalidSearchDate)?;
            (
                Some(range_start),
                Some(range_end),
                start.format("%Y-%m-%d").to_string(),
                exclusive_end.format("%Y-%m-%d").to_string(),
            )
        } else {
            (None, None, String::new(), String::new())
        };

    // Eventos: se parte de los maestros y, si hay filtro de fechas, se
    // devuelve la primera ocurrencia que cae en el rango.
    let mut events: Vec<Event> = Vec::new();
    let mut masters: Vec<Event> = Vec::new();
    // Una serie terminada puede tener una ocurrencia movida al rango; esas
    // series no se descartan por la cota del RRULE. Solo interesan las
    // excepciones que solapan el rango de fechas.
    let overridden_event_ids: std::collections::HashSet<String> = if date_filter.is_some() {
        let mut statement = conn.prepare(
            "SELECT DISTINCT event_id FROM event_overrides
             WHERE user_id = ?1 AND deleted_at IS NULL
               AND (
                 (all_day = 0 AND start_utc < ?3 AND end_utc > ?2)
                 OR (all_day = 1 AND start_local < ?5 AND end_local > ?4)
               )",
        )?;
        let rows = statement.query_map(
            params![
                user_id,
                range_start.map(format_utc),
                range_end.map(format_utc),
                range_start_date,
                range_end_date
            ],
            |row| row.get::<_, String>(0),
        )?;
        rows.collect::<rusqlite::Result<_>>()?
    } else {
        std::collections::HashSet::new()
    };

    let event_window = EventSearchWindow {
        user_id: &user_id,
        calendar_filter,
        date_filter,
        range_start,
        range_end,
        range_start_date: &range_start_date,
        range_end_date: &range_end_date,
    };
    if let Some(matcher) = &matcher {
        for id in fts_event_ids(conn, matcher, &event_window)? {
            if let Some(event) = get_event_for_user(conn, &user_id, &id)? {
                masters.push(event);
            }
        }
    } else {
        // Si hay filtro de calendario y fechas, también hay que considerar
        // maestros de otros calendarios que tengan una excepción movida al
        // calendario filtrado. Así no se expanden series irrelevantes.
        let mut statement = conn.prepare(
            "SELECT e.id, e.calendar_id, e.title, e.description, e.location, e.url,
                    e.start_utc, e.end_utc, e.start_local, e.end_local, e.all_day,
                    e.timezone, e.status, e.rrule
             FROM events e
             WHERE e.user_id = ?1 AND e.deleted_at IS NULL
               AND (
                 ?2 IS NULL
                 OR e.calendar_id = ?2
                 OR (?3 = 1 AND EXISTS (
                       SELECT 1 FROM event_overrides o
                       WHERE o.event_id = e.id AND o.calendar_id = ?2
                         AND o.deleted_at IS NULL
                     ))
               )
             ORDER BY e.start_utc, e.title",
        )?;
        let allow_override = i64::from(date_filter.is_some());
        masters = statement
            .query_map(
                params![user_id, calendar_filter, allow_override],
                row_to_event,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
    }

    let matches_calendar = |calendar_id: &str| {
        calendar_filter
            .map(|filter| filter == calendar_id)
            .unwrap_or(true)
    };

    for master in masters {
        if events.len() >= MAX_SEARCH_RESULTS {
            break;
        }
        let (Some(range_start), Some(range_end)) = (range_start, range_end) else {
            if matches_calendar(&master.calendar_id) {
                events.push(master);
            }
            continue;
        };

        if master.recurring
            && !overridden_event_ids.contains(&master.id)
            && rule_ended_before(&master, range_start, &range_start_date)
        {
            continue;
        }

        if master.recurring {
            let exdates = load_exdates(conn, &user_id, &master.id)?;
            let overrides = load_overrides(conn, &user_id, &master)?;
            let occurrences = match expand_recurring(
                &master,
                range_start,
                range_end,
                &range_start_date,
                &range_end_date,
                &exdates,
                &overrides,
            ) {
                Ok(occurrences) => occurrences,
                // Una serie enorme en un rango muy amplio no debe abortar el
                // resto de la búsqueda; se omite esa serie.
                Err(ServiceError::RecurrenceTooLarge) => continue,
                Err(error) => return Err(error),
            };
            let mut occurrences = occurrences;
            occurrences.sort_by(|left, right| left.start.cmp(&right.start));
            if let Some(first) = occurrences
                .into_iter()
                .find(|occurrence| matches_calendar(&occurrence.calendar_id))
            {
                events.push(first);
            }
        } else if matches_calendar(&master.calendar_id)
            && event_overlaps(
                &master,
                range_start,
                range_end,
                &range_start_date,
                &range_end_date,
            )
        {
            events.push(master);
        }
    }
    sort_event_results(&mut events);
    events.truncate(MAX_SEARCH_RESULTS);

    // Tareas.
    let mut tasks: Vec<Task> = Vec::new();
    if let Some(matcher) = &matcher {
        for id in fts_task_ids(conn, matcher, &user_id, calendar_filter, date_filter)? {
            let Some(task) = get_task(conn, &id)? else {
                continue;
            };
            if task_is_in_filters(&task, calendar_filter, date_filter) {
                tasks.push(task);
            }
        }
    } else {
        for task in list_tasks(conn)? {
            if task_is_in_filters(&task, calendar_filter, date_filter) {
                tasks.push(task);
            }
        }
    }
    sort_task_results(&mut tasks);
    tasks.truncate(MAX_SEARCH_RESULTS);

    Ok(SearchResults { events, tasks })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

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
        assert_eq!(state.settings.time_format, "24h");
        assert_eq!(state.settings.theme, "dark");
        assert_eq!(state.settings.language, "es");
        assert_eq!(
            state.settings.default_calendar_id.as_deref(),
            Some(state.calendars[0].id.as_str())
        );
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
            update_settings(
                &mut conn,
                "Marte/Olympus",
                1,
                "24h",
                "dark",
                "es",
                None,
                false,
            ),
            Err(ServiceError::InvalidTimezone(_))
        ));
        assert!(matches!(
            update_settings(&mut conn, "UTC", 9, "24h", "dark", "es", None, false),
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
        let settings = update_settings(
            &mut conn,
            "Europe/Madrid",
            0,
            "12h",
            "light",
            "en",
            None,
            false,
        )
        .expect("ajustes");

        assert_eq!(settings.timezone, "Europe/Madrid");
        assert_eq!(settings.week_start, 0);
        assert_eq!(settings.time_format, "12h");
        assert_eq!(settings.theme, "light");
        assert_eq!(settings.language, "en");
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

    fn default_calendar(conn: &Connection) -> Calendar {
        list_calendars(conn).expect("listar")[0].clone()
    }

    fn event_input(calendar_id: &str) -> EventInput {
        EventInput {
            calendar_id: calendar_id.to_string(),
            title: "Reunión".into(),
            description: "Sala 1".into(),
            location: "Oficina".into(),
            url: String::new(),
            start: "2026-12-14T10:00".into(),
            end: "2026-12-14T11:00".into(),
            all_day: false,
            timezone: "America/Mexico_City".into(),
            status: "confirmed".into(),
            rrule: None,
            uid: None,
        }
    }

    fn december_range() -> (&'static str, &'static str) {
        ("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z")
    }

    fn task_input(calendar_id: &str) -> TaskInput {
        TaskInput {
            calendar_id: calendar_id.to_string(),
            title: "Pagar renta".into(),
            description: "Casa".into(),
            status: "pending".into(),
            priority: 1,
            due_local: Some("2026-12-20".into()),
            uid: None,
        }
    }

    #[test]
    fn crear_evento_con_hora_lo_convierte_a_utc_y_lo_lista() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let event = create_event(&mut conn, &event_input(&calendar.id)).expect("crear evento");

        assert_eq!(event.title, "Reunión");
        assert_eq!(event.start, "2026-12-14T16:00:00Z");
        assert_eq!(event.end, "2026-12-14T17:00:00Z");
        assert_eq!(event.start_local, "2026-12-14T10:00:00");
        assert!(!event.all_day);
        assert_eq!(event.timezone, "America/Mexico_City");

        let (start, end) = december_range();
        let events = list_events(&conn, start, end, "America/Mexico_City").expect("listar");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].id, event.id);
    }

    #[test]
    fn evento_de_todo_el_dia_usa_fechas_exclusivas() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.all_day = true;
        input.start = "2026-12-16".into();
        input.end = "2026-12-17".into();

        let event = create_event(&mut conn, &input).expect("crear todo el día");
        assert!(event.all_day);
        assert_eq!(event.start, "2026-12-16");
        assert_eq!(event.end, "2026-12-17");

        let (start, end) = december_range();
        assert_eq!(
            list_events(&conn, start, end, "America/Mexico_City")
                .expect("listar")
                .len(),
            1
        );
    }

    #[test]
    fn la_consulta_por_rango_es_semiabierta() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(&mut conn, &event_input(&calendar.id)).expect("crear");

        // El evento termina exactamente al inicio del rango: no entra.
        assert!(
            list_events(
                &conn,
                "2026-12-14T17:00:00Z",
                "2026-12-15T00:00:00Z",
                "America/Mexico_City"
            )
            .expect("antes")
            .is_empty()
        );
        // El evento empieza exactamente al final del rango: no entra.
        assert!(
            list_events(
                &conn,
                "2026-12-14T00:00:00Z",
                "2026-12-14T16:00:00Z",
                "America/Mexico_City"
            )
            .expect("después")
            .is_empty()
        );
        // Solapamiento parcial sí entra.
        let overlapping = list_events(
            &conn,
            "2026-12-14T16:30:00Z",
            "2026-12-14T18:00:00Z",
            "America/Mexico_City",
        )
        .expect("solape");
        assert_eq!(overlapping.len(), 1);
    }

    #[test]
    fn valida_los_campos_del_evento() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        let mut input = event_input(&calendar.id);
        input.title = "   ".into();
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidEventTitle)
        ));

        let mut input = event_input(&calendar.id);
        input.end = "2026-12-14T09:00".into();
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidEventTime)
        ));

        let mut input = event_input(&calendar.id);
        input.timezone = "Marte/Olympus".into();
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidTimezone(_))
        ));

        let mut input = event_input(&calendar.id);
        input.status = "inventado".into();
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidEventStatus)
        ));

        let mut input = event_input(&calendar.id);
        input.url = "javascript:alert(1)".into();
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidEventUrl)
        ));

        let mut input = event_input("no-existe");
        input.timezone = "UTC".into();
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::CalendarNotFound)
        ));
    }

    #[test]
    fn descripcion_multilinea_se_guarda_normalizada() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.description = "Línea 1\r\nLínea 2\tcon tabulador".into();

        let event = create_event(&mut conn, &input).expect("crear");
        assert_eq!(event.description, "Línea 1\nLínea 2\tcon tabulador");
    }

    #[test]
    fn rechaza_controles_invalidos_fuera_de_descripcion() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        let mut input = event_input(&calendar.id);
        input.description = "Línea 1\u{0007}Línea 2".into();
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidEventText(_))
        ));

        let mut input = event_input(&calendar.id);
        input.location = "Oficina\nSala".into();
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidEventText(_))
        ));
    }

    #[test]
    fn dst_de_primavera_rechaza_hora_inexistente() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "America/New_York".into();
        input.start = "2026-03-08T02:30".into();
        input.end = "2026-03-08T03:30".into();

        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidEventTime)
        ));
    }

    #[test]
    fn dst_de_otono_elige_la_primera_ocurrencia() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "America/New_York".into();
        input.start = "2026-11-01T01:30".into();
        input.end = "2026-11-01T02:30".into();

        let event = create_event(&mut conn, &input).expect("crear");
        // 01:30 EDT (UTC-4) es la primera ocurrencia.
        assert_eq!(event.start, "2026-11-01T05:30:00Z");
        assert_eq!(event.start_local, "2026-11-01T01:30:00");
    }

    #[test]
    fn los_eventos_de_todo_el_dia_se_filtran_por_fecha_local() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.all_day = true;
        input.start = "2026-12-17".into();
        input.end = "2026-12-18".into();
        create_event(&mut conn, &input).expect("crear todo el día");

        // Rango del 16 de diciembre en México: no debe entrar.
        let previous_day = list_events(
            &conn,
            "2026-12-16T06:00:00Z",
            "2026-12-17T06:00:00Z",
            "America/Mexico_City",
        )
        .expect("día anterior");
        assert!(previous_day.is_empty());

        // Rango del 17 de diciembre en México: sí debe entrar.
        let event_day = list_events(
            &conn,
            "2026-12-17T06:00:00Z",
            "2026-12-18T06:00:00Z",
            "America/Mexico_City",
        )
        .expect("día del evento");
        assert_eq!(event_day.len(), 1);
    }

    #[test]
    fn listar_con_zona_invalida_falla() {
        let conn = onboarded();
        assert!(matches!(
            list_events(
                &conn,
                "2026-12-01T00:00:00Z",
                "2027-01-01T00:00:00Z",
                "Marte/Olympus"
            ),
            Err(ServiceError::InvalidTimezone(_))
        ));
    }

    #[test]
    fn actualizar_y_eliminar_evento() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let event = create_event(&mut conn, &event_input(&calendar.id)).expect("crear");

        let mut input = event_input(&calendar.id);
        input.title = "Reunión movida".into();
        input.start = "2026-12-15T09:00".into();
        input.end = "2026-12-15T09:30".into();
        let updated = update_event(&mut conn, &event.id, &input).expect("actualizar");
        assert_eq!(updated.title, "Reunión movida");
        assert_eq!(updated.start_local, "2026-12-15T09:00:00");

        let revision: i64 = conn
            .query_row(
                "SELECT revision FROM events WHERE id = ?1",
                [&event.id],
                |row| row.get(0),
            )
            .expect("revisión");
        assert_eq!(revision, 2);

        delete_event(&mut conn, &event.id).expect("eliminar");
        let (start, end) = december_range();
        assert!(
            list_events(&conn, start, end, "America/Mexico_City")
                .expect("listar")
                .is_empty()
        );
        assert!(matches!(
            delete_event(&mut conn, &event.id),
            Err(ServiceError::EventNotFound)
        ));
    }

    #[test]
    fn no_se_puede_eliminar_un_calendario_con_eventos() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(&mut conn, &event_input(&calendar.id)).expect("crear");
        let second = create_calendar(&mut conn, "Trabajo", "#ff8800").expect("crear calendario");

        let error = delete_calendar(&mut conn, &calendar.id).expect_err("protegido");
        assert!(matches!(error, ServiceError::CalendarHasEvents));

        // El calendario alternativo sí se puede borrar.
        delete_calendar(&mut conn, &second.id).expect("eliminar sin eventos");
    }

    #[test]
    fn los_eventos_estan_acotados_al_usuario_local() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(&mut conn, &event_input(&calendar.id)).expect("crear");

        conn.execute(
            "INSERT INTO users (id, display_name, created_at, updated_at)
             VALUES ('otro', 'Otro', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("usuario ajeno");
        conn.execute(
            "INSERT INTO calendars
                (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at)
             VALUES ('cal-ajeno', 'otro', 'Ajeno', '#000000', 1, 1, 0,
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("calendario ajeno");
        conn.execute(
            "INSERT INTO events
                (id, user_id, calendar_id, title, start_utc, end_utc, start_local, end_local,
                 timezone, all_day, status, created_at, updated_at)
             VALUES ('ev-ajeno', 'otro', 'cal-ajeno', 'Ajeno',
                     '2026-12-14T16:00:00Z', '2026-12-14T17:00:00Z',
                     '2026-12-14T10:00:00', '2026-12-14T11:00:00',
                     'America/Mexico_City', 0, 'confirmed',
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("evento ajeno");

        let (start, end) = december_range();
        let events = list_events(&conn, start, end, "America/Mexico_City").expect("listar");
        assert_eq!(events.len(), 1);
        assert_ne!(events[0].id, "ev-ajeno");
        assert!(matches!(
            delete_event(&mut conn, "ev-ajeno"),
            Err(ServiceError::EventNotFound)
        ));
    }

    #[test]
    fn consulta_de_rango_con_diez_mil_eventos() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        {
            let tx = conn.transaction().expect("transacción");
            for index in 0..10_000 {
                let day = (index % 365) + 1;
                let start = format!(
                    "2026-{:02}-{:02}T{:02}:00:00Z",
                    (index % 12) + 1,
                    day % 28 + 1,
                    index % 24
                );
                let end = format!(
                    "2026-{:02}-{:02}T{:02}:30:00Z",
                    (index % 12) + 1,
                    day % 28 + 1,
                    index % 24
                );
                tx.execute(
                    "INSERT INTO events
                        (id, user_id, calendar_id, title, start_utc, end_utc, start_local,
                         end_local, timezone, all_day, status, created_at, updated_at)
                     VALUES (?1, (SELECT id FROM users LIMIT 1), ?2, ?3, ?4, ?5, ?4, ?5,
                             'UTC', 0, 'confirmed', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    params![format!("ev-{index}"), calendar.id, format!("Evento {index}"), start, end],
                )
                .expect("insertar evento");
            }
            tx.commit().expect("commit");
        }

        let started = std::time::Instant::now();
        let events = list_events(&conn, "2026-06-01T00:00:00Z", "2026-07-01T00:00:00Z", "UTC")
            .expect("consulta");
        let elapsed = started.elapsed();
        println!("consulta de rango con 10 000 eventos: {elapsed:?}");

        let expected: i64 = conn
            .query_row(
                "SELECT count(*) FROM events
                 WHERE all_day = 0 AND start_utc < ?2 AND end_utc > ?1",
                ["2026-06-01T00:00:00Z", "2026-07-01T00:00:00Z"],
                |row| row.get(0),
            )
            .expect("contar eventos esperados");
        assert_eq!(events.len() as i64, expected);

        let threshold = if cfg!(debug_assertions) { 200 } else { 50 };
        assert!(
            elapsed.as_millis() < threshold,
            "la consulta debe tardar menos de {threshold} ms, tardó {elapsed:?}"
        );
    }

    fn recurring_input(calendar_id: &str, start: &str, end: &str, rrule: &str) -> EventInput {
        let mut input = event_input(calendar_id);
        input.start = start.into();
        input.end = end.into();
        input.rrule = Some(rrule.into());
        input
    }

    fn range_for(start: &str, end: &str) -> (String, String) {
        (start.into(), end.into())
    }

    #[test]
    fn expansion_diaria_respeta_count() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "FREQ=DAILY;COUNT=3",
            ),
        )
        .expect("crear");

        let (start, end) = range_for("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/Mexico_City").expect("listar");
        assert_eq!(events.len(), 3);
        assert!(events.iter().all(|event| event.recurring));
        assert_eq!(
            events
                .iter()
                .map(|event| event.occurrence_id.as_str())
                .collect::<Vec<_>>(),
            vec![
                "2026-12-14T09:00:00",
                "2026-12-15T09:00:00",
                "2026-12-16T09:00:00"
            ]
        );
    }

    #[test]
    fn expansion_semanal_por_dias() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4",
            ),
        )
        .expect("crear");

        let (start, end) = range_for("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/Mexico_City").expect("listar");
        assert_eq!(events.len(), 4);
        assert_eq!(events[0].start_local, "2026-12-14T09:00:00");
        assert_eq!(events[1].start_local, "2026-12-16T09:00:00");
        assert_eq!(events[2].start_local, "2026-12-21T09:00:00");
        assert_eq!(events[3].start_local, "2026-12-23T09:00:00");
    }

    #[test]
    fn expansion_mensual_omite_meses_sin_dia() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-01-31T09:00",
                "2026-01-31T10:00",
                "FREQ=MONTHLY;BYMONTHDAY=31;COUNT=3",
            ),
        )
        .expect("crear");

        let (start, end) = range_for("2026-01-01T00:00:00Z", "2026-12-31T23:59:59Z");
        let events = list_events(&conn, &start, &end, "America/Mexico_City").expect("listar");
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].start_local, "2026-01-31T09:00:00");
        assert_eq!(events[1].start_local, "2026-03-31T09:00:00");
        assert_eq!(events[2].start_local, "2026-05-31T09:00:00");
    }

    #[test]
    fn expansion_respeta_until() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "FREQ=DAILY;UNTIL=20261216T235959Z",
            ),
        )
        .expect("crear");

        let (start, end) = range_for("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/Mexico_City").expect("listar");
        assert_eq!(events.len(), 3);
        assert_eq!(events[2].start_local, "2026-12-16T09:00:00");
    }

    #[test]
    fn exdate_oculta_una_instancia_y_override_la_modifica() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let master = create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "FREQ=DAILY;COUNT=4",
            ),
        )
        .expect("crear");

        delete_event_occurrence(&mut conn, &master.id, "2026-12-15T09:00:00").expect("excluir");

        let mut override_input = event_input(&calendar.id);
        override_input.title = "Excepción".into();
        override_input.start = "2026-12-16T11:00".into();
        override_input.end = "2026-12-16T12:00".into();
        let override_event = update_event_occurrence(
            &mut conn,
            &master.id,
            "2026-12-16T09:00:00",
            &override_input,
        )
        .expect("excepción");
        assert_eq!(override_event.title, "Excepción");

        let (start, end) = range_for("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/Mexico_City").expect("listar");
        assert_eq!(events.len(), 3);

        let exception = events
            .iter()
            .find(|event| event.title == "Excepción")
            .expect("excepción");
        assert_eq!(exception.start_local, "2026-12-16T11:00:00");
        assert_eq!(exception.occurrence_id, "2026-12-16T09:00:00");
        assert!(
            !events
                .iter()
                .any(|event| event.start_local == "2026-12-15T09:00:00")
        );
    }

    #[test]
    fn rechaza_ocurrencias_que_no_pertenecen_a_la_regla() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let master = create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "FREQ=WEEKLY;COUNT=2",
            ),
        )
        .expect("crear");

        let input = event_input(&calendar.id);
        assert!(matches!(
            update_event_occurrence(&mut conn, &master.id, "2026-12-15T09:00:00", &input),
            Err(ServiceError::InvalidOccurrence)
        ));
        assert!(matches!(
            delete_event_occurrence(&mut conn, &master.id, "2026-12-15T09:00:00"),
            Err(ServiceError::InvalidOccurrence)
        ));
    }

    #[test]
    fn editar_todas_limpia_excepciones() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let master = create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "FREQ=DAILY;COUNT=3",
            ),
        )
        .expect("crear");
        delete_event_occurrence(&mut conn, &master.id, "2026-12-15T09:00:00").expect("excluir");

        let mut input = event_input(&calendar.id);
        input.title = "Serie renombrada".into();
        input.start = "2026-12-14T09:00".into();
        input.end = "2026-12-14T10:00".into();
        input.rrule = Some("FREQ=DAILY;COUNT=3".into());
        update_event(&mut conn, &master.id, &input).expect("editar título");

        let (start, end) = range_for("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/Mexico_City").expect("listar");
        assert_eq!(events.len(), 2, "cambiar solo el título conserva el EXDATE");

        input.start = "2026-12-14T10:00".into();
        input.end = "2026-12-14T11:00".into();
        update_event(&mut conn, &master.id, &input).expect("mover serie");

        let events = list_events(&conn, &start, &end, "America/Mexico_City").expect("listar");
        assert_eq!(
            events.len(),
            3,
            "mover la serie limpia excepciones obsoletas"
        );
    }

    #[test]
    fn recurrencia_dst_conserva_la_hora_local() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-03-01T09:00",
            "2026-03-01T10:00",
            "FREQ=WEEKLY;COUNT=4",
        );
        input.timezone = "America/New_York".into();
        create_event(&mut conn, &input).expect("crear");

        let (start, end) = range_for("2026-03-01T00:00:00Z", "2026-04-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/New_York").expect("listar");
        assert_eq!(events.len(), 4);
        assert!(
            events
                .iter()
                .all(|event| event.start_local.ends_with("T09:00:00"))
        );
        assert_eq!(events[0].start, "2026-03-01T14:00:00Z");
        assert_eq!(events[3].start, "2026-03-22T13:00:00Z");
    }

    #[test]
    fn rechaza_reglas_invalidas_o_demasiado_frecuentes() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T09:00",
            "2026-12-14T10:00",
            "FREQ=HOURLY",
        );
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidRecurrence(_))
        ));

        input.rrule = Some("FREQ=NOPE".into());
        assert!(matches!(
            create_event(&mut conn, &input),
            Err(ServiceError::InvalidRecurrence(_))
        ));
    }

    #[test]
    fn expansion_de_cinco_anos_es_rapida() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-01-01T09:00",
                "2026-01-01T10:00",
                "FREQ=DAILY",
            ),
        )
        .expect("crear");

        let started = std::time::Instant::now();
        let events = list_events(&conn, "2026-01-01T00:00:00Z", "2031-01-01T00:00:00Z", "UTC")
            .expect("expandir");
        let elapsed = started.elapsed();
        println!("expansión de 5 años: {elapsed:?}");

        assert_eq!(events.len(), 1826);
        let threshold = if cfg!(debug_assertions) { 300 } else { 50 };
        assert!(elapsed.as_millis() < threshold, "tardó {elapsed:?}");
    }

    #[test]
    fn recurrencia_de_todo_el_dia() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14",
            "2026-12-15",
            "FREQ=DAILY;COUNT=3",
        );
        input.all_day = true;
        create_event(&mut conn, &input).expect("crear");

        let (start, end) = range_for("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/Mexico_City").expect("listar");
        assert_eq!(events.len(), 3);
        assert!(events.iter().all(|event| event.all_day));
        assert_eq!(events[0].start, "2026-12-14");
        assert_eq!(events[0].end, "2026-12-15");
        assert_eq!(events[2].start, "2026-12-16");
    }

    #[test]
    fn recurrencia_anual_de_bisiesto() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2024-02-29T09:00",
                "2024-02-29T10:00",
                "FREQ=YEARLY;COUNT=3",
            ),
        )
        .expect("crear");

        let (start, end) = range_for("2024-01-01T00:00:00Z", "2033-01-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "UTC").expect("listar");
        assert_eq!(events.len(), 3);
        assert_eq!(
            events
                .iter()
                .map(|event| event.start_local.as_str())
                .collect::<Vec<_>>(),
            vec![
                "2024-02-29T09:00:00",
                "2028-02-29T09:00:00",
                "2032-02-29T09:00:00"
            ]
        );
    }

    #[test]
    fn regla_infinita_fuera_de_limite_devuelve_error() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-01-01T09:00",
                "2026-01-01T10:00",
                "FREQ=DAILY",
            ),
        )
        .expect("crear");

        let error = list_events(&conn, "2026-01-01T00:00:00Z", "2046-01-01T00:00:00Z", "UTC")
            .expect_err("debe superar el límite");
        assert!(matches!(error, ServiceError::RecurrenceTooLarge));
    }

    fn occurrence_starts(
        rrule: &str,
        start: &str,
        end: &str,
        range_start: &str,
        range_end: &str,
        timezone: &str,
    ) -> Vec<String> {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        create_event(&mut conn, &recurring_input(&calendar.id, start, end, rrule))
            .expect("crear caso");
        list_events(&conn, range_start, range_end, timezone)
            .expect("expandir caso")
            .into_iter()
            .map(|event| event.start_local)
            .collect()
    }

    #[allow(clippy::type_complexity)]
    #[test]
    fn suite_de_oro_de_recurrencia() {
        let cases: Vec<(&str, &str, &str, &str, &str, &str, Vec<&str>)> = vec![
            (
                "FREQ=DAILY;INTERVAL=2;COUNT=4",
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "2026-12-01T00:00:00Z",
                "2027-01-01T00:00:00Z",
                "UTC",
                vec![
                    "2026-12-14T09:00:00",
                    "2026-12-16T09:00:00",
                    "2026-12-18T09:00:00",
                    "2026-12-20T09:00:00",
                ],
            ),
            (
                "FREQ=WEEKLY;INTERVAL=2;COUNT=3",
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "2026-12-01T00:00:00Z",
                "2027-03-01T00:00:00Z",
                "UTC",
                vec![
                    "2026-12-14T09:00:00",
                    "2026-12-28T09:00:00",
                    "2027-01-11T09:00:00",
                ],
            ),
            (
                "FREQ=MONTHLY;BYDAY=2MO;COUNT=3",
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "2026-12-01T00:00:00Z",
                "2027-04-01T00:00:00Z",
                "UTC",
                vec![
                    "2026-12-14T09:00:00",
                    "2027-01-11T09:00:00",
                    "2027-02-08T09:00:00",
                ],
            ),
            (
                "FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3",
                "2026-12-31T09:00",
                "2026-12-31T10:00",
                "2026-12-01T00:00:00Z",
                "2027-04-01T00:00:00Z",
                "UTC",
                vec![
                    "2026-12-31T09:00:00",
                    "2027-01-31T09:00:00",
                    "2027-02-28T09:00:00",
                ],
            ),
            (
                "FREQ=YEARLY;BYMONTH=3;BYDAY=2SU;COUNT=2",
                "2026-03-08T09:00",
                "2026-03-08T10:00",
                "2026-01-01T00:00:00Z",
                "2028-01-01T00:00:00Z",
                "UTC",
                vec!["2026-03-08T09:00:00", "2027-03-14T09:00:00"],
            ),
            (
                "FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=5",
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "2026-12-01T00:00:00Z",
                "2027-01-01T00:00:00Z",
                "UTC",
                vec![
                    "2026-12-14T09:00:00",
                    "2026-12-16T09:00:00",
                    "2026-12-18T09:00:00",
                    "2026-12-21T09:00:00",
                    "2026-12-23T09:00:00",
                ],
            ),
        ];

        for (rule, start, end, range_start, range_end, timezone, expected) in cases {
            let starts = occurrence_starts(rule, start, end, range_start, range_end, timezone);
            assert_eq!(starts, expected, "caso {rule}");
        }

        let dst = occurrence_starts(
            "FREQ=DAILY;COUNT=4",
            "2026-03-07T09:00",
            "2026-03-07T10:00",
            "2026-03-01T00:00:00Z",
            "2026-03-15T00:00:00Z",
            "America/New_York",
        );
        assert_eq!(dst.len(), 4);
        assert!(dst.iter().all(|value| value.ends_with("T09:00:00")));

        let leap = occurrence_starts(
            "FREQ=YEARLY;COUNT=3",
            "2024-02-29T09:00",
            "2024-02-29T10:00",
            "2024-01-01T00:00:00Z",
            "2033-01-01T00:00:00Z",
            "UTC",
        );
        assert_eq!(
            leap,
            vec![
                "2024-02-29T09:00:00",
                "2028-02-29T09:00:00",
                "2032-02-29T09:00:00"
            ]
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(40))]

        #[test]
        fn property_diaria_respeta_count_e_intervalo(
            interval in 1u32..10,
            count in 1u32..20,
        ) {
            let mut conn = onboarded();
            let calendar = default_calendar(&conn);
            let rule = format!("FREQ=DAILY;INTERVAL={interval};COUNT={count}");
            create_event(
                &mut conn,
                &recurring_input(
                    &calendar.id,
                    "2026-12-14T09:00",
                    "2026-12-14T10:00",
                    &rule,
                ),
            ).expect("crear");

            let events = list_events(
                &conn,
                "2026-12-01T00:00:00Z",
                "2028-01-01T00:00:00Z",
                "UTC",
            ).expect("listar");

            prop_assert_eq!(events.len() as u32, count);
            let unique: std::collections::HashSet<_> =
                events.iter().map(|event| event.occurrence_id.clone()).collect();
            prop_assert_eq!(unique.len() as u32, count);
            prop_assert!(events.windows(2).all(|pair| pair[0].start_local <= pair[1].start_local));
        }
    }

    #[test]
    fn serie_cruza_el_cambio_de_otono() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-10-25T01:30",
            "2026-10-25T02:30",
            "FREQ=WEEKLY;COUNT=2",
        );
        input.timezone = "America/New_York".into();
        create_event(&mut conn, &input).expect("crear");

        let (start, end) = range_for("2026-10-01T00:00:00Z", "2026-11-30T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/New_York").expect("listar");
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .all(|event| event.start_local.ends_with("T01:30:00"))
        );
        assert_eq!(events[1].start, "2026-11-01T05:30:00Z");
        assert_eq!(events[1].end_local, "2026-11-01T02:30:00");
        assert_eq!(events[1].end, "2026-11-01T07:30:00Z");
    }

    #[test]
    fn fin_de_ocurrencia_en_hueco_dst_no_rompe_la_consulta() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-03-01T01:30",
            "2026-03-01T02:30",
            "FREQ=WEEKLY;COUNT=2",
        );
        input.timezone = "America/New_York".into();
        create_event(&mut conn, &input).expect("crear");

        let (start, end) = range_for("2026-03-01T00:00:00Z", "2026-04-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/New_York").expect("listar");
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].start_local, "2026-03-08T01:30:00");
        assert_eq!(events[1].start, "2026-03-08T06:30:00Z");
        // El fin local 02:30 no existe; se conserva la duración real y el
        // valor local se deriva del instante UTC (03:30 EDT).
        assert_eq!(events[1].end, "2026-03-08T07:30:00Z");
        assert_eq!(events[1].end_local, "2026-03-08T03:30:00");
    }

    #[test]
    fn mover_ultima_ocurrencia_con_until() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let master = create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "FREQ=DAILY;UNTIL=20261216T235959Z",
            ),
        )
        .expect("crear");

        let (start, end) = range_for("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
        let events = list_events(&conn, &start, &end, "America/Mexico_City").expect("listar");
        let last = events.last().expect("última");
        assert_eq!(last.occurrence_id, "2026-12-16T09:00:00");

        let mut input = event_input(&calendar.id);
        input.title = "Última movida".into();
        input.start = "2026-12-17T09:00".into();
        input.end = "2026-12-17T10:00".into();
        let updated = update_event_occurrence(&mut conn, &master.id, &last.occurrence_id, &input)
            .expect("mover");
        assert_eq!(updated.title, "Última movida");
    }

    #[test]
    fn evento_de_todo_el_dia_en_medianoche_inexistente() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.all_day = true;
        input.start = "2026-09-06".into();
        input.end = "2026-09-07".into();
        input.timezone = "America/Santiago".into();

        create_event(&mut conn, &input).expect("crear todo el día");
    }

    #[test]
    fn serie_de_todo_el_dia_en_medianoche_dst() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-09-06",
            "2026-09-07",
            "FREQ=DAILY;COUNT=2",
        );
        input.all_day = true;
        input.timezone = "America/Santiago".into();
        create_event(&mut conn, &input).expect("crear serie");

        let events = list_events(
            &conn,
            "2026-09-05T00:00:00Z",
            "2026-09-09T00:00:00Z",
            "America/Santiago",
        )
        .expect("listar");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].start_local, "2026-09-06");
        assert_eq!(events[1].start_local, "2026-09-07");
    }

    #[test]
    fn serie_de_todo_el_dia_se_filtra_por_fecha_local() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-17",
            "2026-12-18",
            "FREQ=DAILY;COUNT=2",
        );
        input.all_day = true;
        create_event(&mut conn, &input).expect("crear");

        let previous = list_events(
            &conn,
            "2026-12-16T06:00:00Z",
            "2026-12-17T06:00:00Z",
            "America/Mexico_City",
        )
        .expect("día anterior");
        assert!(previous.is_empty());

        let current = list_events(
            &conn,
            "2026-12-17T06:00:00Z",
            "2026-12-18T06:00:00Z",
            "America/Mexico_City",
        )
        .expect("día actual");
        assert_eq!(current.len(), 1);
    }

    #[test]
    fn no_se_puede_borrar_calendario_con_override() {
        let mut conn = onboarded();
        let personal = default_calendar(&conn);
        let work = create_calendar(&mut conn, "Trabajo", "#ff8800").expect("calendario");
        let master = create_event(
            &mut conn,
            &recurring_input(
                &personal.id,
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "FREQ=DAILY;COUNT=2",
            ),
        )
        .expect("serie");

        let mut input = event_input(&work.id);
        input.start = "2026-12-14T09:00".into();
        input.end = "2026-12-14T10:00".into();
        update_event_occurrence(&mut conn, &master.id, "2026-12-14T09:00:00", &input)
            .expect("override");

        let error = delete_calendar(&mut conn, &work.id).expect_err("protegido");
        assert!(matches!(error, ServiceError::CalendarHasEvents));
    }

    #[test]
    fn valida_bordes_de_rrule() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        for rule in [
            "FREQ=DAILY;COUNT=0",
            "FREQ=DAILY;INTERVAL=0",
            "FREQ=DAILY;COUNT=2;UNTIL=20261231T235959Z",
            "FREQ=MONTHLY;BYMONTHDAY=0",
            "FREQ=MONTHLY;BYMONTHDAY=+0",
            "FREQ=MONTHLY;BYMONTHDAY=-0",
            "FREQ=MONTHLY;BYMONTHDAY=00",
            "FREQ=DAILY;BYHOUR=0,12",
            "FREQ=DAILY;BYMINUTE=15",
            "FREQ=DAILY;BYSECOND=30",
            "FREQ=DAILY;COUNT=5001",
        ] {
            let input = recurring_input(&calendar.id, "2026-12-14T09:00", "2026-12-14T10:00", rule);
            assert!(
                matches!(
                    create_event(&mut conn, &input),
                    Err(ServiceError::InvalidRecurrence(_))
                ),
                "debe rechazar {rule}"
            );
        }
    }

    #[test]
    fn cincuenta_series_en_un_mes() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        for index in 0..50 {
            let mut input = recurring_input(
                &calendar.id,
                "2026-12-01T09:00",
                "2026-12-01T10:00",
                "FREQ=DAILY",
            );
            input.title = format!("Serie {index}");
            create_event(&mut conn, &input).expect("crear serie");
        }

        let started = std::time::Instant::now();
        let events = list_events(&conn, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z", "UTC")
            .expect("expandir series");
        let elapsed = started.elapsed();
        println!("50 series en un mes: {elapsed:?}");

        assert_eq!(events.len(), 50 * 31);
        let threshold = if cfg!(debug_assertions) { 300 } else { 50 };
        assert!(elapsed.as_millis() < threshold, "tardó {elapsed:?}");
    }

    #[test]
    fn borrar_serie_limpia_excepciones() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let master = create_event(
            &mut conn,
            &recurring_input(
                &calendar.id,
                "2026-12-14T09:00",
                "2026-12-14T10:00",
                "FREQ=DAILY;COUNT=3",
            ),
        )
        .expect("crear");
        delete_event_occurrence(&mut conn, &master.id, "2026-12-15T09:00:00").expect("excluir");

        let mut input = event_input(&calendar.id);
        input.title = "Excepción".into();
        input.start = "2026-12-16T09:00".into();
        input.end = "2026-12-16T10:00".into();
        update_event_occurrence(&mut conn, &master.id, "2026-12-16T09:00:00", &input)
            .expect("override");

        delete_event(&mut conn, &master.id).expect("borrar serie");

        let active_overrides: i64 = conn
            .query_row(
                "SELECT count(*) FROM event_overrides
                 WHERE event_id = ?1 AND deleted_at IS NULL",
                [&master.id],
                |row| row.get(0),
            )
            .expect("overrides activos");
        let exdates: i64 = conn
            .query_row(
                "SELECT count(*) FROM event_exdates WHERE event_id = ?1",
                [&master.id],
                |row| row.get(0),
            )
            .expect("exdates");
        assert_eq!(active_overrides, 0);
        assert_eq!(exdates, 0);
    }

    #[test]
    fn valida_ajustes_de_interfaz_y_calendario_predeterminado() {
        let mut conn = onboarded();
        let work = create_calendar(&mut conn, "Trabajo", "#0ea5e9").expect("calendario");

        assert!(matches!(
            update_settings(
                &mut conn,
                "UTC",
                1,
                "25h",
                "dark",
                "es",
                Some(&work.id),
                false
            ),
            Err(ServiceError::InvalidTimeFormat)
        ));
        assert!(matches!(
            update_settings(
                &mut conn,
                "UTC",
                1,
                "24h",
                "neon",
                "es",
                Some(&work.id),
                false
            ),
            Err(ServiceError::InvalidTheme)
        ));
        assert!(matches!(
            update_settings(
                &mut conn,
                "UTC",
                1,
                "24h",
                "dark",
                "fr",
                Some(&work.id),
                false
            ),
            Err(ServiceError::InvalidLanguage)
        ));
        assert!(matches!(
            update_settings(
                &mut conn,
                "UTC",
                1,
                "24h",
                "dark",
                "es",
                Some("no-existe"),
                false
            ),
            Err(ServiceError::CalendarNotFound)
        ));

        let settings = update_settings(
            &mut conn,
            "Europe/Madrid",
            0,
            "12h",
            "system",
            "en",
            Some(&work.id),
            true,
        )
        .expect("ajustes");
        assert_eq!(settings.time_format, "12h");
        assert_eq!(settings.theme, "system");
        assert_eq!(settings.language, "en");
        assert!(settings.run_in_background);
        assert!(run_in_background(&conn).expect("segundo plano"));
        assert_eq!(
            settings.default_calendar_id.as_deref(),
            Some(work.id.as_str())
        );

        let state = bootstrap(&conn).expect("bootstrap");
        assert_eq!(
            state.settings.default_calendar_id.as_deref(),
            Some(work.id.as_str())
        );
    }

    #[test]
    fn ajustes_persisten_al_reabrir() {
        let path = std::env::temp_dir()
            .join(format!("tempora-f1-settings-{}", std::process::id()))
            .join("tempora.db");
        let dir = path.parent().expect("directorio");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("crear directorio");

        {
            let mut conn = crate::db::open(&path).expect("abrir");
            complete_onboarding(&mut conn, "America/Mexico_City", 1).expect("onboarding");
            update_settings(
                &mut conn,
                "Europe/Madrid",
                0,
                "24h",
                "dark",
                "es",
                None,
                false,
            )
            .expect("ajustes");
        }

        let conn = crate::db::open(&path).expect("reabrir");
        let state = bootstrap(&conn).expect("bootstrap");
        assert_eq!(state.settings.timezone, "Europe/Madrid");
        assert_eq!(state.settings.week_start, 0);

        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn crear_y_listar_tareas_ordena_pendientes_por_vencimiento() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        let mut later = task_input(&calendar.id);
        later.title = "Más tarde".into();
        later.due_local = Some("2026-12-25".into());
        create_task(&mut conn, &later).expect("más tarde");

        let mut done = task_input(&calendar.id);
        done.title = "Hecha".into();
        done.status = "completed".into();
        done.due_local = Some("2026-12-01".into());
        create_task(&mut conn, &done).expect("hecha");

        let mut no_due = task_input(&calendar.id);
        no_due.title = "Sin fecha".into();
        no_due.due_local = None;
        create_task(&mut conn, &no_due).expect("sin fecha");

        let mut earlier = task_input(&calendar.id);
        earlier.title = "Antes".into();
        earlier.priority = 3;
        earlier.due_local = Some("2026-12-18".into());
        create_task(&mut conn, &earlier).expect("antes");

        let tasks = list_tasks(&conn).expect("listar");
        assert_eq!(
            tasks
                .iter()
                .map(|task| task.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Antes", "Más tarde", "Sin fecha", "Hecha"]
        );
        assert!(tasks[0].completed_at.is_none());
        assert!(tasks[3].completed_at.is_some());
        assert_eq!(tasks[0].priority, 3);
    }

    #[test]
    fn transiciones_de_estado_actualizan_completed_at() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let task = create_task(&mut conn, &task_input(&calendar.id)).expect("crear");

        let completed = set_task_status(&mut conn, &task.id, "completed").expect("completar");
        assert_eq!(completed.status, "completed");
        assert!(completed.completed_at.is_some());

        let reopened = set_task_status(&mut conn, &task.id, "pending").expect("reabrir");
        assert_eq!(reopened.status, "pending");
        assert!(reopened.completed_at.is_none());

        let cancelled = set_task_status(&mut conn, &task.id, "cancelled").expect("cancelar");
        assert_eq!(cancelled.status, "cancelled");
        assert!(cancelled.completed_at.is_none());

        assert!(matches!(
            set_task_status(&mut conn, &task.id, "doing"),
            Err(ServiceError::InvalidTaskStatus)
        ));
        assert!(matches!(
            set_task_status(&mut conn, "no-existe", "completed"),
            Err(ServiceError::TaskNotFound)
        ));
    }

    #[test]
    fn valida_los_campos_de_una_tarea() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        let mut invalid = task_input(&calendar.id);
        invalid.title = "   ".into();
        assert!(matches!(
            create_task(&mut conn, &invalid),
            Err(ServiceError::InvalidTaskTitle)
        ));

        let mut long_title = task_input(&calendar.id);
        long_title.title = "a".repeat(201);
        assert!(matches!(
            create_task(&mut conn, &long_title),
            Err(ServiceError::TaskTitleTooLong)
        ));

        let mut invalid_status = task_input(&calendar.id);
        invalid_status.status = "doing".into();
        assert!(matches!(
            create_task(&mut conn, &invalid_status),
            Err(ServiceError::InvalidTaskStatus)
        ));

        let mut invalid_priority = task_input(&calendar.id);
        invalid_priority.priority = 4;
        assert!(matches!(
            create_task(&mut conn, &invalid_priority),
            Err(ServiceError::InvalidTaskPriority)
        ));

        let mut invalid_due = task_input(&calendar.id);
        invalid_due.due_local = Some("2026-02-30".into());
        assert!(matches!(
            create_task(&mut conn, &invalid_due),
            Err(ServiceError::InvalidTaskDue)
        ));

        let mut old_due = task_input(&calendar.id);
        old_due.due_local = Some("1800-01-01".into());
        assert!(matches!(
            create_task(&mut conn, &old_due),
            Err(ServiceError::InvalidTaskDue)
        ));

        let mut foreign_calendar = task_input("no-existe");
        foreign_calendar.title = "Ajena".into();
        assert!(matches!(
            create_task(&mut conn, &foreign_calendar),
            Err(ServiceError::CalendarNotFound)
        ));

        let mut control = task_input(&calendar.id);
        control.description = "Sala\u{0}".into();
        assert!(matches!(
            create_task(&mut conn, &control),
            Err(ServiceError::InvalidEventText(_))
        ));
    }

    #[test]
    fn editar_y_borrar_una_tarea() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let task = create_task(&mut conn, &task_input(&calendar.id)).expect("crear");

        let mut input = task_input(&calendar.id);
        input.title = "Pagar luz".into();
        input.priority = 3;
        input.due_local = None;
        input.status = "completed".into();
        let updated = update_task(&mut conn, &task.id, &input).expect("editar");
        assert_eq!(updated.title, "Pagar luz");
        assert_eq!(updated.priority, 3);
        assert!(updated.due_local.is_none());
        assert!(updated.completed_at.is_some());

        delete_task(&mut conn, &task.id).expect("borrar");
        assert!(get_task(&conn, &task.id).expect("leer").is_none());
        assert!(list_tasks(&conn).expect("listar").is_empty());
        assert!(matches!(
            delete_task(&mut conn, &task.id),
            Err(ServiceError::TaskNotFound)
        ));
        assert!(matches!(
            update_task(&mut conn, &task.id, &input),
            Err(ServiceError::TaskNotFound)
        ));
    }

    #[test]
    fn un_calendario_con_tareas_no_se_elimina() {
        let mut conn = onboarded();
        let work = create_calendar(&mut conn, "Trabajo", "#0ea5e9").expect("calendario");
        let task = create_task(&mut conn, &task_input(&work.id)).expect("tarea");

        assert!(matches!(
            delete_calendar(&mut conn, &work.id),
            Err(ServiceError::CalendarHasEvents)
        ));

        delete_task(&mut conn, &task.id).expect("borrar tarea");
        delete_calendar(&mut conn, &work.id).expect("borrar calendario");
    }

    #[test]
    fn busqueda_encuentra_eventos_y_tareas_sin_acentos() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.title = "Reunión anual".into();
        input.description = "Sala de juntas".into();
        create_event(&mut conn, &input).expect("evento");

        let mut task = task_input(&calendar.id);
        task.title = "Pagar luz".into();
        create_task(&mut conn, &task).expect("tarea");

        let mut enye = task_input(&calendar.id);
        enye.title = "Año nuevo".into();
        create_task(&mut conn, &enye).expect("eñe");

        let results =
            search(&conn, "reunion", None, None, None, "America/Mexico_City").expect("buscar");
        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].title, "Reunión anual");
        assert!(results.tasks.is_empty());

        let results =
            search(&conn, "REUNIÓN", None, None, None, "America/Mexico_City").expect("mayúsculas");
        assert_eq!(results.events.len(), 1);

        let results =
            search(&conn, "juntas", None, None, None, "America/Mexico_City").expect("cuerpo");
        assert_eq!(results.events.len(), 1);

        let results =
            search(&conn, "oficina", None, None, None, "America/Mexico_City").expect("ubicación");
        assert_eq!(results.events.len(), 1);

        let results = search(&conn, "luz", None, None, None, "America/Mexico_City").expect("tarea");
        assert_eq!(results.tasks.len(), 1);
        assert_eq!(results.tasks[0].title, "Pagar luz");

        let results = search(&conn, "ano", None, None, None, "America/Mexico_City").expect("eñe");
        assert_eq!(results.tasks.len(), 1);
        assert_eq!(results.tasks[0].title, "Año nuevo");

        // La sintaxis de FTS5 escrita por el usuario no se ejecuta.
        let results =
            search(&conn, "\"OR - *", None, None, None, "America/Mexico_City").expect("símbolos");
        assert!(results.events.is_empty());
        assert!(results.tasks.is_empty());
    }

    #[test]
    fn busqueda_respeta_calendario_y_fechas() {
        let mut conn = onboarded();
        let personal = default_calendar(&conn);
        let work = create_calendar(&mut conn, "Trabajo", "#0ea5e9").expect("calendario");

        let mut alpha = event_input(&personal.id);
        alpha.title = "Alfa".into();
        alpha.start = "2026-12-14T10:00".into();
        alpha.end = "2026-12-14T11:00".into();
        create_event(&mut conn, &alpha).expect("alfa");

        let mut beta = event_input(&work.id);
        beta.title = "Beta".into();
        beta.start = "2026-12-14T12:00".into();
        beta.end = "2026-12-14T13:00".into();
        create_event(&mut conn, &beta).expect("beta");

        let mut all_day = event_input(&personal.id);
        all_day.title = "Todo el día".into();
        all_day.all_day = true;
        all_day.start = "2026-12-14".into();
        all_day.end = "2026-12-15".into();
        create_event(&mut conn, &all_day).expect("todo el día");

        let mut gamma = task_input(&work.id);
        gamma.title = "Gamma".into();
        gamma.due_local = Some("2026-12-20".into());
        create_task(&mut conn, &gamma).expect("gamma");

        let mut delta = task_input(&personal.id);
        delta.title = "Delta".into();
        delta.due_local = None;
        create_task(&mut conn, &delta).expect("delta");

        let results = search(
            &conn,
            "",
            Some(&personal.id),
            None,
            None,
            "America/Mexico_City",
        )
        .expect("calendario");
        assert_eq!(results.events.len(), 2);
        assert_eq!(results.tasks.len(), 1);
        assert_eq!(results.tasks[0].title, "Delta");

        let results = search(
            &conn,
            "",
            Some(&work.id),
            Some("2026-12-19"),
            Some("2026-12-21"),
            "America/Mexico_City",
        )
        .expect("rango de tareas");
        assert!(results.events.is_empty());
        assert_eq!(results.tasks.len(), 1);
        assert_eq!(results.tasks[0].title, "Gamma");

        let results = search(
            &conn,
            "alfa",
            None,
            Some("2026-12-14"),
            Some("2026-12-14"),
            "America/Mexico_City",
        )
        .expect("día del evento");
        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].title, "Alfa");

        let results = search(
            &conn,
            "alfa",
            None,
            Some("2026-12-15"),
            Some("2026-12-16"),
            "America/Mexico_City",
        )
        .expect("otro día");
        assert!(results.events.is_empty());

        let results = search(
            &conn,
            "todo",
            None,
            Some("2026-12-14"),
            Some("2026-12-14"),
            "America/Mexico_City",
        )
        .expect("todo el día incluido");
        assert_eq!(results.events.len(), 1);
        assert!(results.events[0].all_day);

        let results = search(
            &conn,
            "todo",
            None,
            Some("2026-12-15"),
            Some("2026-12-15"),
            "America/Mexico_City",
        )
        .expect("fin exclusivo");
        assert!(results.events.is_empty());

        let results = search(
            &conn,
            "delta",
            None,
            Some("2026-12-01"),
            Some("2027-01-01"),
            "America/Mexico_City",
        )
        .expect("tarea sin vencimiento");
        assert!(results.tasks.is_empty());

        assert!(matches!(
            search(
                &conn,
                "alfa",
                None,
                Some("2026-12-14"),
                None,
                "America/Mexico_City"
            ),
            Err(ServiceError::InvalidSearchDate)
        ));
        assert!(matches!(
            search(
                &conn,
                "alfa",
                None,
                Some("2026-12-20"),
                Some("2026-12-14"),
                "America/Mexico_City"
            ),
            Err(ServiceError::InvalidSearchDate)
        ));
    }

    #[test]
    fn el_indice_no_devuelve_resultados_obsoletos() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        let mut input = event_input(&calendar.id);
        input.title = "Café de oficina".into();
        let event = create_event(&mut conn, &input).expect("evento");
        assert_eq!(
            search(&conn, "cafe", None, None, None, "America/Mexico_City")
                .expect("café")
                .events
                .len(),
            1
        );

        assert_eq!(
            search(&conn, "sala", None, None, None, "America/Mexico_City")
                .expect("descripción")
                .events
                .len(),
            1
        );

        input.title = "Té verde".into();
        input.description = "Terraza".into();
        update_event(&mut conn, &event.id, &input).expect("editar");
        assert!(
            search(&conn, "cafe", None, None, None, "America/Mexico_City")
                .expect("café")
                .events
                .is_empty()
        );
        assert!(
            search(&conn, "sala", None, None, None, "America/Mexico_City")
                .expect("descripción antigua")
                .events
                .is_empty()
        );
        assert_eq!(
            search(&conn, "terraza", None, None, None, "America/Mexico_City")
                .expect("descripción nueva")
                .events
                .len(),
            1
        );
        assert_eq!(
            search(&conn, "te", None, None, None, "America/Mexico_City")
                .expect("té")
                .events
                .len(),
            1
        );

        delete_event(&mut conn, &event.id).expect("borrar evento");
        assert!(
            search(&conn, "te", None, None, None, "America/Mexico_City")
                .expect("té")
                .events
                .is_empty()
        );

        let mut task = task_input(&calendar.id);
        task.title = "Comprar café".into();
        task.description = "Oficina".into();
        let task = create_task(&mut conn, &task).expect("tarea");
        assert_eq!(
            search(&conn, "cafe", None, None, None, "America/Mexico_City")
                .expect("café")
                .tasks
                .len(),
            1
        );
        assert_eq!(
            search(&conn, "oficina", None, None, None, "America/Mexico_City")
                .expect("descripción de tarea")
                .tasks
                .len(),
            1
        );

        let mut updated = task_input(&calendar.id);
        updated.title = "Comprar té".into();
        updated.description = "Casa".into();
        update_task(&mut conn, &task.id, &updated).expect("editar tarea");
        assert!(
            search(&conn, "cafe", None, None, None, "America/Mexico_City")
                .expect("café")
                .tasks
                .is_empty()
        );
        assert!(
            search(&conn, "oficina", None, None, None, "America/Mexico_City")
                .expect("descripción antigua de tarea")
                .tasks
                .is_empty()
        );
        assert_eq!(
            search(&conn, "te", None, None, None, "America/Mexico_City")
                .expect("té")
                .tasks
                .len(),
            1
        );

        delete_task(&mut conn, &task.id).expect("borrar tarea");
        assert!(
            search(&conn, "te", None, None, None, "America/Mexico_City")
                .expect("té")
                .tasks
                .is_empty()
        );
    }

    #[test]
    fn busqueda_de_una_serie_devuelve_la_ocurrencia_del_rango() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T09:00",
            "2026-12-14T10:00",
            "FREQ=DAILY;COUNT=3",
        );
        input.title = "Serie buscable".into();
        let master = create_event(&mut conn, &input).expect("serie");

        let results =
            search(&conn, "serie", None, None, None, "America/Mexico_City").expect("maestra");
        assert_eq!(results.events.len(), 1);
        assert!(results.events[0].recurring);
        assert!(results.events[0].occurrence_id.is_empty());

        let results = search(
            &conn,
            "serie",
            None,
            Some("2026-12-15"),
            Some("2026-12-15"),
            "America/Mexico_City",
        )
        .expect("ocurrencia");
        assert_eq!(results.events.len(), 1);
        assert_eq!(
            results.events[0].occurrence_id,
            "2026-12-15T09:00:00".to_string()
        );

        let results = search(
            &conn,
            "serie",
            None,
            Some("2026-12-20"),
            Some("2026-12-21"),
            "America/Mexico_City",
        )
        .expect("fuera del rango");
        assert!(results.events.is_empty());

        // Una excepción puede mover la instancia a otro calendario; el filtro
        // debe aplicarse a la ocurrencia, no solo al maestro.
        let work = create_calendar(&mut conn, "Trabajo", "#0ea5e9").expect("calendario");
        let mut moved = input.clone();
        moved.calendar_id = work.id.clone();
        moved.start = "2026-12-15T09:00".into();
        moved.end = "2026-12-15T10:00".into();
        update_event_occurrence(&mut conn, &master.id, "2026-12-15T09:00:00", &moved)
            .expect("mover instancia");

        let results = search(
            &conn,
            "serie",
            Some(&work.id),
            Some("2026-12-15"),
            Some("2026-12-15"),
            "America/Mexico_City",
        )
        .expect("calendario de la excepción");
        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].calendar_id, work.id);

        let results = search(
            &conn,
            "serie",
            Some(&calendar.id),
            Some("2026-12-15"),
            Some("2026-12-15"),
            "America/Mexico_City",
        )
        .expect("calendario del maestro");
        assert!(results.events.is_empty());
    }

    #[test]
    fn busqueda_filtrada_ignora_series_de_otros_calendarios() {
        let mut conn = onboarded();
        let personal = default_calendar(&conn);
        let work = create_calendar(&mut conn, "Trabajo", "#0ea5e9").expect("calendario");

        let mut input = recurring_input(
            &personal.id,
            "2000-01-01T09:00",
            "2000-01-01T10:00",
            "FREQ=DAILY",
        );
        input.title = "Serie larga".into();
        let master = create_event(&mut conn, &input).expect("serie");

        let results = search(
            &conn,
            "",
            Some(&work.id),
            Some("2026-12-14"),
            Some("2026-12-14"),
            "America/Mexico_City",
        )
        .expect("la serie de otro calendario no debe romper la búsqueda");
        assert!(results.events.is_empty());

        let mut moved = input.clone();
        moved.calendar_id = work.id.clone();
        moved.start = "2026-12-14T09:00".into();
        moved.end = "2026-12-14T10:00".into();
        update_event_occurrence(&mut conn, &master.id, "2026-12-14T09:00:00", &moved)
            .expect("mover instancia");

        let results = search(
            &conn,
            "",
            Some(&work.id),
            Some("2026-12-14"),
            Some("2026-12-14"),
            "America/Mexico_City",
        )
        .expect("la excepción movida sí debe aparecer");
        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].calendar_id, work.id);
    }

    #[test]
    fn busqueda_con_muchas_coincidencias_aplica_el_calendario_antes_del_limite() {
        let mut conn = onboarded();
        let personal = default_calendar(&conn);
        let work = create_calendar(&mut conn, "Trabajo", "#0ea5e9").expect("calendario");
        let user: String = conn
            .query_row(
                "SELECT id FROM users WHERE deleted_at IS NULL LIMIT 1",
                [],
                |row| row.get(0),
            )
            .expect("usuario");

        {
            let tx = conn.transaction().expect("transacción");
            for index in 0..600 {
                tx.execute(
                    "INSERT INTO events
                        (id, user_id, calendar_id, title, description, start_utc, end_utc,
                         start_local, end_local, timezone, all_day, status, created_at, updated_at)
                     VALUES (?1, ?2, ?3, 'Comun', '', '2026-06-14T16:00:00Z',
                             '2026-06-14T17:00:00Z', '2026-06-14T10:00:00',
                             '2026-06-14T11:00:00', 'UTC', 0, 'confirmed',
                             '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    params![format!("comun-a-{index}"), user, personal.id],
                )
                .expect("evento A");
                tx.execute(
                    "INSERT INTO tasks
                        (id, user_id, calendar_id, title, description, status, priority,
                         due_local, created_at, updated_at)
                     VALUES (?1, ?2, ?3, 'Comun', '', 'pending', 0, '2026-06-14',
                             '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    params![format!("comun-t-a-{index}"), user, personal.id],
                )
                .expect("tarea A");
            }
            tx.execute(
                "INSERT INTO events
                    (id, user_id, calendar_id, title, description, start_utc, end_utc,
                     start_local, end_local, timezone, all_day, status, created_at, updated_at)
                 VALUES ('comun-b', ?1, ?2, 'Comun', '', '2026-12-14T16:00:00Z',
                         '2026-12-14T17:00:00Z', '2026-12-14T10:00:00',
                         '2026-12-14T11:00:00', 'UTC', 0, 'confirmed',
                         '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                params![user, work.id],
            )
            .expect("evento B");
            tx.execute(
                "INSERT INTO tasks
                    (id, user_id, calendar_id, title, description, status, priority,
                     due_local, created_at, updated_at)
                 VALUES ('comun-t-b', ?1, ?2, 'Comun', '', 'pending', 0, '2026-12-14',
                         '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                params![user, work.id],
            )
            .expect("tarea B");
            tx.commit().expect("commit");
        }

        let results = search(
            &conn,
            "comun",
            Some(&work.id),
            None,
            None,
            "America/Mexico_City",
        )
        .expect("búsqueda filtrada");
        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].id, "comun-b");
        assert_eq!(results.tasks.len(), 1);
        assert_eq!(results.tasks[0].id, "comun-t-b");
    }

    #[test]
    fn busqueda_con_muchas_coincidencias_aplica_las_fechas_antes_del_limite() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let user: String = conn
            .query_row(
                "SELECT id FROM users WHERE deleted_at IS NULL LIMIT 1",
                [],
                |row| row.get(0),
            )
            .expect("usuario");

        {
            let tx = conn.transaction().expect("transacción");
            for index in 0..600 {
                tx.execute(
                    "INSERT INTO events
                        (id, user_id, calendar_id, title, description, start_utc, end_utc,
                         start_local, end_local, timezone, all_day, status, created_at, updated_at)
                     VALUES (?1, ?2, ?3, 'Reunion', '', '2026-06-14T16:00:00Z',
                             '2026-06-14T17:00:00Z', '2026-06-14T10:00:00',
                             '2026-06-14T11:00:00', 'UTC', 0, 'confirmed',
                             '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    params![format!("fecha-a-{index}"), user, calendar.id],
                )
                .expect("evento A");
                tx.execute(
                    "INSERT INTO tasks
                        (id, user_id, calendar_id, title, description, status, priority,
                         due_local, created_at, updated_at)
                     VALUES (?1, ?2, ?3, 'Reunion', '', 'pending', 0, '2026-06-14',
                             '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    params![format!("fecha-t-a-{index}"), user, calendar.id],
                )
                .expect("tarea A");
            }
            tx.execute(
                "INSERT INTO events
                    (id, user_id, calendar_id, title, description, start_utc, end_utc,
                     start_local, end_local, timezone, all_day, status, created_at, updated_at)
                 VALUES ('fecha-b', ?1, ?2, 'Reunion', '', '2026-12-14T16:00:00Z',
                         '2026-12-14T17:00:00Z', '2026-12-14T10:00:00',
                         '2026-12-14T11:00:00', 'UTC', 0, 'confirmed',
                         '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                params![user, calendar.id],
            )
            .expect("evento B");
            tx.execute(
                "INSERT INTO tasks
                    (id, user_id, calendar_id, title, description, status, priority,
                     due_local, created_at, updated_at)
                 VALUES ('fecha-t-b', ?1, ?2, 'Reunion', '', 'pending', 0, '2026-12-14',
                         '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                params![user, calendar.id],
            )
            .expect("tarea B");
            tx.commit().expect("commit");
        }

        let results = search(
            &conn,
            "reunion",
            None,
            Some("2026-12-14"),
            Some("2026-12-14"),
            "America/Mexico_City",
        )
        .expect("búsqueda por fecha");
        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].id, "fecha-b");
        assert_eq!(results.tasks.len(), 1);
        assert_eq!(results.tasks[0].id, "fecha-t-b");
    }

    #[test]
    fn busqueda_ignora_datos_de_otros_usuarios_antes_del_limite() {
        let mut conn = onboarded();
        let personal = default_calendar(&conn);
        let user: String = conn
            .query_row(
                "SELECT id FROM users WHERE deleted_at IS NULL LIMIT 1",
                [],
                |row| row.get(0),
            )
            .expect("usuario local");

        conn.execute(
            "INSERT INTO users (id, display_name, created_at, updated_at)
             VALUES ('u-ajeno', 'Ajeno', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("usuario ajeno");
        conn.execute(
            "INSERT INTO calendars
                (id, user_id, name, color, visible, is_default, sort_order, created_at, updated_at)
             VALUES ('c-ajeno', 'u-ajeno', 'Ajeno', '#ef4444', 1, 1, 0,
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .expect("calendario ajeno");

        {
            let tx = conn.transaction().expect("transacción");
            for index in 0..600 {
                tx.execute(
                    "INSERT INTO events
                        (id, user_id, calendar_id, title, description, start_utc, end_utc,
                         start_local, end_local, timezone, all_day, status, created_at, updated_at)
                     VALUES (?1, 'u-ajeno', 'c-ajeno', 'Ajeno comun', '',
                             '2026-06-14T16:00:00Z', '2026-06-14T17:00:00Z',
                             '2026-06-14T10:00:00', '2026-06-14T11:00:00', 'UTC', 0,
                             'confirmed', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    [format!("ajeno-e-{index}")],
                )
                .expect("evento ajeno");
                tx.execute(
                    "INSERT INTO tasks
                        (id, user_id, calendar_id, title, description, status, priority,
                         due_local, created_at, updated_at)
                     VALUES (?1, 'u-ajeno', 'c-ajeno', 'Ajeno comun', '', 'pending', 0,
                             '2026-06-14', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    [format!("ajeno-t-{index}")],
                )
                .expect("tarea ajena");
            }
            tx.execute(
                "INSERT INTO events
                    (id, user_id, calendar_id, title, description, start_utc, end_utc,
                     start_local, end_local, timezone, all_day, status, created_at, updated_at)
                 VALUES ('local-e', ?1, ?2, 'Comun local', '', '2026-12-14T16:00:00Z',
                         '2026-12-14T17:00:00Z', '2026-12-14T10:00:00',
                         '2026-12-14T11:00:00', 'UTC', 0, 'confirmed',
                         '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                params![user, personal.id],
            )
            .expect("evento local");
            tx.execute(
                "INSERT INTO tasks
                    (id, user_id, calendar_id, title, description, status, priority,
                     due_local, created_at, updated_at)
                 VALUES ('local-t', ?1, ?2, 'Comun local', '', 'pending', 0, '2026-12-14',
                         '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                params![user, personal.id],
            )
            .expect("tarea local");
            tx.commit().expect("commit");
        }

        let results =
            search(&conn, "comun", None, None, None, "America/Mexico_City").expect("búsqueda");
        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].id, "local-e");
        assert_eq!(results.tasks.len(), 1);
        assert_eq!(results.tasks[0].id, "local-t");
    }

    #[test]
    fn una_serie_larga_en_un_rango_amplio_no_aborta_la_busqueda() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut series = recurring_input(
            &calendar.id,
            "2000-01-01T09:00",
            "2000-01-01T10:00",
            "FREQ=DAILY",
        );
        series.title = "Reunión diaria".into();
        create_event(&mut conn, &series).expect("serie");

        let mut single = event_input(&calendar.id);
        single.title = "Reunión puntual".into();
        single.start = "2026-06-01T10:00".into();
        single.end = "2026-06-01T11:00".into();
        create_event(&mut conn, &single).expect("evento");

        let results = search(
            &conn,
            "reunion",
            None,
            Some("2000-01-01"),
            Some("2026-12-31"),
            "America/Mexico_City",
        )
        .expect("la serie larga no debe abortar la búsqueda");
        assert!(
            results
                .events
                .iter()
                .any(|event| event.title == "Reunión puntual")
        );
        assert!(
            !results
                .events
                .iter()
                .any(|event| event.title == "Reunión diaria")
        );
    }

    #[test]
    fn descarta_series_terminadas_segun_su_regla() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let range_start = DateTime::parse_from_rfc3339("2026-06-01T00:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);

        let create =
            |start: &str, end: &str, rule: &str| recurring_input(&calendar.id, start, end, rule);

        let old_daily = create("2000-01-01T09:00", "2000-01-01T10:00", "FREQ=DAILY;COUNT=1");
        let old_daily = create_event(&mut conn, &old_daily).expect("diaria vieja");
        assert!(rule_ended_before(&old_daily, range_start, "2026-06-01"));

        let old_until = create(
            "2000-01-01T09:00",
            "2000-01-01T10:00",
            "FREQ=WEEKLY;UNTIL=20050101T000000Z",
        );
        let old_until = create_event(&mut conn, &old_until).expect("semanal con until");
        assert!(rule_ended_before(&old_until, range_start, "2026-06-01"));

        let timezone: Tz = "America/Mexico_City".parse().expect("zona");
        assert!(parse_rule_until("20050101", &timezone).is_some());
        assert!(parse_rule_until("20050101T000000", &timezone).is_some());
        assert!(parse_rule_until("20050101T000000Z", &timezone).is_some());
        assert!(parse_rule_until("no-es-fecha", &timezone).is_none());

        let future = create(
            "2026-05-01T09:00",
            "2026-05-01T10:00",
            "FREQ=DAILY;COUNT=100",
        );
        let future = create_event(&mut conn, &future).expect("futura");
        assert!(!rule_ended_before(&future, range_start, "2026-06-01"));

        let with_by = create(
            "2000-01-01T09:00",
            "2000-01-01T10:00",
            "FREQ=WEEKLY;BYDAY=MO;COUNT=2",
        );
        let with_by = create_event(&mut conn, &with_by).expect("con BYDAY");
        assert!(!rule_ended_before(&with_by, range_start, "2026-06-01"));

        let infinite = create("2000-01-01T09:00", "2000-01-01T10:00", "FREQ=DAILY");
        let infinite = create_event(&mut conn, &infinite).expect("infinita");
        assert!(!rule_ended_before(&infinite, range_start, "2026-06-01"));

        let old_monthly = create(
            "2000-01-01T09:00",
            "2000-01-01T10:00",
            "FREQ=MONTHLY;COUNT=2",
        );
        let old_monthly = create_event(&mut conn, &old_monthly).expect("mensual");
        assert!(!rule_ended_before(&old_monthly, range_start, "2026-06-01"));

        let old_yearly = create(
            "2000-01-01T09:00",
            "2000-01-01T10:00",
            "FREQ=YEARLY;COUNT=2",
        );
        let old_yearly = create_event(&mut conn, &old_yearly).expect("anual");
        assert!(!rule_ended_before(&old_yearly, range_start, "2026-06-01"));

        let mut all_day = recurring_input(
            &calendar.id,
            "2000-01-01",
            "2000-01-02",
            "FREQ=DAILY;COUNT=1",
        );
        all_day.all_day = true;
        let all_day = create_event(&mut conn, &all_day).expect("todo el día");
        assert!(rule_ended_before(&all_day, range_start, "2026-06-01"));
    }

    #[test]
    fn serie_mensual_con_dia_31_no_se_descarta() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-01-31T09:00",
            "2026-01-31T10:00",
            "FREQ=MONTHLY;COUNT=2",
        );
        input.title = "Reunión mensual".into();
        create_event(&mut conn, &input).expect("serie");

        let results = search(
            &conn,
            "reunion",
            None,
            Some("2026-03-31"),
            Some("2026-03-31"),
            "America/Mexico_City",
        )
        .expect("búsqueda");
        assert_eq!(results.events.len(), 1);
        assert_eq!(
            results.events[0].occurrence_id,
            "2026-03-31T09:00:00".to_string()
        );
    }

    #[test]
    fn serie_terminada_con_ocurrencia_movida_se_encuentra() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2000-01-01T09:00",
            "2000-01-01T10:00",
            "FREQ=DAILY;COUNT=1",
        );
        input.title = "Reunión movida".into();
        let master = create_event(&mut conn, &input).expect("serie");

        let mut moved = input.clone();
        moved.start = "2026-06-01T09:00".into();
        moved.end = "2026-06-01T10:00".into();
        update_event_occurrence(&mut conn, &master.id, "2000-01-01T09:00:00", &moved)
            .expect("mover ocurrencia");

        let results = search(
            &conn,
            "reunion",
            None,
            Some("2026-06-01"),
            Some("2026-06-01"),
            "America/Mexico_City",
        )
        .expect("búsqueda");
        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].start_local, "2026-06-01T09:00:00");
    }

    #[test]
    fn busqueda_de_tareas_incluye_pendientes_entre_muchas_completadas() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let user: String = conn
            .query_row(
                "SELECT id FROM users WHERE deleted_at IS NULL LIMIT 1",
                [],
                |row| row.get(0),
            )
            .expect("usuario");

        {
            let tx = conn.transaction().expect("transacción");
            for index in 0..60 {
                tx.execute(
                    "INSERT INTO tasks
                        (id, user_id, calendar_id, title, description, status, priority,
                         due_local, completed_at, created_at, updated_at)
                     VALUES (?1, ?2, ?3, 'Comun', '', 'completed', 0, '2026-06-01',
                             '2026-06-01T10:00:00Z', '2026-01-01T00:00:00Z',
                             '2026-01-01T00:00:00Z')",
                    params![format!("completada-{index}"), user, calendar.id],
                )
                .expect("tarea completada");
            }
            tx.execute(
                "INSERT INTO tasks
                    (id, user_id, calendar_id, title, description, status, priority,
                     due_local, created_at, updated_at)
                 VALUES ('pendiente', ?1, ?2, 'Comun pendiente', '', 'pending', 3,
                         '2026-12-01', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                params![user, calendar.id],
            )
            .expect("tarea pendiente");
            tx.commit().expect("commit");
        }

        let results =
            search(&conn, "comun", None, None, None, "America/Mexico_City").expect("búsqueda");
        assert_eq!(results.tasks.len(), MAX_SEARCH_RESULTS);
        assert_eq!(results.tasks[0].id, "pendiente");
    }

    #[test]
    fn busqueda_omite_series_terminadas_fuera_del_rango() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        {
            let tx = conn.transaction().expect("transacción");
            for index in 0..9_999 {
                tx.execute(
                    "INSERT INTO events
                        (id, user_id, calendar_id, title, description, start_utc, end_utc,
                         start_local, end_local, timezone, all_day, status, rrule, created_at,
                         updated_at)
                     VALUES (?1, (SELECT id FROM users LIMIT 1), ?2, 'Reunión vieja', '',
                             '2000-01-01T09:00:00Z', '2000-01-01T10:00:00Z',
                             '2000-01-01T09:00:00', '2000-01-01T10:00:00', 'UTC', 0,
                             'confirmed', 'FREQ=DAILY;COUNT=1',
                             '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    params![format!("vieja-{index}"), calendar.id],
                )
                .expect("serie vieja");
            }
            tx.execute(
                "INSERT INTO events
                    (id, user_id, calendar_id, title, description, start_utc, end_utc,
                     start_local, end_local, timezone, all_day, status, created_at, updated_at)
                 VALUES ('puntual', (SELECT id FROM users LIMIT 1), ?1, 'Reunión puntual', '',
                         '2026-06-01T10:00:00Z', '2026-06-01T11:00:00Z',
                         '2026-06-01T10:00:00', '2026-06-01T11:00:00', 'UTC', 0,
                         'confirmed', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                [&calendar.id],
            )
            .expect("evento puntual");
            tx.commit().expect("commit");
        }

        let started = std::time::Instant::now();
        let results = search(
            &conn,
            "reunion",
            None,
            Some("2026-06-01"),
            Some("2026-06-02"),
            "America/Mexico_City",
        )
        .expect("búsqueda");
        let elapsed = started.elapsed();
        println!("10 000 series fuera de rango: {elapsed:?}");

        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].id, "puntual");
        let threshold = if cfg!(debug_assertions) { 1000 } else { 200 };
        assert!(
            elapsed.as_millis() < threshold,
            "la búsqueda debe tardar menos de {threshold} ms, tardó {elapsed:?}"
        );
    }

    #[test]
    fn busqueda_con_diez_mil_series_es_rapida() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        {
            let tx = conn.transaction().expect("transacción");
            for index in 0..10_000 {
                tx.execute(
                    "INSERT INTO events
                        (id, user_id, calendar_id, title, description, start_utc, end_utc,
                         start_local, end_local, timezone, all_day, status, rrule, created_at,
                         updated_at)
                     VALUES (?1, (SELECT id FROM users LIMIT 1), ?2, 'Reunión diaria', '',
                             '2026-06-01T09:00:00Z', '2026-06-01T10:00:00Z',
                             '2026-06-01T09:00:00', '2026-06-01T10:00:00', 'UTC', 0,
                             'confirmed', 'FREQ=DAILY;COUNT=100',
                             '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    params![format!("serie-{index}"), calendar.id],
                )
                .expect("serie");
            }
            tx.commit().expect("commit");
        }

        let started = std::time::Instant::now();
        let results = search(
            &conn,
            "reunion",
            None,
            Some("2026-06-01"),
            Some("2026-06-02"),
            "America/Mexico_City",
        )
        .expect("búsqueda de series");
        let elapsed = started.elapsed();
        println!("búsqueda con 10 000 series: {elapsed:?}");

        assert_eq!(results.events.len(), MAX_SEARCH_RESULTS);
        // La puerta de F4 es 200 ms con 10 000 entidades en release.
        let threshold = if cfg!(debug_assertions) { 1000 } else { 200 };
        assert!(
            elapsed.as_millis() < threshold,
            "la búsqueda debe tardar menos de {threshold} ms, tardó {elapsed:?}"
        );
    }

    #[test]
    fn busqueda_con_diez_mil_entidades_es_rapida() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);

        {
            let tx = conn.transaction().expect("transacción");
            for index in 0..5_000 {
                tx.execute(
                    "INSERT INTO events
                        (id, user_id, calendar_id, title, description, start_utc, end_utc,
                         start_local, end_local, timezone, all_day, status, created_at, updated_at)
                     VALUES (?1, (SELECT id FROM users LIMIT 1), ?2, ?3, '', ?4, ?5,
                             ?4, ?5, 'UTC', 0, 'confirmed', '2026-01-01T00:00:00Z',
                             '2026-01-01T00:00:00Z')",
                    params![
                        format!("evento-{index}"),
                        calendar.id,
                        format!("Evento índice {index}"),
                        "2026-06-01T10:00:00Z",
                        "2026-06-01T11:00:00Z"
                    ],
                )
                .expect("evento");
                tx.execute(
                    "INSERT INTO tasks
                        (id, user_id, calendar_id, title, description, status, priority,
                         due_local, created_at, updated_at)
                     VALUES (?1, (SELECT id FROM users LIMIT 1), ?2, ?3, '', 'pending', 0,
                             '2026-12-20', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    params![
                        format!("tarea-{index}"),
                        calendar.id,
                        format!("Tarea índice {index}")
                    ],
                )
                .expect("tarea");
            }
            tx.commit().expect("commit");
        }

        let started = std::time::Instant::now();
        let results = search(
            &conn,
            "indice 4999",
            None,
            None,
            None,
            "America/Mexico_City",
        )
        .expect("búsqueda");
        let elapsed = started.elapsed();
        println!("búsqueda con 10 000 entidades: {elapsed:?}");

        assert_eq!(results.events.len(), 1);
        assert_eq!(results.tasks.len(), 1);
        let threshold = if cfg!(debug_assertions) { 200 } else { 50 };
        assert!(
            elapsed.as_millis() < threshold,
            "la búsqueda debe tardar menos de {threshold} ms, tardó {elapsed:?}"
        );
    }

    #[test]
    fn guarda_recordatorios_multiples_y_valida_rango() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "UTC".into();
        input.start = "2026-12-14T10:00".into();
        input.end = "2026-12-14T11:00".into();
        let event = create_event(&mut conn, &input).expect("evento");

        let reminders =
            set_event_reminders(&mut conn, &event.id, &[1440, 10, 10]).expect("recordatorios");
        assert_eq!(
            reminders
                .iter()
                .map(|reminder| reminder.minutes_before)
                .collect::<Vec<_>>(),
            vec![10, 1440]
        );
        assert_eq!(
            list_event_reminders(&conn, &event.id)
                .expect("listar")
                .len(),
            2
        );
        assert!(matches!(
            set_event_reminders(&mut conn, &event.id, &[40_321]),
            Err(ServiceError::InvalidReminder)
        ));
        assert!(
            set_event_reminders(&mut conn, &event.id, &[])
                .expect("vaciar")
                .is_empty()
        );
    }

    #[test]
    fn las_alarmas_disparan_una_vez_y_se_posponen() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.title = "Cita con alarma".into();
        input.timezone = "UTC".into();
        input.start = "2026-12-14T10:00".into();
        input.end = "2026-12-14T11:00".into();
        let event = create_event(&mut conn, &input).expect("evento");
        set_event_reminders(&mut conn, &event.id, &[10]).expect("recordatorio");

        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");
        sync_alarm_jobs(&mut conn, start).expect("sincronizar de nuevo");
        let jobs: i64 = conn
            .query_row("SELECT count(*) FROM alarm_jobs", [], |row| row.get(0))
            .expect("trabajos");
        assert_eq!(jobs, 1);
        assert!(take_due_alarms(&mut conn, start).expect("antes").is_empty());

        let due_at = DateTime::parse_from_rfc3339("2026-12-14T09:50:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        let due = take_due_alarms(&mut conn, due_at).expect("disparar");
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].title, "Cita con alarma");
        assert!(due[0].start_local.starts_with("2026-12-14T10:00"));
        assert!(
            take_due_alarms(&mut conn, due_at)
                .expect("sin duplicados")
                .is_empty()
        );

        snooze_alarm_at(&mut conn, &due[0].id, 5, due_at).expect("posponer");
        let before = due_at + chrono::Duration::minutes(4);
        assert!(
            take_due_alarms(&mut conn, before)
                .expect("antes snooze")
                .is_empty()
        );
        let after = due_at + chrono::Duration::minutes(5);
        assert_eq!(take_due_alarms(&mut conn, after).expect("snooze").len(), 1);
        dismiss_alarm(&mut conn, &due[0].id).expect("descartar");
    }

    #[test]
    fn borrar_o_mover_una_ocurrencia_limpia_sus_alarmas() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T10:00",
            "2026-12-14T11:00",
            "FREQ=DAILY;COUNT=3",
        );
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("serie");
        set_event_reminders(&mut conn, &event.id, &[0]).expect("recordatorio");
        let now = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, now).expect("sincronizar");

        let events = list_events(&conn, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z", "UTC")
            .expect("eventos");
        let first = events
            .iter()
            .find(|event| event.start_local.starts_with("2026-12-14T10:00"))
            .expect("primera");
        let second = events
            .iter()
            .find(|event| event.start_local.starts_with("2026-12-15T10:00"))
            .expect("segunda");

        let first_job: String = conn
            .query_row(
                "SELECT id FROM alarm_jobs
                 WHERE event_id = ?1 AND occurrence_local = ?2",
                params![event.id, first.occurrence_id],
                |row| row.get(0),
            )
            .expect("trabajo");
        snooze_alarm_at(&mut conn, &first_job, 5, now).expect("posponer");
        delete_event_occurrence(&mut conn, &event.id, &first.occurrence_id)
            .expect("borrar ocurrencia");
        let remaining: i64 = conn
            .query_row(
                "SELECT count(*) FROM alarm_jobs
                 WHERE event_id = ?1 AND occurrence_local = ?2",
                params![event.id, first.occurrence_id],
                |row| row.get(0),
            )
            .expect("restantes");
        assert_eq!(remaining, 0);

        let mut moved = event_input(&calendar.id);
        moved.timezone = "UTC".into();
        moved.start = "2026-12-15T15:00".into();
        moved.end = "2026-12-15T16:00".into();
        update_event_occurrence(&mut conn, &event.id, &second.occurrence_id, &moved)
            .expect("mover ocurrencia");
        let remaining: i64 = conn
            .query_row(
                "SELECT count(*) FROM alarm_jobs
                 WHERE event_id = ?1 AND occurrence_local = ?2",
                params![event.id, second.occurrence_id],
                |row| row.get(0),
            )
            .expect("restantes tras mover");
        assert_eq!(remaining, 0);

        sync_alarm_jobs(&mut conn, now).expect("resincronizar");
        let trigger: String = conn
            .query_row(
                "SELECT trigger_utc FROM alarm_jobs
                 WHERE event_id = ?1 AND occurrence_local = ?2",
                params![event.id, second.occurrence_id],
                |row| row.get(0),
            )
            .expect("nueva alarma");
        assert_eq!(trigger, "2026-12-15T15:00:00Z");

        let due = take_due_alarms(
            &mut conn,
            DateTime::parse_from_rfc3339("2026-12-15T15:00:00Z")
                .expect("fecha")
                .with_timezone(&Utc),
        )
        .expect("notificar ocurrencia movida");
        assert_eq!(due.len(), 1);
        assert!(due[0].start_local.starts_with("2026-12-15T15:00"));
        let resolved = get_event_occurrence(
            &conn,
            &event.id,
            &second.occurrence_id,
            &due[0].start_local,
            "UTC",
        )
        .expect("abrir ocurrencia movida");
        assert!(resolved.start_local.starts_with("2026-12-15T15:00"));
        assert_eq!(resolved.occurrence_id, second.occurrence_id);
    }

    #[test]
    fn una_ocurrencia_movida_lejos_se_puede_volver_a_editar() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T10:00",
            "2026-12-14T11:00",
            "FREQ=DAILY;COUNT=5",
        );
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("serie");
        let events = list_events(&conn, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z", "UTC")
            .expect("eventos");
        let occurrence = events
            .iter()
            .find(|event| event.start_local.starts_with("2026-12-15T10:00"))
            .expect("ocurrencia");

        let mut moved = event_input(&calendar.id);
        moved.timezone = "UTC".into();
        moved.title = "Movida lejos".into();
        moved.start = "2026-12-20T15:00".into();
        moved.end = "2026-12-20T16:00".into();
        let first =
            update_event_occurrence(&mut conn, &event.id, &occurrence.occurrence_id, &moved)
                .expect("mover lejos");
        assert!(first.start_local.starts_with("2026-12-20T15:00"));

        let mut edited = moved.clone();
        edited.title = "Título nuevo".into();
        let second =
            update_event_occurrence(&mut conn, &event.id, &occurrence.occurrence_id, &edited)
                .expect("volver a editar la ocurrencia movida");
        assert_eq!(second.title, "Título nuevo");
        assert!(second.start_local.starts_with("2026-12-20T15:00"));
    }

    #[test]
    fn mover_una_ocurrencia_tras_disparar_no_repite_el_aviso() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T10:00",
            "2026-12-14T11:00",
            "FREQ=DAILY;COUNT=2",
        );
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("serie");
        set_event_reminders(&mut conn, &event.id, &[0]).expect("recordatorio");
        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");
        let due_at = DateTime::parse_from_rfc3339("2026-12-14T10:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        assert_eq!(
            take_due_alarms(&mut conn, due_at).expect("disparar").len(),
            1
        );

        let events = list_events(&conn, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z", "UTC")
            .expect("eventos");
        let first = events
            .iter()
            .find(|event| event.start_local.starts_with("2026-12-14T10:00"))
            .expect("primera");
        let mut moved = event_input(&calendar.id);
        moved.timezone = "UTC".into();
        moved.start = "2026-12-14T15:00".into();
        moved.end = "2026-12-14T16:00".into();
        update_event_occurrence(&mut conn, &event.id, &first.occurrence_id, &moved)
            .expect("mover tras disparar");

        sync_alarm_jobs(&mut conn, due_at).expect("resincronizar");
        assert!(
            take_due_alarms(&mut conn, due_at)
                .expect("sin repetición")
                .is_empty()
        );
    }

    #[test]
    fn mover_una_ocurrencia_con_snooze_conserva_el_snooze() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T10:00",
            "2026-12-14T11:00",
            "FREQ=DAILY;COUNT=2",
        );
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("serie");
        set_event_reminders(&mut conn, &event.id, &[0]).expect("recordatorio");
        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");
        let due_at = DateTime::parse_from_rfc3339("2026-12-14T10:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        let due = take_due_alarms(&mut conn, due_at).expect("disparar");
        snooze_alarm_at(&mut conn, &due[0].id, 10, due_at).expect("posponer");

        let events = list_events(&conn, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z", "UTC")
            .expect("eventos");
        let first = events
            .iter()
            .find(|event| event.start_local.starts_with("2026-12-14T10:00"))
            .expect("primera");
        let mut moved = event_input(&calendar.id);
        moved.timezone = "UTC".into();
        moved.start = "2026-12-14T15:00".into();
        moved.end = "2026-12-14T16:00".into();
        update_event_occurrence(&mut conn, &event.id, &first.occurrence_id, &moved)
            .expect("mover con snooze");

        let state: (String, String) = conn
            .query_row(
                "SELECT state, trigger_utc FROM alarm_jobs WHERE id = ?1",
                [&due[0].id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("snooze conservado");
        assert_eq!(state.0, "snoozed");
        assert_eq!(state.1, "2026-12-14T10:10:00Z");
        sync_alarm_jobs(&mut conn, due_at).expect("resincronizar");
        assert!(
            take_due_alarms(&mut conn, due_at + chrono::Duration::minutes(5))
                .expect("antes")
                .is_empty()
        );
        assert_eq!(
            take_due_alarms(&mut conn, due_at + chrono::Duration::minutes(10))
                .expect("snooze")
                .len(),
            1
        );
    }

    #[test]
    fn limpia_recordatorios_duplicados_antiguos() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("evento");
        set_event_reminders(&mut conn, &event.id, &[0]).expect("recordatorio");
        let user_id: String = conn
            .query_row(
                "SELECT id FROM users WHERE deleted_at IS NULL LIMIT 1",
                [],
                |row| row.get(0),
            )
            .expect("usuario");
        conn.execute(
            "INSERT INTO reminders
                (id, user_id, event_id, minutes_before, created_at, updated_at, revision, origin)
             VALUES ('duplicado', ?1, ?2, 0, '2099-01-01T00:00:00Z',
                     '2099-01-01T00:00:00Z', 1, 'local')",
            params![user_id, event.id],
        )
        .expect("duplicado");

        let cleaned = set_event_reminders(&mut conn, &event.id, &[0]).expect("limpiar");
        assert_eq!(cleaned.len(), 1);
        let active: i64 = conn
            .query_row(
                "SELECT count(*) FROM reminders
                 WHERE event_id = ?1 AND deleted_at IS NULL",
                [&event.id],
                |row| row.get(0),
            )
            .expect("recordatorios activos");
        assert_eq!(active, 1);
    }

    #[test]
    fn el_catch_up_respeta_la_creacion_del_recordatorio() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let now = Utc::now();
        let format = "%Y-%m-%dT%H:%M";

        let start = (now + chrono::Duration::minutes(10))
            .format(format)
            .to_string();
        let end = (now + chrono::Duration::minutes(70))
            .format(format)
            .to_string();
        let mut old_reminder = event_input(&calendar.id);
        old_reminder.timezone = "UTC".into();
        old_reminder.start = start;
        old_reminder.end = end;
        let old = create_event(&mut conn, &old_reminder).expect("evento antiguo");
        set_event_reminders(&mut conn, &old.id, &[0]).expect("recordatorio antiguo");
        conn.execute(
            "UPDATE reminders SET created_at = ?2 WHERE event_id = ?1",
            params![old.id, format_utc(now - chrono::Duration::hours(1))],
        )
        .expect("retrasar creación");
        sync_alarm_jobs(&mut conn, now + chrono::Duration::minutes(20)).expect("recuperar");
        assert_eq!(
            take_due_alarms(&mut conn, now + chrono::Duration::minutes(20))
                .expect("aviso recuperado")
                .len(),
            1
        );

        let start = (now - chrono::Duration::hours(2))
            .format(format)
            .to_string();
        let end = (now - chrono::Duration::hours(1))
            .format(format)
            .to_string();
        let mut retroactive = event_input(&calendar.id);
        retroactive.timezone = "UTC".into();
        retroactive.start = start;
        retroactive.end = end;
        let new = create_event(&mut conn, &retroactive).expect("evento retroactivo");
        set_event_reminders(&mut conn, &new.id, &[60]).expect("recordatorio retroactivo");
        sync_alarm_jobs(&mut conn, now).expect("omitir retroactivo");
        let jobs: i64 = conn
            .query_row(
                "SELECT count(*) FROM alarm_jobs WHERE event_id = ?1",
                [&new.id],
                |row| row.get(0),
            )
            .expect("trabajos retroactivos");
        assert_eq!(jobs, 0);
    }

    #[test]
    fn reinicia_los_intentos_al_mostrar_correctamente() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("evento");
        set_event_reminders(&mut conn, &event.id, &[10]).expect("recordatorio");
        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");
        let due_at = start + chrono::Duration::minutes(50);
        let due = take_due_alarms(&mut conn, due_at).expect("disparar");
        conn.execute(
            "UPDATE alarm_jobs SET attempts = 2 WHERE id = ?1",
            [&due[0].id],
        )
        .expect("simular fallos");
        reset_alarm_attempts(&conn, &due[0].id).expect("reiniciar");
        let attempts: i64 = conn
            .query_row(
                "SELECT attempts FROM alarm_jobs WHERE id = ?1",
                [&due[0].id],
                |row| row.get(0),
            )
            .expect("intentos");
        assert_eq!(attempts, 0);
    }

    #[test]
    fn anadir_un_recordatorio_conserva_los_avisos_existentes() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("evento");
        let first = set_event_reminders(&mut conn, &event.id, &[0]).expect("primer recordatorio");
        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");
        let due_at = DateTime::parse_from_rfc3339("2026-12-14T10:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        assert_eq!(
            take_due_alarms(&mut conn, due_at).expect("disparar").len(),
            1
        );

        let updated =
            set_event_reminders(&mut conn, &event.id, &[0, 30]).expect("añadir recordatorio");
        assert_eq!(updated.len(), 2);
        assert_eq!(
            updated
                .iter()
                .find(|reminder| reminder.minutes_before == 0)
                .expect("cero")
                .id,
            first[0].id
        );
        sync_alarm_jobs(&mut conn, due_at).expect("resincronizar");
        let new_due = take_due_alarms(&mut conn, due_at).expect("nuevo recordatorio");
        assert_eq!(new_due.len(), 1);
        let original_jobs: i64 = conn
            .query_row(
                "SELECT count(*) FROM alarm_jobs WHERE reminder_id = ?1",
                [&first[0].id],
                |row| row.get(0),
            )
            .expect("trabajos del recordatorio original");
        assert_eq!(original_jobs, 1, "el aviso ya disparado no se duplica");
        assert!(
            take_due_alarms(&mut conn, due_at)
                .expect("sin más avisos")
                .is_empty()
        );
    }

    #[test]
    fn editar_el_titulo_de_una_ocurrencia_no_repite_el_aviso() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T10:00",
            "2026-12-14T11:00",
            "FREQ=DAILY;COUNT=2",
        );
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("serie");
        set_event_reminders(&mut conn, &event.id, &[0]).expect("recordatorio");
        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");
        let due_at = DateTime::parse_from_rfc3339("2026-12-14T10:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        assert_eq!(
            take_due_alarms(&mut conn, due_at).expect("disparar").len(),
            1
        );

        let events = list_events(&conn, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z", "UTC")
            .expect("eventos");
        let first = events
            .iter()
            .find(|event| event.start_local.starts_with("2026-12-14T10:00"))
            .expect("primera");
        let mut changed = event_input(&calendar.id);
        changed.title = "Solo cambia el título".into();
        changed.timezone = "UTC".into();
        update_event_occurrence(&mut conn, &event.id, &first.occurrence_id, &changed)
            .expect("editar título");

        sync_alarm_jobs(&mut conn, due_at).expect("resincronizar");
        assert!(
            take_due_alarms(&mut conn, due_at)
                .expect("sin duplicados")
                .is_empty()
        );
    }

    #[test]
    fn editar_el_titulo_de_una_ocurrencia_conserva_el_snooze() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T10:00",
            "2026-12-14T11:00",
            "FREQ=DAILY;COUNT=2",
        );
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("serie");
        set_event_reminders(&mut conn, &event.id, &[0]).expect("recordatorio");
        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");
        let due_at = DateTime::parse_from_rfc3339("2026-12-14T10:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        let due = take_due_alarms(&mut conn, due_at).expect("disparar");
        assert_eq!(due.len(), 1);
        snooze_alarm_at(&mut conn, &due[0].id, 10, due_at).expect("posponer");

        let events = list_events(&conn, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z", "UTC")
            .expect("eventos");
        let first = events
            .iter()
            .find(|event| event.start_local.starts_with("2026-12-14T10:00"))
            .expect("primera");
        let mut changed = event_input(&calendar.id);
        changed.title = "Título nuevo".into();
        changed.timezone = "UTC".into();
        update_event_occurrence(&mut conn, &event.id, &first.occurrence_id, &changed)
            .expect("editar título");

        let state: (String, String) = conn
            .query_row(
                "SELECT state, trigger_utc FROM alarm_jobs WHERE id = ?1",
                [&due[0].id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("trabajo conservado");
        assert_eq!(state.0, "snoozed");
        assert_eq!(state.1, "2026-12-14T10:10:00Z");
        sync_alarm_jobs(&mut conn, due_at + chrono::Duration::minutes(1)).expect("resincronizar");
        assert!(
            take_due_alarms(&mut conn, due_at + chrono::Duration::minutes(5))
                .expect("antes")
                .is_empty()
        );
        assert_eq!(
            take_due_alarms(&mut conn, due_at + chrono::Duration::minutes(10))
                .expect("snooze")
                .len(),
            1
        );
    }

    #[test]
    fn guardar_los_mismos_recordatorios_no_repite_el_aviso() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("evento");
        let reminders = set_event_reminders(&mut conn, &event.id, &[10]).expect("recordatorio");
        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");

        let due_at = DateTime::parse_from_rfc3339("2026-12-14T09:50:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        assert_eq!(
            take_due_alarms(&mut conn, due_at).expect("disparar").len(),
            1
        );

        let again = set_event_reminders(&mut conn, &event.id, &[10]).expect("guardar de nuevo");
        assert_eq!(again[0].id, reminders[0].id);
        sync_alarm_jobs(&mut conn, due_at).expect("resincronizar");
        assert!(
            take_due_alarms(&mut conn, due_at)
                .expect("sin duplicados")
                .is_empty()
        );
    }

    #[test]
    fn el_snooze_sobrevive_a_guardar_el_evento() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("evento");
        let reminders = set_event_reminders(&mut conn, &event.id, &[0]).expect("recordatorio");
        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");
        let due_at = DateTime::parse_from_rfc3339("2026-12-14T10:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        let due = take_due_alarms(&mut conn, due_at).expect("disparar");
        assert_eq!(due.len(), 1);
        conn.execute(
            "UPDATE alarm_jobs SET attempts = 2 WHERE id = ?1",
            [&due[0].id],
        )
        .expect("simular fallos");
        snooze_alarm_at(&mut conn, &due[0].id, 10, due_at).expect("posponer");
        let attempts: i64 = conn
            .query_row(
                "SELECT attempts FROM alarm_jobs WHERE id = ?1",
                [&due[0].id],
                |row| row.get(0),
            )
            .expect("intentos");
        assert_eq!(attempts, 0);

        let again = set_event_reminders(&mut conn, &event.id, &[0]).expect("guardar de nuevo");
        assert_eq!(again[0].id, reminders[0].id);
        sync_alarm_jobs(&mut conn, due_at + chrono::Duration::minutes(1)).expect("resincronizar");
        assert!(
            take_due_alarms(&mut conn, due_at + chrono::Duration::minutes(2))
                .expect("antes")
                .is_empty()
        );
        assert_eq!(
            take_due_alarms(&mut conn, due_at + chrono::Duration::minutes(10))
                .expect("snooze")
                .len(),
            1
        );
    }

    #[test]
    fn reintenta_una_alarma_si_falla_la_notificacion() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("evento");
        set_event_reminders(&mut conn, &event.id, &[10]).expect("recordatorio");
        let start = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, start).expect("sincronizar");
        let due_at = start + chrono::Duration::minutes(50);
        let due = take_due_alarms(&mut conn, due_at).expect("disparar");
        assert_eq!(due.len(), 1);

        retry_alarm_at(&mut conn, &due[0].id, 5, due_at).expect("reintentar");
        let state: String = conn
            .query_row(
                "SELECT state FROM alarm_jobs WHERE id = ?1",
                [&due[0].id],
                |row| row.get(0),
            )
            .expect("estado");
        assert_eq!(state, "snoozed");
        assert!(
            take_due_alarms(&mut conn, due_at + chrono::Duration::minutes(4))
                .expect("antes")
                .is_empty()
        );
        let retried =
            take_due_alarms(&mut conn, due_at + chrono::Duration::minutes(5)).expect("reintento");
        assert_eq!(retried.len(), 1);
        retry_alarm_at(&mut conn, &retried[0].id, 5, due_at).expect("segundo reintento");
        let again = take_due_alarms(&mut conn, due_at + chrono::Duration::minutes(10))
            .expect("tercer intento");
        assert_eq!(again.len(), 1);
        retry_alarm_at(&mut conn, &again[0].id, 5, due_at).expect("tercer fallo");
        let attempts: (String, i64) = conn
            .query_row(
                "SELECT state, attempts FROM alarm_jobs WHERE id = ?1",
                [&due[0].id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("estado final");
        assert_eq!(attempts, ("dismissed".to_string(), 3));
    }

    #[test]
    fn una_serie_genera_alarmas_por_ocurrencia_y_el_borrado_las_limpia() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T10:00",
            "2026-12-14T11:00",
            "FREQ=DAILY;COUNT=3",
        );
        input.timezone = "UTC".into();
        input.title = "Serie con alarma".into();
        let event = create_event(&mut conn, &input).expect("serie");
        set_event_reminders(&mut conn, &event.id, &[0]).expect("recordatorio");
        let now = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, now).expect("sincronizar");
        let jobs: i64 = conn
            .query_row("SELECT count(*) FROM alarm_jobs", [], |row| row.get(0))
            .expect("trabajos");
        assert_eq!(jobs, 3);
        let one_hour = chrono::Duration::hours(1);
        let first_due = take_due_alarms(&mut conn, now + one_hour).expect("primera ocurrencia");
        assert_eq!(first_due.len(), 1);
        assert!(first_due[0].start_local.starts_with("2026-12-14T10:00"));
        let second_due = take_due_alarms(&mut conn, now + chrono::Duration::days(1) + one_hour)
            .expect("segunda ocurrencia");
        assert_eq!(second_due.len(), 1);
        assert!(second_due[0].start_local.starts_with("2026-12-15T10:00"));

        delete_event(&mut conn, &event.id).expect("borrar");
        let jobs: i64 = conn
            .query_row("SELECT count(*) FROM alarm_jobs", [], |row| row.get(0))
            .expect("trabajos tras borrar");
        assert_eq!(jobs, 0);
    }

    #[test]
    fn resuelve_la_ocurrencia_de_una_alarma() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2026-12-14T10:00",
            "2026-12-14T11:00",
            "FREQ=DAILY;COUNT=2",
        );
        input.timezone = "America/Mexico_City".into();
        let master = create_event(&mut conn, &input).expect("serie");
        let events = list_events(
            &conn,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            "America/Mexico_City",
        )
        .expect("eventos");
        let second = events
            .iter()
            .find(|event| event.start_local.starts_with("2026-12-15T10:00"))
            .expect("segunda ocurrencia");

        let resolved = get_event_occurrence(
            &conn,
            &master.id,
            &second.occurrence_id,
            &second.start_local,
            "America/Mexico_City",
        )
        .expect("resolver");
        assert_eq!(resolved.occurrence_id, second.occurrence_id);
        assert!(resolved.start_local.starts_with("2026-12-15T10:00"));
        assert!(matches!(
            get_event_occurrence(
                &conn,
                &master.id,
                "2026-12-20T10:00",
                "",
                "America/Mexico_City"
            ),
            Err(ServiceError::EventNotFound)
        ));

        let simple = create_event(&mut conn, &{
            let mut value = event_input(&calendar.id);
            value.timezone = "UTC".into();
            value
        })
        .expect("evento simple");
        let master = get_event_occurrence(&conn, &simple.id, "", "", "UTC").expect("maestro");
        assert_eq!(master.id, simple.id);
        assert!(master.occurrence_id.is_empty());
    }

    #[test]
    fn una_alarma_atrasada_dispara_una_sola_vez_al_reanudar() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = event_input(&calendar.id);
        input.timezone = "UTC".into();
        let event = create_event(&mut conn, &input).expect("evento");
        set_event_reminders(&mut conn, &event.id, &[10]).expect("recordatorio");
        let before = DateTime::parse_from_rfc3339("2026-12-14T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, before).expect("sincronizar");

        let after_suspend = DateTime::parse_from_rfc3339("2026-12-14T12:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        assert_eq!(
            take_due_alarms(&mut conn, after_suspend)
                .expect("reanudar")
                .len(),
            1
        );
        assert!(
            take_due_alarms(&mut conn, after_suspend)
                .expect("sin duplicados")
                .is_empty()
        );
    }

    #[test]
    fn las_alarmas_respetan_el_cambio_de_hora() {
        let mut conn = onboarded();
        let calendar = default_calendar(&conn);
        let mut input = recurring_input(
            &calendar.id,
            "2027-03-27T09:00",
            "2027-03-27T10:00",
            "FREQ=DAILY;COUNT=3",
        );
        input.timezone = "Europe/Madrid".into();
        input.title = "Clase con DST".into();
        let event = create_event(&mut conn, &input).expect("serie");
        set_event_reminders(&mut conn, &event.id, &[0]).expect("recordatorio");
        let now = DateTime::parse_from_rfc3339("2027-03-26T00:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        sync_alarm_jobs(&mut conn, now).expect("sincronizar");

        let mut statement = conn
            .prepare("SELECT trigger_utc FROM alarm_jobs ORDER BY trigger_utc")
            .expect("consulta");
        let triggers = statement
            .query_map([], |row| row.get::<_, String>(0))
            .expect("filas")
            .collect::<rusqlite::Result<Vec<_>>>()
            .expect("valores");
        assert_eq!(
            triggers,
            vec![
                "2027-03-27T08:00:00Z",
                "2027-03-28T07:00:00Z",
                "2027-03-29T07:00:00Z"
            ]
        );
    }
}
