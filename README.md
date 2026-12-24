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
| 7 | **Correções v0.9.7** — gate real da Skill Master (instalação da definitiva passou a funcionar), fix do crash ao instalar modelo (auto-load agora respeita o probe de memória), barras do sistema nunca mais forçadas a sumir, campo de prompt com auto-crescimento, composer acompanha o teclado, splash como primeira tela, notificação de resposta pronta, 2 modelos grátis com contexto ~1M, ícones corrigidos por densidade, permissões de mídia/notificação | ✅ |

## APK

O APK é compilado automaticamente pelo GitHub Actions a cada push na `main`:
**Actions → Android APK → run mais recente → Artifacts → `XCution-apk`**.

- `XCution.apk`: `arm64-v8a` (minSdk 24 / targetSdk 34), pacote `com.xcution.app` — o tamanho exato varia por build (modelos embutidos não entram no APK, só o `.so`); confira o tamanho real nos Artifacts de cada run em vez de um número fixo aqui
- Conteúdo: `libxcution.so` (app + eframe/egui + ponte C++ + llama.cpp/ggml estáticos), `libc++_shared.so`, ícone, manifest
- Assinado com keystore release fixo (`CN=XCution, O=XCution, C=BR`; secrets `XCUTION_KEYSTORE_B64` / `XCUTION_KEYSTORE_PASSWORD`) — builds novos instalam por cima
- SHA-256 do APK release: verificado na página do workflow (Actions → Android APK)

Instalação: baixe o artifact, extraia `XCution.apk` e instale no aparelho (permitir instalar de fontes desconhecidas). Detalhes em `docs/BUILD.md`.

## O que o app faz (v0.9.7)

- **Chat local**: streaming de tokens, parar, regenerar, copiar, histórico persistente em JSON.
- **Trabalhos**: conversas de longo prazo com o mesmo motor, separadas do chat.
- **Modelos**: catálogo de 29 GGUF (Qwen 3/4, Qwen2.5 1M, Gemma 4, Mistral 5, Nemotron 3.5, gpt-oss, Kimi K3) com download direto do Hugging Face (retomada via Range + verificação SHA-256), importação de `.gguf` locais e probe de memória por modelo, incluindo 2 modelos gratuitos com contexto nativo de ~1.010.000 tokens (Qwen2.5 7B/14B Instruct 1M).
- **Contexto nativo preservado**: `n_ctx = 0` no llama.cpp; o KV cache quantiza (q8_0 → q4_0) para caber, nunca o contexto.
- **Auto-seleção segura pós-download**: ao terminar de baixar, o app só carrega sozinho um modelo cujo status no probe seja `RODA` (cabe com folga); antes pegava o primeiro baixado sem checar RAM, o que podia travar o app em aparelhos com memória justa.
- **Skills**: camada de política versionada; a **Skill Master** (prioridade 1000, sempre em primeiro no código — não depende do número gravado no `skill.json`) precede tudo e define quais ferramentas locais podem rodar. A definitiva do usuário substitui o placeholder embutido pela tela Skills → "Skill Master definitiva".
- **Ferramentas locais** (Rust puro, sem rede): calculadora, notas, hora, busca na biblioteca, info do aparelho. O modelo as chama via `<tool_call>` e recebe o resultado.
- **MCP local**: servidor JSON-RPC 2.0 em `127.0.0.1:7827` (opcional) expõe as mesmas ferramentas + `xcution.chat.complete`.
- **Biblioteca**: notas + arquivos de texto indexados localmente, com busca full-text.
- **Privacidade**: nada sai do aparelho exceto o download do GGUF. Sem conta, sem API key, sem telemetria.
- **Barras do sistema sempre visíveis**: status/navegação nunca são forçadas a sumir; ficam translúcidas (não 100% opacas) em vez de ocupar espaço sólido.
- **Botão enviar estilo Gemini**: circular, com elevação, cor dinâmica (accent/stop), hover/press feedback.
- **MCPs no drawer**: configuração direta de servidores MCP locais.
- **Performance extrema**: ahash (hashing 2-3x mais rápido), rayon (scan paralelo), smallvec (alocações pequenas sem heap), parking_lot (mutex mais rápido), release opt-level=3 + LTO fat; reaplicação das propriedades de janela a cada ~2s em vez de todo frame.
- **Composer acompanha o teclado**: a altura do teclado é estimada pela diferença de altura do `decorView` (sem depender de leitura de campo de instância do `WindowInsets`), e o campo de prompt cresce com o texto (até 6 linhas) em vez de ficar travado numa linha só.
- **Notificação de resposta pronta**: avisa quando o modelo termina de gerar (configurável); ao tocar, o app abre na conversa certa — a retomada usa um arquivo local, não o Intent, porque `NativeActivity` não repassa `onNewIntent` para o app.
- **MCPs e Plugins separados**: telas dedicadas no drawer.
- **Toast modal**: avisos não ficam cortados na borda.
- **Logo nova**: identidade visual atualizada; ícones agora com o tamanho certo por densidade (`mdpi` a `xxxhdpi`), incluindo o `_round`.
- **Instagram nas configurações**: botão de contato do criador abre o Instagram de verdade (deep-link com fallback pro navegador).
- **Back button nativo**: navegação por botão voltar do Android.
- **Drawer divider**: separação visual limpa.
- **Emojis válidos**: sem símbolos quebrados.
- **Splash screen animada**: 3.5s com logo, barra de progresso e versão — agora é de fato a primeira tela ao abrir o app.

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
