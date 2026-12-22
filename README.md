# XCution

Workspace de IA **100% local** para Android: Rust puro na UI, llama.cpp como motor de inferência (via FFI, com `mmap`), modelos GGUF baixados do Hugging Face ou importados do aparelho.

- **Sem contas** — o app não pede login em lugar nenhum.
- **Sem API keys** — nenhuma chave, nenhum provedor externo.
- **Sem backend** — inferência roda no aparelho; a única rede é o download do GGUF.
- **Sem corte de contexto** — cada modelo usa o contexto nativo declarado no GGUF; o probe de memória mostra o custo do KV cache e avisa quando não cabe.
- **Catálogo com probe de memória** — modelos que não rodam em celular nenhum ficam listados e desabilitados como `REQUER PC`.

## Status

| Fase | Conteúdo | Estado |
|---|---|---|
| 0 | Scaffold Rust + egui + CI + APK de validação | ✅ em andamento |
| 1 | llama.cpp FFI + model manager + downloader HF + probe | ⏳ |
| 2 | UI completa (drawer, settings, chat, logo) | 🟡 shell pronto, polimento pendente |
| 3 | Skills / Skill Master / plugins / MCP local | ⏳ |
| 4 | Catálogo verificado + testes + release | ⏳ |

## Estrutura

```
src/            app Rust (egui + eframe)
catalog/        catálogo de modelos GGUF (models.json)
android/        recursos Android (ícone, assets)
branding/       logo e identidade visual
docs/           arquitetura, roadmap, modelos, segurança, build
spec/           especificação de UI e funcionalidades
skills/         pacotes de skill (Skill Master etc.)
plugins/        plugins locais
mcp/            servidor MCP local (127.0.0.1)
instructions/   prompts de sistema e políticas
libraries/      bibliotecas de apoio / vendor
scripts/        utilitários (geração de ícone etc.)
```

## Build

O APK é compilado no GitHub Actions (`.github/workflows/android.yml`): Rust + Android NDK + `cargo-apk`. O artifact `XCution-apk` aparece na página da run.

## Licença

MIT (código do app). Modelos mantêm as licenças originais (Apache-2.0, Gemma, NVIDIA Open Model License, etc.) — veja `docs/MODELS.md`.
