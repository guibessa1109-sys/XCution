//! Servidor MCP (Model Context Protocol) local do XCution.
//!
//! HTTP + JSON-RPC 2.0 em `127.0.0.1:<porta>` (padrão 7827), sem autenticação
//! remota e sem exposição externa. Métodos: `initialize`, `ping`,
//! `tools/list`, `tools/call`. Tools: as ferramentas locais permitidas pela
//! política ativa + `xcution.chat.complete`, `xcution.models.list`,
//! `xcution.library.search`, `xcution.skills.list`.

use crate::catalog::Catalog;
use crate::device::DeviceProfile;
use crate::engine::{EngineClient, GenParams};
use crate::library::Library;
use crate::models::ModelStore;
use crate::settings::Settings;
use crate::skills::{SkillBook, ToolsPolicy};
use crate::tools::{self, ToolCtx, TOOL_DEFS};
use serde_json::{json, Value};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const PROTOCOL_VERSION: &str = "2025-03-26";

#[derive(Clone)]
pub struct McpState {
    pub data_dir: PathBuf,
    pub profile: DeviceProfile,
    pub catalog: Catalog,
    pub settings: Settings,
    pub policy: ToolsPolicy,
    pub engine: Option<EngineClient>,
    pub loaded_model: Option<String>,
}

pub struct McpServer {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    pub port: u16,
    pub bound: bool,
    pub last_error: Option<String>,
}

impl McpServer {
    pub fn stopped(port: u16) -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(true)),
            handle: None,
            port,
            bound: false,
            last_error: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.bound
            && self
                .handle
                .as_ref()
                .map(|h| !h.is_finished())
                .unwrap_or(false)
    }

    pub fn start(port: u16, state: Arc<Mutex<McpState>>) -> Self {
        let addr = format!("127.0.0.1:{port}");
        let server = match tiny_http::Server::http(addr.as_str()) {
            Ok(s) => s,
            Err(e) => {
                return Self {
                    stop: Arc::new(AtomicBool::new(true)),
                    handle: None,
                    port,
                    bound: false,
                    last_error: Some(format!("não foi possível abrir 127.0.0.1:{port}: {e}")),
                };
            }
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let handle = std::thread::Builder::new()
            .name("xcution-mcp".into())
            .spawn(move || {
                while !stop_thread.load(Ordering::Relaxed) {
                    match server.recv_timeout(Duration::from_millis(250)) {
                        Ok(Some(mut request)) => {
                            let method = request.method().as_str().to_uppercase();
                            if method != "POST" {
                                let body = json!({
                                    "name": "xcution-local-mcp",
                                    "protocol": PROTOCOL_VERSION,
                                    "http": "POST JSON-RPC 2.0",
                                    "endpoint": format!("http://127.0.0.1:{port}/"),
                                })
                                .to_string();
                                let _ = request.respond(json_response(body, 200));
                                continue;
                            }
                            let mut body = String::new();
                            {
                                let reader = request.as_reader();
                                let mut limited = reader.take(2 * 1024 * 1024);
                                if limited.read_to_string(&mut body).is_err() {
                                    let _ = request.respond(json_response(
                                        rpc_error(Value::Null, -32700, "corpo inválido").to_string(),
                                        200,
                                    ));
                                    continue;
                                }
                            }
                            let parsed: Result<Value, _> = serde_json::from_str(&body);
                            let resp = match parsed {
                                Ok(req) => handle_rpc(&req, &state),
                                Err(_) => Some(rpc_error(Value::Null, -32700, "JSON inválido")),
                            };
                            match resp {
                                Some(v) => {
                                    let _ = request.respond(json_response(v.to_string(), 200));
                                }
                                None => {
                                    let _ = request.respond(tiny_http::Response::empty(202));
                                }
                            }
                        }
                        Ok(None) => continue,
                        Err(_) => break,
                    }
                }
            })
            .ok();
        let bound = handle.is_some();
        Self {
            stop,
            handle,
            port,
            bound,
            last_error: if bound {
                None
            } else {
                Some("falha ao iniciar a thread do MCP".into())
            },
        }
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.bound = false;
    }
}

impl Drop for McpServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn json_response(body: String, status: u16) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    use tiny_http::Header;
    let mut resp = tiny_http::Response::from_string(body).with_status_code(status);
    if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]) {
        resp = resp.with_header(h);
    }
    if let Ok(h) = Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]) {
        resp = resp.with_header(h);
    }
    resp
}

