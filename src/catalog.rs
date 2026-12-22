//! Catálogo de modelos GGUF e classificação por capacidade do aparelho.

use crate::device::DeviceProfile;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Catalog {
    pub schema: u32,
    pub updated: String,
    #[serde(default)]
    pub note: String,
    pub models: Vec<ModelEntry>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ModelEntry {
    pub id: String,
    pub family: String,
    pub name: String,
    pub vendor: String,
    pub params_b: f32,
    #[serde(default)]
    pub active_params_b: Option<f32>,
    pub quant: String,
    pub size_gb: f32,
    pub context_native: u32,
    pub kv_mb_per_1k: f32,
    pub license: String,
    pub hf_repo: String,
    #[serde(default)]
    pub hf_file: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub modalities: Vec<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelStatus {
    /// Cabe com folga no aparelho.
    Runs,
    /// Cabe usando swap / KV quantizado — lento.
    Tight,
    /// Não cabe neste aparelho, mas caberia em outro celular.
    NotNow,
    /// Não roda em celular nenhum: exige PC/servidor.
    PcOnly,
}

impl ModelStatus {
    pub fn label(self) -> &'static str {
        match self {
            ModelStatus::Runs => "RODA",
            ModelStatus::Tight => "APERTADO",
            ModelStatus::NotNow => "NÃO CABE AQUI",
            ModelStatus::PcOnly => "REQUER PC",
        }
    }

    pub fn is_enabled(self) -> bool {
        matches!(self, ModelStatus::Runs | ModelStatus::Tight)
    }
}

impl Catalog {
    pub fn load() -> Self {
        let raw = include_str!("../catalog/models.json");
        serde_json::from_str(raw).unwrap_or_else(|err| {
            log::error!("catalog parse error: {err}");
            Catalog {
                schema: 1,
                updated: String::new(),
                note: String::new(),
                models: Vec::new(),
            }
        })
    }

    /// Classifica um modelo para o aparelho atual.
    ///
    /// Regra: modelos com mais de 40B parâmetros (ou ativos > 40B) ou
    /// arquivo > 30 GB são PC-only. Para os demais, usa a pegada estimada
    /// com o contexto NATIVO e KV cache q4_0 (pior caso de memória).
    pub fn status_for(&self, m: &ModelEntry, dev: &DeviceProfile) -> ModelStatus {
        let active = m.active_params_b.unwrap_or(m.params_b);
        if m.params_b > 40.0 || active > 40.0 || m.size_gb > 30.0 {
            return ModelStatus::PcOnly;
        }
        let (_need_q8, need_q4) = dev.model_footprint_gb(m);
        if need_q4 <= dev.total_ram_gb * 0.65 {
            ModelStatus::Runs
        } else if need_q4 <= dev.total_ram_gb * 1.25 {
            ModelStatus::Tight
        } else {
            ModelStatus::NotNow
        }
    }
}
