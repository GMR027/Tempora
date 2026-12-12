# ADR 0002 — Rust es dueño de los datos; IPC tipado

- **Estado:** aceptado
- **Fecha:** 2026-12-11

## Contexto

La lógica de calendario (recurrencia, zonas horarias, ICS, alarmas) es sensible a errores y debe ser idéntica en Linux y Android. Exponer SQLite al frontend duplicaría reglas y abriría la puerta a corrupción o consultas inconsistentes.

## Decisión

1. Todo acceso a SQLite ocurre en Rust, a través de la capa de servicio (`service.rs`) y comandos Tauri delgados. La extracción de repositorios formales puede hacerse cuando el dominio crezca (F2+).
2. El frontend solo invoca comandos y recibe tipos serializables.
3. Los comandos y tipos se generan con `tauri-specta` hacia `src/bindings.ts`; el archivo generado se versiona.
4. React no construye SQL ni rutas de archivo; los identificadores son opacos (UUIDv7).

## Consecuencias

- Un único lugar donde validar invariantes (fechas, recurrencia, permisos de datos).
- Pruebas de dominio e integración en Rust, sin depender de la UI.
- Cambiar un comando obliga a regenerar bindings; el test `bindings_sincronizados` falla si el frontend y Rust no coinciden, y `beforeBuildCommand` los regenera.
- Las operaciones masivas (expansión de recurrencia, importación) se hacen en Rust y llegan ya resueltas a la UI.
