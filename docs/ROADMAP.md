# Roadmap

## Fase 0 — Validação da cadeia (em andamento)
- [x] Scaffold Rust + eframe/egui + `android-activity`
- [x] Tema dark + neon crimson
- [x] Shell de UI: top bar, drawer, segmento Chat/Trabalhos, empty state, chat, configurações, modelos
- [x] Probe de memória (RAM, armazenamento, CPU) e classificação do catálogo
- [x] Catálogo inicial com dados verificados no Hugging Face
- [x] Ícone e logo próprios (script reprodutível)
- [x] Workflow GitHub Actions (Rust + NDK + cargo-apk → artifact APK)
- [ ] Primeiro APK compilado e instalado no aparelho

## Fase 1 — Motor local
- [ ] `llama-cpp-2` + build do llama.cpp para Android (cmake/NDK no CI)
- [ ] Leitura do cabeçalho GGUF (contexto nativo, camadas, GQA, chat template)
- [ ] Model manager: download HF com resume + SHA-256 + import local
- [ ] Inferência com `mmap`, KV q8_0/q4_0 automático, flash attention
- [ ] Streaming de tokens na UI + parar/regenerar
- [ ] Persistência do histórico

## Fase 2 — UI completa
- [ ] Refinar layouts/bordas (estilo próprio XCution, inspirado em chat moderno)
- [ ] Seletor de modelo inline, status de download, aviso de memória
- [ ] Ajustes de geração (temperatura, top-p, sistema)
- [ ] Exportar conversas (JSON/MD)

## Fase 3 — Skills, plugins, MCP
- [ ] Skill Master: política injetada antes de qualquer resposta + gate de ferramentas
- [ ] Instalador da skill enviada pelo usuário (pacote versionado)
- [ ] Plugins locais em Rust (trait) e/ou WASM
- [ ] Servidor MCP local em 127.0.0.1
- [ ] Biblioteca: indexação local de documentos

## Fase 4 — Catálogo e release
- [ ] Verificar todos os repos GGUF e fixar SHA-256
- [ ] Testes em aparelhos de 4/8/12/16 GB
- [ ] Release assinado (keystore do projeto)
- [ ] Documentação de licenças dos modelos
