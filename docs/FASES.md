# Tempora — Plan de fases

**Versión:** 1.0 (aprobado 2026-12-11)
**Estado vivo:** `docs/ESTADO.md`
**Reglas de sesión:** `AGENTS.md`

Cada fase termina en algo instalable y demostrable, con pruebas y una puerta de aprobación. No se inicia la siguiente fase sin el visto bueno del usuario.

## 1. Decisiones congeladas

| Tema | Decisión |
|---|---|
| Producto | **Tempora**, calendario personal local-first |
| Plataformas | Linux (Flatpak) + Android 8+ (APK firmado) |
| Stack | Tauri 2 · Rust · React 19 + TypeScript · SQLite |
| Nube | Local en v1; esquema `users`/`accounts` listo para sync futura |
| Perfiles | Un perfil local, sin login |
| Linux | Autostart + modo oculto; notificaciones sin ventana |
| Recordatorios | Android nativo (AlarmManager); Linux con scheduler en Rust |
| UI | Funcionalidad primero; pase de diseño en F9 |
| Distribución | Flatpak + APK directo |
| Idioma | Español por defecto, i18n preparado para inglés |
| Licencia | MIT |

## 2. Cómo se trabaja

1. **Una fase por vez.** Solo se construye el alcance de la fase actual.
2. Cada fase termina en algo **instalable y demostrable**, aunque incompleto.
3. **Rama y tag por fase:** `fase/N-nombre` → revisión → merge a `main` → tag `fase-N-aprobada`.
4. **Cero P0/P1 abiertos** al cerrar. P0 = pérdida de datos/crash; P1 = función principal rota.
5. **No se empieza la siguiente fase sin aprobación explícita.**
6. Cada fase incluye un guion de verificación de 5 minutos y datos de prueba.

### Pirámide de pruebas

| Nivel | Herramienta | Qué cubre |
|---|---|---|
| Unitarias Rust | `cargo test` | Dominio, fechas, recurrencia, ICS, alarmas |
| Integración Rust | `cargo test` + SQLite temporal | Repositorios, migraciones, comandos |
| Componentes React | Vitest + Testing Library | Formularios, vistas, estados |
| E2E web | Playwright | Flujos críticos de UI |
| E2E escritorio | `tauri-driver` + WebKitWebDriver | Humo sobre la app real |
| Android nativo | JUnit/Robolectric + Maestro | Alarmas, widget, flujos |
| Rendimiento | Criterion + dataset sintético | Consultas, expansión, arranque |
| Accesibilidad | axe-core + recorrido manual | Teclado, contraste, lectores |
| Regresión visual | Capturas comparables | Cambios no deseados de UI |

Calidad obligatoria por fase: `cargo fmt --check`, `clippy -D warnings`, `tsc --noEmit`, ESLint, suites verdes y checklist manual. Cobertura ≥90 % en módulos críticos (recurrencia, ICS, alarmas); resto ≥75 %.

### Informe de fase

1. Resumen y decisiones cambiadas.
2. Build instalable + guion de prueba.
3. Evidencia: capturas/GIF/video por plataforma.
4. Resultados de pruebas: suites, casos, duración, fallos.
5. Cobertura y rendimiento.
6. Revisión técnica independiente y resolución de hallazgos.
7. Bugs conocidos por severidad.
8. Checklist de aceptación.
9. Propuesta de la siguiente fase.
10. Decisión del usuario: aprobar / ajustar.

## 3. Hitos

| Hito | Fases | Estado del producto |
|---|---|---|
| A — Calendario local completo | F0–F5 | Linux y Android con eventos, recurrencia, tareas, búsqueda e ICS |
| B — Paridad Android | F6–F8 | Recordatorios en ambas plataformas + widget Android |
| C — Release | F9–F10 | Diseño final, Flatpak, APK firmado y QA |

## 4. Las fases

### F0 · Fundaciones — ≈3 días efectivos

**En simple:** preparamos el taller. Instalamos las herramientas, creamos la base del proyecto y comprobamos que una ventana vacía de Tempora abre en Linux y que la versión de prueba para el teléfono se compila correctamente (la instalación real se valida en F5, cuando haya teléfono). También validamos el formato de instalación de Linux.

**Se construye:** git + licencia MIT, `docs/SPEC.md` y ADRs; toolchain Rust/GTK/Android; scaffold Tauri 2 + React + TS + Tailwind; IPC tipado con `tauri-specta`; runner de migraciones SQLite; scripts de calidad; builds Linux/APK; spikes de Flatpak y FullCalendar.

**Verás:** ventana Tempora en Linux llamando a Rust por IPC, APK debug compilado y verificado, y Flatpak de prueba abriendo.

**Pruebas:** smoke Rust/React, typecheck, clippy; build release Linux + debug APK verificado con `apksigner`/`aapt`; Flatpak instalado y abierto.

**Puerta de salida:** ventana Linux funcionando por IPC; APK debug compilado y verificado (instalación real en F5, cuando haya teléfono); Flatpak demuestra WebKit 4.1; NDK y librería de calendario decididos y documentados.

