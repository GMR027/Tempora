//! Comandos IPC expuestos al frontend.
//!
//! Los tipos se exportan a TypeScript con `tauri-specta` (ADR 0002).

use rusqlite::Connection;
use tauri::State;

use crate::AppState;
use crate::backup::{self, BackupInfo};
use crate::db;
use crate::ical::{self, ImportReport};
use crate::models::{
    Bootstrap, Calendar, Event, EventInput, Reminder, SearchResults, Settings, Task, TaskInput,
};
use crate::service::{self, ServiceError};

/// Información básica del núcleo, usada por la pantalla de diagnóstico.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub db_ready: bool,
    pub schema_version: i32,
}

/// Error serializable que consume el frontend.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl ApiError {
    fn internal(message: impl Into<String>) -> Self {
        Self {
            code: "internal".into(),
            message: message.into(),
        }
    }
}

impl From<ServiceError> for ApiError {
    fn from(error: ServiceError) -> Self {
        let code = match &error {
            ServiceError::InvalidName
            | ServiceError::NameTooLong
            | ServiceError::InvalidColor
            | ServiceError::InvalidTimezone(_)
            | ServiceError::InvalidWeekStart
            | ServiceError::InvalidEventTitle
            | ServiceError::EventTitleTooLong
            | ServiceError::EventTextTooLong(_)
            | ServiceError::InvalidEventText(_)
            | ServiceError::InvalidEventTime
            | ServiceError::InvalidEventStatus
            | ServiceError::InvalidEventUrl
            | ServiceError::InvalidRecurrence(_)
            | ServiceError::InvalidOccurrence
            | ServiceError::InvalidTaskTitle
            | ServiceError::TaskTitleTooLong
            | ServiceError::InvalidTaskStatus
            | ServiceError::InvalidTaskPriority
            | ServiceError::InvalidTaskDue
            | ServiceError::InvalidSearchDate
            | ServiceError::InvalidTimeFormat
            | ServiceError::InvalidTheme
            | ServiceError::InvalidLanguage
            | ServiceError::InvalidReminder
            | ServiceError::InvalidIcs(_)
            | ServiceError::IcsTooLarge
            | ServiceError::InvalidBackupName => "invalid_input",
            ServiceError::BackupNotFound => "not_found",
            ServiceError::InvalidBackup => "conflict",
            ServiceError::Backup(_) => "internal",
            ServiceError::NotOnboarded => "not_onboarded",
            ServiceError::CalendarNotFound
            | ServiceError::EventNotFound
            | ServiceError::TaskNotFound
            | ServiceError::AlarmNotFound => "not_found",
            ServiceError::LastCalendar
            | ServiceError::CalendarHasEvents
            | ServiceError::TooManyCalendars
            | ServiceError::RecurrenceTooLarge => "conflict",
            ServiceError::Db(_) | ServiceError::Sqlite(_) => "internal",
        };

        // Los detalles de SQLite se registran, pero no viajan al frontend.
        let message = match &error {
            ServiceError::Db(_) | ServiceError::Sqlite(_) => {
                eprintln!("[tempora] error interno de base de datos: {error}");
                "No se pudo completar la operación.".to_string()
            }
            _ => error.to_string(),
        };

        Self {
            code: code.into(),
            message,
        }
    }
}

fn with_db<T>(
    state: State<'_, AppState>,
    operation: impl FnOnce(&mut Connection) -> Result<T, ServiceError>,
) -> Result<T, ApiError> {
    let mut guard = state
        .db
        .lock()
        .map_err(|_| ApiError::internal("la base de datos está bloqueada"))?;
    let conn = guard.as_mut().ok_or_else(|| {
        let message = if state.startup_error.is_some() {
            "No se pudo abrir la base de datos. Revisa el registro y vuelve a intentarlo."
        } else {
            "La base de datos no está disponible."
        };
        ApiError::internal(message)
    })?;
    operation(conn).map_err(ApiError::from)
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    let (db_ready, schema_version) = match state.db.lock() {
        Ok(guard) => match guard.as_ref() {
            Some(conn) => (
                true,
                conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i32>(0))
                    .unwrap_or(0),
            ),
            None => (false, 0),
        },
        Err(_) => (false, 0),
    };

    AppInfo {
        name: "Tempora".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        db_ready,
        schema_version,
    }
}

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> Result<Bootstrap, ApiError> {
    with_db(state, |conn| service::bootstrap(conn))
}

#[tauri::command]
pub fn complete_onboarding(
    state: State<'_, AppState>,
    timezone: String,
    week_start: i32,
) -> Result<Bootstrap, ApiError> {
    with_db(state, |conn| {
        service::complete_onboarding(conn, &timezone, week_start)
    })
}

