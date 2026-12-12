//! Punto de entrada del núcleo Rust de Tempora.

mod backup;
mod commands;
mod db;
mod ical;
mod models;
mod service;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use chrono::Utc;
use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager};

/// Estado compartido entre comandos. La conexión se conserva para que los
/// pragmas (`foreign_keys`, `busy_timeout`, WAL) sigan activos.
pub struct AppState {
    pub db: Mutex<Option<Connection>>,
    pub startup_error: Option<String>,
    pub db_path: Option<PathBuf>,
}

fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new().commands(tauri_specta::collect_commands![
        commands::app_info,
        commands::bootstrap,
        commands::complete_onboarding,
        commands::create_calendar,
        commands::update_calendar,
        commands::set_calendar_visible,
        commands::delete_calendar,
        commands::update_settings,
        commands::list_events,
        commands::create_event,
        commands::update_event,
        commands::update_event_occurrence,
        commands::delete_event_occurrence,
        commands::delete_event,
        commands::autostart_supported,
        commands::autostart_enabled,
        commands::set_autostart,
        commands::get_event_occurrence,
        commands::list_event_reminders,
        commands::set_event_reminders,
        commands::snooze_alarm,
        commands::dismiss_alarm,
        commands::list_backups,
        commands::create_backup,
        commands::restore_backup,
        commands::import_ics_content,
        commands::export_ics_content,
        commands::import_ics_file,
        commands::export_ics_file,
        commands::list_tasks,
        commands::create_task,
        commands::update_task,
        commands::set_task_status,
        commands::delete_task,
        commands::search,
    ])
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg(target_os = "linux")]
fn scheduler_loop(app: AppHandle) {
    loop {
        {
            let state = app.state::<AppState>();
            let mut guard = match state.db.lock() {
                Ok(guard) => guard,
                Err(_) => {
                    std::thread::sleep(Duration::from_secs(10));
                    continue;
                }
            };
            if let Some(conn) = guard.as_mut() {
                let now = Utc::now();
                if let Err(error) = crate::service::sync_alarm_jobs(conn, now) {
                    eprintln!("[tempora] no se pudieron sincronizar alarmas: {error}");
                }
                let language = crate::service::read_settings(conn)
                    .map(|settings| settings.language)
                    .unwrap_or_else(|_| "es".to_string());
                match crate::service::take_due_alarms(conn, now) {
                    Ok(alarms) => {
                        drop(guard);
                        for alarm in alarms {
                            notify_alarm(app.clone(), alarm, language.clone());
                        }
                    }
                    Err(error) => {
                        eprintln!("[tempora] no se pudieron leer alarmas: {error}");
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_secs(10));
    }
}

#[cfg(target_os = "linux")]
fn notify_alarm(app: AppHandle, alarm: crate::models::AlarmNotification, language: String) {
    std::thread::spawn(move || {
        let body = format!("{} · {}", alarm.title, alarm.start_local.replace('T', " "));
        let (open, snooze) = if language == "en" {
            ("Open", "Snooze 10 min")
        } else {
            ("Abrir", "Posponer 10 min")
        };
        let notification = notify_rust::Notification::new()
            .appname("Tempora")
            .summary("Tempora")
            .body(&body)
            .action("default", open)
            .action("snooze", snooze)
            .show();
        match notification {
            Ok(handle) => {
                if let Ok(mut guard) = app.state::<AppState>().db.lock()
                    && let Some(conn) = guard.as_mut()
                {
                    let _ = crate::service::reset_alarm_attempts(conn, &alarm.id);
                }
                eprintln!(
                    "[tempora] notificación id={} evento={}",
                    handle.id(),
                    alarm.event_id
                );
                handle.wait_for_action(|action| {
                    if action == "snooze" {
                        if let Ok(mut guard) = app.state::<AppState>().db.lock()
                            && let Some(conn) = guard.as_mut()
                        {
                            let _ = crate::service::snooze_alarm(conn, &alarm.id, 10);
                        }
                    } else if action == "default" {
                        show_main_window(&app);
                        let _ = app.emit("open-event", &alarm);
                    }
                });
            }
            Err(error) => {
                eprintln!("[tempora] no se pudo mostrar la notificación: {error}");
                if let Ok(mut guard) = app.state::<AppState>().db.lock()
                    && let Some(conn) = guard.as_mut()
                {
                    let _ = crate::service::retry_alarm_at(conn, &alarm.id, 5, Utc::now());
                }
            }
        }
    });
}

#[cfg(not(target_os = "linux"))]
fn notify_alarm(_app: AppHandle, alarm: crate::models::AlarmNotification, _language: String) {
    eprintln!(
        "[tempora] recordatorio (sin notificador en esta plataforma): {}",
        alarm.title
    );
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        show_main_window(app);
    }));
    let builder = builder.plugin(tauri_plugin_dialog::init());

    builder
        .setup(|app| {
            let (db, startup_error, db_path) = match app.path().app_data_dir() {
                Ok(dir) => {
                    let path = dir.join("tempora.db");
                    match db::open(&path) {
                        Ok(mut conn) => {
                            if let Err(error) = service::repair_defaults(&mut conn) {
                                eprintln!("[tempora] no se pudieron reparar calendarios: {error}");
                            }
                            let backups = backup::backup_dir(&path);
                            if let Err(error) = backup::ensure_daily_backup(&conn, &backups) {
                                eprintln!("[tempora] no se pudo crear el backup diario: {error}");
                            }
                            (Some(conn), None, Some(path))
                        }
                        Err(error) => {
                            eprintln!("[tempora] no se pudo abrir la base: {error}");
                            // Conserva la ruta para poder restaurar un backup
                            // aunque la base actual no abra.
                            (None, Some(error.to_string()), Some(path))
                        }
                    }
                }
                Err(error) => {
                    eprintln!("[tempora] no se pudo resolver el directorio de datos: {error}");
                    (None, Some(error.to_string()), None)
                }
            };

            app.manage(AppState {
                db: Mutex::new(db),
                startup_error,
                db_path,
            });

            if std::env::args().any(|arg| arg == "--hidden")
                && let Some(window) = app.get_webview_window("main")
            {
                let _ = window.hide();
            }
            #[cfg(target_os = "linux")]
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || scheduler_loop(handle));
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let background = window
                    .state::<AppState>()
                    .db
                    .lock()
                    .ok()
                    .and_then(|guard| {
                        guard
                            .as_ref()
                            .and_then(|conn| service::run_in_background(conn).ok())
                    })
                    .unwrap_or(false);
                if background {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(specta_builder().invoke_handler())
        .run(tauri::generate_context!())
        .expect("error al ejecutar Tempora");
}

#[cfg(test)]
mod tests {
    /// Verifica que `src/bindings.ts` coincide con los comandos Rust.
    ///
    /// Con `TEMPORA_WRITE_BINDINGS=1` lo regenera (`npm run bindings`).
    #[test]
    fn bindings_sincronizados() {
        let generated_path =
            std::env::temp_dir().join(format!("tempora-bindings-{}.ts", std::process::id()));

        super::specta_builder()
            .export(specta_typescript::Typescript::default(), &generated_path)
            .expect("generar bindings");

        let generated = std::fs::read_to_string(&generated_path).expect("leer bindings generados");
        let _ = std::fs::remove_file(&generated_path);

        let committed_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts");

        if std::env::var_os("TEMPORA_WRITE_BINDINGS").is_some() {
            std::fs::write(committed_path, generated).expect("escribir bindings");
        } else {
            let committed = std::fs::read_to_string(committed_path).expect("leer bindings");
            assert_eq!(
                generated, committed,
                "src/bindings.ts está desactualizado; ejecuta `npm run bindings`"
            );
        }
    }
}
