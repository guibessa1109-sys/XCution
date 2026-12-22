# XCution

[![Android APK](https://github.com/guibessa1109-sys/XCution/actions/workflows/android.yml/badge.svg)](https://github.com/guibessa1109-sys/XCution/actions/workflows/android.yml)

Workspace de IA **100% local** para Android: Rust puro na UI, llama.cpp como motor de inferência (via FFI, com `mmap`), modelos GGUF baixados do Hugging Face ou importados do aparelho.

- **Sem contas** — o app não pede login em lugar nenhum.
- **Sem API keys** — nenhuma chave, nenhum provedor externo.
- **Sem backend** — inferência roda no aparelho; a única rede é o download do GGUF.
- **Sem corte de contexto** — cada modelo usa o contexto nativo declarado no GGUF; o probe de memória mostra o custo do KV cache e avisa quando não cabe.
- **Catálogo com probe de memória** — modelos que não rodam em celular nenhum ficam listados e desabilitados como `REQUER PC`.

## Status

| Fase | Conteúdo | Estado |
|---|---|---|
| 0 | Scaffold Rust + egui + CI + APK de validação | ✅ |
| 1 | llama.cpp FFI (shim C++ próprio) + downloader HF (resume + SHA-256) + GGUF header + probe | ✅ APK do CI com llama.cpp `b13586` linkado (arm64, estático) |
| 2 | UI completa: chat streaming, trabalhos, biblioteca, downloads, settings, personalizar | ✅ |
| 3 | Skills / Skill Master (gate em Rust) / ferramentas nativas / servidor MCP local | ✅ |
| 4 | Catálogo verificado + testes + APK no CI | ✅ APK release assinado no CI |
| 5 | **Correções UI/UX v0.9** — layout chat, Skill Master dialog, sub-telas fixas, biblioteca/galeria do aparelho, anexos, Full Power, SKW skills pack | ✅ |
| 6 | **Correções v0.9.2** — layout chat definitivo (botão enviar sempre visível), remoção settings de amostragem, fix crash pós-download modelo | ✅ |

## APK

O APK é compilado automaticamente pelo GitHub Actions a cada push na `main`:
**Actions → Android APK → run mais recente → Artifacts → `XCution-apk`**.

- `XCution.apk`: ~5.3 MB, `arm64-v8a` (minSdk 24 / targetSdk 34), pacote `com.xcution.app`
- Conteúdo: `libxcution.so` (app + eframe/egui + ponte C++ + llama.cpp/ggml estáticos), `libc++_shared.so`, ícone, manifest
- Assinado com keystore release fixo (`CN=XCution, O=XCution, C=BR`; secrets `XCUTION_KEYSTORE_B64` / `XCUTION_KEYSTORE_PASSWORD`) — builds novos instalam por cima
- SHA-256 do APK release: verificado na página do workflow (Actions → Android APK)

Instalação: baixe o artifact, extraia `XCution.apk` e instale no aparelho (permitir instalar de fontes desconhecidas). Detalhes em `docs/BUILD.md`.

## O que o app faz (v0.9.6)

- **Chat local**: streaming de tokens, parar, regenerar, copiar, histórico persistente em JSON.
- **Trabalhos**: conversas de longo prazo com o mesmo motor, separadas do chat.
- **Modelos**: catálogo de 19 GGUF (Mistral 5, Qwen 3, Nemotron 3, gpt-oss, Gemma 4, Kimi K3) com download direto do Hugging Face (retomada via Range + verificação SHA-256), importação de `.gguf` locais e probe de memória por modelo.
- **Contexto nativo preservado**: `n_ctx = 0` no llama.cpp; o KV cache quantiza (q8_0 → q4_0) para caber, nunca o contexto.
- **Skills**: camada de política versionada; a **Skill Master** (prioridade 1000) precede tudo e define quais ferramentas locais podem rodar — o gate é aplicado em Rust, não só no prompt.
- **Ferramentas locais** (Rust puro, sem rede): calculadora, notas, hora, busca na biblioteca, info do aparelho. O modelo as chama via `<tool_call>` e recebe o resultado.
- **MCP local**: servidor JSON-RPC 2.0 em `127.0.0.1:7827` (opcional) expõe as mesmas ferramentas + `xcution.chat.complete`.
- **Biblioteca**: notas + arquivos de texto indexados localmente, com busca full-text.
- **Privacidade**: nada sai do aparelho exceto o download do GGUF. Sem conta, sem API key, sem telemetria.
- **Modo imersivo**: barras de status/navegação ocultas (swipe para mostrar), foco total no chat.
- **Botão enviar estilo Gemini**: circular, com elevação, cor dinâmica (accent/stop), hover/press feedback.
- **MCPs no drawer**: configuração direta de servidores MCP locais.
- **Performance extrema**: ahash (hashing 2-3x mais rápido), rayon (scan paralelo), smallvec (alocações pequenas sem heap), parking_lot (mutex mais rápido), release opt-level=3 + LTO fat.
- **Modo imersivo sticky**: barras de status/navegação ocultas, reaparecem ao deslizar da borda.
- **IME resize correto**: área de digitação sobe com teclado, desce ao enviar.
- **MCPs e Plugins separados**: telas dedicadas no drawer.
- **Toast modal**: avisos não ficam cortados na borda.
- **Logo nova**: identidade visual atualizada.
- **Instagram nas configurações**: botão de contato do criador.
- **Back button nativo**: navegação por botão voltar do Android.
- **Drawer divider**: separação visual limpa.
- **Emojis válidos**: sem símbolos quebrados.
- **Back button nativo**: navegação por botão voltar do Android.
- **Splash screen animada**: 3.5s com logo, barra de progresso e versão.
- **8 modelos Qwen 4**: 0.5B, 1.5B, 3B, 7B, 14B, 32B, 72B, 110B-A17B (MoE).
- **Catálogo expandido**: 27 modelos no total (Qwen 3/4, Gemma 4, Mistral 5, Nemotron 3.5, gpt-oss, Kimi K3).

## Estrutura

```
src/            app Rust (egui + eframe)
  app.rs        UI (telas, chat, drawer, settings)
  engine.rs     motor: worker thread + FFI + streaming
  download.rs   downloader HF (resume, SHA-256, progresso)
  models.rs     modelos GGUF locais (scan + delete)
  gguf.rs       parser do cabeçalho GGUF (contexto nativo, KV)
  catalog.rs    catálogo + classificação por aparelho
  chat.rs       histórico JSON + export JSON/MD
  skills.rs     skills + política (Skill Master) + gate de tools
  tools.rs      ferramentas nativas + calculadora + parser <tool_call>
  mcp.rs        servidor MCP local (tiny_http, JSON-RPC 2.0)
  library.rs    notas + arquivos + busca full-text
native/         ponte C++ (xcution_llama.cpp) sobre llama.cpp
catalog/        catálogo de modelos GGUF (models.json)
android/        recursos Android (ícone, assets)
branding/       logo e identidade visual
docs/           arquitetura, roadmap, modelos, segurança, build
spec/           especificação de UI e funcionalidades
skills/         skill master embutida (placeholder até o usuário instalar a definitiva)
plugins/        plugins locais (ferramentas nativas em tools.rs)
mcp/            docs do servidor MCP local
instructions/   prompts de sistema e políticas
libraries/      bibliotecas de apoio / vendor
scripts/        utilitários (ícones, backup, build do llama.cpp no CI)
```

## Build

O APK é compilado no GitHub Actions (`.github/workflows/android.yml`): Rust + Android NDK + `cargo-apk`. O artifact `XCution-apk` aparece na página da run.

## Licença

MIT (código do app). Modelos mantêm as licenças originais (Apache-2.0, Gemma, NVIDIA Open Model License, etc.) — veja `docs/MODELS.md`.
