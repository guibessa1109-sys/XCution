# Especificação de funcionalidades

> Status v0.4: implementados — chat com streaming/parar/regenerar/copiar,
> trabalhos, catálogo + download HF (resume/SHA-256), GGUF header real, skills
> com gate em Rust, 5 ferramentas nativas, servidor MCP local, biblioteca
> (notas + arquivos), personalizar (acento/fonte/densidade/prompt), export
> JSON/MD. Pendentes — SAF para importar `.gguf`, RAG/embeddings, mmproj/visão,
> plugins WASM, cliente MCP externo, geração de imagens.

## 1. Chat local
- Conversa com o modelo GGUF selecionado, streaming de tokens, parar/regenerar/editar.
- Contexto nativo do modelo preservado; medidor de uso de contexto mostra tokens usados / nativos e a pegada de KV.
- Sem conta, sem API key, sem backend.

## 2. Trabalhos
- Tarefas longas com etapas planejadas, uso de ferramentas locais e checkpoints.
- Cada trabalho guarda histórico próprio, modelo usado e arquivos gerados.

## 3. Modelos
- **Gerenciar modelos**: catálogo completo (`catalog/models.json`), agrupado por família, com probe de memória em tempo real.
- **Baixados**: lista de GGUF presentes no aparelho (baixados ou importados), com tamanho, hash e opção de remover.
- Download do Hugging Face com retomada (Range), barra de progresso e verificação de tamanho/SHA-256.
- Importação de `.gguf` local via seletor de arquivo (SAF).
- Regra de memória:
  - `RODA`: pegada com KV q4 ≤ 65% da RAM total.
  - `APERTADO`: ≤ 125% (usa swap, avisa lentidão).
  - `NÃO CABE AQUI`: não selecionável neste aparelho.
  - `REQUER PC`: > 40B parâmetros, ativos > 40B ou arquivo > 30 GB — visível, desabilitado em qualquer celular.

## 4. Skills e Skill Master
- Skills são pacotes versionados (`skills/<id>/skill.json` + `INSTRUCTIONS.md` + recursos opcionais).
- **Skill Master** é a skill de maior prioridade: o texto dela é injetado antes de qualquer system prompt e antes de qualquer requisição; tools só são expostas conforme a política.
- O usuário enviará a skill "Skill Master" definitiva; o repositório reserva `skills/skill-master/` para recebê-la.
- Limite declarado: guardrail de prompt + gate de ferramentas em Rust (não é sandbox criptográfico).

## 5. Plugins
- Ferramentas locais: trait Rust (`Plugin`) com nome, descrição, schema JSON de entrada e execução.
- Futuro: plugins WASM (wasmtime/wasmi) com permissões declaradas.
- Instalação/remoção pela tela Plugins; cada plugin declara quais tools expõe.

## 6. MCP
- Servidor MCP local em `127.0.0.1` (stdio e/ou HTTP+SSE) expondo as ferramentas do XCution para clientes locais e consumindo servidores MCP configurados.
- Nenhuma conexão externa por padrão; tudo em loopback.

## 7. Biblioteca
- Indexação local de documentos (txt, md, pdf, código) com busca full-text e futura busca semântica via embeddings locais (llama.cpp embedding).
- RAG opcional sobre os arquivos do usuário, com citação de fonte.

## 8. Imagens
- Anexar imagens no chat (modelos com visão via `mmproj` quando suportado).
- Visualizador de imagens geradas/extraídas; geração de imagem local fica para fase posterior (requer modelo de difusão leve).

## 9. Personalizar
- Densidade da UI, cor de destaque, tamanho de fonte, prompts de sistema padrão.

## 10. Dados
- Histórico local em JSON por conversa; exportação JSON/MD; limpeza seletiva.
- Nada sai do aparelho.
