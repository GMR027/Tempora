//! Tipos que cruzan el IPC. Se exportan a TypeScript con `tauri-specta`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    pub id: String,
    pub name: String,
    pub color: String,
    pub visible: bool,
    pub is_default: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub timezone: String,
    pub week_start: i32,
    pub time_format: String,
    pub theme: String,
    pub language: String,
    pub default_calendar_id: Option<String>,
    pub run_in_background: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub event_id: String,
    pub minutes_before: i32,
}

/// Recordatorio disparado, usado por la UI y las notificaciones.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AlarmNotification {
    pub id: String,
    pub event_id: String,
    pub title: String,
    pub start_local: String,
    pub trigger_utc: String,
    pub occurrence_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub needs_onboarding: bool,
    pub calendars: Vec<Calendar>,
    pub settings: Settings,
}

/// Entrada del editor de eventos.
///
/// `start`/`end` son fechas `YYYY-MM-DD` si el evento es de todo el día, o
/// horas locales `YYYY-MM-DDTHH:MM[:SS]` en `timezone` si tiene hora.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    pub calendar_id: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub url: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
    pub timezone: String,
    pub status: String,
    #[serde(default)]
    pub rrule: Option<String>,
    /// UID del archivo iCalendar; se conserva al editar.
    #[serde(default)]
    pub uid: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    /// Identificador del evento maestro.
    pub id: String,
    /// Clave local de la ocurrencia; vacía si el evento no se repite.
    pub occurrence_id: String,
    pub recurring: bool,
    pub rrule: Option<String>,
    pub calendar_id: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub url: String,
    /// UTC para eventos con hora; fecha para todo el día.
    pub start: String,
    pub end: String,
    /// Hora local del evento o fecha si es de todo el día.
    pub start_local: String,
    pub end_local: String,
    pub all_day: bool,
    pub timezone: String,
    pub status: String,
    /// Datos del evento maestro, para editar «todas» desde una instancia.
    pub series_calendar_id: String,
    pub series_timezone: String,
    pub series_all_day: bool,
    pub series_start_local: String,
    pub series_end_local: String,
    pub series_title: String,
    pub series_description: String,
    pub series_location: String,
    pub series_url: String,
    pub series_status: String,
}

/// Entrada del editor de tareas.
///
/// `due_local` es una fecha local `YYYY-MM-DD` o `None` si no vence.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TaskInput {
    pub calendar_id: String,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: i32,
    #[serde(default)]
    pub due_local: Option<String>,
    /// UID del archivo iCalendar; se conserva al editar.
    #[serde(default)]
    pub uid: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub calendar_id: String,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: i32,
    pub due_local: Option<String>,
    pub completed_at: Option<String>,
}

/// Resultados agrupados de la búsqueda.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub events: Vec<Event>,
    pub tasks: Vec<Task>,
}
