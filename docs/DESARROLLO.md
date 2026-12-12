# Desarrollo

Guía para compilar y probar Tempora en un equipo Linux (referencia: Fedora Asahi Remix 42, aarch64).

## 1. Requisitos del sistema

```bash
sudo dnf install -y gcc gcc-c++ make cmake ninja-build clang clang-devel \
  pkgconf-pkg-config gtk3-devel webkit2gtk4.1-devel javascriptcoregtk4.1-devel \
  libsoup3-devel openssl-devel curl-devel librsvg2-devel libappindicator-gtk3-devel \
  java-21-openjdk-devel flatpak-builder rpm-build patchelf
```

Rust (instalación de usuario):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
rustup target add aarch64-linux-android armv7-linux-androideabi \
  x86_64-linux-android i686-linux-android
```

Android: SDK con plataforma 36, build-tools 36 y NDK 28.2 en `~/Android/Sdk`.

## 2. Entorno Android

```bash
source scripts/android-env.sh
```

Variables que define: `ANDROID_HOME`, `NDK_HOME` y `platform-tools` en `PATH`.

## 3. Comandos

```bash
npm install              # dependencias web
npm run tauri dev        # app en modo desarrollo
npm run tauri build      # build release + paquete rpm

npm run check            # typecheck + eslint + prettier + clippy + fmt + tests
npm run test             # Vitest + cargo test
npm run bindings         # regenera src/bindings.ts desde Rust
```

### Android

```bash
source scripts/android-env.sh
npm run tauri android init      # una sola vez; genera src-tauri/gen/android
npm run tauri android build -- --debug   # APK debug
```

El APK queda en `src-tauri/gen/android/app/build/outputs/apk/universal/debug/`. En Asahi ARM64 no hay emulador oficial; la instalación se hace con `adb install -r` en un teléfono físico.

### Flatpak (spike de F0)

Requiere los runtimes `org.gnome.Platform//50` y `org.gnome.Sdk//50`:

```bash
flatpak install --user flathub org.gnome.Platform//50 org.gnome.Sdk//50
./flatpak/build.sh
flatpak run io.github.gmr027.tempora
```

## 4. Base de datos

SQLite se crea en el directorio de datos de la app:

- Linux: `~/.local/share/io.github.gmr027.tempora/tempora.db`
- Android: almacenamiento privado de la app (`app_data_dir`).

Las migraciones viven en `src-tauri/migrations/` y se aplican al arrancar.

## 5. Asahi ARM64: compilación Android

El NDK oficial trae herramientas x86_64. En Asahi ARM64 se ejecutan mediante FEX/muvm y fallan al enlazar o al heredar los descriptores de Cargo. Por eso `scripts/android-env.sh`:

- usa el clang nativo con `--target=aarch64-linux-android24` y el sysroot del NDK;
- enlaza con `ld.lld` nativo;
- sustituye `aarch64-linux-android24-clang`, `llvm-ar` y las herramientas `llvm-*` del NDK por envoltorios nativos, guardando los originales como `*.ndk-original`;
- enlaza las cabeceras integradas del clang del sistema en el resource dir del NDK.

Los builds deben lanzarse con:

```bash
./scripts/android-build.sh npm run tauri -- android build --debug
```

Para restaurar el NDK, renombra de vuelta los archivos `*.ndk-original`.

## 6. Calidad

| Comprobación | Comando |
|---|---|
| Tipos TypeScript | `npm run typecheck` |
| ESLint + Prettier | `npx eslint . && npx prettier --check "src/**/*.{ts,tsx,css}"` |
| Rust fmt + clippy | `npm run check:rust` |
| Tests web | `npm run test:web` |
| Tests Rust | `npm run test:rust` |
| E2E (Playwright + Chromium) | `npm run test:e2e` |
| Todo | `npm run check` |

Las pruebas E2E usan Chromium nativo (`/usr/bin/chromium-browser` o `PLAYWRIGHT_CHROMIUM_PATH`), porque Playwright no distribuye binarios para Linux ARM64. El servidor de vista previa se levanta automáticamente.

Cobertura mínima: 90 % en recurrencia, ICS y alarmas; 75 % en el resto.
