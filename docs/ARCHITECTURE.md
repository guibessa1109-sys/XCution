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

## Fluxo de uma mensagem (Fase 1+)

```
input → skill master (política) → monta prompt → llama.cpp (GGUF mmap, KV q8/q4)
      → stream de tokens → UI → histórico local
```

## Dados locais

- Modelos: `filesDir/models/<id>.gguf`
- Catálogo: embutido em `catalog/models.json` (atualizável)
- Histórico: `filesDir/conversations/*.json`
- Skills: `filesDir/skills/<pack>`
- Nenhum dado sai do aparelho; a rede só é usada para baixar GGUF do Hugging Face.