fn rpc_result(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// Trata uma mensagem JSON-RPC. Retorna None para notificações (sem id).
pub fn handle_rpc(req: &Value, state: &Arc<Mutex<McpState>>) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    if id.is_none() {
        // Notificação (ex.: notifications/initialized) — não respondemos.
        return None;
    }
    let id = id.unwrap_or(Value::Null);
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => {
            let client_version = params
                .get("protocolVersion")
                .and_then(|v| v.as_str())
                .unwrap_or(PROTOCOL_VERSION);
            Ok(json!({
                "protocolVersion": if client_version.is_empty() { PROTOCOL_VERSION } else { client_version },
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "xcution-local-mcp",
                    "version": env!("CARGO_PKG_VERSION"),
                },
                "instructions": "Servidor MCP local do XCution. Tudo roda no aparelho; sem nuvem."
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": list_tools(state) })),
        "tools/call" => call_tool(&params, state),
        "resources/list" => Ok(json!({ "resources": [] })),
        "prompts/list" => Ok(json!({ "prompts": [] })),
        other => Err((-32601, format!("método não encontrado: {other}"))),
    };
    Some(match result {
        Ok(r) => rpc_result(id, r),
        Err((code, msg)) => rpc_error(id, code, &msg),
    })
}

fn schema_of(def: &tools::ToolDef) -> Value {
    serde_json::from_str(def.params_schema).unwrap_or_else(|_| json!({"type": "object"}))
}

fn list_tools(state: &Arc<Mutex<McpState>>) -> Vec<Value> {
    let st = match state.lock() {
        Ok(g) => g.clone(),
        Err(p) => p.into_inner().clone(),
    };
    let mut out = Vec::new();
    for def in TOOL_DEFS {
        if st.policy.allows(def.name) {
            out.push(json!({
                "name": def.name,
                "description": def.description,
                "inputSchema": schema_of(def),
            }));
        }
    }
    out.push(json!({
        "name": "xcution.chat.complete",
        "description": "Roda uma inferência no modelo local carregado do XCution e retorna o texto gerado. Sem nuvem.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "prompt": {"type": "string", "description": "Mensagem do usuário"},
                "system": {"type": "string", "description": "Instrução de sistema adicional (opcional)"},
                "max_tokens": {"type": "integer", "description": "Máximo de tokens gerados (padrão 512; 0 = até o fim do contexto)"}
            },
            "required": ["prompt"]
        }
    }));
    out.push(json!({
        "name": "xcution.models.list",
        "description": "Lista os modelos do catálogo com status de memória e se estão baixados.",
        "inputSchema": {"type": "object", "properties": {}}
    }));
    out.push(json!({
        "name": "xcution.library.search",
        "description": "Busca full-text nas notas e arquivos de texto da Biblioteca local.",
        "inputSchema": {
            "type": "object",
            "properties": {"query": {"type": "string"}},
            "required": ["query"]
        }
    }));
    out.push(json!({
        "name": "xcution.skills.list",
        "description": "Lista as skills instaladas, prioridade e se estão ativas (inclui a Skill Master).",
        "inputSchema": {"type": "object", "properties": {}}
    }));
    out
}

fn call_tool(
    params: &Value,
    state: &Arc<Mutex<McpState>>,
) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or((-32602, "params.name obrigatório".to_string()))?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let st = match state.lock() {
        Ok(g) => g.clone(),
        Err(p) => p.into_inner().clone(),
    };
    let ctx = ToolCtx {
        data_dir: &st.data_dir,
        profile: &st.profile,
        catalog: &st.catalog,
    };

    let outcome: Result<String, String> = if tools::find_def(name).is_some() {
        tools::execute(name, &args, &ctx, &st.policy)
    } else {
        match name {
            "xcution.chat.complete" => mcp_chat_complete(&args, &st),
            "xcution.models.list" => Ok(mcp_models_list(&st)),
            "xcution.library.search" => mcp_library_search(&args, &st),
            "xcution.skills.list" => Ok(mcp_skills_list(&st)),
            other => return Err((-32602, format!("ferramenta desconhecida: {other}"))),
        }
    };

    let (text, is_error) = match outcome {
        Ok(t) => (t, false),
        Err(e) => (e, true),
    };
    Ok(json!({
        "content": [ { "type": "text", "text": text } ],
        "isError": is_error
    }))
}

fn mcp_chat_complete(args: &Value, st: &McpState) -> Result<String, String> {
    let prompt = args
        .get("prompt")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "argumento 'prompt' obrigatório".to_string())?;
    let engine = st
        .engine
        .as_ref()
        .ok_or_else(|| "motor local indisponível".to_string())?;
    if st.loaded_model.is_none() {
        return Err("nenhum modelo carregado no XCution (abra o app e carregue um modelo)".into());
    }
    let extra_system = args
        .get("system")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let mut system = String::new();
    if !extra_system.is_empty() {
        system.push_str(&extra_system);
        system.push_str("\n\n");
    }
    let book = SkillBook::load(&st.data_dir);
    let base = book.build_system_prompt(&st.settings, None);
    system.push_str(&base);

    let max_tokens = args
        .get("max_tokens")
        .and_then(|v| v.as_i64())
        .map(|v| v.clamp(0, 8192) as i32)
        .unwrap_or(512);
    let messages = vec![
        ("system".to_string(), system),
        ("user".to_string(), prompt),
    ];
    let params = GenParams {
        max_tokens,
        ..GenParams::default()
    };
    engine.complete(messages, params, Duration::from_secs(300))
}

