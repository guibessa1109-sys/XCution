# Libraries

Bibliotecas de apoio e dependências vendorizadas / fixadas do XCution.

## Dependências Rust (fixadas no Cargo.lock)

| Crate | Papel |
|---|---|
| `eframe` / `egui` 0.38 | UI nativa em Rust sobre glow (OpenGL ES no Android) |
| `android-activity` 0.6 | Integração com NativeActivity (`internal_data_path`/`external_data_path`) |
| `android_logger` | Logs no logcat |
| `serde` / `serde_json` | Catálogo, histórico, configs, skills, MCP |
| `libc` | `statvfs` e FFI |
| `ureq` 2.12 (rustls) | Download HTTPS do Hugging Face com Range/resume |
| `sha2` | Verificação SHA-256 dos GGUF baixados |
| `tiny_http` 0.12 | Servidor MCP local em `127.0.0.1` (JSON-RPC 2.0) |
| `cc` (build-dep) | Compila a ponte C++ `native/xcution_llama.cpp` no build |

## Motor (C++, compilado no CI)

| Biblioteca | Papel |
|---|---|
| `llama.cpp` b13586 (estático) | Inferência via FFI: `mmap`, contexto nativo, KV q8/q4, batch estendido |

## Planejadas (fases futuras)

| Biblioteca | Papel |
|---|---|
| `wasmi` | Sandbox de plugins WASM (fase posterior) |

## Estrutura

```
libraries/
  README.md      esta lista
  VENDOR.md      como vendorizar/patchear crates (ex.: llama.cpp) e política de atualização
```

## Política

- Preferir crates com licença permissiva (MIT/Apache-2.0) e manutenção ativa.
- Tudo que for C/C++ (llama.cpp, ggml) é compilado no CI para `aarch64-linux-android` com o NDK e linkado estaticamente na `.so` do app.
- Sem telemetria, sem rede implícita em nenhuma dependência.
