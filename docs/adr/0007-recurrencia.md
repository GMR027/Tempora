# ADR 0007 — Recurrencia y excepciones

- **Estado:** aceptado
- **Fecha:** 2026-12-11

## Contexto

Los eventos recurrentes deben seguir el estándar iCalendar (RFC 5545) y convivir con excepciones por instancia. La app es local-first y el frontend solo pinta ocurrencias ya resueltas.

## Decisión

- **RRULE en el evento maestro:** `events.rrule` guarda la regla sin el prefijo `RRULE:` (por ejemplo `FREQ=WEEKLY;BYDAY=MO,WE`).
- **EXDATE en tabla propia:** `event_exdates` guarda la clave local de la ocurrencia excluida.
- **Excepciones en `event_overrides`:** cada fila es una instantánea completa de una ocurrencia editada, identificada por `(event_id, occurrence_local)`.
- **Clave de ocurrencia:** hora local naive en la zona del evento (`YYYY-MM-DDTHH:MM:SS`) o fecha (`YYYY-MM-DD`) para todo el día. Es estable frente a cambios de UTC por DST.
- **Expansión en Rust:** se expande por rango visible con `rrule`, se aplican EXDATE y overrides, y se devuelven instancias con `occurrenceId`.
- **Límite:** máximo 5 000 ocurrencias por evento y consulta; si se supera antes del final del rango se devuelve un error explícito.
- **Edición:** «esta vez» crea/actualiza un override; «todas» actualiza el maestro. Los overrides/EXDATE se limpian solo si cambia la regla o el ancla temporal (inicio, fin, zona o todo el día); los cambios de texto, estado o calendario las conservan.
- **Borrado:** «esta vez» inserta un EXDATE; «todas» borra lógicamente el maestro.

## Política DST

- Al crear o editar un evento único, una hora inexistente (hueco de primavera) se rechaza.
- En una serie, el motor RRULE puede desplazar una ocurrencia cuya hora de inicio cae en el hueco al siguiente instante válido; el fin se recalcula con la duración real para no romper la consulta.
- Hora ambigua (otoño): se elige la primera ocurrencia.
- La expansión conserva la hora local; los instantes UTC pueden cambiar de offset.

## Consecuencias

- El frontend recibe ocurrencias ya resueltas y no implementa RRULE.
- La identidad de una instancia es local, lo que facilita EXDATE y edición por instancia.
- Editar «todas» descarta excepciones previas solo cuando cambia la regla o el ancla temporal; los cambios de texto/estado las conservan.
- La UI expone presets (diario/semanal/mensual/anual), no un editor RRULE completo; el backend valida reglas personalizadas.
- F4 (tareas/búsqueda) y F5 (ICS) reutilizan el mismo motor.
