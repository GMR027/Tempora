#!/usr/bin/env bash
# Empaqueta la build release ya compilada en un Flatpak local (spike de F0).
# En F10 el manifiesto compilará desde fuente dentro del SDK.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CARGO="${CARGO:-cargo}"

cd "$ROOT"

# `custom-protocol` incrusta el frontend en el binario. Sin esta feature el
# binario intenta cargar el servidor de desarrollo y falla dentro del sandbox.
"$CARGO" build --release --manifest-path src-tauri/Cargo.toml \
  --features tauri/custom-protocol

cp src-tauri/target/release/tempora flatpak/tempora
cp src-tauri/icons/icon.png flatpak/icon.png

flatpak-builder --user --install --force-clean --disable-rofiles-fuse \
  build-flatpak flatpak/io.github.gmr027.tempora.yml
