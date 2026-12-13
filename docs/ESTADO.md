# Tempora — Tablero de avance

> Fuente de verdad del avance. Se lee al inicio de cada sesión y se actualiza al cerrar cada fase.

**Última actualización:** 2026-12-12
**Fase en curso:** ninguna
**Última fase aprobada:** F6 · Recordatorios Linux (2026-12-12)
**Siguiente fase pendiente:** F7 · Recordatorios Android

## Tablero

| Fase | Nombre | Estado | Fecha | Reporte | Notas |
|---|---|---|---|---|---|
| F0 | Fundaciones | Aprobada | 2026-12-11 | [REPORTE.md](reportes/fase-0/REPORTE.md) | Tag `fase-0-aprobada`; instalación real del APK en F5 |
| F1 | Calendarios y armazón | Aprobada | 2026-12-11 | [REPORTE.md](reportes/fase-1/REPORTE.md) | Tag `fase-1-aprobada` |
| F2 | Eventos y vistas | Aprobada | 2026-12-11 | [REPORTE.md](reportes/fase-2/REPORTE.md) | Tag `fase-2-aprobada`; 49 Rust, 28 web, 1 E2E |
| F3 | Recurrencia y zonas horarias | Aprobada | 2026-12-12 | [REPORTE.md](reportes/fase-3/REPORTE.md) | Tag `fase-3-aprobada` |
| F4 | Tareas y búsqueda | Aprobada | 2026-12-12 | [REPORTE.md](reportes/fase-4/REPORTE.md) | Tag `fase-4-aprobada`; 99 Rust, 57 web, 6 E2E |
| F5 | Portabilidad de datos + checkpoint Android | Aprobada | 2026-12-12 | [REPORTE.md](reportes/fase-5/REPORTE.md) | Tag `fase-5-aprobada`; Hito A con ICS Android runtime en F10 |
| F6 | Recordatorios Linux | Aprobada | 2026-12-12 | [REPORTE.md](reportes/fase-6/REPORTE.md) | Tag `fase-6-aprobada`; notificaciones, snooze, autostart nativo y Flatpak |
| F7 | Recordatorios Android | Pendiente | — | — | Requiere teléfono físico |
| F8 | Widget Android | Pendiente | — | — | Requiere teléfono físico |
| F9 | Diseño visual y accesibilidad | Pendiente | — | — | — |
| F10 | Empaquetado y release | Pendiente | — | — | — |

## Significado de los estados

- **Pendiente:** no iniciada.
- **En curso:** se está construyendo; no se trabaja en otra fase a la vez.
- **En revisión:** construida; esperando aprobación del usuario.
- **Aprobada:** aprobada por el usuario y tag `fase-N-aprobada` creado.
- **Bloqueada:** no puede avanzar por una dependencia externa.

## Reglas para actualizar este archivo

1. Al iniciar una fase: cambia su estado a `En curso`, pon la fecha y actualiza «Fase en curso».
2. Al terminar la construcción y las pruebas: cambia a `En revisión` y enlaza el reporte en `docs/reportes/fase-N/`.
3. Cuando el usuario apruebe: cambia a `Aprobada`, escribe la fecha, crea el tag y actualiza «Última fase aprobada» y «Siguiente fase pendiente».
4. Si una fase se bloquea: usa `Bloqueada` y explica la dependencia en Notas.
5. No marques una fase como aprobada sin confirmación explícita del usuario.

## Bitácora