fn mcp_models_list(st: &McpState) -> String {
    let store = ModelStore::load(&st.data_dir, &st.catalog);
    let items: Vec<Value> = st
        .catalog
        .models
        .iter()
        .map(|m| {
            let local = store.find(&m.id);
            let status = st
                .catalog
                .status_for_gguf(m, &st.profile, local.map(|l| &l.info));
            json!({
                "id": m.id,
                "family": m.family,
                "name": m.name,
                "params_b": m.params_b,
                "quant": m.quant,
                "size_gb": m.size_gb,
                "context_native": m.context_native,
                "status": status.label(),
                "pc_only": status == crate::catalog::ModelStatus::PcOnly,
                "downloadable": m.downloadable(),
                "downloaded": local.is_some(),
                "downloaded_path": local.map(|l| l.path.display().to_string()),
            })
        })
        .collect();
    serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".into())
}

fn mcp_library_search(args: &Value, st: &McpState) -> Result<String, String> {
    let query = args
        .get("query")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "argumento 'query' obrigatório".to_string())?;
    let lib = Library::load(&st.data_dir);
    let hits: Vec<Value> = lib
        .search(&query)
        .into_iter()
        .take(20)
        .map(|h| {
            json!({
                "kind": h.kind,
                "title": h.title,
                "snippet": h.snippet,
                "note_id": h.note_id,
            })
        })
        .collect();
    Ok(serde_json::to_string_pretty(&hits).unwrap_or_else(|_| "[]".into()))
}

fn mcp_skills_list(st: &McpState) -> String {
    let book = SkillBook::load(&st.data_dir);
    let active: Vec<&str> = book
        .active_skills(&st.settings)
        .iter()
        .map(|s| s.meta.id.as_str())
        .collect();
    let items: Vec<Value> = book
        .skills
        .iter()
        .map(|s| {
            json!({
                "id": s.meta.id,
                "name": s.meta.name,
                "version": s.meta.version,
                "priority": s.meta.priority,
                "active": active.contains(&s.meta.id.as_str()),
                "embedded": s.embedded,
                "placeholder": s.meta.placeholder,
                "tools_allow": s.meta.tools_allow,
            })
        })
        .collect();
    serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state() -> Arc<Mutex<McpState>> {
        Arc::new(Mutex::new(McpState {
            data_dir: PathBuf::from("/data/data/com.termux/files/usr/tmp/opencode/xc_mcp_test"),
            profile: DeviceProfile::probe(),
            catalog: Catalog::load(),
            settings: Settings::default(),
            policy: ToolsPolicy { allowed: None },
            engine: None,
            loaded_model: None,
        }))
    }

    #[test]
    fn initialize_and_list_tools() {
        let st = test_state();
        let init = handle_rpc(
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}),
            &st,
        )
        .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "xcution-local-mcp");
        assert!(handle_rpc(
            &json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            &st
        )
        .is_none());
        let list = handle_rpc(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}), &st).unwrap();
        let names: Vec<String> = list["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        assert!(names.contains(&"calculadora".to_string()));
        assert!(names.contains(&"xcution.chat.complete".to_string()));
        assert!(names.contains(&"xcution.models.list".to_string()));
    }

    #[test]
    fn call_calculator_tool() {
        let st = test_state();
        let resp = handle_rpc(
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"calculadora","arguments":{"expressao":"6*7"}}}),
            &st,
        )
        .unwrap();
        assert_eq!(resp["result"]["isError"], false);
        assert_eq!(resp["result"]["content"][0]["text"], "42");
    }

    #[test]
    fn models_list_tool_returns_catalog() {
        let st = test_state();
        let resp = handle_rpc(
            &json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"xcution.models.list","arguments":{}}}),
            &st,
        )
        .unwrap();
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        let parsed: Value = serde_json::from_str(text).unwrap();
        assert_eq!(parsed.as_array().unwrap().len(), st.lock().unwrap().catalog.models.len());
    }

    #[test]
    fn unknown_method_error() {
        let st = test_state();
        let resp = handle_rpc(&json!({"jsonrpc":"2.0","id":9,"method":"nope"}), &st).unwrap();
        assert_eq!(resp["error"]["code"], -32601);
    }
}
