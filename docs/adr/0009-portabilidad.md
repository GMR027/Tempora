# ADR 0009 — Portabilidad iCalendar y backups locales

- **Estado:** aceptado
- **Fecha:** 2026-12-12

## Contexto

F5 necesita importar y exportar calendarios en `.ics`, conservar la recurrencia y las excepciones, evitar duplicados al reimportar y ofrecer copias de seguridad restaurables. El archivo debe funcionar con Google Calendar, Apple Calendar y otros clientes RFC 5545. La app sigue siendo local-first y sin cuentas.

## Decisión

### iCalendar

- Se usa el crate `icalendar` para parsear y serializar; los objetos de dominio siguen siendo los de Rust.
- Se importan `VEVENT` y `VTODO`. Se soportan `UID`, `DTSTART`, `DTEND`, `DUE`, `SUMMARY`, `DESCRIPTION`, `LOCATION`, `URL`, `STATUS`, `PRIORITY`, `RRULE`, `EXDATE` y `RECURRENCE-ID`.
- Las horas con `TZID` IANA se convierten con `chrono-tz`. Los valores UTC se conservan como UTC; los flotantes usan la zona de la aplicación.
- Las excepciones con `RECURRENCE-ID` se guardan en `event_overrides`; las series se importan antes que sus excepciones.
- La importación va a un calendario destino elegido por el usuario. El reporte cuenta creados, actualizados, omitidos y errores por elemento.
- **Deduplicación:** `events.uid` y `tasks.uid` guardan el UID del archivo. Al importar se busca por `(user_id, uid)`; también por `id` para que reimportar una exportación propia actualice en vez de duplicar. Los UID ausentes se generan y se conservan.
- La UI usa el diálogo del sistema mediante `tauri-plugin-dialog` (portal XDG en Flatpak). El backend lee y escribe la ruta elegida.

### Backups

- `VACUUM INTO` crea una copia consistente sin cerrar la base.
- Al arrancar se crea como máximo un backup cada 24 horas; se conservan los 7 más recientes.
- Restaurar valida `PRAGMA integrity_check`, la versión de esquema y la tabla `users`, crea un backup `pre-restore`, reemplaza la base, elimina WAL/SHM y reabre la conexión.
- Una restauración fallida intenta reabrir la base actual y deja el backup previo disponible.

### Ajustes e i18n

- Los ajustes viven en la tabla `settings`: zona, primer día, formato 12/24 h, tema, idioma y calendario predeterminado.
- La UI usa un diccionario propio es/en y `Intl`/FullCalendar para fechas y horas. El tema claro es mínimo hasta F9.

## Consecuencias

- Los archivos externos pueden actualizar registros existentes por UID sin crear duplicados.
- Los campos no soportados por el modelo (asistentes, categorías, adjuntos, `VALARM`) no se exportan; se documentarán como limitación de F5.
- Los TZID personalizados que no sean IANA se rechazan por elemento, no abortan el archivo completo.
- Los backups son archivos SQLite completos; la rotación evita crecimiento indefinido.