- **2026-12-11** — Plan de 11 fases aprobado y guardado. Proyecto sin iniciar; siguiente fase: F0 · Fundaciones.
- **2026-12-11** — F0 iniciada. Decisiones: identidad `GMR027 <GMR027@users.noreply.github.com>`, app id `io.github.gmr027.tempora`, rama por fase, teléfono antes de F5. El APK se verifica por firma/manifiesto en F0; instalación real en F5.
- **2026-12-11** — F0 construida y en revisión. Toolchain, scaffold, IPC tipado, SQLite con migraciones versionadas, RPM, Flatpak GNOME 50, spike FullCalendar 7 y APK arm64 verificado. Revisión independiente sin P0/P1 abiertos; hallazgos P2 corregidos.
- **2026-12-11** — F0 **aprobada** por el usuario. Rama fusionada en `main`, tag `fase-0-aprobada`. Siguiente fase pendiente: F1 · Calendarios y armazón.
- **2026-12-11** — F1 iniciada: migración de usuarios/calendarios/ajustes, CRUD de calendarios, armazón de la app y onboarding mínimo.
- **2026-12-11** — F1 construida y en revisión. Onboarding, CRUD y visibilidad de calendarios, persistencia, IPC probado con runtime mock de Tauri, 33 pruebas Rust y 9 web (cobertura 94,03 % Rust / 90 % web). Revisión independiente resuelta.
- **2026-12-11** — F1 **aprobada** por el usuario. Rama fusionada en `main`, tag `fase-1-aprobada`. Siguiente fase pendiente: F2 · Eventos y vistas.
- **2026-12-11** — F2 iniciada: migración de eventos, CRUD, vistas de calendario, editor, consultas por rango y rendimiento.
- **2026-12-11** — F2 construida y en revisión. Eventos con hora y todo el día, FullCalendar mes/semana/día/agenda, editor, arrastre, atajos, 42 pruebas Rust y 26 web; consulta de 10 000 eventos en 1,19 ms.
- **2026-12-11** — F2 corregida tras revisión: zona horaria de escritura con `Temporal`/FullCalendar, descripciones multilínea, contrato local de todo el día, pruebas DST, Playwright con FullCalendar real y carga diferida. 49 pruebas Rust, 28 web y 1 E2E; 3,10 ms con 10k.
- **2026-12-11** — F2 **aprobada** por el usuario. Rama fusionada en `main`, tag `fase-2-aprobada`. Siguiente fase pendiente: F3 · Recurrencia y zonas horarias.
- **2026-12-11** — F3 iniciada: RRULE, EXDATE, excepciones por instancia, editor de recurrencia, DST y suite de oro.
- **2026-12-11** — F3 construida y en revisión. Motor RRULE con zona IANA, EXDATE, overrides, «esta vez / todas», presets en la UI, suite de oro, property tests y DST. 64 pruebas Rust, 31 web y 2 E2E; 5 años en 7,70 ms.
- **2026-12-11** — F3 corregida tras revisión: DST en fin de ocurrencia, alcance «esta vez» por defecto con datos del maestro, UNTIL al mover instancia, todo el día en medianoche DST, `.before` en expansión, filtro local de todo el día, validación RRULE y evidencia 4/4. 76 Rust, 32 web, 4 E2E; 5 años 2,80 ms, 50 series 9,80 ms.
- **2026-12-12** — F3 **aprobada** por el usuario. Rama fusionada en `main`, tag `fase-3-aprobada`. Siguiente fase pendiente: F4 · Tareas y búsqueda.
- **2026-12-12** — F4 iniciada: tareas, FTS5, búsqueda con filtros y UI.
- **2026-12-12** — F4 construida y en revisión: tareas con estado/prioridad/vencimiento, superposición en FullCalendar, FTS5 con disparadores, búsqueda agrupada con filtros y 6 E2E. 99 Rust, 57 web; búsqueda 10k en 1,61 ms; 10k series en 96 ms; fuera de rango 102 ms.
- **2026-12-12** — F4 **aprobada** por el usuario. Rama fusionada en `main`, tag `fase-4-aprobada`. Siguiente fase pendiente: F5 · Portabilidad de datos + checkpoint Android (requiere teléfono físico).
- **2026-12-12** — F5 iniciada: ICS, backups, ajustes, i18n y checkpoint Android. Teléfono emparejado por depuración inalámbrica.
- **2026-12-12** — F5 construida y en revisión: ICS con UID, backups, ajustes, i18n, responsive y smoke Android. 123 Rust, 70 web, 7 E2E.
- **2026-12-12** — F5 **aprobada** por el usuario. Hito A aprobado con la salvedad de probar ICS runtime en Android durante F10. Rama fusionada en `main`, tag `fase-5-aprobada`. Siguiente fase pendiente: F6 · Recordatorios Linux.
- **2026-12-12** — F6 iniciada: recordatorios múltiples, alarm_jobs, scheduler, notificaciones, snooze, modo oculto, autostart e instancia única.
- **2026-12-12** — F6 construida y en revisión: recordatorios múltiples, `alarm_jobs`, scheduler 10 s, notificaciones con abrir/posponer, modo oculto, autostart, instancia única y Flatpak. 146 Rust, 74 web, 8 E2E. Revisión independiente: P1 de doble aviso corregido; segunda re-verificación detectó la variante al editar una ocurrencia, corregida conservando jobs en cambios de metadatos; tercera re-verificación detectó que una ocurrencia movida lejos no se podía volver a editar, corregida leyendo el override y conservando jobs disparados. P2 de snooze (también al mover), carga del editor, ocurrencias movidas/borradas, autostart Flatpak, alcance de serie, recuperación de avisos y limpieza de duplicados corregidos. Revisión independiente final: **APROBABLE**, sin P0/P1/P2. Pendiente aprobación del usuario.
- **2026-12-12** — F6 **aprobada** por el usuario. Revisión independiente APROBABLE. Rama fusionada en `main`, tag `fase-6-aprobada`. Siguiente fase pendiente: F7 · Recordatorios Android (requiere teléfono físico).
