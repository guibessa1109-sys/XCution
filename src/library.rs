//! Biblioteca local: notas do usuário + arquivos de texto em `data_dir/library/`.
//!
//! Tudo fica no armazenamento privado do app; a busca é full-text simples
//! (case-insensitive, todos os termos) e alimenta a UI e as ferramentas.

use crate::chat::now;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NOTE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub updated: u64,
}

#[derive(Clone, Debug)]
pub struct DocFile {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    /// "nota" ou "arquivo"
    pub kind: &'static str,
    pub title: String,
    pub snippet: String,
    /// id da nota (para abrir/editar) quando kind == "nota".
    pub note_id: Option<String>,
}

pub struct Library {
    pub dir: PathBuf,
    pub notes: Vec<Note>,
    pub files: Vec<DocFile>,
}

const MAX_INDEX_BYTES: u64 = 4 * 1024 * 1024;
const TEXT_EXTS: &[&str] = &["txt", "md", "markdown", "json", "csv", "log", "rs", "toml", "yaml", "yml", "xml", "html", "css", "js", "py"];

impl Library {
    pub fn load(data_dir: &Path) -> Self {
        let dir = data_dir.join("library");
        let _ = fs::create_dir_all(dir.join("files"));
        let mut lib = Self {
            dir,
            notes: Vec::new(),
            files: Vec::new(),
        };
        match fs::read_to_string(lib.notes_path()) {
            Ok(text) => match serde_json::from_str::<Vec<Note>>(&text) {
                Ok(notes) => lib.notes = notes,
                Err(e) => log::warn!("library/notes.json invalido: {e}"),
            },
            Err(_) => {}
        }
        lib.rescan_files();
        lib
    }

    fn notes_path(&self) -> PathBuf {
        self.dir.join("notes.json")
    }

