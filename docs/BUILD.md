# Build

## CI (GitHub Actions)

Workflow: `.github/workflows/android.yml`. A cada push na `main` (ou `workflow_dispatch`):

1. Instala Rust stable + target `aarch64-linux-android`.
2. Instala Android SDK (`platforms;android-34`, `build-tools;34.0.0`, `ndk;27.0.12077973`).
3. Instala `cargo-apk 0.10.0`.
4. Roda `cargo apk build --release --target aarch64-linux-android`.
5. Publica o artifact **XCution-apk** (`XCution.apk`).

### Baixar o APK
1. Abre o repositório → aba **Actions**.
2. Clica na run mais recente do workflow **Android APK**.
3. Em **Artifacts**, baixa `XCution-apk.zip` e extrai o `XCution.apk`.
4. Instala no aparelho (permitir "instalar de fontes desconhecidas").

> O APK do CI é assinado com keystore de debug gerado no runner. Para release, configurar `[package.metadata.android.signing.release]` com um keystore próprio fora do repositório.

## Build local (opcional)

Pré-requisitos: Rust ≥ 1.85, Android SDK + NDK 27, `cargo-apk` 0.10.0.

```bash
export ANDROID_HOME="$HOME/android-sdk"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.0.12077973"
cargo install cargo-apk --version 0.10.0 --locked
cargo apk build --release --target aarch64-linux-android
# saída: target/aarch64-linux-android/release/apk/XCution.apk
```

## Estrutura do APK

- `lib/aarch64/libxcution.so` — app Rust + eframe/egui
- `AndroidManifest.xml` — `com.xcution.app`, `NativeActivity`, tema fullscreen
- `res/mipmap-*/ic_launcher.png` — ícone gerado por `scripts/make_icons.py`

## Fase 1: llama.cpp

O build do llama.cpp para Android será feito no CI com cmake/NDK (via `llama-cpp-2` ou script próprio), gerando `libllama.so`/`libggml.so` empacotadas no APK. Tamanho estimado: +5–10 MB.
