# F5 · Portabilidad de datos + checkpoint Android — Reporte

**Fecha:** 2026-12-12
**Rama:** `fase/5-portabilidad`
**Estado:** Aprobada por el usuario el 2026-12-12; Hito A aprobado con ICS Android pendiente F10
**Alcance:** import/export `.ics`, backups automáticos y restauración, ajustes completos, i18n es/en, archivos vía portal en Flatpak y smoke del núcleo en Android.

## 1. Resumen

F5 convierte a Tempora en una app portátil. Los calendarios se pueden importar y exportar en iCalendar (`.ics`), conservando UID, recurrencia, EXDATE, excepciones y tareas; reimportar un archivo actualiza por UID en vez de duplicar. La app crea una copia de seguridad diaria, rota las siete últimas y permite restaurarlas con validación de integridad y versión de esquema.

Los ajustes incorporan formato de hora 12/24 h, tema, idioma es/en, calendario predeterminado, backups e import/export. La UI está traducida y el armazón se adapta a móvil. El APK se instaló y probó en un HONOR BRP-NX3 con Android 16 (API 36, arm64) por depuración inalámbrica: onboarding, evento, tarea, superposición y búsqueda funcionan.

## 2. Entregables

| Área | Entregable | Estado |
|---|---|---|
| Migración | `0006_portability.sql`: `uid` en eventos/tareas e índices únicos | Hecho |
| iCalendar | Import/export VEVENT y VTODO con UID, RRULE, EXDATE y RECURRENCE-ID | Hecho |
| Dedupe | Actualización por UID (o por id para exportaciones propias) y reporte | Hecho |
| Backups | `VACUUM INTO`, copia diaria, rotación de 7 y restauración validada | Hecho |
| Ajustes | Zona, semana, 12/24 h, tema, idioma, calendario predeterminado | Hecho |
| i18n | Interfaz completa es/en con diccionario propio | Hecho |
| Archivos | Diálogo del sistema vía `tauri-plugin-dialog` (portal XDG en Flatpak) | Hecho |
| Android | Layout responsive, vista de agenda en móvil y smoke del núcleo | Hecho |
| Pruebas | 123 Rust, 70 web y 7 E2E Playwright | Hecho |
| Builds | RPM, Flatpak y APK verificados | Hecho |

## 3. Modelo y reglas

- `events.uid` y `tasks.uid` guardan el UID iCalendar. Índices únicos parciales por `(user_id, uid)` para registros activos; las bajas lógicas no bloquean una reimportación.
- Importar busca primero por UID; si no existe, por `id`, para que exportar e importar en la misma base actualice en lugar de duplicar.
- Los UID ausentes se generan con UUIDv7 y se conservan en la exportación.
- Se soportan `DTSTART`, `DTEND`, `DUE`, `SUMMARY`, `DESCRIPTION`, `LOCATION`, `URL`, `STATUS`, `PRIORITY`, `RRULE`, `EXDATE` y `RECURRENCE-ID`.
- `RECURRENCE-ID` se convierte en una excepción (`event_overrides`); el maestro se importa antes que sus excepciones.
- Las horas con `TZID` IANA usan `chrono-tz`; las UTC se conservan y las flotantes usan la zona de la app.
- La importación va al calendario elegido y devuelve un reporte con creados, actualizados, omitidos y errores por elemento.
- Backups: copia consistente con `VACUUM INTO`, máximo una automática cada 24 h, siete copias, y una copia `pre-restore` antes de restaurar.
- Restaurar valida `integrity_check`, esquema y tabla `users`, reemplaza la base, limpia WAL/SHM y reabre la conexión.

## 4. Interfaz

