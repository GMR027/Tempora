# ADR 0003 — Esquema local-first preparado para sincronización

- **Estado:** aceptado
- **Fecha:** 2026-12-11

## Contexto

La v1 es local y sin cuentas, pero el producto prevé sincronización multi-dispositivo. Cambiar el esquema después de que existan datos reales es caro y arriesgado.

## Decisión

- Identificadores **UUIDv7** generados en el cliente: ordenables por tiempo y sin colisiones entre dispositivos.
- Campos de sincronización en toda entidad: `user_id`, `revision`, `updated_at`, `deleted_at`, `origin`.
- Borrado lógico (tombstones) en lugar de `DELETE` físico para entidades sincronizables.
- Fechas en UTC ISO-8601 para metadatos; la hora local y el `tzid` se guardan para el dominio.
- `users` y `accounts` se crean en F1 (primera migración de dominio), con un único perfil local en v1. En F0 solo existe `app_meta` para validar el runner.
- `settings` es configuración del dispositivo en v1: no lleva `user_id`, `revision` ni tombstone. Si F11 sincroniza ajustes, se añadirán esos campos en su propia migración.

## Consecuencias

- El esquema soporta resolución de conflictos por revisión y sincronización incremental por `updated_at`.
- Las consultas deben filtrar `deleted_at IS NULL`; se encapsula en los repositorios.
- Los backups deben incluir tombstones para no resucitar entidades al restaurar.
- La sincronización futura no requiere migración estructural, solo lógica de merge y un servidor.
