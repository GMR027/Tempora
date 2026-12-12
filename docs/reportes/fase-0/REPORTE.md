# F0 · Fundaciones — Reporte

**Fecha:** 2026-12-11
**Rama:** `fase/0-fundaciones`
**Estado:** En revisión; construcción y verificaciones completas, pendiente de aprobación del usuario
**Alcance:** fundaciones del proyecto, sin funcionalidad de calendario todavía.

## 1. Resumen

F0 deja Tempora lista para empezar el dominio: repositorio con licencia MIT, especificación y ADRs, toolchain de Linux y Android, esqueleto Tauri 2 + React 19 + TypeScript + Tailwind, IPC tipado con `tauri-specta`, runner de migraciones SQLite versionado y transaccional, suite de calidad, build Linux instalable, Flatpak funcional y decisión de librería de calendario.

La revisión técnica independiente encontró y se corrigieron varios problemas de fundación: conexión SQLite descartada (FK apagadas), migraciones no versionadas, CSP desactivada, plugin `opener` innecesario, bindings sin verificación, permisos de la base de datos y manifiesto Android con permiso de red y backup en la nube.

## 2. Entregables

| Área | Entregable | Estado |
|---|---|---|
| Repositorio | `main` + rama `fase/0-fundaciones`, MIT, `.gitignore`, README | Hecho |
| Documentación | `docs/SPEC.md`, ADRs 0001–0006, `docs/DESARROLLO.md` | Hecho |
| Escritorio | Tauri 2 + React 19 + Vite + Tailwind 4 | Hecho |
| IPC | `app_info` tipado y bindings generados/verificados | Hecho |
| Datos | SQLite con WAL, FK, `busy_timeout`, migraciones versionadas y permisos 0700/0600 | Hecho |
| Calidad | `tsc`, ESLint, Prettier, `cargo fmt`, Clippy, Vitest, `cargo test` | Hecho |
| Linux | Binario release + RPM `Tempora-0.1.0-1.aarch64.rpm` | Hecho |
| Flatpak | Runtime GNOME 50 con WebKitGTK 4.1, app abierta en sandbox | Hecho |
| Android | Proyecto Gradle + APK debug verificado | Hecho |
| Spike vistas | FullCalendar 7 renderizando mes con eventos | Hecho |

## 3. Decisiones registradas

| ADR | Decisión |
|---|---|
| 0001 | Tauri 2 + Rust + React 19/TS + SQLite + Tailwind |
| 0002 | Rust es dueño de los datos; IPC tipado con `tauri-specta` |
| 0003 | Esquema local-first preparado para sync (UUIDv7, revisión, tombstones) |
| 0004 | Puente Android por snapshots JSON y plugin Kotlin |
| 0005 | FullCalendar 7 (MIT) tras el adaptador `CalendarView` |
| 0006 | Flatpak primario con runtime GNOME 50; RPM como alternativa nativa |

## 4. Entorno verificado

| Componente | Versión |
|---|---|
| Sistema | Fedora Asahi Remix 42, aarch64, kernel 6.19.14 |
| Rust | 1.100.1 |
| Node / npm | 22.22.0 / 10.9.4 |
| Tauri CLI | 2.13.0 |
| JDK | 21.0.11 |
| Android SDK / build-tools / NDK | 36 / 36.0.0 / 28.2.13676358 |
| WebKitGTK del sistema | 2.52.3 |
| Flatpak / flatpak-builder | 1.16.6 / 1.4.8 |
| Runtime Flatpak | org.gnome.Platform//50 (WebKitGTK 4.1.0.19.4) |

## 5. Pruebas automáticas

| Suite | Comando | Resultado |
|---|---|---|
| Rust | `cargo test` | 6/6 en verde |
| Rust estático | `cargo fmt --check`, `clippy -D warnings` | Limpio |
| Web | `vitest run --coverage` | 4/4 en verde |
| TypeScript | `tsc --noEmit` | Limpio |
| Lint y formato | ESLint + Prettier | Limpio |
| Bindings | `cargo test bindings_sincronizados` | Sin diferencias |

Casos Rust: creación de metadatos, idempotencia, rechazo de base más nueva, rollback de migración fallida, pragmas/permisos de apertura y sincronización de bindings.

Casos web: datos del núcleo, error del núcleo, estado de carga y apertura/cierre del spike.

Cobertura web (`App.tsx`): 100 % de sentencias y líneas, 87,5 % de ramas.

## 6. Verificación manual

- La app nativa abre y muestra versión `0.1.0` y «Base de datos: Lista (esquema 1)» obtenidos por IPC.
- `PRAGMA user_version = 1`, `journal_mode = wal`, `foreign_keys = 1`, `busy_timeout = 5000` en la conexión de la app.
- La base y su directorio quedan con permisos `0600`/`0700`.
- Flatpak abre dentro del sandbox con WebKitGTK 4.1 y la misma pantalla.
- FullCalendar 7 pinta diciembre de 2026 con eventos de todo el día y con hora en WebKitGTK.
- APK debug: `io.github.gmr027.tempora`, versión 0.1.0 (`versionCode 1000`), `minSdk 26`, `targetSdk 36`, ABI `arm64-v8a`, firma debug válida y `allowBackup=false`.
- El APK debug incluye `INTERNET` solo por el manifiesto de desarrollo; el manifiesto principal no lo declara.

