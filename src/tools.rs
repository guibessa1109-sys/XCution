//! Ferramentas locais ("plugins" nativos) do XCution + gate de política.
//!
//! Executam em Rust puro, sem rede. A política efetiva (interseção das skills
//! ativas + `tools_enabled`) é checada em `execute` antes de qualquer ação —
//! o modelo não consegue contornar o gate só pedindo no prompt.

use crate::catalog::Catalog;
use crate::device::DeviceProfile;
use crate::library::{local_datetime, Library};
use crate::models::ModelStore;
use crate::skills::ToolsPolicy;
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    /// Esquema dos argumentos (string JSON, formato JSON Schema simplificado).
    pub params_schema: &'static str,
}

pub const TOOL_DEFS: &[ToolDef] = &[
    ToolDef {
        name: "calculadora",
        description: "Avalia uma expressão aritmética com precisão: + - * / % ^, parênteses, funções sqrt, abs, sin, cos, tan, asin, acos, atan, ln, log, log2, exp, floor, ceil, round e constantes pi, e.",
        params_schema: r#"{"type":"object","properties":{"expressao":{"type":"string","description":"Expressão a calcular, ex.: (2+3)*sqrt(16)"}},"required":["expressao"]}"#,
    },
    ToolDef {
        name: "notas",
        description: "Gerencia as notas da Biblioteca local: listar, criar, ler, excluir ou buscar.",
        params_schema: r#"{"type":"object","properties":{"acao":{"type":"string","enum":["listar","criar","ler","excluir","buscar"]},"titulo":{"type":"string"},"texto":{"type":"string"},"id":{"type":"string"},"consulta":{"type":"string"}},"required":["acao"]}"#,
    },
    ToolDef {
        name: "hora",
        description: "Retorna a data e a hora atuais (horário de Brasília UTC-3 e UTC).",
        params_schema: r#"{"type":"object","properties":{}}"#,
    },
    ToolDef {
        name: "biblioteca_buscar",
        description: "Busca full-text nas notas e arquivos de texto da Biblioteca local e retorna até 5 trechos relevantes.",
        params_schema: r#"{"type":"object","properties":{"consulta":{"type":"string","description":"Termos de busca (todos precisam aparecer)"}},"required":["consulta"]}"#,
    },
    ToolDef {
        name: "dispositivo_info",
        description: "Informações do aparelho (RAM, armazenamento, núcleos, arquitetura) e modelos GGUF baixados.",
        params_schema: r#"{"type":"object","properties":{}}"#,
    },
];

pub fn find_def(name: &str) -> Option<&'static ToolDef> {
    TOOL_DEFS.iter().find(|t| t.name == name)
}

/// Documentação das ferramentas permitidas pela política, para o prompt.
pub fn tool_docs(policy: &ToolsPolicy) -> String {
    let mut out = String::new();
    for def in TOOL_DEFS {
        if policy.allows(def.name) {
            out.push_str(&format!(
                "- {} — {}\n  argumentos (JSON): {}\n",
                def.name, def.description, def.params_schema
            ));
        }
    }
    out
}

pub fn allowed_names(policy: &ToolsPolicy) -> Vec<&'static str> {
    TOOL_DEFS
        .iter()
        .filter(|t| policy.allows(t.name))
        .map(|t| t.name)
        .collect()
}

/// Contexto de execução das ferramentas.
pub struct ToolCtx<'a> {
    pub data_dir: &'a Path,
    pub profile: &'a DeviceProfile,
    pub catalog: &'a Catalog,
}

