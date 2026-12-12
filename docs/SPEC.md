# Tempora — Especificación

**Versión:** 0.4 (F3)
**Fecha:** 2026-12-11
**Estado:** en construcción. Este documento se actualiza al cerrar cada fase.

## 1. Visión

Tempora es un calendario personal **local-first** para Linux y Android. Funciona sin conexión, sin cuentas y sin telemetría. El usuario es dueño de sus datos: viven en una base SQLite en su dispositivo y se pueden exportar en formato estándar `.ics`.

Principios:

1. **Local-first:** toda función de v1 opera sin red. La nube será una capa opcional posterior.
2. **iCalendar-first:** modelo compatible con RFC 5545/5546/7986 (`VEVENT`, `VTODO`, `VALARM`, `VTIMEZONE`). Import/export sin pérdida de campos soportados.
3. **Un núcleo, dos caras:** dominio y persistencia en Rust; React solo presenta y captura.
4. **Rápida y privada:** sin telemetría; arranque < 2 s; búsqueda < 200 ms con 10 000 entidades.
5. **Lista para sincronizar:** UUIDv7, `user_id`, `revision`, `updated_at` y tombstones (`deleted_at`) desde v1.

## 2. Alcance de v1

**Dentro:**

- Múltiples calendarios con color y visibilidad.
- Eventos con título, descripción, ubicación, URL, todo el día, zona IANA, estado y categorías.
- Recurrencia RRULE + EXDATE + excepciones por instancia.
- Recordatorios múltiples con snooze.
- Tareas con estado, prioridad y vencimiento.
- Vistas mes, semana, día y agenda.
- Búsqueda con filtros y sin sensibilidad a acentos.
- Import/export `.ics`; backups automáticos rotativos (7 copias).
- Ajustes; i18n español/inglés.
- Notificaciones en Linux (con la ventana cerrada) y en Android (con la app cerrada y tras reinicio).
- Widget Android con “hoy + 3 próximos”.
- Flatpak para Linux y APK firmado para Android 8+.

**Fuera (diseñado, no implementado en v1):**

- Sincronización real, CalDAV, cuentas o login.
- Integraciones Google/Outlook, invitaciones, adjuntos.
- Mapas, clima, widgets GNOME.
- Cifrado en reposo.
- Windows y macOS.

## 3. Plataformas y requisitos

| Plataforma | Mínimo | Entrega |
|---|---|---|
| Linux | Fedora 42 / GNOME 47 aarch64 (referencia); x86_64 previsto | Flatpak; plan B AppImage |
| Android | API 26 (Android 8) | APK firmado, instalación directa |

Requisitos de desarrollo: Rust estable, Node 22+, JDK 21, Android SDK 36 + NDK, GTK3/WebKitGTK 4.1, Flatpak Builder.

## 4. Arquitectura

```
UI React 19 + TypeScript (Vite)
        │ IPC tipado (tauri-specta)
Núcleo Rust (Tauri 2)
  dominio · recurrencia · iCalendar · búsqueda · alarmas
        │ rusqlite (WAL)
SQLite local (fuente de verdad)
        │ adaptadores
Linux: notificaciones, autostart, bandeja
Android: plugin Kotlin (AlarmManager, BootReceiver, widget)
```

Decisiones estructurales:

- **Rust es dueño de la base de datos.** React nunca abre SQLite ni conoce SQL.
- **IPC tipado:** los comandos y sus tipos se generan desde Rust con `tauri-specta`; el frontend consume `src/bindings.ts`.
- **Vistas de calendario:** FullCalendar Standard (MIT) detrás de un adaptador `CalendarView`; alternativa Schedule-X si el spike de F0 falla.
- **Estado del frontend:** TanStack Query para datos del núcleo y Zustand para estado de interfaz (se incorporan en F1/F2).
- **Android:** plugin propio `tempora-mobile` en Kotlin; Rust escribe snapshots JSON (`alarms.json`, `widget.json`) que el lado nativo consume.
- **Linux:** scheduler en proceso Rust, `tauri-plugin-notification`, autostart e instancia única.

## 5. Modelo de datos

Reglas comunes a todas las tablas sincronizables:

| Campo | Tipo | Nota |
|---|---|---|
| `id` | TEXT | UUIDv7 |
| `user_id` | TEXT | Perfil local; preparado para sync |
| `revision` | INTEGER | Contador de cambios |
| `updated_at` | TEXT | UTC ISO-8601 |
| `deleted_at` | TEXT NULL | Tombstone para sync/undo |
| `origin` | TEXT | `local`, `import`, `sync` |

Tablas previstas: `users`, `accounts`, `calendars`, `events`, `event_overrides`, `event_exdates`, `tasks`, `reminders`, `alarm_jobs`, `settings`, `search_index` (FTS5). `events.uid` y `tasks.uid` guardan el UID iCalendar para deduplicar importaciones.

Fechas:

- Eventos con hora: hora local + `tzid` IANA y UTC derivado para consultas por rango.
- Eventos de todo el día: `YYYY-MM-DD` con fin exclusivo.
- Recurrencia: `RRULE`, `EXDATE` y excepciones; instancias expandidas en Rust por rango visible.
- Tareas: vencimiento opcional como fecha local `YYYY-MM-DD`, prioridad 0–3 y estados `pending`, `completed`, `cancelled`.
- Búsqueda: FTS5 con `unicode61 remove_diacritics 2`; el índice se mantiene con disparadores en `events` y `tasks`, incluidas las bajas lógicas.

