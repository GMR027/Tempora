# F4 · Tareas y búsqueda — Reporte

**Fecha:** 2026-12-12
**Rama:** `fase/4-tareas-busqueda`
**Estado:** En revisión; veredicto independiente aprobable, pendiente de aprobación del usuario
**Alcance:** CRUD de tareas con estado, prioridad y vencimiento; vista y superposición en el calendario; búsqueda FTS5 sin acentos con filtros y resultados agrupados.

## 1. Resumen

F4 añade dos bloques que comparten el mismo núcleo local-first. Las tareas viven en SQLite con vencimiento opcional, prioridad de 0 a 3 y estados `pending`, `completed` y `cancelled`; se pueden crear, editar, completar, reabrir y borrar desde el panel lateral; las pendientes también abren su editor desde el calendario. Las tareas pendientes con vencimiento se dibujan como franjas de todo el día en las vistas de mes, semana, día y agenda.

La búsqueda usa FTS5 con `unicode61 remove_diacritics 2`: «reunion» encuentra «Reunión» y «cafe» encuentra «Café». El índice se mantiene con disparadores sobre `events` y `tasks`, por lo que las altas, ediciones y bajas lógicas no dejan resultados obsoletos. Los resultados se agrupan en eventos y tareas y admiten filtros de calendario y de rango de fechas.

## 2. Entregables

| Área | Entregable | Estado |
|---|---|---|
| Migración | `0005_tasks_search.sql`: `tasks`, `search_index` FTS5, disparadores y backfill | Hecho |
| Servicio | CRUD de tareas, transiciones de estado, validaciones y búsqueda | Hecho |
| IPC | `list_tasks`, `create_task`, `update_task`, `set_task_status`, `delete_task`, `search` | Hecho |
| UI tareas | Panel lateral, editor modal, completar/reabrir y borrar con confirmación | Hecho |
| Superposición | Tareas pendientes con vencimiento como eventos de todo el día | Hecho |
| UI búsqueda | Buscador con debounce, filtros y resultados agrupados | Hecho |
| Pruebas | 99 Rust, 57 web y 6 E2E Playwright | Hecho |
| Rendimiento | Búsqueda con 10 000 entidades en 1,61 ms (release) | Hecho |
| Builds | Linux, Flatpak y APK actualizados | Hecho |

## 3. Modelo y reglas

- `tasks` guarda `calendar_id`, título, descripción, estado, prioridad, `due_local` opcional, `completed_at`, campos de sincronización y baja lógica.
- Estados: `pending`, `completed`, `cancelled`. Al completar se registra `completed_at`; al reabrir o cancelar se limpia.
- Prioridad: 0 sin prioridad, 1 baja, 2 media, 3 alta.
- Vencimiento: fecha local `YYYY-MM-DD` entre 1900 y 2200; sin hora.
- Un calendario con tareas activas no se puede eliminar, igual que con eventos.
- `search_index` es una tabla FTS5 normal con `kind`, `entity_id`, `calendar_id`, título y cuerpo; el tokenizador elimina diacríticos.
- Los disparadores de `events` y `tasks` mantienen el índice en alta, edición y baja lógica. La migración rellena el índice con los eventos existentes.
- La consulta del usuario se convierte en tokens alfanuméricos con búsqueda por prefijo; la sintaxis de FTS5 nunca se ejecuta.
- Sin texto, se puede buscar solo con filtros de calendario o fechas. El rango de fechas exige «desde» y «hasta».
- En eventos con rango se devuelve la primera ocurrencia que cae dentro; en series sin rango se devuelve el maestro.
- Límite de 50 resultados por grupo y 10 000 candidatos FTS por tipo. La consulta FTS se une a `events`/`tasks` y aplica usuario, calendario y fechas antes del límite en eventos no recurrentes y tareas; en series recurrentes con fechas, la comprobación se hace al expandir porque depende del RRULE.
- Decisiones de diseño en [`docs/adr/0008-busqueda-fts5.md`](../../adr/0008-busqueda-fts5.md).

## 4. Interfaz

- **Panel de tareas:** contador de pendientes, creación, edición, casilla para completar/reabrir, filtro «Mostrar terminadas», vencimiento atrasado en rojo y prioridad. Solo muestra tareas de calendarios visibles, igual que el lienzo.
- **Editor de tarea:** título, calendario, vencimiento, prioridad, estado y descripción; borrado con confirmación.
- **Calendario:** las tareas pendientes con vencimiento se superponen como franjas de todo el día con borde discontinuo; no se arrastran ni redimensionan.
- **Buscador:** campo en la cabecera, atajo `Ctrl+K`, debounce de 200 ms, filtros de calendario, desde y hasta, y resultados agrupados en Eventos y Tareas. Al pulsar un resultado se abre el editor correspondiente.
- **Invalidación:** los cambios de eventos invalidan eventos y búsqueda; los de tareas invalidan tareas y búsqueda. Los calendarios se invalidan por separado.

## 5. Pruebas