- **Ajustes:** formulario de preferencias, backups con creación/restauración confirmada e import/export ICS con reporte.
- **Idioma:** cambio inmediato tras guardar; FullCalendar usa locale inglés o español.
- **Formato de hora:** afecta a las horas de FullCalendar.
- **Tema:** preferencia oscuro/claro/sistema; el tema claro es mínimo hasta F9.
- **Calendario predeterminado:** se usa al crear eventos y tareas.
- **Móvil:** sidebar apilada, lienzo a 70 vh, vista de agenda por defecto en pantallas estrechas, modales adaptados y cabecera con safe-area.
- **Archivos:** el diálogo nativo devuelve la ruta; Rust lee/escribe el `.ics` y el portal de Flatpak media en el acceso.

## 5. Pruebas

| Suite | Resultado |
|---|---|
| `cargo test` | 123/123 |
| `vitest run --coverage` | 70/70 |
| Playwright E2E | 7/7 |
| Cobertura Rust | 94,64 % líneas (ICS 90,63 %) |
| Cobertura web | 82,46 % líneas, 75,81 % ramas |
| `tsc`, ESLint, Prettier, Clippy, fmt | Limpios |

Casos cubiertos:

- Importación de ICS tipo Google con TZID, RRULE, EXDATE y VTODO.
- Todo el día, excepción con RECURRENCE-ID y maestro importado después de la excepción.
- Round-trip exportar/importar en bases distintas y reimportación idempotente.
- Exportación de EXDATE y RECURRENCE-ID.
- Archivos corruptos y calendario destino inexistente.
- Backups: creación, listado, rotación, corrupción, nombres inválidos, restauración real y backup diario único.
- IPC de exportación, importación, backup, listado y restauración con reapertura de la base.
- Ajustes: valores válidos, formato/tema/idioma inválidos, calendario predeterminado.
- i18n es/en, incluida la UI en inglés y el cambio desde ajustes.
- E2E: idioma inglés, creación de backup y flujo de tareas/búsqueda.

## 6. Checkpoint Android

- Dispositivo: HONOR BRP-NX3, Android 16 (API 36), arm64-v8a.
- Instalación por ADB inalámbrico sobre la app existente; migración de esquema 5→6 en el dispositivo.
- Onboarding completado y APK abierto sin crash.
- Evento «Cita Android» creado y visible en la vista de agenda/mes.
- Tarea «Tarea Android» creada, visible en el panel y contador.
- Búsqueda «Android» devuelve evento y tarea.
- Capturas en `evidencia/android-*.png`.
- ICS en Android: importación por selector de archivos del sistema y exportación por hoja de compartir/portapapeles/texto. La prueba runtime queda pendiente para F10 por inestabilidad del ADB; el usuario lo aceptó explícitamente.

## 7. Evidencia

| Archivo | Contenido |
|---|---|
| `evidencia/android-onboarding.png` | Onboarding en el teléfono |
| `evidencia/android-principal.png` | Panel, tareas y calendario responsive |
| `evidencia/android-search.png` | Búsqueda con evento y tarea en Android |
| `evidencia/pruebas-ics.txt` | Salida de pruebas iCalendar |
| `evidencia/pruebas-backup.txt` | Salida de pruebas de backups |
| `evidencia/rpm-verificacion.txt` | RPM, metadatos y SHA-256 |
| `evidencia/flatpak-verificacion.txt` | Flatpak, runtime, WebKit y portal |
| `evidencia/portales-flatpak.txt` | FileChooser del portal y backup automático |
| `evidencia/cobertura-rust.txt` | Cobertura Rust |
| `evidencia/cobertura-web.txt` | Cobertura web |
| `evidencia/apk-verificacion.txt` | Firma, SDK, ABI y SHA-256 |
| `evidencia/e2e-verificacion.txt` | Salida de Playwright (7/7) |

## 8. Bugs conocidos y limitaciones

