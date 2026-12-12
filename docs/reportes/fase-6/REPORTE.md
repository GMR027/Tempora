# F6 · Recordatorios Linux — Reporte

**Fecha:** 2026-12-12
**Rama:** `fase/6-recordatorios-linux`
**Estado:** En revisión independiente
**Alcance:** recordatorios múltiples, `alarm_jobs`, scheduler Rust, notificaciones de escritorio, snooze, modo oculto, autostart, instancia única y recuperación tras suspensión.

## 1. Resumen

F6 hace que los eventos avisen sin depender de la ventana abierta. Cada evento puede tener varios recordatorios (al empezar, 5/10/15/30 minutos, 1 hora, 1 día o 1 semana antes). Rust materializa los avisos en `alarm_jobs`, los revisa cada 10 segundos y envía notificaciones nativas por D-Bus.

La notificación permite abrir el evento o posponerlo 10 minutos. Si la ventana está cerrada y el ajuste «seguir en segundo plano» está activo, el proceso continúa; con `--hidden` arranca oculto para autostart. Una segunda instancia no crea otro scheduler: enfoca la ventana existente y termina.

La puerta de salida se cumple en la prueba nativa: aviso 6 segundos después del vencimiento, dos eventos con dos notificaciones, sin duplicados tras 20 segundos adicionales. Flatpak también notifica dentro del sandbox.

## 2. Entregables

| Área | Entregable | Estado |
|---|---|---|
| Migración | `0007_reminders.sql`: `reminders` y `alarm_jobs` con índices | Hecho |
| Editor | Selección múltiple de recordatorios por evento | Hecho |
| Scheduler | Hilo Rust cada 10 s, horizonte de 30 días y recuperación tras suspensión | Hecho |
| Notificaciones | `notify-rust` con acciones abrir y posponer | Hecho |
| Snooze | 10 minutos desde la notificación y desde IPC | Hecho |
| Segundo plano | Ajuste para ocultar al cerrar y `--hidden` al arrancar | Hecho |
| Autostart | `.desktop` en `$XDG_CONFIG_HOME/autostart` con `--hidden` | Hecho (nativo) |
| Instancia única | `tauri-plugin-single-instance` | Hecho |
| Flatpak | Permiso de notificaciones y prueba en sandbox | Hecho |
| Pruebas | 131 Rust, 72 web y 8 E2E Playwright | Hecho |
| Builds | RPM y Flatpak verificados | Hecho |

## 3. Modelo y reglas

- `reminders.minutes_before` admite 0–40320 minutos; el editor ofrece ocho presets y el backend deduplica y ordena.
- `alarm_jobs` tiene una fila por `(reminder_id, occurrence_local)`. Las series generan una alarma por ocurrencia dentro del horizonte.
- Estados: `scheduled`, `fired`, `snoozed`, `dismissed`, `cancelled`.
- `sync_alarm_jobs` regenera los trabajos futuros para reflejar cambios de fecha, pero conserva los pospuestos y los ya disparados.
- `take_due_alarms` marca `fired` antes de notificar y limita el lote a 20. Una alarma atrasada por suspensión se dispara una sola vez al reanudar.
- Si `notify-rust` falla, la alarma vuelve a `snoozed` con reintento a 5 minutos.
- Borrar un evento o un recordatorio elimina sus trabajos; cambiar la hora del evento actualiza el `trigger_utc`.
- El scheduler solo corre en Linux. Android recibe notificaciones nativas en F7.

## 4. Interfaz y segundo plano

- **Editor de evento:** campo «Recordatorios» con casillas; se cargan al editar y se guardan tras crear o actualizar el evento.
- **Ajustes:** «Cerrar la ventana y seguir en segundo plano» e «Iniciar Tempora con el sistema».
- **Notificación:** título «Tempora», cuerpo «evento · fecha/hora», acciones «Abrir» y «Posponer 10 min».
- **Clic:** muestra la ventana y abre el editor del evento; en series resuelve la ocurrencia concreta.
- **Autostart:** crea un `.desktop` con `Exec=<binario> --hidden`; al desactivarlo lo elimina. En Flatpak la opción devuelve un error explicativo.
- **Instancia única:** la segunda ejecución termina y enfoca la ventana existente.

## 5. Pruebas

| Suite | Resultado |
|---|---|
| `cargo test` | 131/131 |
| `vitest run --coverage` | 72/72 |
| Playwright E2E | 8/8 |
| Cobertura Rust | 92,93 % líneas (servicio 96,71 %) |
| Cobertura web | 80,78 % líneas, 75,82 % ramas |
| `tsc`, ESLint, Prettier, Clippy, fmt | Limpios |

Casos cubiertos:

- Recordatorios múltiples, deduplicados y ordenados; rango 0–40320 y rechazo de valores inválidos.
- Disparo único, snooze de 5 minutos y descarte.
- Serie diaria con una alarma por ocurrencia y limpieza al borrar el evento.
- Resolución de la ocurrencia al abrir una notificación.
- Alarma atrasada tras suspensión: se dispara una vez al reanudar.
- Recurrencia diaria en `Europe/Madrid` cruzando el cambio de hora: 08:00Z, 07:00Z, 07:00Z.
- Reintento si falla la notificación.
- Autostart: creación, contenido `--hidden`, consulta y eliminación.
- IPC de recordatorios, snooze, descarte y apertura de ocurrencia.
- Ajustes de segundo plano y autostart en web.
- E2E: guardar un recordatorio y recuperarlo al editar.

