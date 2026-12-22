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
    // Extended device info
    pub manufacturer: String,
    pub model: String,
    pub android_version: String,
    pub api_level: u32,
    pub kernel_version: String,
    pub max_cpu_freq_ghz: f32,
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
        
        // Get extended device info
        let manufacturer = read_sys_prop("ro.product.manufacturer").unwrap_or_else(|| "Unknown".into());
        let model = read_sys_prop("ro.product.model").unwrap_or_else(|| "Unknown".into());
        let android_version = read_sys_prop("ro.build.version.release").unwrap_or_else(|| "Unknown".into());
        let api_level = read_sys_prop("ro.build.version.sdk")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let kernel_version = read_file("/proc/version")
            .and_then(|s| s.split_whitespace().nth(2).map(|s| s.to_string()))
            .unwrap_or_else(|| "Unknown".into());
        let max_cpu_freq_ghz = read_max_cpu_freq_ghz();
        
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let arch = std::env::consts::ARCH.to_string();
        
        let (total_kb, avail_kb) = read_meminfo();
        let (free_s, total_s) = statvfs_gb(storage_path());
        
        Self {
            total_ram_gb: total_kb as f32 / 1024.0 / 1024.0,
            available_ram_gb: avail_kb as f32 / 1024.0 / 1024.0,
            free_storage_gb: free_s,
            total_storage_gb: total_s,
            cores,
            arch: std::env::consts::ARCH.to_string(),
            manufacturer,
            model,
            android_version,
            api_level,
            kernel_version,
            max_cpu_freq_ghz,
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

fn read_sys_prop(key: &str) -> Option<String> {
    let path = format!("/sys/prop/{}", key);
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_file(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_max_cpu_freq_ghz() -> f32 {
    // Try to read max CPU frequency from sysfs
    let paths = [
        "/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq",
        "/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq",
    ];
    for path in paths {
        if let Ok(content) = fs::read_to_string(path) {
            if let Ok(khz) = content.trim().parse::<u64>() {
                return (khz as f32) / 1_000_000.0; // Convert kHz to GHz
            }
        }
    }
    // Fallback: estimate based on architecture
    if std::env::consts::ARCH == "aarch64" {
        2.8 // Typical max for modern ARM64
    } else {
        2.0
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
