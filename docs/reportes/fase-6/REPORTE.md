# F6 · Recordatorios Linux — Reporte

**Fecha:** 2026-12-12
**Rama:** `fase/6-recordatorios-linux`
**Estado:** Aprobable por revisión independiente; pendiente de aprobación del usuario
**Alcance:** recordatorios múltiples, `alarm_jobs`, scheduler Rust, notificaciones de escritorio, snooze, modo oculto, autostart, instancia única y recuperación tras suspensión.

## 1. Resumen

F6 hace que los eventos avisen sin depender de la ventana abierta. Cada evento puede tener varios recordatorios (al empezar, 5/10/15/30 minutos, 1 hora, 1 día o 1 semana antes). Rust materializa los avisos en `alarm_jobs`, los reconcilia cada 10 segundos y envía notificaciones nativas por D-Bus.

La notificación permite abrir el evento o posponerlo 10 minutos. Si la ventana está cerrada y el ajuste «seguir en segundo plano» está activo, el proceso continúa; con `--hidden` arranca oculto para autostart. Una segunda instancia no crea otro scheduler: enfoca la ventana existente y termina.

La puerta de salida se cumple en la prueba nativa: aviso 3 segundos después del vencimiento, dos eventos con dos notificaciones, sin duplicados tras 20 segundos adicionales. Flatpak también notifica dentro del sandbox.

## 2. Entregables

| Área | Entregable | Estado |
|---|---|---|
| Migraciones | `0007_reminders.sql` y `0008_alarm_hardening.sql` (esquema 8) | Hecho |
| Editor | Selección múltiple de recordatorios por evento; bloqueada al editar una sola ocurrencia | Hecho |
| Scheduler | Hilo Rust cada 10 s, reconciliación de 7 días atrás a 30 adelante | Hecho |
| Notificaciones | `notify-rust` con acciones abrir/posponer y textos según idioma | Hecho |
| Snooze | 10 minutos desde la notificación y desde IPC | Hecho |
| Reintentos | Máximo 3 intentos a 5 minutos si falla el notificador | Hecho |
| Segundo plano | Ajuste para ocultar al cerrar y `--hidden` al arrancar | Hecho |
| Autostart | `.desktop` en `$XDG_CONFIG_HOME/autostart` con `--hidden` (nativo) | Hecho |
| Instancia única | `tauri-plugin-single-instance` registrado primero | Hecho |
| Flatpak | Permiso de notificaciones y prueba en sandbox; autostart oculto | Hecho |
| Pruebas | 146 Rust, 74 web y 8 E2E Playwright | Hecho |
| Builds | RPM y Flatpak verificados | Hecho |

## 3. Modelo y reglas

- `reminders.minutes_before` admite 0–40320 minutos; el editor ofrece ocho presets y el backend deduplica y ordena.
- `alarm_jobs` tiene una fila por `(reminder_id, occurrence_local)`. Las series generan una alarma por ocurrencia dentro del horizonte.
- Estados: `scheduled`, `fired`, `snoozed`, `dismissed`, `cancelled`; `attempts` cuenta reintentos.
- `set_event_reminders` es idempotente: si los minutos no cambian, conserva los IDs, los avisos disparados y el snooze.
- `sync_alarm_jobs` reconcilia: conserva `fired`/`dismissed`/`cancelled`, mantiene `snoozed` mientras exista la ocurrencia, actualiza triggers de `scheduled` y elimina los huérfanos.
- Solo crea trabajos nuevos si el disparo es futuro o si el recordatorio existía antes del disparo; un recordatorio creado después no genera avisos retroactivos. Los trabajos ya existentes vencidos se disparan una vez al reanudar.
- `take_due_alarms` marca `fired` antes de notificar y limita el lote a 20.
- Si `notify-rust` falla, vuelve a `snoozed` con reintento a 5 minutos; al tercer fallo queda `dismissed`.
- Borrar una ocurrencia elimina sus alarmas. Mover una ocurrencia regenera las programadas y conserva las pospuestas y las ya disparadas; cancelar elimina programadas y pospuestas, pero conserva el historial disparado.
- El scheduler solo corre en Linux. Android recibe notificaciones nativas en F7.

## 4. Interfaz y segundo plano

