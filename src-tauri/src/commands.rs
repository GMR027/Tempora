//! Comandos IPC expuestos al frontend.
//!
//! Los tipos se exportan a TypeScript con `tauri-specta` (ADR 0002).

use crate::AppState;

/// Información básica del núcleo, usada por la pantalla de F0.
///
/// No expone rutas absolutas: el frontend no necesita conocer el sistema de
/// archivos y la ruta filtra el nombre de usuario en capturas.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub db_ready: bool,
    pub schema_version: i32,
}

#[tauri::command]
pub fn app_info(state: tauri::State<'_, AppState>) -> AppInfo {
    let (db_ready, schema_version) = match state.db.lock() {
        Ok(conn) => {
            let version = conn
                .query_row("PRAGMA user_version", [], |row| row.get::<_, i32>(0))
                .unwrap_or(0);
            (true, version)
        }
        Err(_) => (false, 0),
    };

    AppInfo {
        name: "Tempora".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        db_ready,
        schema_version,
    }
}
