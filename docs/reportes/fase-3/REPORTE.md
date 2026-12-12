# F3 · Recurrencia y zonas horarias — Reporte

**Fecha:** 2026-12-11
**Rama:** `fase/3-recurrencia`
**Estado:** En revisión; revisión independiente resuelta (aprobable), pendiente de aprobación
**Alcance:** RRULE, EXDATE, excepciones por instancia, presets de recurrencia y DST.

## 1. Resumen

F3 añade la función más delicada del calendario: eventos que se repiten. El motor vive en Rust, expande las ocurrencias por rango visible en la zona IANA del evento, aplica EXDATE y excepciones por instancia, y entrega al frontend ocurrencias ya resueltas. La UI permite elegir diario/semanal/mensual/anual y decidir si una edición o borrado afecta a «esta vez» o a «todas».

La fase se apoya en una **suite de oro** de reglas, pruebas property-based, casos DST de Nueva York y un límite explícito de 5 000 ocurrencias por consulta.

## 2. Entregables

| Área | Entregable | Estado |
|---|---|---|
| Migración | `0004_recurrence.sql`: `rrule`, `event_exdates`, `event_overrides` | Hecho |
| Motor | Expansión RRULE/EXDATE/overrides con zona IANA y límite | Hecho |
| IPC | `update_event_occurrence`, `delete_event_occurrence` | Hecho |
| UI | Selector de recurrencia y alcance «esta vez / todas» | Hecho |
| Integración | Identidad única de instancia en FullCalendar | Hecho |
| Pruebas | 76 Rust, 32 web y 4 E2E Playwright | Hecho |
| Rendimiento | 5 años en 2,80 ms; 50 series en 9,80 ms; 10k eventos en 5,58 ms | Hecho |
| Builds | Linux, Flatpak y APK actualizados | Hecho |

## 3. Modelo y reglas

- `events.rrule` guarda la regla sin prefijo (`FREQ=WEEKLY;COUNT=4`).
- `event_exdates` guarda ocurrencias excluidas por clave local.
- `event_overrides` guarda una instantánea de una instancia editada, única por `(event_id, occurrence_local)`.
- La clave de ocurrencia es hora local naive en la zona del evento, o fecha para todo el día.
- Frecuencias soportadas: `DAILY`, `WEEKLY`, `MONTHLY`, `YEARLY`; se rechazan las de hora/minuto/segundo.
- Límite: 5 000 ocurrencias devueltas por evento y consulta; `COUNT` admite hasta 5 000. Si se superan, se devuelve un error explícito.
- Editar «todas» actualiza el maestro y limpia overrides/EXDATE solo si cambia la regla o el ancla temporal; editar «esta vez» crea un override.
- Borrar «esta vez» inserta un EXDATE; borrar «todas» elimina lógicamente el maestro.

### Política DST

- Hora inexistente (hueco de primavera): error de validación.
- Hora ambigua (otoño): primera ocurrencia.
- La expansión conserva la hora local aunque cambie el offset UTC.

## 4. Interfaz

- Campo **Recurrencia** con «No se repite», diario, semanal, mensual, anual y personalizada.
- Si el evento ya se repite, el editor muestra «Solo esta vez / Todas las ocurrencias».
- Al editar una instancia, el selector de recurrencia se deshabilita (la serie no cambia).
- FullCalendar usa un identificador compuesto para que cada instancia sea única.
- Arrastrar una instancia recurrente edita esa instancia; el resto de la serie no cambia.

## 5. Pruebas

| Suite | Resultado |
|---|---|
| `cargo test` | 76/76 |
| `vitest run --coverage` | 32/32 |
| Playwright E2E | 4/4 |
| Cobertura Rust (total) | 95,41 % líneas |
| Cobertura Rust (servicio) | 95,86 % líneas |
| Cobertura Rust (comandos) | 94,98 % líneas |
| Cobertura Rust (DB) | 99,42 % líneas |
| Cobertura web | 86,79 % líneas, 79,60 % ramas |
| `tsc`, ESLint, Prettier, Clippy, fmt | Limpios |

Casos de la suite de oro: diaria con intervalo, semanal cada dos semanas, segundo lunes del mes, último día del mes, segundo domingo de marzo, varios días por semana, UNTIL/COUNT, bisiesto, DST de primavera/otoño, EXDATE, override y edición «todas».

Property-based: 40 combinaciones de intervalo y COUNT para reglas diarias, verificando número, unicidad y orden.

## 6. Rendimiento

| Medición | Resultado |
|---|---|
| Expansión de 5 años de una regla diaria (release) | **2,80 ms** |
| 50 series diarias en un mes (release) | **9,80 ms** |
| Consulta de un mes con 10 000 eventos (release) | **5,58 ms** |
| Límite de la puerta | 50 ms |

## 7. Verificación manual

- Una base de F2 migra a esquema 4 y añade `rrule`, EXDATE y overrides sin perder eventos ni calendarios.
- Un evento semanal con `COUNT=4` se muestra cuatro veces en el mes.
- Un override cambia una sola instancia y conserva la clave original.
- Cobertura Playwright con serie diaria: cinco instancias visibles en FullCalendar.

La captura nativa de la app queda pendiente porque la sesión gráfica estaba bloqueada al generarla; la captura E2E y las pruebas cubren la vista. Se puede añadir al desbloquear la sesión.

Verificado además: mover la última ocurrencia con UNTIL, todo el día en medianoche DST, serie de todo el día filtrada por fecha local y calendario con override protegido.

