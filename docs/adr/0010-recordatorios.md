# ADR 0010 — Recordatorios y scheduler local

- **Estado:** aceptado
- **Fecha:** 2026-12-12

## Contexto

F6 necesita avisar de eventos aunque la ventana esté cerrada, con varios recordatorios por evento, opción de posponer y recuperación tras suspensión. La app sigue siendo local-first, sin cuentas ni servicios externos. Linux y Android comparten SQLite, pero las notificaciones nativas de Android llegan en F7.

## Decisión

### Modelo de datos

- `reminders` guarda los avisos de un evento: `minutes_before` entre 0 y 40320 (28 días), con borrado lógico y revisión.
- `alarm_jobs` materializa cada aviso por ocurrencia: `(reminder_id, occurrence_local)` es único. Estados: `scheduled`, `fired`, `snoozed`, `dismissed`, `cancelled`.
- `attempts` cuenta los reintentos de notificación y se añade en la migración 0008.
- La ocurrencia usa la clave local de la serie (o `start_local` del evento simple), por lo que una serie diaria recibe una alarma por día.
- Editar recordatorios conserva los IDs de los minutos que siguen; solo elimina los retirados. Editar el título de una ocurrencia no toca sus alarmas. Borrar una ocurrencia elimina sus trabajos; cambiar su fecha/hora regenera los programados y conserva pospuestos/disparados; cancelar descarta programados/pospuestos y conserva el historial disparado.

### Scheduler

- Un hilo Rust arranca con la app y despierta cada 10 segundos en Linux.
- En cada tick reconcilia los trabajos con los eventos de una ventana de 7 días atrás a 30 días adelante:
  - conserva `fired`, `dismissed` y `cancelled`;
  - conserva `snoozed` mientras su ocurrencia siga existiendo;
  - actualiza el `trigger_utc` de los `scheduled` si cambió la hora;
  - elimina los `scheduled`/`snoozed` cuya ocurrencia o recordatorio ya no existe;
  - crea trabajos nuevos si el disparo es futuro o si el recordatorio existía antes del disparo; un recordatorio creado después no genera avisos retroactivos.
- La reconciliación evita reescribir todos los trabajos en cada tick y, sobre todo, evita volver a materializar un aviso ya disparado cuando se guarda el evento.
- `take_due_alarms` selecciona como máximo 20 trabajos vencidos, los marca `fired` en una transacción y los entrega al notificador. Los avisos atrasados tras una suspensión se disparan una sola vez.
- Si `notify-rust` falla, el trabajo vuelve a `snoozed` con reintento a 5 minutos y un máximo de 3 intentos; después queda `dismissed`. El contador se reinicia al mostrar correctamente o al posponer.
- Los `fired`/`dismissed` se podan a los 90 días.
- El scheduler solo se inicia en Linux. Android usará alarmas nativas y `BootReceiver` en F7.

### Notificaciones y acciones

- `notify-rust` envía la notificación al servicio `org.freedesktop.Notifications` (Flatpak incluye `--talk-name`).
- Acciones: `default` abre Tempora y emite `open-event`; `snooze` pospone 10 minutos. Los textos usan el idioma de la app.
- El cuerpo y el título toman los datos de la ocurrencia (incluido un override movido), no solo del maestro.
- El frontend escucha `open-event`, resuelve la ocurrencia con `get_event_occurrence` y abre el editor. La búsqueda cubre la fecha original y la nueva fecha.
- Las notificaciones se envían en hilos independientes para no bloquear el scheduler.

### Segundo plano y arranque

- Ajuste `run_in_background`: al cerrar la ventana se oculta en vez de terminar el proceso.
- `tauri-plugin-single-instance` se registra antes que el resto de plugins; una segunda instancia muestra y enfoca la ventana existente.
- Autostart nativo: `.desktop` en `$XDG_CONFIG_HOME/autostart` con `--hidden`. En Flatpak no se escribe autostart y la casilla no se muestra (el portal Background llega en F10).
- Con `--hidden` la ventana no se muestra; el scheduler y las notificaciones siguen activos.

## Consecuencias

- Guardar un evento sin cambiar sus recordatorios no reemplaza sus IDs, conserva el snooze y no repite avisos.
- Editar solo metadatos de una ocurrencia conserva sus avisos disparados y pospuestos; mover su fecha/hora regenera los programados y conserva los pospuestos/disparados.
- Los avisos no se duplican al editar: un trabajo ya disparado no se recrea. Un cambio real de recordatorio conserva los disparados y genera los nuevos según su trigger y la fecha de creación del recordatorio.
- Política **at-most-once** deliberada: el trabajo se marca `fired` antes de mostrar la notificación. Si el proceso muere entre ambos pasos, ese aviso se pierde; se prefirió no arriesgar notificaciones duplicadas. Un fallo controlado de `notify-rust` sí se reintenta.
- El scheduler mantiene el mutex de SQLite durante la reconciliación. La ventana es acotada y el diff reduce escrituras, pero en calendarios muy grandes puede notarse un bloqueo breve cada 10 s.
- El horizonte de 30 días limita el número de trabajos; las series muy largas se materializan por tramos y los avisos de más de 7 días de antigüedad no se recuperan.
- El autostart no está disponible dentro de Flatpak; el usuario puede usar la app nativa o el `.desktop` del sistema.
- Android mantiene los datos y el editor de recordatorios, pero las notificaciones nativas se implementan en F7.