## 6. Contrato IPC

Los comandos se declaran en Rust y se exportan a TypeScript (`src/bindings.ts`).

Implementados hasta F4:

| Comando | Uso |
|---|---|
| `app_info` | Diagnóstico del núcleo y del esquema |
| `bootstrap` | Estado inicial: onboarding pendiente, calendarios y ajustes |
| `complete_onboarding` | Perfil local, calendario Personal y ajustes iniciales |
| `create_calendar` | Crear calendario con nombre y color |
| `update_calendar` | Renombrar, recolorear y cambiar visibilidad |
| `set_calendar_visible` | Mostrar u ocultar desde la barra lateral |
| `delete_calendar` | Borrado lógico, protegiendo el último calendario |
| `list_events` | Eventos que solapan un rango UTC, con zona de visualización para todo el día |
| `create_event` | Crear evento con calendario, fechas, zona y estado |
| `update_event` | Editar evento |
| `delete_event` | Borrado lógico de evento |
| `update_event_occurrence` | Editar solo una instancia recurrente |
| `delete_event_occurrence` | Excluir (EXDATE) una instancia recurrente |
| `list_tasks` | Tareas activas ordenadas por estado, vencimiento y prioridad |
| `create_task` | Crear tarea con calendario, vencimiento, prioridad y estado |
| `update_task` | Editar tarea |
| `set_task_status` | Completar, reabrir o cancelar una tarea |
| `delete_task` | Borrado lógico de tarea |
| `search` | Búsqueda agrupada de eventos y tareas con filtros de calendario y fechas |
| `update_settings` | Zona, semana, formato 12/24 h, tema, idioma y calendario predeterminado |
| `list_backups`, `create_backup`, `restore_backup` | Copias locales y restauración validada |
| `import_ics_file`, `export_ics_file` | Import/export iCalendar con deduplicación por UID |

Convenciones:

- Nombres de comando en `snake_case`; funciones TS generadas en `camelCase`.
- Los errores se rechazan con `{ code, message }` (`invalid_input`, `not_found`, `conflict`, `not_onboarded`, `internal`).
- Ningún comando acepta SQL ni rutas arbitrarias del sistema.

## 7. Interfaz

Pantallas de v1:

0. **Onboarding (F1):** zona horaria y primer día de la semana; crea el perfil local y el calendario «Personal».
1. **Ventana principal (F2–F4):** barra (Hoy, ‹ ›, selector mes/semana/día/agenda, buscar, nuevo evento), sidebar con calendarios y tareas, lienzo FullCalendar con eventos y tareas superpuestas, editor modal con recurrencia y alcance «esta vez / todas».
2. **Editor de evento:** fechas y zonas, todo el día, recurrencia, recordatorios, calendario y categorías.
3. **Editor de tarea (F4):** vencimiento, prioridad, estado y notas.
4. **Búsqueda (F4):** resultados agrupados de eventos y tareas, con filtros de calendario y fechas.
5. **Ajustes (F5):** semana, 12/24 h, tema, idioma, calendario predeterminado, backups e import/export `.ics`.
6. **Widget Android:** hoy + 3 próximos.

Accesibilidad desde el inicio: navegación por teclado, foco visible, contraste AA y etiquetas para lectores de pantalla.

**Estilos:** de F0 a F8 solo se aplican estilos mínimos y funcionales con Tailwind (legibilidad, espaciado y foco). La dirección visual se definirá en F9 con Google Stitch y se aplicará como sistema de tokens, sin reescribir lógica ni componentes.

## 8. Requisitos no funcionales

| Área | Objetivo |
|---|---|
| Arranque | < 2 s en hardware de referencia |
| Consulta de rango | < 50 ms con 10 000 eventos |
| Búsqueda | < 200 ms con 10 000 entidades |
| Notificación | ≤ 30 s de retraso en segundo plano |
| Datos | Cero pérdida; escrituras transaccionales; backups verificados y rotación de 7 copias |
| Privacidad | Sin llamadas de red en v1; CSP restrictiva |
| Accesibilidad | WCAG AA en flujos núcleo al cerrar F9 |
| Cobertura | ≥ 90 % en recurrencia, ICS y alarmas; ≥ 75 % resto |
| Portabilidad | Import/export `.ics` sin duplicados por UID; restauración validada |

## 9. Calidad y fases

El plan completo está en [`FASES.md`](FASES.md) y el avance vivo en [`ESTADO.md`](ESTADO.md). Cada fase termina con pruebas automáticas, checklist manual, build instalable y reporte con evidencias; no se inicia la siguiente sin aprobación explícita.

## 10. Decisiones del spike de F0

1. **Android:** NDK 28.2. En Asahi ARM64 el clang del NDK es x86_64 y falla bajo FEX/muvm; se compila con el clang nativo y el sysroot del NDK mediante envoltorios documentados en `docs/DESARROLLO.md`.
2. **Flatpak:** runtime `org.gnome.Platform//50`, que incluye WebKitGTK 4.1. La app arranca dentro del sandbox; Flatpak es la entrega Linux primaria.
3. **Vistas:** FullCalendar 7 (MIT), encapsulado tras el adaptador `CalendarView`.
4. **Empaquetado:** Flatpak + RPM; no se necesita AppImage como plan B.

Los detalles están en `docs/adr/0005` y `docs/adr/0006`.
