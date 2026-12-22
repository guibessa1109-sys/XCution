# Libraries

Bibliotecas de apoio e dependências vendorizadas / fixadas do XCution.

## Dependências Rust (fixadas no Cargo.lock)

| Crate | Papel |
|---|---|
| `eframe` / `egui` 0.38 | UI nativa em Rust sobre glow (OpenGL ES no Android) |
| `android-activity` 0.6 | Integração com NativeActivity |
| `android_logger` | Logs no logcat |
| `serde` / `serde_json` | Catálogo, histórico, configs |
| `libc` | `statvfs` e FFI |

## Planejadas (Fase 1+)

| Biblioteca | Papel |
|---|---|
| `llama-cpp-2` (ou build cmake próprio) | Motor de inferência `llama.cpp` via FFI, `mmap`, KV cache quantizado |
| `ureq` / `rustls` | Download HTTPS do Hugging Face com Range/resume |
| `sha2` | Verificação SHA-256 dos GGUF |
| `tiny_http` (ou similar) | Endpoint MCP local em `127.0.0.1` |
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
