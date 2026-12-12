#!/usr/bin/env bash
# Compilador Android para Tempora en Asahi ARM64.
#
# El clang incluido en el NDK es x86_64 y falla bajo FEX/muvm al compilar y,
# sobre todo, al enlazar. Usamos el clang nativo (aarch64) con el sysroot del
# NDK: la compilación es nativa y el enlazador ld.lld también.
set -euo pipefail

REAL_CLANG="${TEMPORA_HOST_CLANG:-/usr/bin/clang}"
: "${ANDROID_NDK_SYSROOT:?define ANDROID_NDK_SYSROOT}"
: "${ANDROID_NDK_RESOURCE_DIR:?define ANDROID_NDK_RESOURCE_DIR}"

# libunwind.a de Android vive en el resource dir de clang 19 del NDK.
LIBUNWIND_DIR="${ANDROID_NDK_LIBUNWIND_DIR:-$ANDROID_NDK_RESOURCE_DIR/../19/lib/linux/aarch64}"

exec "$REAL_CLANG" \
  --target=aarch64-linux-android24 \
  --sysroot="$ANDROID_NDK_SYSROOT" \
  -resource-dir="$ANDROID_NDK_RESOURCE_DIR" \
  -L"$LIBUNWIND_DIR" \
  "$@"