pub fn execute(name: &str, args: &Value, ctx: &ToolCtx<'_>, policy: &ToolsPolicy) -> Result<String, String> {
    if find_def(name).is_none() {
        return Err(format!("ferramenta desconhecida: {name}"));
    }
    if !policy.allows(name) {
        return Err(format!(
            "ferramenta '{name}' bloqueada pela política ativa (Skill Master / Skills / configurações)"
        ));
    }
    match name {
        "calculadora" => {
            let expr = arg_str(args, "expressao")
                .or_else(|| arg_str(args, "expression"))
                .or_else(|| arg_str(args, "expr"))
                .ok_or_else(|| "argumento 'expressao' obrigatório".to_string())?;
            let v = eval_expr(&expr)?;
            Ok(fmt_num(v))
        }
        "notas" => tool_notas(args, ctx),
        "hora" => {
            let (local, utc, unix) = local_datetime();
            Ok(format!("Local: {local}\nUTC: {utc}\n{unix}"))
        }
        "biblioteca_buscar" => {
            let q = arg_str(args, "consulta")
                .or_else(|| arg_str(args, "query"))
                .or_else(|| arg_str(args, "q"))
                .ok_or_else(|| "argumento 'consulta' obrigatório".to_string())?;
            let lib = Library::load(ctx.data_dir);
            let hits = lib.search(&q);
            if hits.is_empty() {
                return Ok(format!("Nenhum resultado para '{q}' na Biblioteca local."));
            }
            let mut out = String::new();
            for (i, h) in hits.iter().take(5).enumerate() {
                out.push_str(&format!(
                    "{}. [{}] {} — {}\n",
                    i + 1,
                    h.kind,
                    h.title,
                    h.snippet
                ));
            }
            Ok(out)
        }
        "dispositivo_info" => {
            let store = ModelStore::load(ctx.data_dir, ctx.catalog);
            let mut out = format!(
                "RAM total: {:.2} GB (disponível {:.2} GB)\nArmazenamento livre: {:.2} GB de {:.2} GB\nNúcleos: {}\nArquitetura: {}\nModelos GGUF baixados: {}\n",
                ctx.profile.total_ram_gb,
                ctx.profile.available_ram_gb,
                ctx.profile.free_storage_gb,
                ctx.profile.total_storage_gb,
                ctx.profile.cores,
                ctx.profile.arch,
                store.files.len()
            );
            for f in &store.files {
                out.push_str(&format!(
                    "- {} ({:.2} GB, {})\n",
                    f.display_name(ctx.catalog),
                    f.size_bytes as f64 / 1e9,
                    f.info.summary()
                ));
            }
            Ok(out.trim_end().to_string())
        }
        _ => Err(format!("ferramenta não implementada: {name}")),
    }
}

fn arg_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn tool_notas(args: &Value, ctx: &ToolCtx<'_>) -> Result<String, String> {
    let acao = arg_str(args, "acao")
        .or_else(|| arg_str(args, "action"))
        .unwrap_or_else(|| "listar".into())
        .to_lowercase();
    let mut lib = Library::load(ctx.data_dir);
    match acao.as_str() {
        "listar" => {
            if lib.notes.is_empty() {
                return Ok("Nenhuma nota na Biblioteca local.".into());
            }
            let mut out = String::from("Notas na Biblioteca local:\n");
            for n in lib.notes.iter().take(30) {
                let preview: String = n.body.replace('\n', " ").chars().take(80).collect();
                out.push_str(&format!("- [{}] {} — {}\n", n.id, n.title, preview));
            }
            Ok(out.trim_end().to_string())
        }
        "criar" | "adicionar" | "create" => {
            let texto = arg_str(args, "texto")
                .or_else(|| arg_str(args, "body"))
                .or_else(|| arg_str(args, "conteudo"))
                .ok_or_else(|| "argumento 'texto' obrigatório para criar nota".to_string())?;
            let titulo = arg_str(args, "titulo")
                .or_else(|| arg_str(args, "title"))
                .unwrap_or_default();
            let id = lib.add_note(&titulo, &texto)?;
            Ok(format!("Nota criada com id {id}."))
        }
        "ler" | "read" => {
            let id = arg_str(args, "id").ok_or_else(|| "argumento 'id' obrigatório".to_string())?;
            let note = lib
                .get_note(&id)
                .or_else(|| {
                    // Permite buscar pelo título exato se o modelo não souber o id.
                    lib.notes.iter().find(|n| n.title.eq_ignore_ascii_case(&id))
                })
                .ok_or_else(|| format!("nota '{id}' não encontrada"))?;
            let body: String = note.body.chars().take(4000).collect();
            Ok(format!("# {}\n(id {})\n\n{}", note.title, note.id, body))
        }
        "excluir" | "apagar" | "delete" => {
            let id = arg_str(args, "id").ok_or_else(|| "argumento 'id' obrigatório".to_string())?;
            lib.delete_note(&id)?;
            Ok(format!("Nota {id} excluída."))
        }
        "buscar" | "search" => {
            let q = arg_str(args, "consulta")
                .or_else(|| arg_str(args, "query"))
                .or_else(|| arg_str(args, "titulo"))
                .ok_or_else(|| "argumento 'consulta' obrigatório".to_string())?;
            let hits = lib.search(&q);
            if hits.is_empty() {
                return Ok(format!("Nenhuma nota encontrada para '{q}'."));
            }
            let mut out = String::new();
            for h in hits.iter().take(10) {
                out.push_str(&format!(
                    "- [{}] {} — {}\n",
                    h.note_id.as_deref().unwrap_or("-"),
                    h.title,
                    h.snippet
                ));
            }
            Ok(out.trim_end().to_string())
        }
        other => Err(format!(
            "ação desconhecida '{other}' (use listar, criar, ler, excluir ou buscar)"
        )),
    }
}

