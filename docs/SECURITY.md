# Segurança e privacidade

## Princípios

- **Local-first**: nenhuma mensagem, prompt ou arquivo sai do aparelho.
- **Sem contas**: nenhum login, e-mail ou token.
- **Sem API keys**: nenhum provedor externo.
- **Sem backend**: o app não tem servidor; a rede só é usada para baixar GGUF do Hugging Face (quando o usuário pede) e nada mais.
- **Sem telemetria**: nenhum analytics, crash reporter ou rastreamento.

## Superfície de rede

- Download de modelos: HTTPS para `huggingface.co` (repos públicos, `resolve/main`).
- Verificação de integridade: SHA-256 fixado no catálogo (Fase 4) ou calculado no primeiro download e conferido em re-downloads.
- Nenhum upload. Nenhuma chamada em background.
- Permissões Android: `INTERNET` (download de modelos, `usesCleartextTraffic=false`); `MANAGE_EXTERNAL_STORAGE`/`READ_EXTERNAL_STORAGE` (importar `.gguf` e anexar qualquer arquivo do aparelho); `READ_MEDIA_VIDEO`/`READ_MEDIA_AUDIO` (anexar vídeo/áudio em API 33+ sem precisar da permissão de armazenamento completa); `POST_NOTIFICATIONS` (API 33+, avisar quando o modelo termina de responder — desligável nas configurações). Nenhuma permissão de localização, contatos, câmera, microfone ou telefonia.

## Skill Master (implementado)

A Skill Master é aplicada como **camada de política** antes de qualquer requisição ao modelo:

1. A skill é carregada e validada (`skill.json` parseado; instruções obrigatórias; sem path traversal no arquivo de instruções).
2. O texto da política é injetado no prompt de sistema com prioridade máxima (antes do prompt do usuário e de outras skills).
3. Ferramentas só são expostas se a política permitir — a política efetiva é a **interseção** das `tools_allow` das skills ativas + `tools_enabled`.
4. O gate é executado em Rust (`tools::execute` recusa antes de qualquer efeito colateral), e o mesmo gate vale para o servidor MCP local.

**Limite honesto**: a injeção de política é um guardrail de prompt, não um sandbox criptográfico — o modelo pode, em tese, ser induzido a ignorar instruções. Por isso as *ações* (executar ferramenta, excluir nota, etc.) ficam atrás de código Rust que não depende de o modelo obedecer.

## Modelos e arquivos

- GGUF é lido com parser próprio e limites de tamanho/tipos antes de mapear.
- Caminhos de importação local são normalizados; nada é executado a partir do arquivo do modelo.
- Sem `unsafe` fora do necessário para `statvfs` e a FFI do llama.cpp.

## Build

- Build reproduzível no GitHub Actions com toolchain fixada.
- Sem segredos no repositório; keystore de release fica fora do git (`.gitignore`).
- Dependências Rust auditáveis (`cargo audit` na Fase 4).
