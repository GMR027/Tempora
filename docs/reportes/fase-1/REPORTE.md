# F1 · Calendarios y armazón — Reporte

**Fecha:** 2026-12-11
**Rama:** `fase/1-calendarios`
**Estado:** En revisión; revisión independiente resuelta, pendiente de aprobación del usuario
**Alcance:** primera funcionalidad visible; sin eventos todavía.

## 1. Resumen

F1 convierte el esqueleto de F0 en una app usable para organizar calendarios. Al abrir por primera vez, Tempora pide zona horaria y primer día de la semana, crea un perfil local y un calendario «Personal». Después se pueden crear más calendarios con color, renombrarlos, recolorearlos, ocultarlos y eliminarlos; todo persiste en SQLite y sobrevive a reinicios.

El esquema sube a la versión 2 (usuarios, cuentas, calendarios y ajustes) y los comandos IPC quedan tipados y probados.

## 2. Entregables

| Área | Entregable | Estado |
|---|---|---|
| Migración | `0002_calendars.sql`: users, accounts, calendars, settings, FK e índices | Hecho |
| Dominio | Servicio con onboarding, perfil local, CRUD, visibilidad, ajustes y validaciones | Hecho |
| IPC | 8 comandos tipados y bindings regenerados | Hecho |
| UI | Onboarding, barra lateral, crear/editar/eliminar, visibilidad, estados vacíos y errores | Hecho |
| Persistencia | SQLite con borrado lógico y reapertura verificada | Hecho |
| Pruebas | 18 pruebas Rust y 8 web en verde | Hecho |
| Linux | Binario + RPM actualizados | Hecho |
| Flatpak | Runtime GNOME 50 con F1 | Hecho |
| Android | APK debug arm64 verificado | Hecho |

## 3. Modelo y reglas

- `users`: perfil local único, con campos de sincronización (`revision`, `origin`, `deleted_at`).
- `accounts`: cuenta local asociada al perfil.
- `calendars`: nombre, color `#RRGGBB`, visibilidad, predeterminado, orden y campos de sync. Índice parcial por usuario y borrado lógico.
- `settings`: `timezone`, `week_start` y `onboarding_completed`.
- Validaciones: nombre 1–80 caracteres sin controles, color hexadecimal, zona IANA válida, primer día 0–6.
- Límite de 50 calendarios; no se puede eliminar el último; al borrar el predeterminado se reasigna el rol.
- Las operaciones multientidad usan transacciones; los updates individuales son atómicos. Todo el SQL es parametrizado.
- El índice único parcial `idx_calendars_one_default` garantiza como máximo un calendario predeterminado activo por usuario.
- Las consultas y mutaciones están acotadas al perfil local por `user_id`, aunque v1 solo tenga un perfil.

## 4. Comandos nuevos

`bootstrap`, `complete_onboarding`, `create_calendar`, `update_calendar`, `set_calendar_visible`, `delete_calendar`, `update_settings`, además de `app_info`.

Los errores llegan al frontend como `{ code, message }` y se muestran junto al formulario o en la barra lateral.

## 5. Interfaz

- Onboarding centrado con zona horaria prellenada desde el sistema y selector de primer día.
- Barra lateral con calendarios, casilla de visibilidad, color, rol predeterminado y acciones de editar/eliminar con confirmación.
- Formulario reutilizable para crear y editar, con Escape para cancelar y Enter para guardar.
- Lienzo vacío con resumen de ajustes y calendarios visibles; los eventos llegan en F2.
- Estilos mínimos funcionales; el diseño visual se define en F9 con Google Stitch.

## 6. Pruebas

| Suite | Resultado |
|---|---|
| `cargo test` | 33/33 |
| `vitest run --coverage` | 9/9 |
| Cobertura Rust (total) | 94,03 % de líneas |
| Cobertura Rust (servicio) | 96,73 % de líneas |
| Cobertura Rust (DB) | 99,21 % de líneas |
| Cobertura Rust (comandos) | 90,71 % de líneas |
| Cobertura web | 90 % sentencias, 81,8 % ramas |
| `tsc`, ESLint, Prettier, `cargo fmt`, Clippy | Limpios |

Los comandos se prueban por IPC real con el runtime de test de Tauri (`mock_builder` + `get_ipc_response`): registro, argumentos camelCase, serialización y mapeo de errores. La persistencia se prueba cerrando y reabriendo la base, además de la prueba de UI con Query.

## 7. Verificación manual

