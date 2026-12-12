# ADR 0004 — Puente nativo Android por snapshots JSON

- **Estado:** aceptado
- **Fecha:** 2026-12-11

## Contexto

Los recordatorios y el widget de Android necesitan funcionar con la app cerrada. Depender del proceso Rust o del WebView en ese momento no es viable: Android puede matar la aplicación y, tras un reinicio, el sistema espera receptores nativos.

## Decisión

- Rust calcula las alarmas y los datos del widget y escribe **snapshots JSON** en el almacenamiento privado de la app:
  - `alarms.json`: próxima alarma por recordatorio, fecha, evento y acción.
  - `widget.json`: eventos de hoy y los tres próximos.
- Un plugin Kotlin propio (`tempora-mobile`) lee esos snapshots y programa `AlarmManager` / actualiza el widget.
- El lado nativo nunca consulta SQLite ni interpreta recurrencia; solo consume datos ya resueltos.
- La comunicación app cerrada → nativo ocurre por `BroadcastReceiver` y servicios del sistema.

## Consecuencias

- La lógica crítica (recurrencia, zonas, snooze) vive en un solo lugar: Rust.
- El formato JSON es un contrato versionado; un cambio incompatible requiere migración y regeneración del snapshot.
- Si el snapshot está desactualizado, el nativo puede mostrar datos viejos; se mitiga regenerándolo en cada cambio y al arrancar.
- Las acciones del usuario en la notificación (posponer/completar) deben volver a Rust cuando la app abra; se encolan en un archivo de eventos pendientes.
- Permite probar el lado Kotlin con JUnit/Robolectric sin emulador completo.
