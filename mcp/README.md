# MCP — Model Context Protocol

O XCution fala MCP em duas direções, sempre em **loopback** (`127.0.0.1`), sem tráfego externo:

1. **Servidor MCP (implementado, `src/mcp.rs`)**: expõe as capacidades do XCution
   (chat local, modelos, biblioteca, skills, ferramentas nativas) para clientes
   MCP no mesmo aparelho. Ative em **Plugins & MCP** no app.
2. **Cliente MCP (futuro)**: conectar a servidores MCP definidos em
   `mcp/servers.json` / `data_dir/mcp/` e registrar as ferramentas delas no
   mesmo gate de política. A API de ferramentas já comporta.

## Transporte (servidor)

- HTTP + JSON-RPC 2.0 em `127.0.0.1:<porta>` (padrão **7827**, configurável).
- Sem autenticação: só escuta em loopback, nada sai do aparelho.
- Métodos: `initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`,
  `prompts/list`. Notificações (ex.: `notifications/initialized`) → `202`.
- Protocolo declarado: `2025-03-26`.

## Estrutura

```
mcp/
  README.md      este documento
  servers.json   servidores locais configurados (vazio por padrão; cliente futuro)
  tools.md       catálogo de tools expostas pelo servidor (implementadas)
```

Nenhum servidor MCP é obrigatório para o app funcionar; o chat local funciona
sem nenhum deles. Se a porta estiver ocupada, o app segue normal e só mostra aviso.