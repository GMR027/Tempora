#!/usr/bin/env bash
# Lanza un comando con el entorno Android de Tempora en Asahi ARM64.
# Uso: scripts/android-build.sh npm run tauri -- android build --debug
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=/dev/null
source "$ROOT/scripts/android-env.sh"

export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"

# `android-env.sh` ya sustituye las herramientas x86 del NDK por envoltorios
# nativos, así que Tauri usará el clang aarch64 aunque fije la ruta del NDK.
exec "$@"
