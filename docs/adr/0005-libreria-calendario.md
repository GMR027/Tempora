# ADR 0005 — Librería de vistas de calendario

- **Estado:** aceptada (validación Android pendiente en F5)
- **Fecha:** 2026-12-11

## Contexto

Las vistas mes/semana/día necesitan renderizado eficiente, gestos de arrastrar/redimensionar y buen comportamiento en WebKitGTK (Linux) y WebView (Android). El dominio y la expansión de recurrencia viven en Rust; la librería solo pinta instancias resueltas.

## Decisión

Se adopta **FullCalendar 7 (MIT)**, encapsulado tras el adaptador `CalendarView`:

- `@fullcalendar/react` incluye las vistas y plugins en subrutas: `@fullcalendar/react/daygrid`, `/timegrid`, `/list`, `/interaction`.
- Los paquetes sueltos de FullCalendar 6 (`@fullcalendar/daygrid`, etc.) no se usan con la versión 7.
- Tema clásico (`@fullcalendar/react/themes/classic`) con sus CSS; en F9 se sustituye por tokens propios.
- Los eventos se pasan ya expandidos desde Rust; la librería no calcula recurrencia.

## Evidencia

- Vista mensual con eventos de todo el día y con hora renderizada correctamente en WebKitGTK 4.1 sobre Linux (captura en `docs/reportes/fase-0/evidencia/linux-spike-calendario.png`).
- Licencia MIT verificada en el paquete.
- En F0 no hay teléfono Android: la validación en WebView se hará en F5, antes del Hito A.

## Consecuencias

- El bundle web supera los 500 kB (aviso de Vite); se acepta en F0 y se mitigará con carga diferida de vistas en F2.
- Cualquier cambio de librería queda limitado al adaptador `CalendarView`.
- La API de FullCalendar 7 es incompatible con la 6; no se mezclan versiones.