## 8. Evidencia

| Archivo | Contenido |
|---|---|
| `evidencia/recurrencia-e2e.png` | Serie diaria en FullCalendar (Playwright) |
| `evidencia/suite-oro.txt` | Ejecución de la suite de oro |
| `evidencia/rendimiento-5-anos.txt` | Expansión de 5 años |
| `evidencia/rendimiento-50-series.txt` | 50 series en un mes |
| `evidencia/rendimiento-10k.txt` | Consulta de 10 000 eventos |
| `evidencia/cobertura-rust.txt` | Cobertura Rust |
| `evidencia/cobertura-web.txt` | Cobertura web |
| `evidencia/e2e-verificacion.txt` | Salida de Playwright (4/4) |
| `evidencia/rpm-verificacion.txt` | RPM, metadatos y SHA-256 |
| `evidencia/apk-verificacion.txt` | Firma, SDK, ABI y SHA-256 |

## 9. Revisión técnica independiente

Sin P0. El revisor encontró 2 P1, 4 P2 y 7 P3; los P1/P2 y los P3 relevantes se corrigieron:

| ID | Hallazgo | Resolución |
|---|---|---|
| P1-1 | Fin de ocurrencia en hueco DST rompía la consulta | El motor puede desplazar el inicio al siguiente instante válido; si no hay inicio válido se omite. Si el fin cae en el hueco se conserva la duración real y se deriva el valor local del UTC. Prueba NY 01:30–02:30 con `end_local` coherente. |
| P1-2 | «Todas» por defecto reescribía la serie con la instancia | Alcance por defecto «esta vez»; al elegir «todas» el editor usa el inicio/fin/calendario/zona del maestro (`series*`). Editar solo textos conserva excepciones; mover la serie las limpia. Pruebas UI y de servicio. |
| P2-1 | Borrar calendario con override ocultaba la instancia | `delete_calendar` cuenta también overrides activos. Test. |
| P2-2 | Mover una ocurrencia con UNTIL fallaba | La excepción no valida el RRULE contra su nueva fecha; se conserva la regla del maestro. Test. |
| P2-3 | Todo el día en medianoche DST se rechazaba | El ancla RRULE solo se calcula si hay regla. Test Santiago. |
| P2-4 | Reglas infinitas generaban 5 000 ocurrencias por consulta | `.before(fin + padding)` y prueba de 50 series en 9,80 ms. |
| P3-1 | Todo el día recurrente se filtraba por UTC | Se comparan fechas locales del rango. Test México. |
| P3-2 | Bordes RRULE (COUNT/INTERVAL/BYMONTHDAY) | Validación explícita y tests. |
| P3-3 | DST de otoño no probado en series | Test de serie que cruza noviembre en NY y ADR actualizado. |
| P3-4 | Evidencia E2E incompleta | 4/4 E2E, edición de instancia y de toda la serie, mock con maestro+series*; migración v3→v4 con evento. |
| P3-5 | Borrado maestro dejaba excepciones | Se soft-deletean overrides y se limpian EXDATE en la misma transacción. |
| P3-6 | Opción «Personalizada» sin editor | Se eliminó de la creación; la opción residual no se ofrece para reglas nuevas. |
| P3-7 | Claves de ocurrencia no validadas | `occurrence_exists` valida la clave contra la regla antes de editar/borrar; test de clave inválida. |
| P3-8 | Limpieza de excepciones al borrar sin test | Test de serie con EXDATE y override, borrado del maestro y verificación de limpieza. |

## 10. Bugs conocidos y limitaciones

1. **Presets, no editor RRULE completo:** la UI ofrece las frecuencias comunes; reglas personalizadas se aceptan por API y se validan en Rust.
2. **Editar «todas» limpia excepciones solo si cambia la regla o el ancla:** los cambios de texto/estado las conservan; documentado en ADR 0007.
3. **Sin «esta y siguientes»:** solo «esta vez» y «todas» en F3.
4. **Sin RDATE ni editor de EXDATE:** los EXDATE se crean al borrar una instancia.
5. **Límite de 5 000 ocurrencias:** una regla infinita en un rango muy amplio devuelve un error explícito.
6. **Todo el día en zonas extremas:** la expansión usa claves de fecha local; los bordes UTC±14 se revisarán con la importación ICS en F5.
7. **Captura nativa pendiente** por bloqueo de la sesión gráfica.
8. **Reglas personalizadas:** solo se conservan en edición; la creación usa presets.
9. **Sin «esta y siguientes»:** queda para una fase posterior.

## 11. Checklist de aceptación

- [x] Migración de recurrencia, EXDATE y overrides
- [x] Expansión RRULE por rango con zona IANA
- [x] Edición «esta vez / todas»
- [x] Borrado de una instancia y de la serie
- [x] Suite de oro y property tests
- [x] DST de primavera y otoño
- [x] Límite de expansión documentado
- [x] Pruebas Rust, web y E2E en verde
- [x] Builds Linux, Flatpak y APK
- [x] Revisión independiente resuelta (sin P0/P1/P2 abiertos)
- [ ] Aprobación explícita del usuario

## 12. Propuesta para F4

F4 · Tareas y búsqueda: CRUD de tareas con estado/prioridad/vencimiento, vista de tareas, FTS5 con búsqueda sin acentos, filtros y resultados agrupados. Puerta: búsqueda < 200 ms con 10 000 entidades y sin resultados obsoletos.
