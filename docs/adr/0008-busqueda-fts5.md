# ADR 0008 — Búsqueda de texto completo con FTS5

- **Estado:** aceptado
- **Fecha:** 2026-12-12

## Contexto

La búsqueda debe encontrar eventos y tareas por título, descripción y ubicación, sin distinguir mayúsculas ni acentos, y devolver resultados agrupados con filtros de calendario y fechas. La app es local-first, el volumen de referencia es de 10 000 entidades y la puerta de salida exige menos de 200 ms sin resultados obsoletos.

## Decisión

- **FTS5 en SQLite:** `search_index` es una tabla FTS5 normal con `kind`, `entity_id`, `calendar_id`, título y cuerpo. Se usa el tokenizador `unicode61 remove_diacritics 2`.
- **Disparadores como fuente de consistencia:** `events` y `tasks` mantienen el índice con disparadores de alta, edición y borrado. El borrado lógico (`deleted_at`) retira el documento; el borrado físico también. La migración rellena el índice con los eventos existentes.
- **Sin external content:** el índice guarda su propio texto para que las bajas lógicas y los cambios de calendario sean explícitos y comprobables con pruebas.
- **Consulta saneada:** el texto del usuario se divide en tokens alfanuméricos y se convierte en prefijos entre comillas. La sintaxis de FTS5 nunca se interpreta como código de búsqueda.
- **Filtros en SQL antes del límite:** la consulta FTS se une con `events`/`tasks` y aplica usuario, calendario y fechas antes del `LIMIT` (en eventos no recurrentes y en el vencimiento de tareas). Los maestros recurrentes con filtro de fechas se incluyen y la fecha se comprueba al expandir, porque depende del RRULE. Así un filtro no se pierde por el orden de relevancia.
- **Corte temprano:** la búsqueda deja de procesar coincidencias al alcanzar 50 resultados, aunque el límite de candidatos FTS sea 10 000.
- **Series terminadas:** si una regla con `UNTIL` o `COUNT` diario/semanal sin `BY*` termina antes del rango, se descarta sin expandirla. Las reglas mensuales/anuales y las series con excepciones se expanden siempre, para no perder ocurrencias movidas o saltos de mes.
- **Series recurrentes:** con filtro de fechas se devuelve la primera ocurrencia que cae en el rango, expandida por el motor de F3; sin filtro se devuelve el maestro.
- **Límites:** hasta 10 000 coincidencias FTS por tipo y 50 resultados por grupo. Usuario, calendario y fechas se aplican en SQL antes del límite; si no, un filtro podría perder coincidencias válidas.

## Consecuencias

- La búsqueda es rápida y consistente tras CRUD y bajas lógicas sin reconstruir el índice manualmente.
- Los disparadores añaden una escritura FTS por cada alta o edición de evento/tarea; el coste es despreciable frente a la consulta.
- El título de una excepción (`event_overrides`) no se indexa por separado. Una instancia con título propio se encuentra por el texto del maestro; se revisará si F5/F6 lo requiere.
- La búsqueda por fechas exige ambos extremos y usa la zona de visualización para convertir el rango a UTC.
- El índice no incluye recordatorios ni otros dominios futuros; se ampliará con nuevas migraciones y disparadores.
