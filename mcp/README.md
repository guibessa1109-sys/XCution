# MCP — Model Context Protocol

O XCution fala MCP em duas direções, sempre em **loopback** (`127.0.0.1`), sem tráfego externo:

1. **Cliente MCP**: conecta a servidores MCP locais configurados pelo usuário e registra as ferramentas deles no mesmo gate de plugins (Fase 3).
2. **Servidor MCP**: expõe as capacidades do XCution (chat local, modelos baixados, biblioteca, skills) para clientes MCP no mesmo aparelho.

## Transporte

- Fase 3: stdio (processo filho local) e HTTP/SSE em porta alta `127.0.0.1:<porta>` com token local gerado no primeiro uso.

## Estrutura

```
mcp/
  README.md      este documento
  servers.json   servidores locais configurados (vazio por padrão)
  tools.md       catálogo de tools expostas (preenchido na Fase 3)
```

Nenhum servidor MCP é obrigatório para o app funcionar; o chat local funciona sem nenhum deles.
