# F2 · Eventos y vistas — Reporte

**Fecha:** 2026-12-11
**Rama:** `fase/2-eventos`
**Estado:** En revisión; pendiente de la revisión independiente y aprobación del usuario
**Alcance:** eventos, editor, vistas mes/semana/día/agenda, arrastre y consultas por rango.

## 1. Resumen

F2 convierte Tempora en un calendario usable. Los eventos se crean, editan, mueven, redimensionan y eliminan; se muestran en vistas de mes, semana, día y agenda con FullCalendar 7 en español. Los eventos de todo el día usan fechas con fin exclusivo y los eventos con hora se guardan con hora local, zona IANA y UTC para consultas por rango.

La app filtra por calendarios visibles, conserva la persistencia de F1 y añade índices y pruebas de rendimiento: **1,19 ms** para una consulta de rango con 10 000 eventos en release (límite: 50 ms).

## 2. Entregables

| Área | Entregable | Estado |
|---|---|---|
| Migración | `0003_events.sql` con eventos, índices de rango y versión 3 | Hecho |
| Dominio | Conversión local/UTC, todo el día, validaciones, CRUD y scoping | Hecho |
| IPC | `list_events`, `create_event`, `update_event`, `delete_event` | Hecho |
| UI | Vistas mes/semana/día/agenda, sidebar y editor modal | Hecho |
| Interacción | Crear con selección, arrastrar, redimensionar y eliminar | Hecho |
| Atajos | `N` nuevo evento, `T` hoy, navegación de FullCalendar | Hecho |
| Pruebas | 42 Rust y 26 web | Hecho |
| Rendimiento | 1,19 ms con 10 000 eventos (release) | Hecho |
| Linux | RPM + Flatpak con F2 | Hecho |
| Android | APK debug arm64 verificado | Hecho |

## 3. Modelo y reglas

Tabla `events`: calendario, título, descripción, ubicación, URL, `start_utc`, `end_utc`, `start_local`, `end_local`, zona IANA, todo el día, estado y campos de sincronización.

- **Con hora:** la UI envía hora local naive + zona IANA; Rust la convierte a UTC y conserva la hora local para el editor.
- **Todo el día:** fechas `YYYY-MM-DD` con fin exclusivo; se almacenan a medianoche UTC para que la consulta por rango sea uniforme.
- **Rango:** semiabierto (`start_utc < fin_rango AND end_utc > inicio_rango`), con índice `(user_id, start_utc, end_utc)`.
- **Validaciones:** título 1–200, textos acotados, URL solo `http(s)`, estado `confirmed/tentative/cancelled`, calendario propio y fechas coherentes.
- **Borrado:** lógico; un calendario con eventos no se puede eliminar (se avisa en la UI).
- **Scoping:** todas las consultas y mutaciones se limitan al perfil local.

## 4. Comandos nuevos

`list_events(rangeStart, rangeEnd)`, `create_event(input)`, `update_event(id, input)` y `delete_event(id)`. Los errores usan el mismo contrato `{ code, message }` de F1.

## 5. Interfaz

- FullCalendar 7 con tema clásico, locale español, semana según ajustes y botones Mes/Semana/Día/Agenda.
- Los eventos toman el color de su calendario; los calendarios ocultos no se muestran.
- Selección de hueco para crear, arrastre para mover y tirador para redimensionar.
- Editor modal con título, calendario, estado, todo el día, inicio/fin, zona horaria, ubicación, URL y descripción.
- Confirmación de borrado dentro del editor y mensajes de error accesibles.
- Atajos `N` (nuevo) y `T` (hoy), además de la navegación propia de FullCalendar.

## 6. Pruebas

| Suite | Resultado |
|---|---|
| `cargo test` | 42/42 |
| `vitest run --coverage` | 26/26 |
| Cobertura Rust (total) | 95,09 % líneas |
| Cobertura Rust (servicio) | 96,70 % líneas |
| Cobertura Rust (comandos) | 93,44 % líneas |
| Cobertura Rust (DB) | 99,21 % líneas |
| Cobertura web | 88,97 % líneas, 78,68 % ramas |
| `tsc`, ESLint, Prettier, `cargo fmt`, Clippy | Limpios |

Casos destacados: conversión México→UTC, todo el día exclusivo, límites semiabiertos del rango, solapamiento parcial, validaciones, scoping entre usuarios, borrado protegido, IPC con runtime mock y 10 000 eventos.

## 7. Rendimiento

| Medición | Resultado |
|---|---|
| Consulta de un mes con 10 000 eventos (release) | **1,19 ms** |
| Límite de la puerta | < 50 ms |

La medición está en `evidencia/rendimiento-10k.txt`. En debug la prueba usa un umbral más laxo (200 ms).

## 8. Verificación manual

- La app migra una base de F1 (esquema 2) a esquema 3 automáticamente.
- Vista mensual en español con eventos con hora y de todo el día, colores por calendario y semana empezando en lunes.
- El evento de todo el día ocupa solo su fecha; los eventos con hora se convierten correctamente a la zona del navegador.
- Flatpak abre la misma vista dentro del sandbox con WebKitGTK 4.1.
- APK F2 verificado con firma debug, `minSdk 26`, `targetSdk 36`, arm64-v8a.

## 9. Evidencia

| Archivo | Contenido |
|---|---|
| `evidencia/calendario-mes.png` | Vista mensual con eventos (Linux) |
| `evidencia/flatpak-mes.png` | Vista mensual dentro del Flatpak |
| `evidencia/rendimiento-10k.txt` | Medición de 1,19 ms |
| `evidencia/cobertura-rust.txt` | Cobertura Rust |
| `evidencia/cobertura-web.txt` | Cobertura web |
| `evidencia/apk-verificacion.txt` | Firma, SDK, ABI y SHA-256 |

## 10. Revisión técnica independiente

Pendiente de completar.

## 11. Bugs conocidos y limitaciones

1. **Zona horaria de visualización:** los eventos con hora se muestran en la zona del navegador; el editor conserva la zona del evento. La visualización por zona propia y los casos DST se refinan en F3.
2. **Arrastrar y redimensionar** usan la hora local del navegador para recalcular; si la zona del evento difiere, F3 lo hará explícito.
3. **Sin recurrencia:** llega en F3.
4. **Editor modal, no inspector:** el panel lateral de detalle puede añadirse en F9; el flujo funcional está cubierto.
5. **Layout móvil:** la barra lateral fija se revisará en F5/F9.
6. **APK sin instalar:** se valida en F5 con el teléfono físico.

## 12. Checklist de aceptación

- [x] Migración de eventos con índices y versión
- [x] CRUD completo con validaciones y scoping
- [x] Vistas mes/semana/día/agenda
- [x] Todo el día con fin exclusivo
- [x] Consulta por rango < 50 ms con 10 000 eventos
- [x] Arrastrar/redimensionar y atajos
- [x] Pruebas Rust y web en verde
- [x] Build Linux, Flatpak y APK actualizados
- [ ] Revisión independiente resuelta
- [ ] Aprobación explícita del usuario

## 13. Propuesta para F3

F3 · Recurrencia y zonas horarias: RRULE, EXDATE, excepciones por instancia, edición «esta instancia / todas», editor de recurrencia, expansión por rango con límites, DST de México/EE. UU./Europa y suite de oro. Es la fase más delicada del proyecto.
