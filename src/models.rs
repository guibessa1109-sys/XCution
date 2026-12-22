//! Modelos GGUF presentes no aparelho (`data_dir/models/`).
//!
//! O diretório é a única fonte de verdade: qualquer `.gguf` baixado ou
//! colocado manualmente ali é detectado, tem o cabeçalho lido e aparece como
//! "Baixado". Arquivos `.part` (download em andamento) são ignorados.

use crate::catalog::{Catalog, ModelEntry};
use crate::gguf::{self, GgufInfo};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct LocalModel {
    /// id do catálogo (quando o arquivo casa com um modelo) ou `local:<arquivo>`.
    pub model_id: String,
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub info: GgufInfo,
}

impl LocalModel {
    pub fn display_name(&self, catalog: &Catalog) -> String {
        catalog
            .find(&self.model_id)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| self.file_name.clone())
    }

    pub fn is_custom(&self) -> bool {
        self.model_id.starts_with("local:")
    }
}

pub struct ModelStore {
    pub dir: PathBuf,
    pub files: Vec<LocalModel>,
}

impl ModelStore {
    pub fn load(data_dir: &Path, catalog: &Catalog) -> Self {
        let dir = data_dir.join("models");
        let _ = fs::create_dir_all(&dir);
        let mut s = Self {
            dir,
            files: Vec::new(),
        };
        s.rescan(catalog);
        s
    }

    pub fn rescan(&mut self, catalog: &Catalog) {
        self.files.clear();
        let rd = match fs::read_dir(&self.dir) {
            Ok(rd) => rd,
            Err(e) => {
                log::warn!("models dir: {e}");
                return;
            }
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("gguf") {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()).map(|s| s.to_string())
            else {
                continue;
            };
            let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if size_bytes < 16 {
                continue;
            }
            let info = match gguf::parse_header(&path) {
                Ok(i) => i,
                Err(e) => {
                    log::warn!("GGUF invalido ignorado ({file_name}): {e}");
                    continue;
                }
            };
            let model_id = catalog
                .models
                .iter()
                .find(|m| !m.hf_file.is_empty() && hf_basename(&m.hf_file) == file_name)
                .map(|m| m.id.clone())
                .unwrap_or_else(|| format!("local:{file_name}"));
            self.files.push(LocalModel {
                model_id,
                path,
                file_name,
                size_bytes,
                info,
            });
        }
        self.files.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    }

    pub fn find(&self, model_id: &str) -> Option<&LocalModel> {
        self.files.iter().find(|f| f.model_id == model_id)
    }

    pub fn find_by_file(&self, file_name: &str) -> Option<&LocalModel> {
        self.files.iter().find(|f| f.file_name == file_name)
    }

    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size_bytes).sum()
    }

    pub fn delete(&mut self, model_id: &str) -> Result<(), String> {
        let Some(pos) = self.files.iter().position(|f| f.model_id == model_id) else {
            return Err("modelo não encontrado".into());
        };
        let model = self.files.remove(pos);
        // Nunca apaga nada fora da pasta de modelos.
        if model.path.parent() == Some(self.dir.as_path()) {
            fs::remove_file(&model.path).map_err(|e| format!("excluir {}: {e}", model.file_name))?;
        }
        // Limpa restos de download do mesmo arquivo.
        let _ = fs::remove_file(crate::download::part_path(&model.path));
        Ok(())
    }
}

pub fn hf_basename(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

/// Caminho de destino padrão de um modelo do catálogo em `models_dir`.
pub fn dest_for(dir: &Path, entry: &ModelEntry) -> PathBuf {
    dir.join(hf_basename(&entry.hf_file))
}
