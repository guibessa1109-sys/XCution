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
- Permissão Android: apenas `INTERNET` (download de modelos). `usesCleartextTraffic=false`.

## Skill Master

A skill enviada pelo usuário será aplicada como **camada de política** antes de qualquer requisição ao modelo:

1. A skill é carregada e validada (schema, versão, hash).
2. O texto da política é injetado como mensagem de sistema de maior prioridade.
3. Ferramentas/plugins só são expostos se a política permitir.
4. A saída pode passar por filtros declarados na skill.

**Limite honesto**: isso é um guardrail de prompt, não um sandbox criptográfico. Modelos podem ser induzidos a ignorar instruções; por isso o gate de ferramentas fica no código Rust (fora do modelo), e não só no prompt.

## Modelos e arquivos

- GGUF é lido com parser próprio e limites de tamanho/tipos antes de mapear.
- Caminhos de importação local são normalizados; nada é executado a partir do arquivo do modelo.
- Sem `unsafe` fora do necessário para `statvfs` e a FFI do llama.cpp.

## Build

- Build reproduzível no GitHub Actions com toolchain fixada.
- Sem segredos no repositório; keystore de release fica fora do git (`.gitignore`).
- Dependências Rust auditáveis (`cargo audit` na Fase 4).