// ---------------------------------------------------------------------------
// Chamadas de ferramenta no texto do modelo
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub name: String,
    pub arguments: Value,
}

#[derive(Deserialize)]
struct RawCall {
    #[serde(alias = "tool", alias = "function")]
    name: String,
    #[serde(default, alias = "args", alias = "parameters")]
    arguments: Value,
}

/// Extrai blocos `<tool_call>{...}</tool_call>` do texto do modelo.
pub fn extract_tool_calls(text: &str) -> Vec<ToolCall> {
    const OPEN: &str = "<tool_call>";
    const CLOSE: &str = "</tool_call>";
    let mut calls = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        let after = &rest[start + OPEN.len()..];
        match after.find(CLOSE) {
            Some(end) => {
                if let Some(call) = parse_tool_call(&after[..end]) {
                    calls.push(call);
                }
                rest = &after[end + CLOSE.len()..];
            }
            None => {
                // Bloco sem fechamento (ex.: limite de tokens): tenta interpretar
                // o final se for um JSON completo.
                if let Some(call) = parse_tool_call(after) {
                    calls.push(call);
                }
                break;
            }
        }
    }
    calls
}

fn parse_tool_call(inner: &str) -> Option<ToolCall> {
    let mut s = inner.trim();
    if let Some(stripped) = s.strip_prefix("```json") {
        s = stripped;
    } else if let Some(stripped) = s.strip_prefix("```") {
        s = stripped;
    }
    if let Some(stripped) = s.strip_suffix("```") {
        s = stripped;
    }
    let s = s.trim();
    let s = match (s.find('{'), s.rfind('}')) {
        (Some(a), Some(b)) if b > a => &s[a..=b],
        _ => s,
    };
    let raw: RawCall = serde_json::from_str(s).ok()?;
    let name = raw.name.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let arguments = match raw.arguments {
        Value::Null => Value::Object(serde_json::Map::new()),
        Value::String(text) => {
            let t = text.trim();
            serde_json::from_str::<Value>(t).unwrap_or(Value::Object(serde_json::Map::new()))
        }
        other => other,
    };
    Some(ToolCall { name, arguments })
}

/// Remove os blocos `<tool_call>` do texto exibido ao usuário.
pub fn strip_tool_call_blocks(text: &str) -> String {
    const OPEN: &str = "<tool_call>";
    const CLOSE: &str = "</tool_call>";
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        out.push_str(&rest[..start]);
        let after = &rest[start + OPEN.len()..];
        match after.find(CLOSE) {
            Some(end) => rest = &after[end + CLOSE.len()..],
            None => {
                // Bloco aberto no final: só remove se for um tool call válido.
                if parse_tool_call(after).is_some() {
                    rest = "";
                    break;
                }
                out.push_str(OPEN);
                rest = after;
                break;
            }
        }
    }
    out.push_str(rest);
    let trimmed = out.trim();
    trimmed.to_string()
}

