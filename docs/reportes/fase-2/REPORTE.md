# F2 · Eventos y vistas — Reporte

**Fecha:** 2026-12-11
**Rama:** `fase/2-eventos`
**Estado:** En revisión; revisión independiente resuelta, pendiente de aprobación del usuario
**Alcance:** eventos, editor, vistas mes/semana/día/agenda, arrastre y consultas por rango.

## 1. Resumen

F2 convierte Tempora en un calendario usable. Los eventos se crean, editan, mueven, redimensionan y eliminan; se muestran en vistas de mes, semana, día y agenda con FullCalendar 7 en español. Los eventos de todo el día usan fechas con fin exclusivo y los eventos con hora se guardan con hora local, zona IANA y UTC para consultas por rango.

La app filtra por calendarios visibles, conserva la persistencia de F1 y añade índices y pruebas de rendimiento: **3,10 ms** para una consulta de rango con 10 000 eventos en release (límite: 50 ms), incluyendo la consulta separada de eventos de todo el día.

## 2. Entregables

| Área | Entregable | Estado |
|---|---|---|
| Migración | `0003_events.sql` con eventos, índices de rango y versión 3 | Hecho |
| Dominio | Conversión local/UTC, todo el día, validaciones, CRUD y scoping | Hecho |
| IPC | `list_events`, `create_event`, `update_event`, `delete_event` | Hecho |
| UI | Vistas mes/semana/día/agenda, sidebar y editor modal | Hecho |
| Interacción | Crear con selección, arrastrar, redimensionar y eliminar | Hecho |
| Atajos | `N` nuevo evento, `T` hoy, navegación de FullCalendar | Hecho |
| Pruebas | 49 Rust, 28 web y 1 E2E con Chromium/FullCalendar real | Hecho |
| Rendimiento | 3,10 ms con 10 000 eventos (release) | Hecho |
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
| `cargo test` | 49/49 |
| `vitest run --coverage` | 28/28 |
| Playwright (Chromium + FullCalendar real) | 1/1 |
| Cobertura Rust (total) | 95,72 % líneas |
| Cobertura Rust (servicio) | 97,32 % líneas |
| Cobertura Rust (comandos) | 93,50 % líneas |
| Cobertura Rust (DB) | 99,32 % líneas |
| Cobertura web | 89,13 % líneas, 81,34 % ramas |
| `tsc`, ESLint, Prettier, `cargo fmt`, Clippy | Limpios |

Casos destacados: conversión México→UTC, DST de primavera y otoño, descripciones multilínea, todo el día exclusivo y su rango local, límites semiabiertos, solapamiento parcial, validaciones, scoping entre usuarios, borrado protegido, IPC con runtime mock, 10 000 eventos y flujo E2E de onboarding → crear evento → cambiar a semana → ocultar calendario.

## 7. Rendimiento

| Medición | Resultado |
|---|---|
| Consulta de un mes con 10 000 eventos (release) | **3,10 ms** |
| Límite de la puerta | < 50 ms |

La medición está en `evidencia/rendimiento-10k.txt`. Incluye la consulta de eventos con hora y la de todo el día por fechas locales. En debug la prueba usa un umbral más laxo (200 ms) y verifica el número exacto de resultados.

## 8. Verificación manual

- La app migra una base de F1 (esquema 2) a esquema 3 automáticamente.
- Vista mensual en español con eventos con hora y de todo el día, colores por calendario y semana empezando en lunes.
- El evento de todo el día ocupa solo su fecha; los eventos con hora se muestran en la zona de ajustes y el editor conserva la zona del evento.
- Flatpak abre la misma vista dentro del sandbox con WebKitGTK 4.1.
- APK F2 verificado con firma debug, `minSdk 26`, `targetSdk 36`, arm64-v8a.
- Playwright abre Chromium nativo, completa el onboarding, crea un evento, cambia a semana y oculta el calendario.

## 9. Evidencia

