# ADR 0001 — Stack de la aplicación

- **Estado:** aceptado
- **Fecha:** 2026-12-11

## Contexto

Tempora debe ser un calendario local-first para Linux y Android, con interfaz rica (vistas de calendario, arrastrar y soltar), persistencia fiable y notificaciones en segundo plano. El equipo es pequeño y el objetivo es un producto mantenible a largo plazo, no un prototipo.

## Decisión

- **Núcleo:** Rust (edición 2024) con Tauri 2.
- **Interfaz:** React 19 + TypeScript + Vite.
- **Persistencia:** SQLite vía `rusqlite` con SQLite embebido (`bundled`).
- **Estilos:** Tailwind CSS v4. Radix/shadcn se incorporarán en el pase de diseño (F9); hasta entonces solo estilos funcionales.
- **Estado:** TanStack Query (datos) y Zustand (interfaz).
- **IPC:** comandos Tauri tipados con `tauri-specta`.

## Consecuencias

- Un único lenguaje para el dominio en escritorio y Android; el mismo binario Rust se compila para ambas plataformas.
- Tauri produce binarios pequeños y usa WebKitGTK/WebView del sistema, con dependencia de su calidad y versiones.
- React permite reutilizar componentes entre escritorio y Android sin duplicar UI.
- La combinación exige toolchain de C/C++ y GTK en Linux, y NDK/JDK para Android.
- El acoplamiento a Tauri se aísla tras comandos; migrar la UI sería costoso pero el núcleo Rust es reutilizable.