- Una base de F0 (esquema 1) migra automáticamente a esquema 2 al abrir la app.
- Sin perfil, aparece el onboarding con la zona del sistema (`America/Mazatlan`).
- Con perfil y datos, el armazón muestra tres calendarios, dos visibles y uno oculto, con su rol y colores.
- Reiniciar la app conserva calendarios y ajustes.
- Flatpak abre el onboarding de F1 dentro del sandbox.
- APK F1 verificado: arm64-v8a, `minSdk 26`, `targetSdk 36`, firma debug y sin backup.
- Teclado: el formulario recibe el foco al abrirse, Escape cancela y devuelve el foco a «Nuevo calendario», y la confirmación de borrado enfoca «Sí». Cubierto por pruebas RTL además de controles nativos con etiqueta.

## 8. Evidencia

| Archivo | Contenido |
|---|---|
| `evidencia/onboarding.png` | Onboarding en Linux nativo |
| `evidencia/calendarios.png` | Armazón con calendarios y visibilidad |
| `evidencia/flatpak-onboarding.png` | Onboarding dentro del Flatpak |
| `evidencia/cobertura-rust.txt` | Salida de `cargo llvm-cov` (33 pruebas) |
| `evidencia/cobertura-web.txt` | Cobertura de Vitest |
| `evidencia/apk-verificacion.txt` | Firma, SDK, ABI y SHA-256 del APK |

## 9. Revisión técnica independiente

Sin P0 ni P1. El revisor señaló 11 P2; todos se resolvieron o se documentaron:

| ID | Hallazgo | Resolución |
|---|---|---|
| P2-1 | Fase sin commit | Se commitea completa antes de la puerta |
| P2-2 | Sin integración IPC ni E2E | Pruebas de IPC con runtime mock de Tauri y persistencia cerrando/reabriendo la base; 9 pruebas web |
| P2-3 | Foco y teclado sin verificar | AutoFocus, Escape, foco en confirmación y retorno a «Nuevo calendario»; pruebas RTL |
| P2-4 | Invariante de un solo predeterminado | Índice único parcial, tombstone limpio, revisión del reemplazo y reparación al arrancar |
| P2-5 | Carrera visibilidad/edición | `update_calendar` ya no recibe `visible`; se separaron las mutaciones |
| P2-6 | Errores internos filtrados | Mensaje genérico en la UI; detalle solo en el log de Rust |
| P2-7 | Fallo de arranque con `expect` | La app arranca y muestra la pantalla de error de React si la base no abre |
| P2-8 | Base futura tocada antes de validar | `user_version` se comprueba antes de WAL; prueba de journal intacto |
| P2-9 | Consultas sin scope de usuario | Todas las operaciones se filtran por el perfil local; prueba con dos usuarios |
| P2-10 | Huecos de pruebas | v1→v2, FK, índices, límite, revisión, tombstone, cuentas, scoping, ajustes y errores |
| P2-11 | Contradicciones del dossier | Corregidas en este reporte, ESTADO, README, SPEC y ADRs |

Quedan como deuda consciente para F2/F5/F11: layout responsive para teléfono, pantalla de ajustes, repositorios formales, actualizaciones optimistas y campos de sync en `settings`.

## 10. Bugs conocidos y limitaciones

1. **Sin edición de ajustes en la UI:** el comando `update_settings` existe y está probado, pero la pantalla de ajustes completa llega en F5.
2. **APK arm64 únicamente**, igual que F0; se añadirá armv7 si el teléfono de F5 lo requiere.
3. **Sin teléfono físico:** no se ha instalado el APK; se validará en F5.
4. **Estilos mínimos** por decisión del proyecto; F9 con Google Stitch.
5. **Layout de escritorio:** la barra lateral fija de 320 px no está adaptada a pantallas de teléfono; se revisará en F5/F9.
6. **Ajustes de dispositivo:** `settings` no tiene campos de sincronización; en v1 son preferencias locales del dispositivo (documentado en ADR 0003).

## 11. Checklist de aceptación

- [x] Migración versionada con FK, índices y transacciones
- [x] Onboarding con zona horaria y primer día
- [x] Crear, editar, ocultar y eliminar calendarios
- [x] Persistencia tras reiniciar
- [x] Protección del último calendario
- [x] Pruebas Rust y web en verde
- [x] Cobertura de dominio/DB ≥ 80 %
- [x] Build Linux, Flatpak y APK actualizados
- [x] Operable con teclado en los flujos cubiertos (foco, Escape, confirmación)
- [x] Revisión independiente resuelta
- [ ] Aprobación explícita del usuario

## 12. Propuesta para F2

F2 · Eventos y vistas: migración de eventos, CRUD completo, editor e inspector, vistas mes/semana/día/agenda con FullCalendar 7 tras el adaptador, consultas por rango con índices, arrastrar para crear/mover/redimensionar, todo el día, zona por evento y atajos. Puerta: consulta de rango < 50 ms con 10 000 eventos, sin duplicados ni eventos fantasma.
