//! Preferências persistidas em `data_dir/settings.json`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub accent: String,
    pub font_scale: f32,
    pub compact: bool,
    pub skill_master: bool,
    pub kv_pref: String, // "auto" | "q8" | "q4" | "f16"
    pub temp: f32,
    pub top_p: f32,
    pub top_k: i32,
    pub repeat_penalty: f32,
    pub max_tokens: i32, // 0 = até o fim do contexto nativo
    pub tools_enabled: bool,
    pub system_prompt: String,
    pub threads: usize, // 0 = automático
    pub mcp_enabled: bool,
    pub mcp_port: u16,
    pub last_model: Option<String>,
    /// ids de skills instaladas desativadas pelo usuário.
    pub disabled_skills: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            accent: "crimson".into(),
            font_scale: 1.0,
            compact: false,
            skill_master: true,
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
        }
    }
}

impl Settings {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("settings.json");
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                log::warn!("settings.json invalido: {e}");
                Settings::default()
            }),
            Err(_) => Settings::default(),
        }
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
