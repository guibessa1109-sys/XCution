//! Probe de capacidade do aparelho: RAM, armazenamento, CPU.
//!
//! O identificador de memória usa estes dados para classificar cada modelo
//! do catálogo (RODA / APERTADO / NÃO CABE AQUI / REQUER PC).

use crate::catalog::ModelEntry;
use std::fs;

#[derive(Clone, Debug)]
pub struct DeviceProfile {
    pub total_ram_gb: f32,
    pub available_ram_gb: f32,
    pub free_storage_gb: f32,
    pub total_storage_gb: f32,
    pub cores: usize,
    pub arch: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceTier {
    Low,
    Mid,
    High,
}

impl DeviceProfile {
    pub fn probe() -> Self {
        let (total_kb, avail_kb) = read_meminfo();
        let (free_s, total_s) = statvfs_gb(storage_path());
        Self {
            total_ram_gb: total_kb as f32 / 1024.0 / 1024.0,
            available_ram_gb: avail_kb as f32 / 1024.0 / 1024.0,
            free_storage_gb: free_s,
            total_storage_gb: total_s,
            cores: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4),
            arch: std::env::consts::ARCH.to_string(),
        }
    }

    pub fn tier(&self) -> DeviceTier {
        if self.total_ram_gb >= 11.0 {
            DeviceTier::High
        } else if self.total_ram_gb >= 7.0 {
            DeviceTier::Mid
        } else {
            DeviceTier::Low
        }
    }

    pub fn tier_label(&self) -> &'static str {
        match self.tier() {
            DeviceTier::Low => "Baixo",
            DeviceTier::Mid => "Médio",
            DeviceTier::High => "Alto",
        }
    }

    /// Retorna (necessário com KV q8_0, necessário com KV q4_0), em GB,
    /// preservando o contexto nativo do modelo. Usa o cabeçalho GGUF real
    /// quando disponível (contexto nativo + KV por token exatos).
    pub fn model_footprint_gb(&self, m: &ModelEntry, info: Option<&crate::gguf::GgufInfo>) -> (f32, f32) {
        let weights = m.size_gb;
        let ctx = info
            .and_then(|i| i.ctx_native())
            .unwrap_or(m.context_native);
        let kv_fp16_gb = match info.and_then(|i| i.kv_bytes_per_token_fp16()) {
            Some(bytes_per_tok) => (bytes_per_tok as f64 * ctx as f64 / 1e9) as f32,
            None => m.kv_mb_per_1k * (ctx as f32 / 1024.0) / 1024.0,
        };
        let kv_q8 = kv_fp16_gb * 0.5;
        let kv_q4 = kv_fp16_gb * 0.25;
        let overhead = 0.35;
        (weights + kv_q8 + overhead, weights + kv_q4 + overhead)
    }
}

fn read_meminfo() -> (u64, u64) {
    let mut total = 0u64;
    let mut avail = 0u64;
    if let Ok(text) = fs::read_to_string("/proc/meminfo") {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("MemTotal:") {
                total = parse_kb(v);
            } else if let Some(v) = line.strip_prefix("MemAvailable:") {
                avail = parse_kb(v);
            }
        }
    }
    if total == 0 {
        total = 4 * 1024 * 1024;
    }
    (total, avail)
}

fn parse_kb(s: &str) -> u64 {
    s.split_whitespace()
        .next()
        .and_then(|x| x.parse().ok())
        .unwrap_or(0)
}

fn storage_path() -> &'static str {
    #[cfg(target_os = "android")]
    {
        "/data"
    }
    #[cfg(not(target_os = "android"))]
    {
        "/"
    }
}

fn statvfs_gb(path: &str) -> (f32, f32) {
    #[cfg(unix)]
    {
        use std::ffi::CString;
        if let Ok(c) = CString::new(path) {
            let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
            let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
            if rc == 0 {
                let bsize = st.f_frsize as f64;
                let free = (st.f_bavail as f64 * bsize) / 1e9;
                let total = (st.f_blocks as f64 * bsize) / 1e9;
                return (free as f32, total as f32);
            }
        }
    }
    (0.0, 0.0)
}