// ---------------------------------------------------------------------------
// Calculadora (parser recursivo, sem eval)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    LP,
    RP,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let save = i;
                i += 1;
                if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                    i += 1;
                }
                let dstart = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if i == dstart {
                    i = save;
                }
            }
            let s: String = chars[start..i].iter().collect();
            let n: f64 = s.parse().map_err(|_| format!("número inválido: {s}"))?;
            out.push(Tok::Num(n));
            continue;
        }
        if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect::<String>().to_lowercase();
            out.push(Tok::Ident(name));
            continue;
        }
        match c {
            '+' | '-' | '*' | '/' | '%' | '^' => {
                out.push(Tok::Op(c));
                i += 1;
            }
            '(' => {
                out.push(Tok::LP);
                i += 1;
            }
            ')' => {
                out.push(Tok::RP);
                i += 1;
            }
            _ => return Err(format!("caractere inválido na expressão: '{c}'")),
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    depth: u32,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        self.depth += 1;
        if self.depth > 64 {
            return Err("expressão aninhada demais".into());
        }
        let mut v = self.parse_term()?;
        loop {
            match self.peek() {
                Some(Tok::Op('+')) => {
                    self.pos += 1;
                    v += self.parse_term()?;
                }
                Some(Tok::Op('-')) => {
                    self.pos += 1;
                    v -= self.parse_term()?;
                }
                _ => break,
            }
        }
        self.depth -= 1;
        Ok(v)
    }

    fn parse_term(&mut self) -> Result<f64, String> {
        let mut v = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(Tok::Op('*')) => {
                    self.pos += 1;
                    v *= self.parse_unary()?;
                }
                Some(Tok::Op('/')) => {
                    self.pos += 1;
                    let d = self.parse_unary()?;
                    if d == 0.0 {
                        return Err("divisão por zero".into());
                    }
                    v /= d;
                }
                Some(Tok::Op('%')) => {
                    self.pos += 1;
                    let d = self.parse_unary()?;
                    if d == 0.0 {
                        return Err("resto por zero".into());
                    }
                    v %= d;
                }
                _ => break,
            }
        }
        Ok(v)
    }

    fn parse_unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.pos += 1;
                Ok(-self.parse_unary()?)
            }
            Some(Tok::Op('+')) => {
                self.pos += 1;
                self.parse_unary()
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<f64, String> {
        let base = self.parse_primary()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.pos += 1;
            let exp = self.parse_unary()?;
            Ok(base.powf(exp))
        } else {
            Ok(base)
        }
    }

    fn parse_primary(&mut self) -> Result<f64, String> {
        let tok = self.peek().cloned().ok_or_else(|| "expressão incompleta".to_string())?;
        match tok {
            Tok::Num(n) => {
                self.pos += 1;
                Ok(n)
            }
            Tok::LP => {
                self.pos += 1;
                let v = self.parse_expr()?;
                match self.peek() {
                    Some(Tok::RP) => {
                        self.pos += 1;
                        Ok(v)
                    }
                    _ => Err("parêntese ')' ausente".into()),
                }
            }
            Tok::Ident(name) => {
                self.pos += 1;
                if let Some(Tok::LP) = self.peek() {
                    self.pos += 1;
                    if self.depth > 60 {
                        return Err("expressão aninhada demais".into());
                    }
                    self.depth += 1;
                    let arg = self.parse_expr()?;
                    self.depth -= 1;
                    match self.peek() {
                        Some(Tok::RP) => {
                            self.pos += 1;
                        }
                        _ => return Err("parêntese ')' ausente na função".into()),
                    }
                    apply_fn(&name, arg)
                } else {
                    match name.as_str() {
                        "pi" => Ok(std::f64::consts::PI),
                        "e" => Ok(std::f64::consts::E),
                        "tau" => Ok(std::f64::consts::TAU),
                        _ => Err(format!("identificador desconhecido: {name}")),
                    }
                }
            }
            Tok::Op(op) => Err(format!("operador inesperado: {op}")),
            Tok::RP => Err("parêntese ')' inesperado".into()),
        }
    }
}