| Archivo | Contenido |
|---|---|
| `evidencia/calendario-mes.png` | Vista mensual con eventos (Linux) |
| `evidencia/flatpak-mes.png` | Vista mensual dentro del Flatpak |
| `evidencia/rendimiento-10k.txt` | Medición de 3,10 ms |
| `evidencia/cobertura-rust.txt` | Cobertura Rust |
| `evidencia/cobertura-web.txt` | Cobertura web |
| `evidencia/e2e-verificacion.txt` | Salida de Playwright |
| `evidencia/rpm-verificacion.txt` | RPM, metadatos y SHA-256 |
| `evidencia/apk-verificacion.txt` | Firma, SDK, ABI y SHA-256 |

## 10. Revisión técnica independiente

Sin P0. El revisor encontró dos P1 y seis P2; todos los P1 y los P2 relevantes se resolvieron:

| ID | Hallazgo | Resolución |
|---|---|---|
| P1-1 | Desfase de zona al crear/mover/redimensionar | Capa única con `Temporal` en la zona del calendario, `timeZone` en FullCalendar y formato según la zona del evento al arrastrar. Pruebas con México, Madrid y navegador UTC. |
| P1-2 | Descripciones multilínea rechazadas | Se permiten `\n` y `\t` en descripción, se normaliza CRLF y se usa un error específico. Pruebas de servicio y editor. |
| P2-1 | Todo el día fuera del rango local | `list_events` recibe la zona de visualización y consulta los eventos de todo el día por fechas locales, separados de los instantes. Pruebas en México y límites. |
| P2-2 | DST sin pruebas | Casos de hueco de primavera (error) y hora ambigua de otoño (primera ocurrencia), documentados. |
| P2-3 | Sin Playwright ni FullCalendar real | Playwright con Chromium nativo, FullCalendar real, IPC simulado y flujo completo. |
| P2-4 | Fin exclusivo confuso | El editor muestra «El día de fin no se incluye» para todo el día. |
| P2-5 | Sin carga diferida | `CalendarView` se carga con `React.lazy`/`Suspense` en un chunk aparte. |
| P2-6 | Comparación ISO frágil | Se documenta como deuda de F5: la importación ICS debe canonicalizar a UTC con formato fijo; hoy el servicio siempre escribe el mismo formato. |
| P3 | URL sensible a mayúsculas, atajo N en otra fecha, sin reintento de eventos, pruebas de migración incompletas | Corregidos; quedan foco atrapado, reversión visual de drag y estilo de estados para F9. |

## 11. Bugs conocidos y limitaciones

1. **Zona por evento:** la vista muestra todos los eventos en la zona de ajustes; el editor conserva la zona de cada evento. La visualización por zona propia y la recurrencia se completan en F3.
2. **DST:** hora inexistente = error; hora ambigua = primera ocurrencia. La política está probada y se refinará con recurrencia en F3.
3. **Sin recurrencia:** llega en F3.
4. **Editor modal, no inspector:** el panel lateral de detalle puede añadirse en F9; el flujo funcional está cubierto.
5. **Layout móvil:** la barra lateral fija se revisará en F5/F9.
6. **APK sin instalar:** se valida en F5 con el teléfono físico.
7. **Drag fallido:** el evento puede quedar movido visualmente hasta el siguiente refetch; se corregirá con reversión explícita en F9.
8. **Foco del diálogo:** Escape y autoFocus funcionan, pero no hay focus trap completo; F9.
9. **E2E con IPC simulado:** Playwright prueba FullCalendar y la UI; la integración Rust se prueba por separado con el runtime mock de Tauri.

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
- [x] Pruebas Rust, web y E2E en verde
- [x] Build Linux, Flatpak y APK actualizados
- [x] Revisión independiente resuelta
- [ ] Aprobación explícita del usuario

## 13. Propuesta para F3

F3 · Recurrencia y zonas horarias: RRULE, EXDATE, excepciones por instancia, edición «esta instancia / todas», editor de recurrencia, expansión por rango con límites, DST de México/EE. UU./Europa y suite de oro. Es la fase más delicada del proyecto.
