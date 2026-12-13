# Tempora

Calendario personal **local-first** para Linux y Android. Sin cuentas, sin nube y sin telemetría: tus datos viven en tu dispositivo.

> **Estado:** F6 · Recordatorios Linux aprobada (2026-12-12). Siguiente: F7 · Recordatorios Android (requiere teléfono físico). Consulta [`docs/ESTADO.md`](docs/ESTADO.md).

## Stack

- **Núcleo:** Rust + SQLite (`rusqlite`), dueño del dominio y de los datos.
- **Escritorio y móvil:** Tauri 2.
- **Interfaz:** React 19 + TypeScript + Vite + Tailwind.
- **IPC:** comandos tipados generados con `tauri-specta`.
- **Plataformas:** Linux (Flatpak) y Android 8+ (APK).

## Documentación

| Documento | Contenido |
|---|---|
| [`docs/FASES.md`](docs/FASES.md) | Plan de las 11 fases, hitos y puertas de salida |
| [`docs/ESTADO.md`](docs/ESTADO.md) | Tablero de avance: fase en curso, aprobadas y pendientes |
| [`docs/SPEC.md`](docs/SPEC.md) | Especificación funcional y técnica |
| [`docs/adr/`](docs/adr/) | Decisiones de arquitectura |
| [`docs/reportes/`](docs/reportes/) | Evidencia y resultados de cada fase |

## Desarrollo

Requisitos y comandos se documentan en [`docs/DESARROLLO.md`](docs/DESARROLLO.md) a medida que se estabilizan en F0.

## Licencia

MIT. Consulta [`LICENSE`](LICENSE).
