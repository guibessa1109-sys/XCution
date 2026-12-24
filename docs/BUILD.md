# Build

## CI (GitHub Actions)

Workflow: `.github/workflows/android.yml`. A cada push na `main` (ou `workflow_dispatch`):

1. Instala Rust stable + target `aarch64-linux-android`.
2. Instala Android SDK (`platforms;android-34`, `build-tools;34.0.0`, `ndk;27.0.12077973`, `cmake;3.22.1`).
3. Cacheia o cargo (registry + target) e o `vendor/llama` (archives estáticos).
4. Se o cache do llama.cpp não bateu: `scripts/ci/build_llama.sh` clona o
   llama.cpp `b13586` e compila **estático** para arm64-v8a (NDK toolchain file,
   `BUILD_SHARED_LIBS=OFF`), instalando em `vendor/llama/{include,lib}`.
5. Instala `cargo-apk 0.10.0`.
6. Prepara a chave de assinatura: decodifica `XCUTION_KEYSTORE_B64` para
   `$RUNNER_TEMP/xcution-release.p12` e exporta `CARGO_APK_RELEASE_KEYSTORE` /
   `CARGO_APK_RELEASE_KEYSTORE_PASSWORD` (fallback: keystore efêmero via
   `keytool`).
7. Roda `cargo apk build --release --target aarch64-linux-android`. O `build.rs`
   enxerga `vendor/llama/lib/libllama.a`, compila a ponte C++
   (`native/xcution_llama.cpp`) e linka `libllama.a libggml.a libggml-cpu.a
   libggml-base.a` (+ demais archives) na `libxcution.so`.
8. Inspeciona o APK (lista libs/manifest e valida a assinatura com
   `apksigner verify --print-certs`) e publica o artifact **XCution-apk**
   (`XCution.apk`), retenção 30 dias.

> `libc++_shared.so` é empacotado automaticamente pelo cargo-apk (o build
> linkage usa `c++_shared`), então não há `runtime_libs` manual.

### Baixar o APK
1. Abre o repositório → aba **Actions**.
2. Clica na run mais recente do workflow **Android APK**.
3. Em **Artifacts**, baixa `XCution-apk.zip` e extrai o `XCution.apk`.
4. Instala no aparelho (permitir "instalar de fontes desconhecidas").

> **Assinatura**: o `cargo-apk 0.10` exige chave para `--release`. O workflow usa o
> keystore PKCS12 fixo guardado nos secrets do repositório
> `XCUTION_KEYSTORE_B64` (base64) e `XCUTION_KEYSTORE_PASSWORD`, então a
> assinatura é estável entre builds e o APK novo instala por cima do anterior.
> Se os secrets não existirem (ex.: PR de fork), o workflow gera um keystore
> efêmero só para não travar o build (a assinatura muda a cada build). Para
> trocar a chave, gere outro PKCS12 e atualize os dois secrets — nunca commite
> o keystore.

## Build local (opcional)

Pré-requisitos: Rust ≥ 1.85, Android SDK + NDK 27, `cargo-apk` 0.10.0.

```bash
export ANDROID_HOME="$HOME/android-sdk"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.0.12077973"
cargo install cargo-apk --version 0.10.0 --locked
cargo apk build --release --target aarch64-linux-android
# saída: target/release/apk/XCution.apk (o cargo-apk 0.10 usa target/<profile>/apk)
```

> Saída completa do build release de referência, **histórica** (run
> `50957557192`, commit `d5d10ce`): `XCution.apk` com 5.3 MB;
> `libxcution.so` com 10,6 MB descomprimido (llama.cpp/ggml estáticos + ponte
> C++ + app Rust) e `libc++_shared.so` com 1,7 MB. O diretório também guarda o
> intermediário `XCution-unaligned.apk` (não assinado) — o workflow ignora e
> publica somente `XCution.apk`.
>
> Esse número é de um commit específico, não um valor fixo do projeto — ele
> cresce conforme skills/catálogo/código aumentam. Para o tamanho do build
> atual, veja o artifact `XCution-apk` da run mais recente em vez de confiar
> neste parágrafo.

## Estrutura do APK

- `lib/arm64-v8a/libxcution.so` — app Rust + eframe/egui + ponte C++ + llama.cpp estático
- `lib/arm64-v8a/libc++_shared.so` — runtime C++ (empacotado pelo cargo-apk)
- `AndroidManifest.xml` — `com.xcution.app`, `NativeActivity`, tema fullscreen, permissão `INTERNET`
- `res/mipmap-*/ic_launcher.png` — ícone gerado por `scripts/make_icons.py`

## llama.cpp (motor)

- Tag fixa: `b13586` (commit `12e4ac33`). API usada verificada contra
  `llama.h`/`ggml.h` da tag: `llama_model_params.load_mode = LLAMA_LOAD_MODE_MMAP`,
  `cp.n_ctx = 0` (contexto nativo), `type_k/type_v`, flash attention auto,
  batch API nova (`llama_batch_ext_*` + `llama_process`).
- Build estático sem examples/tests/tools/server/curl/OpenMP; `GGML_LLAMAFILE=ON`.
- Tamanho estimado no APK: +8–15 MB (arquivos estáticos linkados na `libxcution.so`).
- Build local sem NDK: o app compila **sem** o motor (`xcution_no_llama`),
  útil para `cargo check`/testes; a UI mostra aviso.