| Suite | Resultado |
|---|---|
| `cargo test` | 99/99 |
| `vitest run --coverage` | 57/57 |
| Playwright E2E | 6/6 |
| Cobertura Rust (total) | 96,37 % líneas |
| Cobertura Rust (servicio) | 96,83 % líneas |
| Cobertura Rust (comandos) | 94,94 % líneas |
| Cobertura Rust (DB) | 99,50 % líneas |
| Cobertura web | 88,07 % líneas, 81,48 % ramas |
| `tsc`, ESLint, Prettier, Clippy, fmt | Limpios |

Casos cubiertos:

- Migración v4→v5 con backfill del índice y borrado lógico que retira el documento.
- CRUD de tareas, orden por estado/vencimiento/prioridad y transiciones `pending → completed → pending → cancelled`.
- Validación de título, prioridad, estado, fecha y calendario; tarea ajena y calendario con tareas.
- Búsqueda sin acentos en título y cuerpo, mayúsculas, símbolos de FTS5 y resultados agrupados.
- Filtros por calendario y fechas; tareas sin vencimiento excluidas de un rango; rangos inválidos o incompletos.
- Consistencia del índice tras crear, editar y borrar eventos y tareas.
- Serie recurrente: maestro sin rango y ocurrencia concreta con filtro de fecha.
- Búsqueda con 10 000 entidades, con 10 000 series recurrentes bajo filtro de fechas y con 10 000 series terminadas fuera del rango.
- E2E de tareas, superposición, completar y búsqueda sin acentos.

## 6. Rendimiento

| Medición | Resultado |
|---|---|
| Búsqueda «indice 4999» con 10 000 entidades (release) | **1,61 ms** |
| Búsqueda amplia con 10 000 series recurrentes y filtro de fecha (release) | **96,26 ms** |
| Búsqueda con 10 000 series terminadas fuera del rango + 1 evento (release) | **102,30 ms** |
| Límite de la puerta | 200 ms |

La primera prueba inserta 5 000 eventos y 5 000 tareas, busca un término que coincide con una de cada grupo y mide solo la consulta. La segunda inserta 10 000 series diarias y busca un término común con un rango de dos días; es el caso más costoso porque obliga a expandir hasta 50 series.

## 7. Verificación manual

- Una base de F3 migra a esquema 5, crea `tasks` y `search_index` y conserva eventos y calendarios.
- Crear una tarea con vencimiento la muestra en el panel y en el calendario; completarla la retira de pendientes y de la superposición.
- Buscar «cafe» encuentra «Café de equipo»; tras renombrarlo a «Té de equipo», «cafe» no devuelve nada y «te» lo encuentra.
- El buscador abre el editor de evento o de tarea al pulsar un resultado.
- Captura nativa en Linux con la app real: panel de tareas, superposición en el mes y eventos de F3 conviviendo.

## 8. Evidencia

| Archivo | Contenido |
|---|---|
| `evidencia/nativo-linux.png` | App real en Linux: panel de tareas y superposición |
| `evidencia/tareas-e2e.png` | Panel y superposición de una tarea en FullCalendar |
| `evidencia/busqueda-e2e.png` | Resultados agrupados de búsqueda |
| `evidencia/rendimiento-busqueda-10k.txt` | Búsqueda con 10 000 entidades |
| `evidencia/rendimiento-busqueda-10k-series.txt` | Búsqueda amplia con 10 000 series recurrentes |
| `evidencia/rendimiento-busqueda-10k-fuera-rango.txt` | 10 000 series terminadas + 1 evento válido |
| `evidencia/cobertura-rust.txt` | Cobertura Rust |
| `evidencia/cobertura-web.txt` | Cobertura web |
| `evidencia/e2e-verificacion.txt` | Salida de Playwright (6/6) |
| `evidencia/verificacion-manual.txt` | Esquema, tareas sembradas e índice FTS en la captura nativa |
| `evidencia/rpm-verificacion.txt` | RPM, metadatos y SHA-256 |
| `evidencia/flatpak-verificacion.txt` | Flatpak, runtime y WebKitGTK |
| `evidencia/apk-verificacion.txt` | Firma, SDK, ABI y SHA-256 |

## 9. Revisión técnica independiente

Sin P0. El revisor encontró un P1 y dos P2; todos se corrigieron:

