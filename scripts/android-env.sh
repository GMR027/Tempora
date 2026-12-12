# Entorno de desarrollo Android
# Uso: source scripts/android-env.sh

TEMPORA_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export NDK_HOME="${NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}"
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"

if [[ ! -d "$NDK_HOME" ]]; then
  echo "No se encuentra el NDK en $NDK_HOME" >&2
  return 1 2>/dev/null || exit 1
fi

# En Asahi ARM64 el clang del NDK es x86_64 y no puede enlazar bajo FEX/muvm.
# Compilamos con el clang nativo + sysroot del NDK.
export ANDROID_NDK_SYSROOT="$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot"
export ANDROID_NDK_RESOURCE_DIR="$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/lib/clang/20"
export TEMPORA_HOST_CLANG="/usr/bin/clang"

# El clang nativo busca los builtins de Android en una ruta concreta; el NDK
# los guarda bajo clang/19. Se crea un enlace idempotente la primera vez.
BUILTINS_DIR="$ANDROID_NDK_RESOURCE_DIR/lib/aarch64-unknown-linux-android24"
if [[ ! -e "$BUILTINS_DIR/libclang_rt.builtins.a" ]]; then
  mkdir -p "$BUILTINS_DIR"
  ln -sf ../../../19/lib/linux/libclang_rt.builtins-aarch64-android.a \
    "$BUILTINS_DIR/libclang_rt.builtins.a"
fi

# El resource dir del NDK no incluye las cabeceras integradas del compilador
# (stdarg.h, stddef.h, ...). Se enlazan las del clang nativo.
HOST_CLANG_INCLUDE="$("$TEMPORA_HOST_CLANG" -print-resource-dir)/include"
if [[ ! -e "$ANDROID_NDK_RESOURCE_DIR/include" ]]; then
  ln -sfn "$HOST_CLANG_INCLUDE" "$ANDROID_NDK_RESOURCE_DIR/include"
fi

# Tauri fuerza el linker del NDK por ruta absoluta. Para que use el clang
# nativo, se sustituyen las herramientas x86_64 del NDK por envoltorios.
# Los originales quedan como *.ndk-original para poder restaurarlos.
NDK_BIN="$NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
NDK_MARKER="# tempora-asahi-wrapper"

if [[ -f "$NDK_BIN/aarch64-linux-android24-clang" ]] &&
  ! grep -q "$NDK_MARKER" "$NDK_BIN/aarch64-linux-android24-clang" 2>/dev/null; then
  [[ -e "$NDK_BIN/aarch64-linux-android24-clang.ndk-original" ]] ||
    mv "$NDK_BIN/aarch64-linux-android24-clang" "$NDK_BIN/aarch64-linux-android24-clang.ndk-original"
  cat >"$NDK_BIN/aarch64-linux-android24-clang" <<EOF
#!/usr/bin/env bash
$NDK_MARKER
exec "$TEMPORA_HOST_CLANG" --target=aarch64-linux-android24 \\
  --sysroot="$ANDROID_NDK_SYSROOT" \\
  -resource-dir="$ANDROID_NDK_RESOURCE_DIR" \\
  -L"$ANDROID_NDK_RESOURCE_DIR/../19/lib/linux/aarch64" "\$@"
EOF
  chmod +x "$NDK_BIN/aarch64-linux-android24-clang"
fi

if [[ -f "$NDK_BIN/llvm-ar" ]] && ! grep -q "$NDK_MARKER" "$NDK_BIN/llvm-ar" 2>/dev/null; then
  [[ -e "$NDK_BIN/llvm-ar.ndk-original" ]] ||
    mv "$NDK_BIN/llvm-ar" "$NDK_BIN/llvm-ar.ndk-original"
  cat >"$NDK_BIN/llvm-ar" <<EOF
#!/usr/bin/env bash
$NDK_MARKER
exec /usr/bin/ar "\$@"
EOF
  chmod +x "$NDK_BIN/llvm-ar"
fi

# Herramientas de inspección que Tauri invoca directamente. Las del NDK son
# x86_64 y FEX las ejecuta mal; las nativas del sistema leen ELF sin problema.
for tool in llvm-readelf llvm-strip llvm-objcopy llvm-nm llvm-objdump; do
  [[ -x "/usr/bin/$tool" ]] || continue
  [[ -f "$NDK_BIN/$tool" ]] || continue
  grep -q "$NDK_MARKER" "$NDK_BIN/$tool" 2>/dev/null && continue

  [[ -e "$NDK_BIN/$tool.ndk-original" ]] ||
    mv "$NDK_BIN/$tool" "$NDK_BIN/$tool.ndk-original"
  cat >"$NDK_BIN/$tool" <<EOF
#!/usr/bin/env bash
$NDK_MARKER
exec /usr/bin/$tool "\$@"
EOF
  chmod +x "$NDK_BIN/$tool"
done

# Variables que cc-rs consulta antes de autodetectar el toolchain.
export CC_aarch64_linux_android="$NDK_BIN/aarch64-linux-android24-clang"
export CXX_aarch64_linux_android="$NDK_BIN/aarch64-linux-android24-clang"
export AR_aarch64_linux_android="$NDK_BIN/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android24-clang"
