# Tempora — Instrucciones para cualquier sesión

Proyecto: aplicación de calendario local-first para Linux y Android.
Stack: Tauri 2 + Rust + React 19/TypeScript + SQLite.

## REGLA OBLIGATORIA AL INICIAR UNA SESIÓN

Antes de responder cualquier otra cosa, antes de leer código y antes de tocar archivos:

1. Lee `docs/ESTADO.md` y `docs/FASES.md`.
2. Preséntate brevemente y pregunta al usuario:
   - «¿En qué fase te quedaste?»
   - «Según el tablero, la última fase aprobada es \<X\> y la siguiente pendiente es \<Y\>. ¿Retomamos \<Y\> o corregimos el estado?»
3. Espera la confirmación del usuario. No inicies ni reanudes trabajo hasta entonces.
4. Si lo que dice el usuario no coincide con `docs/ESTADO.md`, actualiza el tablero y explica qué cambiaste.
5. Si hay una fase en estado `En revisión`, pregunta si se aprueba o si requiere ajustes antes de continuar.

## Reglas de desarrollo

- Se trabaja **una fase a la vez**. No adelantar trabajo de fases posteriores.
- Cada fase termina con: pruebas automáticas, checklist manual, build instalable y reporte con evidencia.
- No se inicia una fase nueva sin aprobación explícita del usuario.
- Antes de cerrar una fase: actualiza `docs/ESTADO.md`, guarda el reporte en `docs/reportes/fase-N/` y crea el tag `fase-N-aprobada` cuando el usuario apruebe.
- Si aparecen bugs P0 (pérdida de datos/crash) o P1 (función principal rota), se corrigen antes de cerrar.
- Las duraciones son estimaciones; se recalibran tras cada fase.
- F7 y F8 requieren un teléfono Android físico conectado por USB (en Asahi ARM64 no hay emulador oficial).
- **Estilos:** hasta F9 solo estilos mínimos y funcionales con Tailwind. El diseño visual se define en F9 con Google Stitch; no invertir tiempo en pulido visual antes.

## Dónde está la información

- `docs/FASES.md` — plan completo de las 11 fases, hitos y criterios de salida.
- `docs/ESTADO.md` — tablero vivo: fase en curso, aprobadas y pendientes.
- `docs/reportes/` — evidencia y resultados de cada fase.
- Plan original de referencia: `/home/edgar/.opencode/plan/roadmap-tempora.md`.