| ID | Hallazgo | Resolución |
|---|---|---|
| P1 | El límite de coincidencias FTS se aplicaba antes de los filtros; con >500 coincidencias en otro calendario o fecha se devolvía un falso vacío | La consulta FTS se une a `events`/`tasks` y aplica usuario, calendario y fechas antes del `LIMIT` (10 000). Tests con 600 coincidencias + 1 válida por calendario, por fecha y con usuario ajeno. |
| P2 | Una serie larga en un rango amplio devolvía `RecurrenceTooLarge` y abortaba toda la búsqueda | La serie que supera el límite se omite y el resto de resultados se devuelve; test de serie diaria 2000–2026 con otro evento. |
| P2 latente | Coincidencias de otros usuarios consumían el límite antes de descartarse | El join con `events`/`tasks` filtra `user_id` antes del límite; test con 600 eventos y tareas ajenos. |
| P3 | El resultado mostraba la hora en la zona del evento, no en la del usuario | `SearchBar` formatea `event.start` en la zona de visualización; todo el día conserva su fecha. |
| P3 | `fts_query` descartaba palabras después de la octava | Se usan todos los tokens alfanuméricos. |
| P3 | El panel mostraba tareas de calendarios ocultos | El panel recibe solo tareas de calendarios visibles. |
| P3 | Evidencia manual incompleta y capturas E2E sobrescritas | La verificación incluye las tres tareas y la consulta; Playwright escribe en `test-results/` y la evidencia final se copia de forma deliberada. |
| P3 | Etiqueta ambigua en la casilla de una tarea cancelada | Etiqueta específica «Tarea cancelada: …». |
| P3 | Afirmaciones imprecisas del reporte | Se corrigieron invalidación, reapertura desde el panel y semántica del límite. |
| P3 rendimiento | 10 000 series recurrentes con filtro de fechas superaban los 200 ms en la medición del revisor | Corte temprano al alcanzar 50 resultados, descarte seguro de series terminadas y corte de tareas después de ordenar: **96,26 ms** y **102,30 ms** release, con tests y evidencia propios. |
| P2 revisor | El corte temprano de tareas podía omitir una pendiente entre 50 completadas | Las tareas se recopilan y ordenan antes de truncar; test con 60 completadas + 1 pendiente. |
| P1 revisor | El descarte de series terminadas perdía una ocurrencia movida al rango | Las series con excepciones nunca se descartan por la cota del RRULE; test de ocurrencia movida de 2000 a 2026. |
| P2 revisor | La cota mensual/anual con COUNT era incorrecta para días 31 o 29 de febrero | Solo se descartan reglas diarias/semanales sin `BY*`; test mensual del 31 de enero con ocurrencia el 31 de marzo. |

La limitación de excepciones no indexadas por título propio sigue documentada; la navegación avanzada por teclado en resultados y el retorno de foco en modales se dejan para F9.

**Veredicto final:** F4 aprobable para el alcance declarado, sin P0/P1/P2 abiertos. El revisor midió 10 000 series mensuales terminadas fuera de rango en ~198 ms release: pasa la puerta de 200 ms pero sin margen; queda como P3 no bloqueante.

## 10. Bugs conocidos y limitaciones

1. **Búsqueda de excepciones:** el índice guarda el maestro del evento; una instancia con título propio solo se encuentra por el título del maestro. Sin filtro de fechas, el calendario del resultado es el del maestro; con rango se aplica el de la ocurrencia.
2. **Series terminadas:** sin filtro de fechas, una serie concluida sigue apareciendo como maestro; con rango de fechas se comprueba su expansión real.
3. **Rango de fechas completo:** la búsqueda por fechas exige «desde» y «hasta»; con un solo extremo no se aplica el filtro.
4. **Sin búsqueda avanzada:** no hay operadores, comodines manuales ni filtros por estado o prioridad en F4.
5. **Tareas sin hora:** el vencimiento es una fecha local; no hay recordatorio ni hora límite.
6. **Límite de resultados:** 50 por grupo y hasta 10 000 coincidencias FTS por tipo; suficiente para la UI, ampliable por API.
7. **Series enormes en rangos amplios:** si una serie supera el límite de 5 000 ocurrencias, se omite de los resultados de búsqueda sin abortar el resto.
8. **Navegación avanzada:** flechas dentro de resultados y retorno/trampa de foco en modales quedan para F9.
9. **Selección de eventos:** con texto y rango se procesan las coincidencias por relevancia FTS y se corta al llegar a 50; después se ordenan por fecha. No se recorren todos los maestros para elegir los 50 más antiguos.
10. **Series mensuales/anuales terminadas:** no se descartan por la cota segura y se expanden; 10 000 de ellas fuera de rango rondan los 200 ms en la medición del revisor (P3 no bloqueante).
11. **Captura nativa con datos de demostración:** usa una copia de la base local con tareas sembradas, no la base personal.

## 11. Checklist de aceptación

- [x] Migración de tareas e índice FTS5 con backfill
- [x] CRUD de tareas y transiciones de estado
- [x] Panel de tareas y superposición en el calendario
- [x] Búsqueda sin acentos con filtros y resultados agrupados
- [x] Índice consistente tras CRUD y borrado
- [x] Búsqueda con 10 000 entidades por debajo de 200 ms
- [x] Pruebas Rust, web y E2E en verde
- [x] Builds Linux, Flatpak y APK
- [ ] Revisión independiente resuelta
- [ ] Aprobación explícita del usuario

## 12. Propuesta para F5

F5 · Portabilidad de datos + checkpoint Android: import/export `.ics` con deduplicación por UID, backups automáticos y restauración, ajustes completos e i18n es/en, y prueba del núcleo completo en un teléfono Android físico. Puerta: ningún dato perdido; hito A aprobado.