**Riesgo/plan B:** si el runtime GNOME no trae WebKitGTK 4.1, AppImage/tarball como entrega Linux primaria.

### F1 · Calendarios y armazón — ≈4 días

**En simple:** la app empieza a tener forma. Podrás crear varios calendarios (Personal, Trabajo, etc.), cada uno con su color, ocultarlos cuando quieras y comprobar que todo se guarda al cerrar y abrir.

**Se construye:** migración inicial (`users`, `calendars`, `settings`), repos y comandos; shell (sidebar, toolbar, estados vacíos); CRUD de calendarios con color/visibilidad; onboarding mínimo (zona horaria, primer día).

**Verás:** crear varios calendarios, ocultarlos y verificar persistencia tras reiniciar.

**Pruebas:** repos con DB temporal, migración desde cero, integración de comandos, formularios RTL, E2E de persistencia.

**Puerta de salida:** cero pérdida de datos, cobertura dominio/DB ≥80 %, operable solo con teclado.

### F2 · Eventos y vistas — ≈8 días

**En simple:** ya podrás crear eventos con hora, de todo el día, con lugar y descripción; moverlos, estirarlos para cambiar su duración y verlos por mes, semana, día o en lista. Al terminar esta fase, Tempora ya será una app de calendario usable.

**Se construye:** migración de eventos, CRUD, editor/inspector, vistas mes/semana/día/agenda, consultas por rango con índices, arrastrar para crear/mover/redimensionar, todo el día, zona por evento, atajos.

**Verás:** calendario usable: crear, mover y editar eventos entre vistas.

**Pruebas:** límites de rango y todo el día, solapamientos, rendimiento con 10 000 eventos, componentes, Playwright, gestos manuales.

**Puerta de salida:** consulta de rango <50 ms con 10k, sin duplicados ni eventos fantasma.

### F3 · Recurrencia y zonas horarias — ≈8 días

**En simple:** eventos que se repiten cada semana, cada mes o todos los años. Podrás cambiar solo una ocasión (por ejemplo, mover la reunión de este martes) sin afectar a las demás, y los cambios de horario de verano no descolocarán tus citas. Es la fase más delicada, por eso lleva más pruebas.

**Se construye:** motor RRULE + EXDATE + excepciones; edición “esta instancia / todas”; editor de recurrencia; zonas IANA; expansión por rango visible con límites; fixturas de oro.

**Verás:** eventos semanales, mensuales y anuales correctos al cruzar cambios de horario, con instancias editadas.

**Pruebas:** tabla grande de casos, property-based tests, DST México/EE. UU./Europa, rendimiento de 5 años.

**Puerta de salida:** cero fallos en suite de oro; limitaciones documentadas.

### F4 · Tareas y búsqueda — ≈6 días

**En simple:** agregamos pendientes con fecha, prioridad y la opción de marcarlos como hechos, visibles junto al calendario. También un buscador que encuentra eventos y tareas aunque escribas sin acentos, con filtros por fecha o calendario.

**Se construye:** CRUD de tareas (estado, prioridad, vencimiento), vista de tareas y superposición en agenda/mes, FTS5, búsqueda con filtros y resultados agrupados, completar desde UI.

**Verás:** tareas conviviendo con eventos y búsqueda instantánea con acentos.

**Pruebas:** transiciones de estado, consistencia del índice tras CRUD/borrado, búsqueda con 10 000 entidades, E2E.

**Puerta de salida:** búsqueda <200 ms sin resultados obsoletos.

### F5 · Portabilidad de datos + checkpoint Android — ≈6 días

**En simple:** podrás traer calendarios de otros programas (el archivo estándar `.ics`), exportar los tuyos y tener copias de seguridad automáticas. Además probamos que todo lo construido hasta aquí ya funcione en Android. Es el primer gran punto de control: app completa, aunque todavía sin avisos.

**Se construye:** import/export `.ics` con dedupe por UID y reporte; backups automáticos y restauración; ajustes completos; i18n es/en; archivos vía portales Flatpak; prueba del núcleo completo en Android.

**Verás:** exportar, borrar todo, importar y recuperar; restaurar backup; APK con eventos, tareas y búsqueda.

**Pruebas:** round-trip con fixturas, ICS Google/Apple, archivos corruptos, backup/restore, portales Flatpak, smoke Android.

**Puerta de salida:** ningún dato perdido. **Hito A aprobado.**

**Dependencia:** teléfono Android físico conectado por USB antes de iniciar F5.

### F6 · Recordatorios Linux — ≈6 días

**En simple:** los recordatorios empiezan a funcionar en la computadora. Te avisan aunque tengas la ventana cerrada, con opción de posponerlos. Si lo activas, Tempora arranca oculta con el sistema para no perder ningún aviso.

**Se construye:** editor de recordatorios múltiples, `alarm_jobs`, scheduler Rust, notificaciones de escritorio, snooze, modo oculto, autostart, instancia única, recuperación tras suspensión.

**Verás:** notificación con la ventana cerrada; clic abre el evento; sobrevive a cerrar sesión.