- **Editor de evento:** campo «Recordatorios» con casillas. En una ocurrencia concreta se bloquea y avisa de que los recordatorios son de toda la serie.
- **Carga:** el editor espera a que terminen de cargar los recordatorios; si fallan, muestra error y reintento, sin sobrescribir con una lista vacía.
- **Ajustes:** «Cerrar la ventana y seguir en segundo plano» e «Iniciar Tempora con el sistema» (esta última solo si la plataforma la soporta).
- **Notificación:** título «Tempora», cuerpo con título y hora de la ocurrencia, acciones «Abrir» y «Posponer 10 min» (o «Open»/«Snooze 10 min» en inglés).
- **Clic:** muestra la ventana y abre la ocurrencia; si la ocurrencia se movió, busca por la fecha original y la nueva.
- **Autostart:** crea un `.desktop` con `Exec=<binario> --hidden`; al desactivarlo lo elimina. En Flatpak la casilla no se muestra.
- **Instancia única:** la segunda ejecución termina y enfoca la ventana existente.

## 5. Pruebas

| Suite | Resultado |
|---|---|
| `cargo test` | 146/146 |
| `vitest run --coverage` | 74/74 |
| Playwright E2E | 8/8 |
| Cobertura Rust | 93,67 % líneas (servicio 96,79 %) |
| Cobertura web | 80,69 % líneas, 76,43 % ramas |
| `tsc`, ESLint, Prettier, Clippy, fmt | Sin errores (2 warnings preexistentes de i18n) |

Casos cubiertos:

- Recordatorios múltiples, deduplicados y ordenados; rango 0–40320 y rechazo de valores inválidos.
- Disparo único, snooze de 5 minutos y descarte.
- Serie diaria con una alarma por ocurrencia y limpieza al borrar el evento.
- **Regresión del P1:** tras disparar, guardar los mismos recordatorios conserva IDs y no repite el aviso.
- **Regresión del P2:** el snooze sobrevive a guardar el evento.
- Borrar una ocurrencia elimina sus alarmas; mover regenera las programadas y conserva pospuestas/disparadas; cancelar descarta programadas/pospuestas. El clic encuentra la ocurrencia movida.
- Resolución de la ocurrencia al abrir una notificación.
- Alarma atrasada tras suspensión: se dispara una vez al reanudar.
- Recurrencia diaria en `Europe/Madrid` cruzando el cambio de hora: 08:00Z, 07:00Z, 07:00Z.
- Reintento limitado a tres intentos.
- Autostart: creación, contenido `--hidden`, consulta y eliminación.
- IPC de recordatorios, apertura de ocurrencia, snooze y descarte.
- Migración v6→v8 conservando eventos y creando tablas/índice.
- Ajustes de segundo plano, autostart y ocultado en Flatpak.
- E2E: guardar un recordatorio y recuperarlo al editar.

## 6. Verificación nativa

- Binario release lanzado con `--hidden` y un perfil temporal; ventana nunca visible.
- Evento N: vencimiento 22:49:58Z, `fired_at` 22:50:01Z (3 s). Notificación «Recordatorio F6 N».
- Evento O: vencimiento 22:50:23Z, `fired_at` 22:50:32Z (9 s). Notificación «Recordatorio F6 O».
- Acción `default` sobre la notificación N: la ventana oculta se mostró y abrió el editor del evento.
- Acción `snooze` sobre la notificación O: quedó `snoozed` con `trigger_utc` 23:00:32Z (10 minutos).
- Tras 20 s adicionales, el log de la app seguía con 2 notificaciones (una por evento), sin duplicados.
- Segunda instancia: terminó en 92 ms, la primera siguió viva y solo quedó un proceso.
- Flatpak: notificación «Recordatorio Flatpak final» y `fired_at` 22:51:51Z dentro del sandbox.
- Migración real de una base v7 anterior a v8: `user_version=8` y columna `attempts` presente.

**Método:** las acciones de la notificación se emitieron por D-Bus (`ActionInvoked`) porque el compositor no permite inyectar clics; la app recibió las acciones reales de `notify-rust`. Las capturas muestran la notificación y el editor abierto.

## 7. Evidencia

