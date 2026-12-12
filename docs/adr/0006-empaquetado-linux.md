# ADR 0006 — Empaquetado Linux

- **Estado:** aceptada
- **Fecha:** 2026-12-11

## Contexto

La entrega principal en Linux será Flatpak, por aislamiento, actualizaciones y disponibilidad en Flathub. Tauri usa WebKitGTK 4.1, que debe existir dentro del runtime; si el runtime GNOME no lo incluye, el paquete no arrancará.

## Decisión

**Flatpak es la entrega Linux primaria.**

- Runtime: `org.gnome.Platform//50` con `org.gnome.Sdk//50` (soportado).
- WebKitGTK 4.1 está presente en el runtime, en `/usr/lib/aarch64-linux-gnu/`.
- El manifiesto vive en `flatpak/io.github.gmr027.tempora.yml`.
- El spike de F0 empaqueta el binario release ya compilado; en F10 el manifiesto compilará desde fuente dentro del SDK.
- `flatpak-builder` se ejecuta con `--disable-rofiles-fuse` en este equipo porque `rofiles-fuse` no tiene permisos de montaje; el resto del flujo es estándar.

## Evidencia

- La app abre dentro del sandbox y muestra la misma pantalla que la versión nativa (captura `docs/reportes/fase-0/evidencia/flatpak.png`).
- La base de datos se crea en `~/.var/app/io.github.gmr027.tempora/data/`.
- El runtime 47 se descartó por estar descontinuado (EOL el 15 de octubre de 2025); la primera prueba con 50 fue correcta.

## Consecuencias

- No hace falta AppImage como plan B; se mantiene el bundle RPM como instalación nativa alternativa.
- En F10 hay que migrar al runtime más reciente soportado y añadir permisos mínimos y portales para archivos.
- El manifiesto actual no compila desde fuente; es deuda consciente de F0 que se resuelve en F10.
