# Plugins

Ferramentas locais que o modelo pode chamar, sempre passando pelo gate de
política (Skill Master + skills ativas + configurações) antes de executar.

## Implementado (v0.4) — ferramentas nativas em Rust (`src/tools.rs`)

| Tool | Função |
|---|---|
| `calculadora` | Parser aritmético próprio (sem eval): operadores, funções e constantes. |
| `notas` | CRUD + busca nas notas da Biblioteca local. |
| `hora` | Data/hora atual (UTC-3 e UTC). |
| `biblioteca_buscar` | Busca full-text em notas e arquivos. |
| `dispositivo_info` | RAM/armazenamento/CPU + modelos GGUF baixados. |

O modelo emite `<tool_call>{"name":"...","arguments":{...}}</tool_call>`;
`extract_tool_calls`/`strip_tool_call_blocks` separam o chamado do texto visível;
`tools::execute` checa a política (`ToolsPolicy::allows`) antes de qualquer
efeito colateral; o resultado volta ao modelo como mensagem de usuário
(`[Resultado da ferramenta]`), com no máximo 3 rodadas por mensagem.

As mesmas ferramentas são expostas pelo servidor MCP local (com o gate de
política aplicado em `tools/list` e `tools/call`).

## Futuro

```rust
pub trait Plugin: Send + Sync {
    fn id(&self) -> &str;
    fn description(&self) -> &str;
    /// JSON Schema dos argumentos (para function calling / MCP tools)
    fn schema(&self) -> serde_json::Value;
    fn run(&self, args: serde_json::Value) -> Result<serde_json::Value, String>;
}
```

- **WASM (fase posterior)**: plugins de terceiros isolados em sandbox de capacidades (sem rede por padrão).
- **Cliente MCP**: ferramentas de servidores MCP configurados (`mcp/servers.json`) entram no mesmo registro e no mesmo gate.

Cada plugin declara `tool_id`, e a Skill Master decide se ele está exposto naquela sessão.