**Pruebas:** reloj/notificador falsos, recurrencia con DST, suspensión/reanudación, Flatpak.

**Puerta de salida:** aviso en ≤30 s en segundo plano, sin duplicados.

### F7 · Recordatorios Android — ≈8 días

**En simple:** lo mismo, pero en el teléfono: recordatorios que suenan aunque hayas cerrado la app, e incluso después de reiniciar el teléfono, con botones para posponer o completar. Esta fase necesita tu teléfono conectado por cable.

**Se construye:** plugin Kotlin con canal de notificaciones, permisos, alarmas exactas con fallback, acciones snooze/completar, BootReceiver, deep link al evento, snapshot `alarms.json`.

**Verás:** recordatorio con la app cerrada y tras reiniciar el teléfono.

**Pruebas:** JUnit/Robolectric, snapshot desde Rust, manual con app eliminada de recientes, reinicio, permiso denegado, ahorro de batería agresivo; Maestro.

**Puerta de salida:** funciona en teléfono físico con app cerrada y tras reinicio.

**Dependencia:** teléfono Android físico conectado por USB antes de iniciar F7.

### F8 · Widget Android — ≈6 días

**En simple:** un recuadro en la pantalla de inicio del teléfono con los eventos de hoy y los próximos. Se actualiza solo cuando cambias algo en la app y aguanta reinicios y cambios de tema.

**Se construye:** widget nativo (Glance/RemoteViews) “hoy + 3 próximos”, tema claro/oscuro, tap para abrir, actualización inmediata al cambiar datos, periódica y tras arranque.

**Verás:** widget en pantalla de inicio actualizándose al crear un evento.

**Pruebas:** mapeo del snapshot, redimensionado, reinicio del launcher, latencia, consumo y ANR.

**Puerta de salida:** actualiza en ≤1 min y resiste reinicios. **Hito B aprobado.**

### F9 · Diseño visual y accesibilidad — ≈6 días

**En simple:** hasta aquí todo funciona pero se ve sencillo. Le damos un aspecto agradable y consistente: colores, tipografía, modo claro y oscuro, y accesibilidad para usarla solo con teclado o con lector de pantalla.

**Se construye:** tokens (color, tipografía, espaciado, densidad), claro/oscuro, estados vacíos, movimiento, responsive; auditoría de accesibilidad.

**Verás:** galería “antes/después” de los flujos principales.

**Pruebas:** axe/Playwright, contraste, recorrido solo con teclado, TalkBack/Orca básicos, regresión visual.

**Puerta de salida:** WCAG AA en flujos núcleo y aprobación de la dirección visual.

### F10 · Empaquetado y release — ≈6 días

**En simple:** empaquetamos la versión final para instalar en Linux y Android, la probamos desde cero en equipos limpios, corregimos los últimos fallos y preparamos la documentación.

**Se construye:** Flatpak final con permisos mínimos, APK release firmado, versionado, íconos, docs de usuario, licencias de terceros, performance pass y corrección de bugs del QA.

**Verás:** instalación limpia en Linux y Android, recorrido completo.

**Pruebas:** regresión total, matriz API 26+, rotación, modo oscuro, idioma, actualización de BD desde fase anterior, auditoría sin llamadas de red.

**Puerta de salida:** cero P0/P1 y artefactos entregados. **Hito C aprobado.**

### Post-v1

F11 · Nube — cuentas, CalDAV/API propia, sync, conflictos y cifrado.

## 5. Estimación

60–80 días efectivos en total. Recalibrar al terminar F1 con la velocidad real.

## 6. Entorno verificado (2026-12-11)

- **Listo:** Node 22.22, JDK 21, SDK Android 36, build-tools 36, NDK 28.2, `adb`, Flatpak 1.16.
- **Falta:** Rust, clang, cmake, ninja, headers GTK/WebKit/Libsoup, `javac`, `flatpak-builder`, AppIndicator.
- **Sin dispositivo Android conectado.**
- **Nota:** en Asahi ARM64 no hay emulador oficial de Android; F7/F8 requieren teléfono físico.

Preparación F0:

```bash
sudo dnf install clang cmake ninja-build gcc gcc-c++ \
  gtk3-devel webkit2gtk4.1-devel libsoup3-devel javascriptcoregtk4.1-devel \
  openssl-devel curl-devel librsvg2-devel libappindicator-gtk3-devel \
  java-21-openjdk-devel flatpak-builder
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
```

Exportar `ANDROID_HOME`, `NDK_HOME` y `PATH` del SDK. Validar NDK 28.2 en F0; si falla, instalar NDK 27.

## 7. Riesgos principales

1. WebKitGTK 4.1 en Flatpak aarch64 → validar en F0; plan B AppImage.
2. Alarmas exactas Android (permisos, OEMs) → jobs persistidos + BootReceiver + fallback inexacto; probar en físico.
3. Widget Android exige Kotlin nativo → snapshot JSON desacoplado.
4. GNOME sin bandeja → modo oculto + instancia única; documentar.
5. Recurrencia + DST → suite de oro y property tests.
6. Madurez de Tauri móvil → plugins propios para lo crítico.
