# ADR 0010 — Recordatorios y scheduler local

- **Estado:** aceptado
- **Fecha:** 2026-12-12

## Contexto

F6 necesita avisar de eventos aunque la ventana esté cerrada, con varios recordatorios por evento, opción de posponer y recuperación tras suspensión. La app sigue siendo local-first, sin cuentas ni servicios externos. Linux y Android comparten SQLite, pero las notificaciones nativas de Android llegan en F7.

## Decisión

### Modelo de datos

- `reminders` guarda los avisos de un evento: `minutes_before` entre 0 y 40320 (28 días), con borrado lógico y revisión.
- `alarm_jobs` materializa cada aviso por ocurrencia: `(reminder_id, occurrence_local)` es único. Estados: `scheduled`, `fired`, `snoozed`, `dismissed`, `cancelled`.
- La ocurrencia usa la clave local de la serie (o `start_local` del evento simple), por lo que una serie diaria recibe una alarma por día.
- Editar o borrar recordatorios y eventos limpia los trabajos correspondientes.

### Scheduler

- Un hilo Rust arranca con la app y despierta cada 10 segundos en Linux.
- En cada tick sincroniza los próximos 30 días: elimina los trabajos futuros `scheduled`, los regenera desde los eventos y conserva `snoozed` y los ya disparados.
- `take_due_alarms` selecciona como máximo 20 trabajos vencidos, los marca `fired` en una transacción y los entrega al notificador. Esto garantiza un aviso por trabajo, incluso si el reloj avanza varios minutos tras una suspensión.
- Si una notificación no se puede mostrar, el trabajo vuelve a `snoozed` con reintento a 5 minutos para no perder el aviso.
- El scheduler solo se inicia en Linux. Android usará alarmas nativas y `BootReceiver` en F7.

### Notificaciones y acciones

- `notify-rust` envía la notificación al servicio `org.freedesktop.Notifications` (Flatpak incluye `--talk-name`).
- Acciones: `default` abre Tempora y emite `open-event` al frontend; `snooze` pospone 10 minutos.
- El frontend escucha `open-event`, resuelve la ocurrencia con `get_event_occurrence` y abre el editor.
- Las notificaciones se envían en hilos independientes para no bloquear el scheduler.

### Segundo plano y arranque

- Ajuste `run_in_background`: al cerrar la ventana se oculta en vez de terminar el proceso.
- `tauri-plugin-single-instance` evita dos schedulers; una segunda instancia muestra y enfoca la ventana existente.
- Autostart nativo: `.desktop` en `$XDG_CONFIG_HOME/autostart` con `--hidden`. En Flatpak no se escribe autostart (sandbox); se documenta como limitación.
- Con `--hidden` la ventana no se muestra; el scheduler y las notificaciones siguen activos.

## Consecuencias

- Un recordatorio vencido con la app cerrada se dispara al abrir Tempora (o al arrancar con autostart) en el siguiente tick.
- Los avisos no se duplican: el estado `fired` se escribe antes de notificar y el reintento solo ocurre si falla el envío.
- El horizonte de 30 días limita el número de trabajos; las series muy largas se materializan por tramos.
- El autostart no está disponible dentro de Flatpak; el usuario puede añadir el `.desktop` del sistema o usar la app nativa.
- Android mantiene los datos y el editor de recordatorios, pero las notificaciones nativas se implementan en F7.