1. **Campos iCalendar no soportados:** asistentes, categorías, adjuntos, `VALARM` y `VTIMEZONE` personalizados no se importan/exportan; se documentará en F6/F10.
2. **TZID no IANA:** una zona personalizada inválida se reporta por elemento y no aborta el archivo.
3. **Sin sincronización de borrados:** un evento eliminado en el `.ics` no borra el registro local; la importación crea/actualiza.
4. **Excepciones locales no presentes en el ICS:** los overrides se conservan; las EXDATE del evento se reemplazan por las del archivo al actualizar.
5. **ICS en Android:** la importación usa el `<input type=file>` del WebView (contenido, no ruta) y la exportación usa compartir/portapapeles/texto; falta la prueba final en el dispositivo por la conexión ADB inestable.
6. **Tema claro mínimo:** el sistema visual completo llega en F9.
7. **Errores del backend:** los mensajes de validación de Rust siguen en español; los códigos permiten traducirlos en una fase posterior.
8. **DURATION:** se usan `DTEND`/`DUE`; un VEVENT solo con `DURATION` recibe una hora de fin por defecto.
9. **Importación por elementos:** un error a mitad no revierte los elementos ya importados; el reporte lo indica, se crea un backup `pre-import` y reimportar es idempotente por UID.
10. **ICS sin UID:** se genera un UID nuevo; un archivo no conforme que se reimporte puede duplicar.
11. **Backup diario al arrancar:** si la app permanece abierta más de 24 h no se crea otra copia automática hasta reiniciar.
12. **APK de fase:** el APK de F5 es debug; la firma release y el QA final llegan en F10.

## 9. Revisión técnica independiente

Sin P0. La primera revisión encontró 4 P1 y varios P2; todos los bloqueos se corrigieron:

| ID | Hallazgo | Resolución |
|---|---|---|
| P1-1 | Restaurar la copia más antigua la borraba al crear el `pre-restore` | El backup previo no rota; test con 7 copias + pre-restore. |
| P1-2 | No se podía restaurar si la base no abría | `db_path` se conserva y la pantalla de error ofrece `RecoveryPanel`; restore funciona sin conexión viva. Test IPC con DB caída. |
| P1-3 | Restauración no atómica y validación insuficiente | Copia a temporal, rename atómico, base anterior apartada con rollback, sidecars WAL/SHM/journal y validación de tablas requeridas. |
| P1-4 | RECURRENCE-ID se calculaba en la zona de la excepción | Se resuelve con la zona del maestro; test México→Madrid. |
| P2 | EXDATE locales reemplazadas al reimportar | Documentado como limitación aceptada. |
| P2 | Campos largos o URL no http(s) descartaban el elemento | Título/descripción/ubicación se truncan; URL inválida se omite; test. |
| P2 | `DURATION` no se importaba | Parser de días/horas/minutos; tests P3D, PT2H y PT1H30M. |
| P2 | Import sin snapshot ni rollback | Backup `pre-import` antes de cada importación; reporte por elemento y dedupe idempotente. |
| P2 | Suite web con 1 fallo dependiente del entorno | Test de onboarding fija UTC; 70/70. |
| P3 | Escape/atajos de Ajustes, i18n de cabecera, conteo de importación, export atómico y errores de backup | Corregidos. |
| Hito A | ICS Android sin prueba runtime | Import por archivo y export por share/clipboard/texto implementados; prueba runtime aceptada como pendiente F10 por el usuario. |

**Veredicto final:** F5 aprobable con la salvedad aceptada de ICS Android en F10.

## 10. Checklist de aceptación

- [x] Migración UID y esquema 6
- [x] Import/export `.ics` con dedupe por UID
- [x] Backups automáticos, rotación y restauración validada
- [x] Ajustes completos y calendario predeterminado
- [x] i18n es/en
- [x] Layout responsive y núcleo probado en Android
- [x] ICS Android implementado; prueba runtime aceptada como pendiente F10
- [x] Pruebas Rust, web y E2E en verde
- [x] Builds Linux, Flatpak y APK finales
- [x] Revisión independiente (sin P0/P1/P2 abiertos)
- [x] Aprobación explícita del usuario

## 11. Propuesta para F6

F6 · Recordatorios Linux: editor de recordatorios múltiples, `alarm_jobs`, scheduler Rust, notificaciones de escritorio, snooze, modo oculto, autostart, instancia única y recuperación tras suspensión. Puerta: aviso en ≤30 s en segundo plano, sin duplicados.