#[tauri::command]
pub fn create_calendar(
    state: State<'_, AppState>,
    name: String,
    color: String,
) -> Result<Calendar, ApiError> {
    with_db(state, |conn| service::create_calendar(conn, &name, &color))
}

#[tauri::command]
pub fn update_calendar(
    state: State<'_, AppState>,
    id: String,
    name: String,
    color: String,
) -> Result<Calendar, ApiError> {
    with_db(state, |conn| {
        service::update_calendar(conn, &id, &name, &color)
    })
}

#[tauri::command]
pub fn set_calendar_visible(
    state: State<'_, AppState>,
    id: String,
    visible: bool,
) -> Result<Calendar, ApiError> {
    with_db(state, |conn| {
        service::set_calendar_visible(conn, &id, visible)
    })
}

#[tauri::command]
pub fn delete_calendar(state: State<'_, AppState>, id: String) -> Result<(), ApiError> {
    with_db(state, |conn| service::delete_calendar(conn, &id))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn update_settings(
    state: State<'_, AppState>,
    timezone: String,
    week_start: i32,
    time_format: String,
    theme: String,
    language: String,
    default_calendar_id: Option<String>,
    run_in_background: bool,
) -> Result<Settings, ApiError> {
    with_db(state, |conn| {
        service::update_settings(
            conn,
            &timezone,
            week_start,
            &time_format,
            &theme,
            &language,
            default_calendar_id.as_deref(),
            run_in_background,
        )
    })
}

#[tauri::command]
pub fn list_events(
    state: State<'_, AppState>,
    range_start: String,
    range_end: String,
    timezone: String,
) -> Result<Vec<Event>, ApiError> {
    with_db(state, |conn| {
        service::list_events(conn, &range_start, &range_end, &timezone)
    })
}

#[tauri::command]
pub fn create_event(state: State<'_, AppState>, input: EventInput) -> Result<Event, ApiError> {
    with_db(state, |conn| service::create_event(conn, &input))
}

#[tauri::command]
pub fn update_event(
    state: State<'_, AppState>,
    id: String,
    input: EventInput,
) -> Result<Event, ApiError> {
    with_db(state, |conn| service::update_event(conn, &id, &input))
}

#[tauri::command]
pub fn update_event_occurrence(
    state: State<'_, AppState>,
    id: String,
    occurrence_id: String,
    input: EventInput,
) -> Result<Event, ApiError> {
    with_db(state, |conn| {
        service::update_event_occurrence(conn, &id, &occurrence_id, &input)
    })
}

#[tauri::command]
pub fn delete_event_occurrence(
    state: State<'_, AppState>,
    id: String,
    occurrence_id: String,
) -> Result<(), ApiError> {
    with_db(state, |conn| {
        service::delete_event_occurrence(conn, &id, &occurrence_id)
    })
}

#[tauri::command]
pub fn delete_event(state: State<'_, AppState>, id: String) -> Result<(), ApiError> {
    with_db(state, |conn| service::delete_event(conn, &id))
}

fn backups_directory(state: &AppState) -> Result<std::path::PathBuf, ApiError> {
    state
        .db_path
        .as_ref()
        .map(|path| backup::backup_dir(path))
        .ok_or_else(|| ApiError::internal("La ruta de la base de datos no está disponible."))
}

#[cfg(target_os = "linux")]
fn autostart_path() -> Result<std::path::PathBuf, ApiError> {
    if std::env::var_os("FLATPAK_ID").is_some() {
        return Err(ApiError {
            code: "unsupported".into(),
            message: "El inicio automático no está disponible dentro de Flatpak.".into(),
        });
    }
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        })
        .ok_or_else(|| ApiError::internal("No se pudo resolver la configuración del usuario."))?;
    Ok(config
        .join("autostart")
        .join("io.github.gmr027.tempora.desktop"))
}

#[tauri::command]
pub fn autostart_supported() -> bool {
    #[cfg(target_os = "linux")]
    {
        return std::env::var_os("FLATPAK_ID").is_none();
    }
    #[allow(unreachable_code)]
    false
}

#[tauri::command]
pub fn autostart_enabled() -> Result<bool, ApiError> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("FLATPAK_ID").is_some() {
            return Ok(false);
        }
        return Ok(autostart_path()?.is_file());
    }
    #[allow(unreachable_code)]
    Ok(false)
}

