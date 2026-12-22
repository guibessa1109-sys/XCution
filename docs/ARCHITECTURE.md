# Arquitetura do XCution

## Objetivo

App Android **local-first** de IA: conversa, trabalhos longos, biblioteca e plugins — tudo rodando no aparelho, sem conta, sem API key, sem backend.

## Camadas

```
┌─────────────────────────────────────────────────────────────┐
│ UI — Rust puro (eframe/egui, glow/OpenGL ES)                │
│  • Chat / Trabalhos (segmento)                              │
│  • Drawer: Biblioteca, Plugins, Imagens, Personalizar,      │
│    Modelos, Skills, Trabalhos, Todas                        │
│  • Configurações, Gerenciador de modelos                    │
├─────────────────────────────────────────────────────────────┤
│ Core — Rust                                                 │
│  • device: probe de RAM/armazenamento/CPU                   │
│  • catalog: models.json + classificação por aparelho        │
│  • model manager: download HF, import local, SHA-256        │
│  • gguf: leitura do cabeçalho (contexto nativo, metadata)   │
│  • inference: llama.cpp via FFI (mmap, KV q8/q4)            │
│  • chat store: histórico local (JSON/SQLite)                │
├─────────────────────────────────────────────────────────────┤
│ Extensões — Rust                                            │
│  • skills: pacotes de instrução versionados                 │
│  • skill master: política pré-resposta + gate de tools      │
│  • plugins: ferramentas locais (trait Rust / WASM)          │
│  • mcp: servidor local em 127.0.0.1                         │
└─────────────────────────────────────────────────────────────┘
```

## Por que Rust + llama.cpp

- **UI e app em Rust puro** — binário único, sem runtime Java, sem WebView.
- **Inferência via llama.cpp (C/C++ por baixo, FFI Rust)** — melhor desempenho e maturidade em ARM; `mmap` faz o modelo paginar do disco em vez de carregar tudo na RAM. Alternativa 100% Rust (Candle) é mais lenta e usa mais memória no celular.

## Estratégia de memória

1. **`mmap` no GGUF** — pesos ficam no disco; só as páginas usadas entram na RAM.
2. **Contexto nativo preservado** — o app não corta o contexto original do modelo. O `device::model_footprint_gb` calcula:
   `peso + KV_cache(ctx_nativo) + overhead`.
3. **KV cache quantizado** — tenta `q8_0` primeiro; se não couber, `q4_0`. O tamanho do contexto continua o nativo.
4. **Classificação** — `RODA` (≤65% da RAM), `APERTADO` (≤125%, usa swap), `NÃO CABE AQUI` (desabilitado neste aparelho), `REQUER PC` (desabilitado em qualquer celular: >40B parâmetros, ativos >40B ou arquivo >30 GB).
5. **Build enxuto** — `opt-level = "s"`, LTO, `strip`, sem assets pesados; ícones e logo desenhados via painter.

## Fluxo de uma mensagem

```
input → prompt de sistema (identidade → skills por prioridade → prompt do usuário
      → docs das ferramentas permitidas pela política)
      → llama.cpp (GGUF mmap, n_ctx nativo, KV q8/q4)
      → stream de tokens → UI → histórico local
      → se o modelo emitiu <tool_call>: gate em Rust → executa ferramenta
        → resultado vira mensagem de usuário → continuação (máx. 3 rodadas)
```

A camada de política (`SkillBook::policy`) é a interseção das `tools_allow` das
skills ativas (ausente = todas, `[]` = nenhuma). O gate é checado em
`tools::execute` antes de qualquer efeito colateral — o modelo não contorna
pedindo no prompt.

## Motor (engine.rs)

- Worker thread `xcution-engine` possui o handle do llama.cpp; comandos por
  canal (`Load`, `Generate`, `Complete` one-shot do MCP, `Unload`, `Shutdown`).
- Eventos (`Loaded`, `Token`, `Done`, …) voltam por canal para a UI.
- Ponte C++ `native/xcution_llama.cpp` (API C estável): `xc_load` com
  `load_mode = LLAMA_LOAD_MODE_MMAP`, `cp.n_ctx = 0` (contexto nativo),
  `n_batch/n_ubatch = 512`, `type_k/type_v` configuráveis, flash attention auto,
  `xc_format_chat` usa o chat template do GGUF (fallback interno se ausente),
  `xc_generate` com callback de token + callback de parada.
- Sem `vendor/llama` (build local), `build.rs` define `xcution_no_llama` e o
  app compila com backend stub — a UI avisa que o motor só existe no APK do CI.

## Servidor MCP (mcp.rs)

- `tiny_http` em `127.0.0.1:<porta>` (padrão 7827), JSON-RPC 2.0.
- Métodos: `initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`,
  `prompts/list`; notificações respondem 202.
- Tools: as nativas permitidas pela política + `xcution.chat.complete`
  (geração one-shot via `EngineClient`), `xcution.models.list`,
  `xcution.library.search`, `xcution.skills.list`.
- Falha de bind não derruba o app (apenas aviso).

## Dados locais (filesDir privado do app)

- Modelos: `models/*.gguf` (+ `.part` de downloads em andamento)
- Catálogo: embutido em `catalog/models.json`
- Histórico: `chats/<id>.json`
- Biblioteca: `library/notes.json` + `library/files/`
- Skills: `skills/<id>/{skill.json,INSTRUCTIONS.md}` (substituem a embutida por id)
- Settings: `settings.json`
- Export: `exports/` (+ cópia best-effort em `Download/XCution/export`)
- Nenhum dado sai do aparelho; a rede só é usada para baixar GGUF do Hugging Face.
