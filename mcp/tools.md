# Tools MCP do XCution (implementadas)

Servidor local: `http://127.0.0.1:7827/` (porta configurável), JSON-RPC 2.0 via
POST. Métodos: `initialize`, `ping`, `tools/list`, `tools/call`,
`resources/list`, `prompts/list`. Notificações (sem `id`) respondem `202`.

## Tools nativas (gate de política se aplica)

Só aparecem em `tools/list` se a política ativa (Skill Master + skills +
configurações) permitir. Executadas por `tools::execute` em Rust puro, sem rede.

| Tool | Args | O que faz |
|---|---|---|
| `calculadora` | `expressao: string` | Avalia expressão aritmética própria (parser, sem eval): `+ - * / % ^`, parênteses, `sqrt abs sin cos tan asin acos atan ln log log2 exp floor ceil round`, constantes `pi e tau`. |
| `notas` | `acao: listar\|criar\|ler\|excluir\|buscar`, `titulo`, `texto`, `id`, `consulta` | CRUD + busca nas notas da Biblioteca local. |
| `hora` | — | Data/hora atual (UTC-3 e UTC). |
| `biblioteca_buscar` | `consulta: string` | Busca full-text (AND, case-insensitive) em notas e arquivos; até 5 trechos. |
| `dispositivo_info` | — | RAM, armazenamento, núcleos, arquitetura e modelos GGUF baixados. |

## Tools do XCution

| Tool | Args | O que faz |
|---|---|---|
| `xcution.chat.complete` | `prompt: string`, `system?: string`, `max_tokens?: int` | Inferência one-shot no modelo já carregado no app (via `EngineClient::complete`). Erra se nenhum modelo estiver carregado. |
| `xcution.models.list` | — | JSON com os 19 modelos do catálogo: status de memória, se é PC-only, se é baixável e se está baixado. |
| `xcution.library.search` | `query: string` | Busca full-text na Biblioteca; JSON com até 20 hits. |
| `xcution.skills.list` | — | JSON com skills instaladas, prioridade, se estão ativas e `tools_allow`. |

## Exemplo

```bash
curl -s -X POST http://127.0.0.1:7827/ \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"calculadora","arguments":{"expressao":"(2+3)*sqrt(16)"}}}'
# → {"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"20"}],"isError":false}}
```

Erros de ferramenta voltam como `result.isError = true` com a mensagem em
`content[0].text` (não como erro JSON-RPC), para o cliente MCP distinguir
"tool falhou" de "protocolo falhou".