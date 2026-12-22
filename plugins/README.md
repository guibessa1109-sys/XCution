# Plugins

Ferramentas locais que o modelo pode chamar (com aprovação do usuário e da Skill Master).

## Modelo planejado (Fase 3)

```rust
pub trait Plugin: Send + Sync {
    fn id(&self) -> &str;
    fn description(&self) -> &str;
    /// JSON Schema dos argumentos (para function calling / MCP tools)
    fn schema(&self) -> serde_json::Value;
    fn run(&self, args: serde_json::Value) -> Result<serde_json::Value, String>;
}
```

- **Nativos (Rust)**: compilados no app — ex.: calculadora, leitura de arquivos escolhidos pelo usuário, notas, busca na Biblioteca.
- **WASM (fase posterior)**: plugins de terceiros isolados em sandbox de capacidades (sem rede por padrão).
- **MCP**: ferramentas expostas por servidores MCP locais entram no mesmo registro.

Cada plugin declara `tool_id`, e a Skill Master decide se ele está exposto naquela sessão.