| Archivo | Contenido |
|---|---|
| `evidencia/notificacion-escritorio.png` | Notificación nativa con Tempora oculta |
| `evidencia/notificacion-clic-evento.png` | Acción abrir: ventana y editor del evento |
| `evidencia/notificacion-flatpak.png` | Notificación dentro del sandbox Flatpak |
| `evidencia/dbus-notificaciones.txt` | Llamadas Notify, acciones y estados SQLite |
| `evidencia/segunda-instancia.txt` | Segunda instancia en 92 ms y primer proceso vivo |
| `evidencia/pruebas-recordatorios.txt` | Pruebas específicas de alarmas, DST, regresiones, IPC y migración |
| `evidencia/pruebas-rust.txt` | Salida completa de Rust (146/146) |
| `evidencia/pruebas-web.txt` | Vitest y cobertura web (74/74) |
| `evidencia/e2e-verificacion.txt` | Playwright (8/8) |
| `evidencia/cobertura-rust.txt` | Cobertura Rust |
| `evidencia/rpm-verificacion.txt` | RPM, metadatos y SHA-256 |
| `evidencia/flatpak-verificacion.txt` | Flatpak, binario y WebKitGTK |
| `evidencia/migracion-v7-v8.txt` | Migración real de una base v7 a v8 con `attempts` |

## 8. Bugs conocidos y limitaciones

1. **Android:** el scheduler no se inicia en Android; las notificaciones, alarmas exactas y `BootReceiver` llegan en F7. El editor permite guardar recordatorios, pero no avisan en el teléfono todavía.
2. **Autostart en Flatpak:** no se escribe el `.desktop` dentro del sandbox; la casilla se oculta. En RPM funciona mediante el archivo de autostart. El portal Background queda para F10.
3. **Cierre de ventana:** la prueba nativa usa `--hidden`, que deja el proceso en el mismo estado que cerrar con «seguir en segundo plano». El compositor no permite inyectar el clic de cierre para automatizarlo.
4. **At-most-once:** el trabajo se marca `fired` antes de mostrar la notificación. Si el proceso muere entre ambos pasos, ese aviso se pierde; se prefirió no arriesgar duplicados. Un fallo controlado del notificador sí se reintenta.
5. **Bloqueo del scheduler:** mantiene el mutex de SQLite durante la reconciliación. El diff evita reescrituras y la ventana es acotada, pero en calendarios muy grandes puede notarse un bloqueo breve cada 10 s.
6. **Horizonte y antigüedad:** 30 días adelante y 7 días atrás; los avisos de más de 7 días no se recuperan. Un recordatorio creado después de su propio disparo no genera un aviso retroactivo; si existía antes, el aviso se recupera aunque la app estuviera cerrada.
7. **Acciones de notificación:** dependen del servidor D-Bus; GNOME las soporta. En entornos sin acciones, el aviso sigue visible pero sin botones.
8. **Zona horaria:** si el usuario cambia la zona, los trabajos se regeneran en el siguiente tick; una alarma ya disparada no se repite.
9. **Tema claro mínimo:** el diseño visual completo llega en F9.
10. **APK:** F6 no genera APK nuevo; F7 añade el plugin Android.
11. **Arranque oculto:** `--hidden` oculta la ventana en `setup`; en algunos compositores podría verse un parpadeo antes de ocultarse.

## 9. Revisión técnica independiente

La primera revisión (commit `2a2167b`) fue **NO APROBABLE** por un P1 de doble aviso al guardar el evento, más varios P2. La segunda revisión encontró una variante del P1 al editar una sola ocurrencia y la tercera una regresión al volver a editar una ocurrencia movida lejos; la cuarta detectó que mover descartaba el snooze. Correcciones aplicadas:

