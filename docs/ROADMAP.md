# Roadmap

## Fase 0 — Validação da cadeia ✅
- [x] Scaffold Rust + eframe/egui + `android-activity`
- [x] Tema dark + neon (acento trocável em runtime)
- [x] Shell de UI: top bar, drawer, segmento Chat/Trabalhos, empty state, chat, configurações, modelos
- [x] Probe de memória (RAM, armazenamento, CPU) e classificação do catálogo
- [x] Catálogo inicial com dados do Hugging Face
- [x] Ícone e logo próprios (script reprodutível)
- [x] Workflow GitHub Actions (Rust + NDK + cargo-apk → artifact APK)
- [x] Primeiro APK compilado pelo CI (run `50957557192`, commit `d5d10ce`, 5.3 MB, assinado)
- [ ] APK instalado e testado no aparelho (pendente: baixar o artifact e instalar)

## Fase 1 — Motor local ✅ (compilado no APK do CI)
- [x] Ponte C++ própria (`native/xcution_llama.cpp`) sobre llama.cpp `b13586`
- [x] Build estático llama.cpp arm64 no CI (`scripts/ci/build_llama.sh`, cacheado)
- [x] `build.rs`: compila a ponte + linka archives; fallback `xcution_no_llama` fora do CI
- [x] Leitura do cabeçalho GGUF (contexto nativo, KV por token, quant, camadas)
- [x] Model manager: scan de `.gguf`, matching com catálogo, exclusão
- [x] Downloader HF: resume via `Range`, progresso, velocidade, cancelamento, SHA-256 final
- [x] Inferência com `mmap` (`load_mode = MMAP`), KV auto (q8_0 → q4_0), `n_ctx = 0` (nativo)
- [x] Streaming de tokens na UI + parar/regenerar/copy
- [x] Persistência do histórico (JSON) + export

## Fase 2 — UI completa ✅
- [x] Telas: Chat, Trabalhos, Modelos, Baixados, Biblioteca, Plugins/MCP, Imagens, Personalizar, Skills, Skill Master, Configurações
- [x] Seletor de modelo inline, status de download com barra, aviso de memória por modelo
- [x] Ajustes de geração (temperatura, top-p, top-k, repeat penalty, máx. tokens, threads)
- [x] Exportar conversas (JSON/MD) para armazenamento do app + Download (best-effort)
- [x] Personalizar: acento, fonte, densidade, prompt de sistema

## Fase 3 — Skills, plugins, MCP ✅
- [x] Skill Master: política injetada antes de qualquer resposta + gate de ferramentas em Rust
- [x] Instalador de skills pelo usuário (id, prioridade, `tools_allow`, instruções)
- [x] Ferramentas nativas em Rust: calculadora, notas, hora, biblioteca_buscar, dispositivo_info
- [x] Loop de ferramentas: `<tool_call>` → execução gateada → resultado → continuação (máx. 3 rodadas)
- [x] Servidor MCP local em 127.0.0.1 (JSON-RPC 2.0: initialize, tools/list, tools/call…)
- [x] Biblioteca: notas + arquivos de texto + busca full-text
- [ ] Plugins WASM (fase futura; a API de ferramentas já comporta)

## Fase 4 — Catálogo e release 🟡
- [ ] Verificar os 3 modelos sem repo público (qwen3-235b, gpt-oss-120b, kimi-k3) e fixar SHA-256
- [ ] Testes em aparelhos de 4/8/12/16 GB
- [x] Assinatura release estável (keystore PKCS12 nos secrets `XCUTION_KEYSTORE_B64` / `XCUTION_KEYSTORE_PASSWORD`)
- [x] APK release compilado e assinado no CI (artifact `XCution-apk`, retenção 30 dias)
- [x] Documentação de licenças dos modelos (`docs/MODELS.md`)
- [ ] Skill Master definitiva do usuário (placeholder embutido até lá)