fn apply_fn(name: &str, x: f64) -> Result<f64, String> {
    let v = match name {
        "sqrt" => {
            if x < 0.0 {
                return Err("raiz de número negativo".into());
            }
            x.sqrt()
        }
        "abs" => x.abs(),
        "sin" | "sen" => x.sin(),
        "cos" => x.cos(),
        "tan" => x.tan(),
        "asin" => x.asin(),
        "acos" => x.acos(),
        "atan" => x.atan(),
        "ln" | "loge" => {
            if x <= 0.0 {
                return Err("logaritmo de valor não positivo".into());
            }
            x.ln()
        }
        "log" | "log10" => {
            if x <= 0.0 {
                return Err("logaritmo de valor não positivo".into());
            }
            x.log10()
        }
        "log2" => {
            if x <= 0.0 {
                return Err("logaritmo de valor não positivo".into());
            }
            x.log2()
        }
        "exp" => x.exp(),
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        "round" => x.round(),
        other => return Err(format!("função desconhecida: {other}")),
    };
    Ok(v)
}

/// Avalia uma expressão aritmética com segurança (sem `eval`).
pub fn eval_expr(expr: &str) -> Result<f64, String> {
    let expr = expr.trim();
    if expr.is_empty() {
        return Err("expressão vazia".into());
    }
    if expr.chars().count() > 256 {
        return Err("expressão longa demais (máx. 256 caracteres)".into());
    }
    let toks = tokenize(expr)?;
    let mut p = Parser {
        toks,
        pos: 0,
        depth: 0,
    };
    let v = p.parse_expr()?;
    if p.pos != p.toks.len() {
        return Err("expressão inválida (sobrou texto no final)".into());
    }
    if !v.is_finite() {
        return Err("resultado não finito (divisão por zero ou overflow)".into());
    }
    Ok(v)
}

pub fn fmt_num(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let abs = v.abs();
    if abs >= 1e15 || abs < 1e-9 {
        return format!("{v:e}");
    }
    if (v - v.round()).abs() < 1e-9 && abs < 1e15 {
        return format!("{:.0}", v.round());
    }
    let s = format!("{:.10}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn calculator_basics() {
        assert_eq!(eval_expr("2+3*4").unwrap(), 14.0);
        assert_eq!(eval_expr("(2+3)*4").unwrap(), 20.0);
        assert_eq!(eval_expr("2^10").unwrap(), 1024.0);
        assert_eq!(eval_expr("-3 + 5").unwrap(), 2.0);
        assert_eq!(eval_expr("-2^2").unwrap(), -4.0);
        assert_eq!(eval_expr("2^-1").unwrap(), 0.5);
        assert_eq!(fmt_num(eval_expr("sqrt(16) + 0.5").unwrap()), "4.5");
        assert_eq!(fmt_num(eval_expr("10 % 3").unwrap()), "1");
        assert!(eval_expr("1/0").is_err());
        assert!(eval_expr("2 +").is_err());
        assert!(eval_expr("__import__('os')").is_err());
    }

    #[test]
    fn tool_calls_extract() {
        let text = "Vou calcular.\n<tool_call>{\"name\":\"calculadora\",\"arguments\":{\"expressao\":\"2+2\"}}</tool_call>";
        let calls = extract_tool_calls(text);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].name, "calculadora");
        assert_eq!(calls[0].arguments["expressao"], "2+2");
        assert_eq!(strip_tool_call_blocks(text), "Vou calcular.");
    }

    #[test]
    fn tool_calls_string_arguments() {
        let calls = extract_tool_calls(
            "<tool_call>```json\n{\"name\":\"calculadora\",\"arguments\":\"{\\\"expressao\\\":\\\"3*3\\\"}\"}\n```</tool_call>",
        );
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].arguments["expressao"], "3*3");
    }

    #[test]
    fn gate_blocks_tool() {
        let policy = ToolsPolicy {
            allowed: Some(["notas".to_string()].into_iter().collect()),
        };
        let profile = DeviceProfile::probe();
        let catalog = Catalog::load();
        let ctx = ToolCtx {
            data_dir: Path::new("/data/data/com.termux/files/usr/tmp/opencode/xc_nonexistent"),
            profile: &profile,
            catalog: &catalog,
        };
        let args = json!({"expressao": "2+2"});
        let err = execute("calculadora", &args, &ctx, &policy).unwrap_err();
        assert!(err.contains("bloqueada"));
    }
}