| ID | Hallazgo | Resolución |
|---|---|---|
| P1 | Guardar el evento repetía un aviso ya disparado | `set_event_reminders` conserva IDs por minuto; la reconciliación conserva los trabajos existentes y no recrea los pasados. Test de regresión. |
| P1 | Editar el título de una ocurrencia borraba sus alarmas y repetía el aviso | Al cambiar fecha/hora solo se regeneran los jobs programados; los pospuestos y disparados se conservan. Cancelar descarta programados/pospuestos y conserva el historial disparado. Tests con y sin snooze. |
| P1 | Una ocurrencia movida lejos no se podía volver a editar | El estado actual se lee directamente de `event_overrides`; test de mover 5 días y volver a editar/mover. |
| P2 | Cambiar la hora podía repetir un aviso ya disparado o perder el snooze | Los jobs `fired`/`dismissed` y los `snoozed` se conservan; solo se regeneran los programados. Cancelar descarta programados/pospuestos. Tests de mover tras disparar y con snooze. |
| P2 | Catch-up sin test | Tests dinámicos para aviso recuperado y recordatorio retroactivo omitido. |
| P2 | Cambiar el conjunto de recordatorios duplicaba los que ya existían | Diff por minuto: se conservan IDs y jobs de los minutos que siguen; solo se eliminan los retirados. Test al añadir un recordatorio. |
| P2 | Avisos nunca materializados se perdían | Se permite catch-up si el recordatorio se creó antes del disparo; si se creó después, no hay aviso retroactivo. |
| P2 | El snooze se perdía al guardar | Los IDs se conservan si los minutos no cambian; test. |
| P2 | Carrera al cargar recordatorios en el editor | Se espera a la query; error con reintento; se eliminó el remontaje por `key`. |
| P2 | Borrar/mover una ocurrencia dejaba alarmas fantasma | Borrar elimina sus trabajos; mover regenera programados y conserva pospuestos/disparados; tests. |
| P2 | Notificación y clic con datos del maestro en ocurrencias movidas | Se usan override (título/hora) y la búsqueda cubre la fecha original y la nueva; test. |
| P2 | Autostart inexistente en Flatpak con casilla rota | Comando `autostart_supported`; la casilla se oculta en Flatpak; test web. |
| P2 | Sin límite de reintentos | Máximo 3 intentos; `attempts` se reinicia al mostrar o posponer; test. |
| P2 | El scheduler reescribía todo cada 10 s | Reconciliación por diff: solo actualiza/inserta/borra lo necesario. |
| P2 | Editar «solo esta vez» cambiaba los recordatorios de la serie | Campo bloqueado con aviso y guardado de recordatorios omitido en ese alcance; test. |
| P2 | Faltaban tests de IPC y migración | Tests IPC de recordatorios/snooze/descarte/ocurrencia y migración v6→v8. |
| P3 | Orden del plugin de instancia única | Registrado antes del plugin de diálogo. |
| P3 | Jobs huérfanos sin poda e índice ausente | Limpieza también sin recordatorios, poda a 90 días e índice por evento. |
| P3 | Notificación en español con UI inglesa | Acciones según el idioma guardado. |
| P3 | Warnings de query en tests | Mocks por defecto añadidos. |
| P3 | Cobertura de `lib.rs` y acciones Flatpak | Evidencia nativa del scheduler/acciones; Flatpak verifica Notify; cobertura documentada. |
| P3 | Sin evidencia de migración real v7→v8 | Archivo `migracion-v7-v8.txt` con base real migrada. |
| P3 | La limpieza de recordatorios duplicados no se ejecutaba si el conjunto no cambiaba | La comparación usa el número de filas existentes y conserva una por minuto; test. |

Limitaciones aceptadas: at-most-once, bloqueo breve del scheduler, cierre real no automatizado, autostart Flatpak oculto y cobertura de `lib.rs`/acciones Flatpak.

**Veredicto final:** **APROBABLE** en la quinta verificación independiente; sin P0/P1/P2 abiertos.

## 10. Checklist de aceptación

- [x] Migraciones 0007/0008 y esquema 8
- [x] Editor de recordatorios múltiples
- [x] `alarm_jobs` con estados, unicidad y reintentos acotados
- [x] Scheduler Rust cada 10 s con recuperación tras suspensión
- [x] Notificaciones nativas con abrir y posponer
- [x] Snooze de 10 minutos
- [x] Modo oculto y ajuste de segundo plano
- [x] Autostart nativo con `--hidden`; Flatpak lo oculta
- [x] Instancia única
- [x] Prueba nativa en ≤30 s y sin duplicados
- [x] Regresión del doble aviso al guardar
- [x] Flatpak notifica
- [x] Pruebas Rust, web y E2E en verde
- [x] Builds RPM y Flatpak finales
- [x] Revisión independiente (APROBABLE, sin P0/P1/P2 abiertos)
- [ ] Aprobación explícita del usuario

## 11. Propuesta para F7

F7 · Recordatorios Android: plugin Kotlin con canal de notificaciones, permisos, alarmas exactas con fallback, acciones snooze/completar, `BootReceiver`, deep link al evento y snapshot `alarms.json`. Requiere el teléfono Android por USB.
