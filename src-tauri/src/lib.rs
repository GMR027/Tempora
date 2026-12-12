//! Punto de entrada del núcleo Rust de Tempora.

mod backup;
mod commands;
mod db;
mod ical;
mod models;
mod service;

use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::Connection;
use tauri::Manager;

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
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
            Ok(())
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
