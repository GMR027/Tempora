//! Punto de entrada del núcleo Rust de Tempora.

mod commands;
mod db;

use std::sync::Mutex;

use tauri::Manager;

/// Estado compartido entre comandos. La conexión se conserva para que los
/// pragmas (`foreign_keys`, `busy_timeout`, WAL) sigan activos.
pub struct AppState {
    pub db: Mutex<rusqlite::Connection>,
}

fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(tauri_specta::collect_commands![commands::app_info])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let db_path = app.path().app_data_dir()?.join("tempora.db");
            let db = db::open(&db_path)?;
            app.manage(AppState { db: Mutex::new(db) });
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
