//! Preferências persistidas em `data_dir/settings.json`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Tema de fundo do app
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
    Auto,
}

impl Default for ThemeMode {
    fn default() -> Self { ThemeMode::Dark }
}

/// Limite máximo de linhas para as instruções personalizadas do usuário.
pub const MAX_INSTRUCTION_LINES: usize = 50_000;

/// Conta linhas lógicas (separadas por `\n`). Texto vazio = 0 linhas.
pub fn count_lines(text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        text.split('\n').count()
    }
}

/// Corta o texto para no máximo `max_lines` linhas. Retorna `(texto, foi_cortado)`.
pub fn clamp_lines(text: &str, max_lines: usize) -> (String, bool) {
    if count_lines(text) <= max_lines {
        return (text.to_string(), false);
    }
    let mut out = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i >= max_lines {
            break;
        }
        if i > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    (out, true)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpExternalServer {
    pub name: String,
    pub url: String,
    pub tools: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub accent: String,
    pub font_scale: f32,
    pub compact: bool,
    pub theme_mode: ThemeMode,
    pub kv_pref: String, // "auto" | "q8" | "q4" | "f16"
    pub temp: f32,
    pub top_p: f32,
    pub top_k: i32,
    pub repeat_penalty: f32,
    pub max_tokens: i32, // 0 = até o fim do contexto nativo
    pub tools_enabled: bool,
    /// Instruções personalizadas do usuário (até 50.000 linhas).
    pub system_prompt: String,
    pub threads: usize, // 0 = automático
    pub mcp_enabled: bool,
    pub mcp_port: u16,
    pub last_model: Option<String>,
    /// ids de skills instaladas desativadas pelo usuário.
    pub disabled_skills: Vec<String>,
    /// Modo Full Power: respostas mais elaboradas, raciocínio mais profundo.
    pub full_power: bool,
    /// Controle interno: skills do pacote SKW já semeadas como desativadas.
    pub bundled_skills_seeded: bool,
    /// Servidores MCP externos configurados pelo usuário.
    pub mcp_external_servers: Vec<McpExternalServer>,
    /// Notifica quando o modelo termina de responder (útil com o app em
    /// segundo plano). Ligado por padrão; o usuário pode desligar aqui.
    pub notifications_enabled: bool,
    /// Controle interno: já pedimos POST_NOTIFICATIONS (API 33+) uma vez.
    pub notif_perm_requested: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            accent: "crimson".into(),
            font_scale: 1.0,
            compact: false,
            theme_mode: ThemeMode::default(),
            kv_pref: "auto".into(),
            temp: 0.7,
            top_p: 0.9,
            top_k: 40,
            repeat_penalty: 1.1,
            max_tokens: 0,
            tools_enabled: true,
            system_prompt: String::new(),
            threads: 0,
            mcp_enabled: false,
            mcp_port: 7827,
            last_model: None,
            disabled_skills: Vec::new(),
            full_power: false,
            bundled_skills_seeded: false,
            mcp_external_servers: Vec::new(),
            notifications_enabled: true,
            notif_perm_requested: false,
        }
    }
}

impl Settings {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("settings.json");
        let mut s = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                log::warn!("settings.json invalido: {e}");
                Settings::default()
            }),
            Err(_) => Settings::default(),
        };
        let (capped, cut) = clamp_lines(&s.system_prompt, MAX_INSTRUCTION_LINES);
        if cut {
            log::warn!("instruções personalizadas excediam {MAX_INSTRUCTION_LINES} linhas; cortando");
            s.system_prompt = capped;
        }
        s
    }

    pub fn save(&self, data_dir: &Path) {
        let path = data_dir.join("settings.json");
        match serde_json::to_string_pretty(self) {
            Ok(text) => {
                if let Err(e) = fs::write(&path, text) {
                    log::warn!("falha ao salvar settings.json: {e}");
                }
            }
            Err(e) => log::warn!("falha ao serializar settings: {e}"),
        }
    }

    pub fn kv_pref_label(&self) -> &'static str {
        match self.kv_pref.as_str() {
            "q8" => "Sempre q8_0",
            "q4" => "Sempre q4_0",
            "f16" => "Sempre f16",
            _ => "Auto (q8 → q4)",
        }
    }

    pub fn cycle_kv_pref(&mut self) {
        self.kv_pref = match self.kv_pref.as_str() {
            "auto" => "q8".into(),
            "q8" => "q4".into(),
            "q4" => "f16".into(),
            _ => "auto".into(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_count_and_clamp() {
        assert_eq!(count_lines(""), 0);
        assert_eq!(count_lines("a"), 1);
        assert_eq!(count_lines("a\nb\nc"), 3);
        let big = "x\n".repeat(5) + "y";
        assert_eq!(count_lines(&big), 6);
        let (out, cut) = clamp_lines(&big, 3);
        assert!(cut);
        assert_eq!(count_lines(&out), 3);
        assert_eq!(out, "x\nx\nx");
        let (same, cut2) = clamp_lines("a\nb", 3);
        assert!(!cut2);
        assert_eq!(same, "a\nb");
        let (capped, cut3) = clamp_lines(&"a\n".repeat(MAX_INSTRUCTION_LINES + 10), MAX_INSTRUCTION_LINES);
        assert!(cut3);
        assert!(count_lines(&capped) <= MAX_INSTRUCTION_LINES);
    }
}
