//! Histórico local de conversas e trabalhos (JSON em `data_dir/chats/`).

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
    System,
    Tool,
}

/// Anexo de uma mensagem (foto ou arquivo do aparelho).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attachment {
    /// "image" ou "file".
    #[serde(default)]
    pub kind: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub size: u64,
}

impl Attachment {
    pub fn is_image(&self) -> bool {
        self.kind == "image"
    }

    pub fn kind_label(&self) -> &'static str {
        if self.is_image() {
            "imagem"
        } else {
            "arquivo"
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub text: String,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

impl Message {
    pub fn new(role: Role, text: impl Into<String>) -> Self {
        Self {
            role,
            text: text.into(),
            created: now(),
            attachments: Vec::new(),
        }
    }

    pub fn with_attachments(mut self, attachments: Vec<Attachment>) -> Self {
        self.attachments = attachments;
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    #[serde(default = "default_kind")]
    pub kind: String, // "chat" | "trabalho"
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub messages: Vec<Message>,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub updated: u64,
}

fn default_kind() -> String {
    "chat".into()
}

impl Conversation {
    pub fn new(kind: &str) -> Self {
        let t = now();
        Self {
            id: format!("c{}-{}", t, (t % 100_000) ^ (std::process::id() as u64 % 9973)),
            title: if kind == "trabalho" {
                "Novo trabalho".into()
            } else {
                "Nova conversa".into()
            },
            kind: kind.into(),
            model_id: None,
            messages: Vec::new(),
            created: t,
            updated: t,
        }
    }

    pub fn refresh_title(&mut self) {
        if let Some(first) = self.messages.iter().find(|m| m.role == Role::User) {
            let clean: String = first.text.split_whitespace().collect::<Vec<_>>().join(" ");
            if !clean.is_empty() {
                let mut title: String = clean.chars().take(42).collect();
                if clean.chars().count() > 42 {
                    title.push('…');
                }
                self.title = title;
            }
        }
    }

    pub fn preview(&self) -> String {
        self.messages
            .iter()
            .rev()
            .find(|m| m.role == Role::Assistant || m.role == Role::User)
            .map(|m| {
                let clean: String = m.text.split_whitespace().collect::<Vec<_>>().join(" ");
                clean.chars().take(70).collect()
            })
            .unwrap_or_default()
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct ChatStore {
    pub dir: PathBuf,
    pub items: Vec<Conversation>,
}

impl ChatStore {
    pub fn load(data_dir: &Path) -> Self {
        let dir = data_dir.join("chats");
        let _ = fs::create_dir_all(&dir);
        let mut items = Vec::new();
        if let Ok(rd) = fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                match fs::read_to_string(&p)
                    .ok()
                    .and_then(|t| serde_json::from_str::<Conversation>(&t).ok())
                {
                    Some(c) => items.push(c),
                    None => log::warn!("chat invalido ignorado: {}", p.display()),
                }
            }
        }
        items.sort_by(|a, b| b.updated.cmp(&a.updated));
        Self { dir, items }
    }

    pub fn save(&mut self, id: &str) {
        if let Some(c) = self.items.iter_mut().find(|c| c.id == id) {
            c.updated = now();
            c.refresh_title();
        }
        let Some(c) = self.items.iter().find(|c| c.id == id) else {
            return;
        };
        if let Ok(text) = serde_json::to_string_pretty(c) {
            let _ = fs::write(self.dir.join(format!("{id}.json")), text);
        }
    }

    pub fn delete(&mut self, id: &str) {
        self.items.retain(|c| c.id != id);
        let _ = fs::remove_file(self.dir.join(format!("{id}.json")));
    }

    pub fn clear(&mut self) {
        self.items.clear();
        if let Ok(rd) = fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("json") {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }

    pub fn upsert(&mut self, conv: Conversation) {
        if let Some(pos) = self.items.iter().position(|c| c.id == conv.id) {
            self.items[pos] = conv;
        } else {
            self.items.insert(0, conv);
        }
        self.items.sort_by(|a, b| b.updated.cmp(&a.updated));
    }

    /// Exporta todas as conversas como JSON e cada uma como Markdown em exports/.
    pub fn export_all(&self, data_dir: &Path) -> Result<PathBuf, String> {
        let dir = data_dir.join("exports");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let all = serde_json::to_string_pretty(&self.items).map_err(|e| e.to_string())?;
        fs::write(dir.join("xcution-conversas.json"), all).map_err(|e| e.to_string())?;
        for c in &self.items {
            let mut md = format!("# {}\n\n_{} • {} msgs_\n\n", c.title, c.kind, c.messages.len());
            for m in &c.messages {
                let who = match m.role {
                    Role::User => "Usuário",
                    Role::Assistant => "XCution",
                    Role::System => "Sistema",
                    Role::Tool => "Ferramenta",
                };
                md.push_str(&format!("**{who}:**\n\n{}\n\n", m.text));
                if !m.attachments.is_empty() {
                    md.push_str("_Anexos:_\n");
                    for a in &m.attachments {
                        md.push_str(&format!("- {} ({}) — `{}`\n", a.name, a.kind_label(), a.path));
                    }
                    md.push('\n');
                }
                md.push_str("---\n\n");
            }
            let safe: String = c
                .id
                .chars()
                .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
                .collect();
            fs::write(dir.join(format!("{safe}.md")), md).map_err(|e| e.to_string())?;
        }
        Ok(dir)
    }
}