#[tauri::command]
pub fn set_autostart(enabled: bool) -> Result<bool, ApiError> {
    #[cfg(target_os = "linux")]
    {
        let path = autostart_path()?;
        if !enabled {
            if path.is_file() {
                std::fs::remove_file(&path).map_err(|_| {
                    ApiError::internal("No se pudo desactivar el inicio automático.")
                })?;
            }
            return Ok(false);
        }
        let executable = std::env::current_exe()
            .map_err(|_| ApiError::internal("No se pudo resolver el ejecutable de Tempora."))?;
        let executable = executable.to_string_lossy();
        let exec = if executable.contains(' ') {
            format!("\"{executable}\" --hidden")
        } else {
            format!("{executable} --hidden")
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|_| ApiError::internal("No se pudo crear el directorio de autostart."))?;
        }
        let desktop = format!(
            "[Desktop Entry]\nType=Application\nName=Tempora\nComment=Calendario local\nExec={exec}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
        );
        std::fs::write(&path, desktop)
            .map_err(|_| ApiError::internal("No se pudo activar el inicio automático."))?;
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

#[tauri::command]
pub fn get_event_occurrence(
    state: State<'_, AppState>,
    event_id: String,
    occurrence_local: String,
    start_local: String,
    timezone: String,
) -> Result<Event, ApiError> {
    with_db(state, |conn| {
        service::get_event_occurrence(conn, &event_id, &occurrence_local, &start_local, &timezone)
    })
}

#[tauri::command]
pub fn list_event_reminders(
    state: State<'_, AppState>,
    event_id: String,
) -> Result<Vec<Reminder>, ApiError> {
    with_db(state, |conn| service::list_event_reminders(conn, &event_id))
}

#[tauri::command]
pub fn set_event_reminders(
    state: State<'_, AppState>,
    event_id: String,
    minutes: Vec<i32>,
) -> Result<Vec<Reminder>, ApiError> {
    with_db(state, |conn| {
        service::set_event_reminders(conn, &event_id, &minutes)
    })
}

#[tauri::command]
pub fn snooze_alarm(state: State<'_, AppState>, id: String, minutes: i32) -> Result<(), ApiError> {
    with_db(state, |conn| service::snooze_alarm(conn, &id, minutes))
}

#[tauri::command]
pub fn dismiss_alarm(state: State<'_, AppState>, id: String) -> Result<(), ApiError> {
    with_db(state, |conn| service::dismiss_alarm(conn, &id))
}

#[tauri::command]
pub fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupInfo>, ApiError> {
    backup::list_backups(&backups_directory(&state)?).map_err(ApiError::from)
}

#[tauri::command]
pub fn create_backup(state: State<'_, AppState>) -> Result<BackupInfo, ApiError> {
    let directory = backups_directory(&state)?;
    with_db(state, |conn| {
        backup::create_backup(conn, &directory, "tempora")
    })
}

#[tauri::command]
pub fn restore_backup(state: State<'_, AppState>, name: String) -> Result<Bootstrap, ApiError> {
    let directory = backups_directory(&state)?;
    let database_path = state
        .db_path
        .clone()
        .ok_or_else(|| ApiError::internal("La ruta de la base de datos no está disponible."))?;
    let backup_path = backup::resolve_backup(&directory, &name)?;
    backup::validate_backup(&backup_path)?;

    let mut guard = state
        .db
        .lock()
        .map_err(|_| ApiError::internal("la base de datos está bloqueada"))?;
    if let Some(conn) = guard.as_ref() {
        // La copia previa no rota: la copia seleccionada por el usuario debe
        // seguir existiendo hasta que el reemplazo termine.
        backup::create_pre_restore_backup(conn, &directory)?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    }
    let current = guard.take();
    drop(current);

    match backup::restore_database(&backup_path, &database_path) {
        Ok(conn) => {
            *guard = Some(conn);
            let state = service::bootstrap(guard.as_ref().expect("conexión restaurada"))
                .map_err(ApiError::from)?;
            Ok(state)
        }
        Err(error) => {
            if let Ok(conn) = db::open(&database_path) {
                *guard = Some(conn);
            }
            Err(ApiError::from(error))
        }
    }
}

#[tauri::command]
pub fn import_ics_content(
    state: State<'_, AppState>,
    content: String,
    calendar_id: String,
    timezone: String,
) -> Result<ImportReport, ApiError> {
    let directory = backups_directory(&state)?;
    with_db(state, |conn| {
        backup::create_backup(conn, &directory, "pre-import")?;
        ical::import_ics(conn, &content, &calendar_id, &timezone)
    })
}

#[tauri::command]
pub fn export_ics_content(
    state: State<'_, AppState>,
    calendar_id: String,
    timezone: String,
) -> Result<String, ApiError> {
    with_db(state, |conn| {
        ical::export_ics(conn, &calendar_id, &timezone)
    })
}

#[tauri::command]
pub fn import_ics_file(
    state: State<'_, AppState>,
    path: String,
    calendar_id: String,
    timezone: String,
) -> Result<ImportReport, ApiError> {
    let metadata = std::fs::metadata(&path)
        .map_err(|_| ApiError::internal("No se pudo leer el archivo iCalendar."))?;
    if metadata.len() > 10 * 1024 * 1024 {
        return Err(ApiError::from(ServiceError::IcsTooLarge));
    }
    let content = std::fs::read_to_string(&path)
        .map_err(|_| ApiError::internal("No se pudo leer el archivo iCalendar."))?;
    let directory = backups_directory(&state)?;
    with_db(state, |conn| {
        backup::create_backup(conn, &directory, "pre-import")?;
        ical::import_ics(conn, &content, &calendar_id, &timezone)
    })
}

#[tauri::command]
pub fn export_ics_file(
    state: State<'_, AppState>,
    path: String,
    calendar_id: String,
    timezone: String,
) -> Result<(), ApiError> {
    let content = with_db(state, |conn| {
        ical::export_ics(conn, &calendar_id, &timezone)
    })?;
    let temporary = format!("{path}.tmp-export");
    std::fs::write(&temporary, content)
        .map_err(|_| ApiError::internal("No se pudo escribir el archivo iCalendar."))?;
    if let Err(error) = std::fs::rename(&temporary, &path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(ApiError::internal(format!(
            "No se pudo activar el archivo iCalendar: {error}"
        )));
    }
    Ok(())
}

#[tauri::command]
pub fn list_tasks(state: State<'_, AppState>) -> Result<Vec<Task>, ApiError> {
    with_db(state, |conn| service::list_tasks(conn))
}

#[tauri::command]
pub fn create_task(state: State<'_, AppState>, input: TaskInput) -> Result<Task, ApiError> {
    with_db(state, |conn| service::create_task(conn, &input))
}

#[tauri::command]
pub fn update_task(
    state: State<'_, AppState>,
    id: String,
    input: TaskInput,
) -> Result<Task, ApiError> {
    with_db(state, |conn| service::update_task(conn, &id, &input))
}

#[tauri::command]
pub fn set_task_status(
    state: State<'_, AppState>,
    id: String,
    status: String,
) -> Result<Task, ApiError> {
    with_db(state, |conn| service::set_task_status(conn, &id, &status))
}

#[tauri::command]
pub fn delete_task(state: State<'_, AppState>, id: String) -> Result<(), ApiError> {
    with_db(state, |conn| service::delete_task(conn, &id))
}

#[tauri::command]
pub fn search(
    state: State<'_, AppState>,
    query: String,
    calendar_id: Option<String>,
    start: Option<String>,
    end: Option<String>,
    timezone: String,
) -> Result<SearchResults, ApiError> {
    with_db(state, |conn| {
        service::search(
            conn,
            &query,
            calendar_id.as_deref(),
            start.as_deref(),
            end.as_deref(),
            &timezone,
        )
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};
    use tauri::WebviewWindow;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{
        INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
    };
    use tauri::webview::InvokeRequest;

    use super::*;
    use crate::backup::BackupInfo;
    use crate::ical::ImportReport;
    use crate::models::{Bootstrap, Calendar, Event, Reminder, SearchResults, Task};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn test_state() -> AppState {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);

        let path = std::env::temp_dir()
            .join(format!(
                "tempora-ipc-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::SeqCst)
            ))
            .join("tempora.db");
        let dir = path.parent().expect("directorio");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).expect("crear directorio");
        let conn = crate::db::open(&path).expect("abrir base");

        AppState {
            db: Mutex::new(Some(conn)),
            startup_error: None,
            db_path: Some(path),
        }
    }

    fn build_app(state: AppState) -> tauri::App<MockRuntime> {
        mock_builder()
            .manage(state)
            .invoke_handler(tauri::generate_handler![
                app_info,
                bootstrap,
                complete_onboarding,
                create_calendar,
                update_calendar,
                set_calendar_visible,
                delete_calendar,
                update_settings,
                list_events,
                create_event,
                update_event,
                update_event_occurrence,
                delete_event_occurrence,
                delete_event,
                autostart_supported,
                autostart_enabled,
                set_autostart,
                get_event_occurrence,
                list_event_reminders,
                set_event_reminders,
                snooze_alarm,
                dismiss_alarm,
                list_backups,
                create_backup,
                restore_backup,
                import_ics_content,
                export_ics_content,
                import_ics_file,
                export_ics_file,
                list_tasks,
                create_task,
                update_task,
                set_task_status,
                delete_task,
                search,
            ])
            .build(mock_context(noop_assets()))
            .expect("construir app de prueba")
    }

    fn call<T: DeserializeOwned>(
        webview: &WebviewWindow<MockRuntime>,
        command: &str,
        body: Value,
    ) -> Result<T, Value> {
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().expect("url"),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };

        let response = get_ipc_response(webview, request)?;
        Ok(response
            .deserialize::<T>()
            .expect("deserializar respuesta IPC"))
    }

    #[test]
    fn comandos_de_calendarios_funcionan_por_ipc() {
        let app = build_app(test_state());
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("crear webview");

        let bootstrap_state: Bootstrap = call(&webview, "bootstrap", json!({})).expect("bootstrap");
        assert!(bootstrap_state.needs_onboarding);

        let onboarded: Bootstrap = call(
            &webview,
            "complete_onboarding",
            json!({ "timezone": "America/Mexico_City", "weekStart": 1 }),
        )
        .expect("onboarding");
        assert!(!onboarded.needs_onboarding);
        assert_eq!(onboarded.calendars.len(), 1);

        let created: Calendar = call(
            &webview,
            "create_calendar",
            json!({ "name": "Trabajo", "color": "#ff8800" }),
        )
        .expect("crear");
        assert_eq!(created.name, "Trabajo");

        let updated: Calendar = call(
            &webview,
            "update_calendar",
            json!({ "id": created.id, "name": "Trabajo remoto", "color": "#0088ff" }),
        )
        .expect("actualizar");
        assert_eq!(updated.name, "Trabajo remoto");

        let hidden: Calendar = call(
            &webview,
            "set_calendar_visible",
            json!({ "id": created.id, "visible": false }),
        )
        .expect("ocultar");
        assert!(!hidden.visible);

        let _: Value =
            call(&webview, "delete_calendar", json!({ "id": created.id })).expect("eliminar");

        let error: Value = call::<Value>(
            &webview,
            "delete_calendar",
            json!({ "id": onboarded.calendars[0].id }),
        )
        .expect_err("el último calendario no se puede borrar");
        assert_eq!(error["code"], "conflict");

        let info: AppInfo = call(&webview, "app_info", json!({})).expect("app_info");
        assert!(info.db_ready);
        assert_eq!(info.schema_version, 8);
    }

    #[test]
    fn comandos_de_eventos_funcionan_por_ipc() {
        let app = build_app(test_state());
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("crear webview");

        let state: Bootstrap = call(
            &webview,
            "complete_onboarding",
            json!({ "timezone": "America/Mexico_City", "weekStart": 1 }),
        )
        .expect("onboarding");
        let calendar_id = state.calendars[0].id.clone();

        let input = json!({
            "calendarId": calendar_id,
            "title": "Reunión",
            "description": "Sala 1",
            "location": "Oficina",
            "url": "",
            "start": "2026-12-14T10:00",
            "end": "2026-12-14T11:00",
            "allDay": false,
            "timezone": "America/Mexico_City",
            "status": "confirmed"
        });

        let event: Event = call(&webview, "create_event", json!({ "input": input.clone() }))
            .expect("crear evento");
        assert_eq!(event.title, "Reunión");
        assert_eq!(event.start, "2026-12-14T16:00:00Z");

        let events: Vec<Event> = call(
            &webview,
            "list_events",
            json!({
                "rangeStart": "2026-12-01T00:00:00Z",
                "rangeEnd": "2027-01-01T00:00:00Z",
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("listar eventos");
        assert_eq!(events.len(), 1);

        let mut updated_input = input;
        updated_input["title"] = json!("Reunión movida");
        updated_input["start"] = json!("2026-12-15T09:00");
        updated_input["end"] = json!("2026-12-15T09:30");
        let updated: Event = call(
            &webview,
            "update_event",
            json!({ "id": event.id, "input": updated_input }),
        )
        .expect("actualizar evento");
        assert_eq!(updated.title, "Reunión movida");

        let _: Value =
            call(&webview, "delete_event", json!({ "id": event.id })).expect("eliminar evento");

        let events: Vec<Event> = call(
            &webview,
            "list_events",
            json!({
                "rangeStart": "2026-12-01T00:00:00Z",
                "rangeEnd": "2027-01-01T00:00:00Z",
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("listar de nuevo");
        assert!(events.is_empty());
    }

    #[test]
    fn comandos_de_recordatorios_funcionan_por_ipc() {
        let app = build_app(test_state());
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("crear webview");

        let state: Bootstrap = call(
            &webview,
            "complete_onboarding",
            json!({ "timezone": "UTC", "weekStart": 1 }),
        )
        .expect("onboarding");
        let calendar_id = state.calendars[0].id.clone();
        let input = json!({
            "calendarId": calendar_id,
            "title": "Con recordatorio",
            "description": "",
            "location": "",
            "url": "",
            "start": "2026-12-14T10:00",
            "end": "2026-12-14T11:00",
            "allDay": false,
            "timezone": "UTC",
            "status": "confirmed"
        });
        let event: Event =
            call(&webview, "create_event", json!({ "input": input })).expect("crear evento");

        let reminders: Vec<Reminder> = call(
            &webview,
            "set_event_reminders",
            json!({ "eventId": event.id, "minutes": [10, 30] }),
        )
        .expect("guardar recordatorios");
        assert_eq!(reminders.len(), 2);
        assert_eq!(reminders[0].minutes_before, 10);

        let listed: Vec<Reminder> = call(
            &webview,
            "list_event_reminders",
            json!({ "eventId": event.id }),
        )
        .expect("listar recordatorios");
        assert_eq!(listed.len(), 2);

        let same: Vec<Reminder> = call(
            &webview,
            "set_event_reminders",
            json!({ "eventId": event.id, "minutes": [30, 10] }),
        )
        .expect("guardar de nuevo");
        assert_eq!(same[0].id, reminders[0].id);

        let resolved: Event = call(
            &webview,
            "get_event_occurrence",
            json!({
                "eventId": event.id,
                "occurrenceLocal": "",
                "startLocal": "",
                "timezone": "UTC"
            }),
        )
        .expect("resolver evento");
        assert_eq!(resolved.id, event.id);

        let error: Value = call::<Value>(
            &webview,
            "snooze_alarm",
            json!({ "id": "no-existe", "minutes": 10 }),
        )
        .expect_err("alarma inexistente");
        assert_eq!(error["code"], "not_found");
        let error: Value = call::<Value>(&webview, "dismiss_alarm", json!({ "id": "no-existe" }))
            .expect_err("alarma inexistente");
        assert_eq!(error["code"], "not_found");
    }

    #[test]
    fn comandos_de_recurrencia_funcionan_por_ipc() {
        let app = build_app(test_state());
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("crear webview");

        let state: Bootstrap = call(
            &webview,
            "complete_onboarding",
            json!({ "timezone": "America/Mexico_City", "weekStart": 1 }),
        )
        .expect("onboarding");
        let calendar_id = state.calendars[0].id.clone();

        let input = json!({
            "calendarId": calendar_id,
            "title": "Serie",
            "description": "",
            "location": "",
            "url": "",
            "start": "2026-12-14T09:00",
            "end": "2026-12-14T10:00",
            "allDay": false,
            "timezone": "America/Mexico_City",
            "status": "confirmed",
            "rrule": "FREQ=DAILY;COUNT=3"
        });

        let _: Event =
            call(&webview, "create_event", json!({ "input": input })).expect("crear serie");

        let events: Vec<Event> = call(
            &webview,
            "list_events",
            json!({
                "rangeStart": "2026-12-01T00:00:00Z",
                "rangeEnd": "2027-01-01T00:00:00Z",
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("listar serie");
        assert_eq!(events.len(), 3);
        let occurrence_id = events[1].occurrence_id.clone();

        let mut override_input = input.clone();
        override_input["title"] = json!("Instancia editada");
        let updated: Event = call(
            &webview,
            "update_event_occurrence",
            json!({
                "id": events[0].id,
                "occurrenceId": occurrence_id,
                "input": override_input
            }),
        )
        .expect("editar instancia");
        assert_eq!(updated.title, "Instancia editada");

        let _: Value = call(
            &webview,
            "delete_event_occurrence",
            json!({ "id": events[0].id, "occurrenceId": events[2].occurrence_id }),
        )
        .expect("excluir instancia");

        let events: Vec<Event> = call(
            &webview,
            "list_events",
            json!({
                "rangeStart": "2026-12-01T00:00:00Z",
                "rangeEnd": "2027-01-01T00:00:00Z",
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("listar tras excepción");
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .any(|event| event.title == "Instancia editada")
        );
    }

    #[test]
    fn comandos_de_tareas_y_busqueda_funcionan_por_ipc() {
        let app = build_app(test_state());
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("crear webview");

        let state: Bootstrap = call(
            &webview,
            "complete_onboarding",
            json!({ "timezone": "America/Mexico_City", "weekStart": 1 }),
        )
        .expect("onboarding");
        let calendar_id = state.calendars[0].id.clone();

        let task: Task = call(
            &webview,
            "create_task",
            json!({
                "input": {
                    "calendarId": calendar_id,
                    "title": "Pagar renta",
                    "description": "Casa",
                    "status": "pending",
                    "priority": 2,
                    "dueLocal": "2026-12-20"
                }
            }),
        )
        .expect("crear tarea");
        assert_eq!(task.title, "Pagar renta");
        assert_eq!(task.due_local.as_deref(), Some("2026-12-20"));

        let tasks: Vec<Task> = call(&webview, "list_tasks", json!({})).expect("listar tareas");
        assert_eq!(tasks.len(), 1);

        let completed: Task = call(
            &webview,
            "set_task_status",
            json!({ "id": task.id, "status": "completed" }),
        )
        .expect("completar tarea");
        assert_eq!(completed.status, "completed");
        assert!(completed.completed_at.is_some());

        let results: SearchResults = call(
            &webview,
            "search",
            json!({
                "query": "renta",
                "calendarId": null,
                "start": null,
                "end": null,
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("buscar tarea");
        assert_eq!(results.tasks.len(), 1);
        assert_eq!(results.tasks[0].id, task.id);

        let event: Event = call(
            &webview,
            "create_event",
            json!({
                "input": {
                    "calendarId": calendar_id,
                    "title": "Café con Ana",
                    "description": "Terraza",
                    "location": "",
                    "url": "",
                    "start": "2026-12-15T10:00",
                    "end": "2026-12-15T11:00",
                    "allDay": false,
                    "timezone": "America/Mexico_City",
                    "status": "confirmed"
                }
            }),
        )
        .expect("crear evento");

        let results: SearchResults = call(
            &webview,
            "search",
            json!({
                "query": "cafe",
                "calendarId": null,
                "start": null,
                "end": null,
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("buscar sin acento");
        assert_eq!(results.events.len(), 1);
        assert_eq!(results.events[0].id, event.id);

        let _: Value =
            call(&webview, "delete_task", json!({ "id": task.id })).expect("borrar tarea");
        let results: SearchResults = call(
            &webview,
            "search",
            json!({
                "query": "renta",
                "calendarId": null,
                "start": null,
                "end": null,
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("buscar tras borrar");
        assert!(results.tasks.is_empty());
    }

    #[test]
    fn comandos_de_portabilidad_funcionan_por_ipc() {
        let app = build_app(test_state());
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("crear webview");

        let state: Bootstrap = call(
            &webview,
            "complete_onboarding",
            json!({ "timezone": "America/Mexico_City", "weekStart": 1 }),
        )
        .expect("onboarding");
        let calendar_id = state.calendars[0].id.clone();

        let event: Event = call(
            &webview,
            "create_event",
            json!({
                "input": {
                    "calendarId": calendar_id,
                    "title": "Evento portable",
                    "description": "Sala",
                    "location": "Oficina",
                    "url": "",
                    "start": "2026-12-14T10:00",
                    "end": "2026-12-14T11:00",
                    "allDay": false,
                    "timezone": "America/Mexico_City",
                    "status": "confirmed"
                }
            }),
        )
        .expect("crear evento");

        let path =
            std::env::temp_dir().join(format!("tempora-portability-{}.ics", std::process::id()));
        let _: Value = call(
            &webview,
            "export_ics_file",
            json!({
                "path": path.to_string_lossy(),
                "calendarId": calendar_id,
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("exportar");
        let content = std::fs::read_to_string(&path).expect("leer ICS");
        assert!(content.contains("BEGIN:VEVENT"));
        assert!(content.contains("Evento portable"));

        let report: ImportReport = call(
            &webview,
            "import_ics_file",
            json!({
                "path": path.to_string_lossy(),
                "calendarId": calendar_id,
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("importar");
        assert_eq!(report.events_updated, 1);

        let backup: BackupInfo = call(&webview, "create_backup", json!({})).expect("backup");
        assert!(backup.size_bytes > 0);
        let backups: Vec<BackupInfo> = call(&webview, "list_backups", json!({})).expect("listar");
        assert_eq!(backups.len(), 2, "pre-import + manual");

        let _: Value = call(&webview, "delete_event", json!({ "id": event.id })).expect("borrar");
        let restored: Bootstrap =
            call(&webview, "restore_backup", json!({ "name": backup.name })).expect("restaurar");
        assert_eq!(restored.calendars.len(), 1);
        let events: Vec<Event> = call(
            &webview,
            "list_events",
            json!({
                "rangeStart": "2026-12-01T00:00:00Z",
                "rangeEnd": "2027-01-01T00:00:00Z",
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("listar tras restaurar");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "Evento portable");

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn comandos_de_ics_por_contenido_funcionan_por_ipc() {
        let app = build_app(test_state());
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("crear webview");
        let state: Bootstrap = call(
            &webview,
            "complete_onboarding",
            json!({ "timezone": "America/Mexico_City", "weekStart": 1 }),
        )
        .expect("onboarding");
        let calendar_id = state.calendars[0].id.clone();
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:contenido-1\r\nDTSTART:20261214T160000Z\r\nDTEND:20261214T170000Z\r\nSUMMARY:Desde contenido\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

        let report: ImportReport = call(
            &webview,
            "import_ics_content",
            json!({
                "content": ics,
                "calendarId": calendar_id,
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("importar contenido");
        assert_eq!(report.events_created, 1);

        let exported: String = call(
            &webview,
            "export_ics_content",
            json!({
                "calendarId": calendar_id,
                "timezone": "America/Mexico_City"
            }),
        )
        .expect("exportar contenido");
        assert!(exported.contains("Desde contenido"));
    }

    #[test]
    fn restaura_un_backup_aunque_la_base_no_abra() {
        let dir = std::env::temp_dir().join(format!("tempora-recovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directorio");
        let source_path = dir.join("source.db");
        let mut source = crate::db::open(&source_path).expect("fuente");
        service::complete_onboarding(&mut source, "UTC", 1).expect("onboarding");
        let backup =
            crate::backup::create_backup(&source, &dir.join("backups"), "tempora").expect("backup");
        drop(source);

        let app = build_app(AppState {
            db: Mutex::new(None),
            startup_error: Some("la base no abre".into()),
            db_path: Some(dir.join("tempora.db")),
        });
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("crear webview");
        let state: Bootstrap =
            call(&webview, "restore_backup", json!({ "name": backup.name })).expect("restaurar");
        assert_eq!(state.calendars.len(), 1);
        let info: AppInfo = call(&webview, "app_info", json!({})).expect("app_info");
        assert!(info.db_ready);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn autostart_soportado_segun_flatpak() {
        let _guard = ENV_LOCK.lock().expect("bloqueo de entorno");
        let previous = std::env::var_os("FLATPAK_ID");
        // SAFETY: el bloqueo serializa los cambios de entorno de esta prueba.
        unsafe { std::env::remove_var("FLATPAK_ID") };
        assert!(autostart_supported());
        unsafe { std::env::set_var("FLATPAK_ID", "io.github.gmr027.tempora") };
        assert!(!autostart_supported());
        unsafe {
            match previous {
                Some(value) => std::env::set_var("FLATPAK_ID", value),
                None => std::env::remove_var("FLATPAK_ID"),
            }
        }
    }

    #[test]
    fn autostart_crea_y_elimina_el_desktop_file() {
        let _guard = ENV_LOCK.lock().expect("bloqueo de entorno");
        let config = std::env::temp_dir().join(format!("tempora-autostart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&config);
        std::fs::create_dir_all(&config).expect("crear config");
        // SAFETY: el bloqueo serializa el cambio y solo este test lee la variable.
        unsafe { std::env::set_var("XDG_CONFIG_HOME", &config) };

        assert!(!autostart_enabled().expect("consultar"));
        assert!(set_autostart(true).expect("activar"));
        let desktop = config
            .join("autostart")
            .join("io.github.gmr027.tempora.desktop");
        let contents = std::fs::read_to_string(&desktop).expect("leer desktop");
        println!("desktop: {}\n{contents}", desktop.display());
        assert!(contents.contains("--hidden"));
        assert!(contents.contains("Type=Application"));
        assert!(autostart_enabled().expect("consultar activo"));

        assert!(!set_autostart(false).expect("desactivar"));
        assert!(!desktop.exists());
        unsafe { std::env::remove_var("XDG_CONFIG_HOME") };
        let _ = std::fs::remove_dir_all(&config);
    }

    #[test]
    fn la_falta_de_base_devuelve_error_interno_sin_detalles() {
        let app = build_app(AppState {
            db: Mutex::new(None),
            startup_error: Some("detalle interno".into()),
            db_path: None,
        });
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("crear webview");

        let error: Value = call::<Value>(&webview, "bootstrap", json!({})).expect_err("sin base");
        assert_eq!(error["code"], "internal");
        assert!(
            error["message"]
                .as_str()
                .expect("mensaje")
                .contains("No se pudo abrir la base")
        );
    }
}