## 7. Evidencia

| Archivo | Contenido |
|---|---|
| `evidencia/linux-principal.png` | App nativa tras IPC y migración |
| `evidencia/linux-spike-calendario.png` | Vista mensual de FullCalendar 7 |
| `evidencia/flatpak.png` | App dentro del Flatpak GNOME 50 |
| `evidencia/apk-verificacion.txt` | Firma, SDK, manifiesto y SHA-256 del APK |
| APK | `src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk` (151 MB, debug sin strip) |

## 8. Cobertura y rendimiento

- Cobertura web: 100 % sentencias/líneas, 87,5 % ramas (umbral 75 % configurado).
- Rendimiento de dominio: no se mide en F0; la línea base llega con F2 (consulta de rango y 10 000 eventos).

## 9. Revisión técnica independiente

Revisión separada sobre el diff completo. Hallazgos y resolución:

| ID | Hallazgo | Resolución |
|---|---|---|
| P0 | Ninguno | — |
| P1-1 | Sin APK y `compileSdk 37` no instalado | `compileSdk/targetSdk` fijados a 36; APK arm64 compilado y verificado |
| P2-1 | Conexión SQLite descartada; FK apagadas | Conexión persistente en `AppState` + test de pragmas |
| P2-2 | Migraciones sin versión ni transacción | Runner con lista versionada, transacción y rechazo de base futura |
| P2-3 | CSP desactivada | CSP restrictiva + `devCsp` para Vite |
| P2-4 | Plugin `opener` sin uso y permiso amplio | Eliminado de Rust, frontend y capabilities |
| P2-5 | Bindings podían desincronizarse | Test de comparación y regeneración en `beforeBuildCommand` |
| P2-6 | Android con INTERNET y backup en nube | INTERNET solo en debug; `allowBackup=false` |
| P2-7 | Base legible por otros usuarios | Directorio `0700`, archivo `0600` + test |
| P2-8 | Flatpak sobre runtime EOL | Migrado a GNOME 50 y ADR cerrado |
| P3 | Ruta de BD expuesta, `lang=en`, deps sin uso, `minSdk 24`, cobertura no aplicada | Corregidos salvo los aplazados conscientemente (ver limitaciones) |

## 10. Bugs conocidos y limitaciones

1. **Sin teléfono Android:** el APK se verifica por firma y manifiesto; la instalación real se hará en F5, según lo acordado. No hay emulador viable en Asahi.
2. **ABI del APK:** F0 genera solo `arm64-v8a`. Si el teléfono de F5 fuera de 32 bits, se añadirá `armeabi-v7a` antes de ese checkpoint.
3. **APK de 151 MB:** es una build debug con símbolos sin strip; la release firmada de F10 será mucho menor.
4. **Avisos GTK del tema Infinity:** ruido del tema del escritorio, sin impacto funcional.
5. **Bundle web > 500 kB:** FullCalendar completo; se mitigará con carga diferida en F2.
6. **Flatpak de F0 empaqueta binario precompilado:** en F10 el manifiesto compilará desde fuente y añadirá AppStream.
7. **Workaround de Asahi:** el NDK se parchea localmente con envoltorios nativos (documentado y reversible).
8. **CSP:** se verificó en la app release; si F2 introduce contenido remoto habrá que ampliarla con criterio.
9. **Deuda menor consciente:** la versión vive en tres archivos y el error de arranque de la BD usa `expect`; se unificarán con `package_info` y una pantalla de error en F1.
10. **Rendimiento:** aún no hay medición; se establece la línea base en F2.

## 11. Checklist de aceptación

- [x] Repositorio, licencia MIT, documentación y ADRs
- [x] Toolchain Linux y Android verificado
- [x] Scaffold Tauri + React + TypeScript + Tailwind
- [x] IPC tipado y bindings verificados
- [x] SQLite con migraciones versionadas, WAL, FK y permisos
- [x] Pruebas y checks estáticos en verde
- [x] Build Linux + RPM
- [x] Flatpak con WebKitGTK 4.1 (runtime soportado)
- [x] FullCalendar 7 validado en Linux
- [x] APK debug compilado y verificado (firma, manifiesto, ABI)
- [ ] Aprobación explícita del usuario

## 12. Propuesta para F1

F1 · Calendarios y armazón: migración de `users`, `accounts`, `calendars` y `settings`; repositorios y comandos tipados; shell con sidebar, toolbar y estados vacíos; CRUD de calendarios con color y visibilidad; onboarding mínimo (zona horaria y primer día de semana). Puerta: persistencia tras reinicio, cero pérdida de datos, cobertura de dominio/DB ≥ 80 % y operación solo con teclado.