## 6. Verificación nativa

- Binario release lanzado con `--hidden` y un perfil temporal; ventana nunca visible.
- Evento F: vencimiento 21:14:10Z, `fired_at` 21:14:16Z (6 s). Notificación D-Bus con «Recordatorio F6 F».
- Evento G: vencimiento 21:14:35Z, `fired_at` 21:14:38Z (3 s). Notificación «Recordatorio F6 G».
- Acción `default` sobre la notificación F: la ventana oculta se mostró y abrió el editor del evento.
- Acción `snooze` sobre la notificación G: quedó `snoozed` con `trigger_utc` 21:24:38Z (10 minutos).
- Tras 20 s adicionales, el log de la app seguía con 2 notificaciones (una por evento), sin duplicados.
- Segunda instancia: terminó en 95 ms, la primera siguió viva y solo quedó un proceso.
- Flatpak: notificación «Recordatorio Flatpak final» y `fired_at` 21:17:33Z dentro del sandbox.

**Método:** las acciones de la notificación se emitieron por D-Bus (`ActionInvoked`) porque el compositor no permite inyectar clics; la app recibió las acciones reales de `notify-rust`. Las capturas muestran la notificación y el editor abierto.

## 7. Evidencia

| Archivo | Contenido |
|---|---|
| `evidencia/notificacion-escritorio.png` | Notificación nativa con Tempora oculta |
| `evidencia/notificacion-clic-evento.png` | Acción abrir: ventana y editor del evento |
| `evidencia/notificacion-flatpak.png` | Notificación dentro del sandbox Flatpak |
| `evidencia/dbus-notificaciones.txt` | Llamadas Notify, acciones y estados SQLite |
| `evidencia/segunda-instancia.txt` | Segunda instancia en 95 ms y primer proceso vivo |
| `evidencia/pruebas-recordatorios.txt` | Pruebas específicas de alarmas, DST y autostart |
| `evidencia/pruebas-rust.txt` | Salida completa de Rust (131/131) |
| `evidencia/pruebas-web.txt` | Vitest y cobertura web (72/72) |
| `evidencia/e2e-verificacion.txt` | Playwright (8/8) |
| `evidencia/cobertura-rust.txt` | Cobertura Rust |
| `evidencia/rpm-verificacion.txt` | RPM, metadatos y SHA-256 |
| `evidencia/flatpak-verificacion.txt` | Flatpak, binario y WebKitGTK |

## 8. Bugs conocidos y limitaciones

1. **Android:** el scheduler no se inicia en Android; las notificaciones, alarmas exactas y `BootReceiver` llegan en F7. El editor permite guardar recordatorios, pero no avisan en el teléfono todavía.
2. **Autostart en Flatpak:** no se escribe el `.desktop` dentro del sandbox; la opción muestra un error. En RPM funciona mediante el archivo de autostart.
3. **Cierre de ventana:** la prueba nativa usa `--hidden`, que deja el proceso en el mismo estado que cerrar con «seguir en segundo plano». El compositor no permite inyectar el clic de cierre para automatizarlo; el ajuste y la rama de ocultado están cubiertos por pruebas.
4. **Acciones de notificación:** dependen del servidor D-Bus; GNOME las soporta. En entornos sin acciones, el aviso sigue siendo visible pero sin botones.
5. **Horizonte de 30 días:** las series se materializan por tramos; no se generan avisos más lejanos hasta que entren en el horizonte.
6. **Reintento:** si el servicio de notificaciones falla repetidamente, la alarma se reintenta cada 5 minutos; no hay límite de reintentos.
7. **Zona horaria:** si el usuario cambia la zona, los trabajos se regeneran en el siguiente tick; una alarma ya disparada no se repite.
8. **Tema claro mínimo:** el diseño visual completo llega en F9.
9. **APK:** F6 no genera APK nuevo; F7 añade el plugin Android.

## 9. Revisión técnica independiente

Pendiente de completar.

## 10. Checklist de aceptación

- [x] Migración `0007` y esquema 7
- [x] Editor de recordatorios múltiples
- [x] `alarm_jobs` con estados y unicidad por ocurrencia
- [x] Scheduler Rust cada 10 s con recuperación tras suspensión
- [x] Notificaciones nativas con abrir y posponer
- [x] Snooze de 10 minutos
- [x] Modo oculto y ajuste de segundo plano
- [x] Autostart nativo con `--hidden`
- [x] Instancia única
- [x] Prueba nativa en ≤30 s y sin duplicados
- [x] Flatpak notifica
- [x] Pruebas Rust, web y E2E en verde
- [x] Builds RPM y Flatpak finales
- [ ] Revisión independiente
- [ ] Aprobación explícita del usuario

## 11. Propuesta para F7

F7 · Recordatorios Android: plugin Kotlin con canal de notificaciones, permisos, alarmas exactas con fallback, acciones snooze/completar, `BootReceiver`, deep link al evento y snapshot `alarms.json`. Requiere el teléfono Android por USB.