    pub fn rescan_files(&mut self) {
        self.files.clear();
        let files_dir = self.dir.join("files");
        if let Ok(rd) = fs::read_dir(&files_dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()).map(|s| s.to_string())
                else {
                    continue;
                };
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_lowercase())
                    .unwrap_or_default();
                if !TEXT_EXTS.contains(&ext.as_str()) {
                    continue;
                }
                let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                if size > MAX_INDEX_BYTES {
                    continue;
                }
                self.files.push(DocFile {
                    name,
                    path,
                    size,
                });
            }
        }
        self.files.sort_by(|a, b| a.name.cmp(&b.name));
    }

    pub fn save_notes(&self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.notes).map_err(|e| e.to_string())?;
        let tmp = self.dir.join("notes.json.tmp");
        fs::write(&tmp, text).map_err(|e| format!("gravar notas: {e}"))?;
        fs::rename(&tmp, self.notes_path()).map_err(|e| format!("salvar notas: {e}"))?;
        Ok(())
    }

    pub fn add_note(&mut self, title: &str, body: &str) -> Result<String, String> {
        let t = now();
        let id = format!(
            "n{t}-{}",
            NOTE_SEQ.fetch_add(1, Ordering::Relaxed)
        );
        let title = if title.trim().is_empty() {
            let first_line = body.lines().find(|l| !l.trim().is_empty()).unwrap_or("Nota");
            first_line.trim().chars().take(48).collect()
        } else {
            title.trim().to_string()
        };
        self.notes.insert(
            0,
            Note {
                id: id.clone(),
                title,
                body: body.to_string(),
                tags: Vec::new(),
                created: t,
                updated: t,
            },
        );
        self.save_notes()?;
        Ok(id)
    }

    pub fn update_note(&mut self, id: &str, title: &str, body: &str) -> Result<(), String> {
        let Some(n) = self.notes.iter_mut().find(|n| n.id == id) else {
            return Err("nota não encontrada".into());
        };
        if !title.trim().is_empty() {
            n.title = title.trim().to_string();
        }
        n.body = body.to_string();
        n.updated = now();
        self.save_notes()
    }

    pub fn delete_note(&mut self, id: &str) -> Result<(), String> {
        self.notes.retain(|n| n.id != id);
        self.save_notes()
    }

    pub fn get_note(&self, id: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }

    pub fn import_file(&mut self, src: &Path) -> Result<String, String> {
        let name = src
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| "caminho inválido".to_string())?
            .to_string();
        let size = fs::metadata(src).map_err(|e| format!("abrir arquivo: {e}"))?.len();
        if size > MAX_INDEX_BYTES {
            return Err("arquivo grande demais para a Biblioteca (máx. 4 MB)".into());
        }
        let dest = self.dir.join("files").join(&name);
        fs::copy(src, &dest).map_err(|e| format!("copiar arquivo: {e}"))?;
        self.rescan_files();
        Ok(name)
    }

    pub fn remove_file(&mut self, name: &str) -> Result<(), String> {
        let Some(pos) = self.files.iter().position(|f| f.name == name) else {
            return Err("arquivo não encontrado".into());
        };
        let f = self.files.remove(pos);
        if f.path.parent() == Some(self.dir.join("files").as_path()) {
            fs::remove_file(&f.path).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Busca full-text em notas e arquivos. Todos os termos da consulta precisam
    /// aparecer (AND, case-insensitive).
    pub fn search(&self, query: &str) -> Vec<SearchHit> {
        let terms = split_terms(query);
        if terms.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for n in &self.notes {
            let hay = format!("{}\n{}", n.title, n.body);
            if let Some(snippet) = make_snippet(&hay, &terms) {
                hits.push(SearchHit {
                    kind: "nota",
                    title: n.title.clone(),
                    snippet,
                    note_id: Some(n.id.clone()),
                });
            }
        }
        for f in &self.files {
            let Ok(text) = fs::read_to_string(&f.path) else {
                continue;
            };
            if let Some(snippet) = make_snippet(&text, &terms) {
                hits.push(SearchHit {
                    kind: "arquivo",
                    title: f.name.clone(),
                    snippet,
                    note_id: None,
                });
            }
        }
        hits
    }
}

fn lower_chars(s: &str) -> Vec<char> {
    s.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

pub fn split_terms(query: &str) -> Vec<Vec<char>> {
    query
        .split_whitespace()
        .map(lower_chars)
        .filter(|t| !t.is_empty())
        .collect()
}

fn find_sub(hay: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    let mut i = from;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == *needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Retorna um trecho ao redor da primeira ocorrência (se todos os termos existirem).
pub fn make_snippet(text: &str, terms: &[Vec<char>]) -> Option<String> {
    let lower = lower_chars(text);
    let mut first: Option<usize> = None;
    for t in terms {
        let pos = find_sub(&lower, t, 0)?;
        first = Some(match first {
            Some(f) => f.min(pos),
            None => pos,
        });
    }
    let pos = first?;
    let chars: Vec<char> = text.chars().collect(); // aproximação: índice no texto original
    let center = pos.min(chars.len());
    let start = center.saturating_sub(40);
    let end = (center + 100).min(chars.len());
    let mut snippet = String::new();
    if start > 0 {
        snippet.push('…');
    }
    snippet.extend(&chars[start..end]);
    if end < chars.len() {
        snippet.push('…');
    }
    Some(snippet.replace('\n', " "))
}

/// Data/hora local aproximada (UTC-3) e UTC para a ferramenta de hora, sem
/// dependências externas. Retorna (data, hora) em ISO-like.
pub fn local_datetime() -> (String, String, String) {
    let secs = now();
    let (date_utc, time_utc) = format_unix(secs);
    // fuso de Brasília (UTC-3) como padrão amigável; o usuário vê UTC também.
    let local_secs = secs.saturating_sub(3 * 3600);
    let (date_local, time_local) = format_unix(local_secs);
    (
        format!("{date_local} {time_local} (UTC-3)"),
        format!("{date_utc} {time_utc} UTC"),
        format!("unix {secs}"),
    )
}

fn format_unix(secs: u64) -> (String, String) {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    (format!("{y:04}-{m:02}-{d:02}"), format!("{hh:02}:{mm:02}:{ss:02}"))
}

/// Algoritmo civil_from_days (Howard Hinnant), dias desde 1970-01-01.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_matches_case_insensitive() {
        let terms = split_terms("gato");
        let s = make_snippet("O GATO subiu no telhado", &terms).unwrap();
        assert!(s.contains("GATO"));
        assert!(make_snippet("cachorro", &terms).is_none());
    }

    #[test]
    fn snippet_requires_all_terms() {
        let terms = split_terms("gato telhado");
        assert!(make_snippet("O gato subiu no telhado", &terms).is_some());
        assert!(make_snippet("O gato subiu na árvore", &terms).is_none());
    }

    #[test]
    fn date_conversion() {
        assert_eq!(format_unix(0), ("1970-01-01".into(), "00:00:00".into()));
        assert_eq!(format_unix(86_400), ("1970-01-02".into(), "00:00:00".into()));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    }
}
