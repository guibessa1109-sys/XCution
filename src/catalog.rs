//! Catálogo de modelos GGUF e classificação por capacidade do aparelho.

use crate::device::DeviceProfile;
use crate::gguf::GgufInfo;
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

impl ModelEntry {
    /// Tamanho do arquivo esperado em bytes (para download/verificação).
    pub fn expected_bytes(&self) -> u64 {
        (self.size_gb as f64 * 1e9) as u64
    }

    pub fn downloadable(&self) -> bool {
        self.verified && !self.hf_repo.is_empty() && !self.hf_file.is_empty()
    }

    /// Modelos que não rodam em celular nenhum (exigem PC/servidor): listados
    /// no catálogo apenas por nome, sem download/carregamento/seleção.
    pub fn is_pc_only(&self) -> bool {
        let active = self.active_params_b.unwrap_or(self.params_b);
        self.params_b > 40.0 || active > 40.0 || self.size_gb > 30.0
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

    pub fn find(&self, id: &str) -> Option<&ModelEntry> {
        self.models.iter().find(|m| m.id == id)
    }

    /// Classifica um modelo com as estimativas do catálogo (sem GGUF local).
    pub fn status_for(&self, m: &ModelEntry, dev: &DeviceProfile) -> ModelStatus {
        self.status_for_gguf(m, dev, None)
    }

    /// Classifica um modelo; se houver GGUF baixado/importado, usa o contexto
    /// nativo e o KV por token lidos do próprio arquivo (mais preciso).
    pub fn status_for_gguf(
        &self,
        m: &ModelEntry,
        dev: &DeviceProfile,
        info: Option<&GgufInfo>,
    ) -> ModelStatus {
        if m.is_pc_only() {
            return ModelStatus::PcOnly;
        }
        let (_need_q8, need_q4) = dev.model_footprint_gb(m, info);
        if need_q4 <= dev.total_ram_gb * 0.65 {
            ModelStatus::Runs
        } else if need_q4 <= dev.total_ram_gb * 1.25 {
            ModelStatus::Tight
        } else {
            ModelStatus::NotNow
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(ram_gb: f32) -> DeviceProfile {
        DeviceProfile {
            total_ram_gb: ram_gb,
            available_ram_gb: ram_gb * 0.5,
            free_storage_gb: 20.0,
            total_storage_gb: 128.0,
            cores: 8,
            arch: "aarch64".into(),
            manufacturer: "Test".into(),
            model: "TestModel".into(),
            android_version: "14".into(),
            api_level: 34,
            kernel_version: "5.15".into(),
            max_cpu_freq_ghz: 2.8,
        }
    }

    fn entry(params_b: f32, size_gb: f32, kv_mb_per_1k: f32, ctx: u32) -> ModelEntry {
        ModelEntry {
            id: "t".into(),
            family: "Teste".into(),
            name: "Teste".into(),
            vendor: "Teste".into(),
            params_b,
            active_params_b: None,
            quant: "Q4_K_M".into(),
            size_gb,
            context_native: ctx,
            kv_mb_per_1k,
            license: "MIT".into(),
            hf_repo: String::new(),
            hf_file: String::new(),
            verified: false,
            modalities: Vec::new(),
            notes: String::new(),
        }
    }

    #[test]
    fn pc_only_rules() {
        let catalog = Catalog::load();
        let dev = profile(16.0);
        // > 40B parâmetros.
        assert_eq!(
            catalog.status_for(&entry(45.0, 25.0, 64.0, 4096), &dev),
            ModelStatus::PcOnly
        );
        // MoE com <= 40B totais mas > 40B ativos.
        let mut moe = entry(30.0, 20.0, 64.0, 4096);
        moe.active_params_b = Some(45.0);
        assert_eq!(catalog.status_for(&moe, &dev), ModelStatus::PcOnly);
        // arquivo > 30 GB.
        assert_eq!(
            catalog.status_for(&entry(30.0, 35.0, 64.0, 4096), &dev),
            ModelStatus::PcOnly
        );
    }

    #[test]
    fn runs_tight_notnow_by_ram() {
        let catalog = Catalog::load();
        // 4B ≈ 2.5 GB + KV q4 (ctx 32k, 64 MB/1k fp16 → 2 GB fp16 → 0.5 GB q4) + 0.35
        // ≈ 3.35 GB. Em 8 GB: ≤ 5.2 → RUNS.
        let small = entry(4.0, 2.5, 64.0, 32768);
        assert_eq!(catalog.status_for(&small, &profile(8.0)), ModelStatus::Runs);
        // Em 4 GB: 3.35 > 2.6 (65%) mas ≤ 5.0 (125%) → APERTADO.
        assert_eq!(catalog.status_for(&small, &profile(4.0)), ModelStatus::Tight);
        // Em 2 GB: 3.35 > 2.5 (125%) → NÃO CABE AQUI.
        assert_eq!(catalog.status_for(&small, &profile(2.0)), ModelStatus::NotNow);
    }

    #[test]
    fn downloadable_requires_verified_and_file() {
        let mut m = entry(1.0, 1.0, 16.0, 4096);
        assert!(!m.downloadable());
        m.verified = true;
        m.hf_repo = "org/repo".into();
        assert!(!m.downloadable());
        m.hf_file = "dir/model.gguf".into();
        assert!(m.downloadable());
        assert_eq!(m.expected_bytes(), (1.0f32 as f64 * 1e9) as u64);
    }
}
