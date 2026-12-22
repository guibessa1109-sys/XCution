//! Parser mínimo do cabeçalho GGUF (v1–v3).
//!
//! Lê apenas metadados escalares e strings úteis ao probe de memória e ao
//! template de chat; arrays grandes (vocabulário etc.) são pulados em streaming
//! sem alocar. Usado ao importar/baixar um modelo e ao escanear `models/`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const MAX_STRING_KEEP: u64 = 512 * 1024;
const MAX_ARRAY_LEN: u64 = 100_000_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GgufInfo {
    pub version: u32,
    #[serde(default)]
    pub arch: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub context_length: Option<u64>,
    #[serde(default)]
    pub block_count: Option<u64>,
    #[serde(default)]
    pub head_count: Option<u64>,
    #[serde(default)]
    pub head_count_kv: Option<u64>,
    #[serde(default)]
    pub key_length: Option<u64>,
    #[serde(default)]
    pub value_length: Option<u64>,
    #[serde(default)]
    pub embedding_length: Option<u64>,
    #[serde(default)]
    pub rope_dim: Option<u64>,
    #[serde(default)]
    pub file_type: Option<u64>,
    #[serde(default)]
    pub chat_template: Option<String>,
    #[serde(default)]
    pub n_tensors: u64,
    #[serde(default)]
    pub n_kv: u64,
}

impl GgufInfo {
    /// Bytes de KV cache (FP16, K+V) por token, se os metadados permitirem calcular.
    pub fn kv_bytes_per_token_fp16(&self) -> Option<u64> {
        let layers = self.block_count?;
        let heads_kv = self.head_count_kv.or(self.head_count)?;
        let head_dim = self.key_length.or_else(|| {
            let e = self.embedding_length?;
            let h = self.head_count?;
            if h > 0 {
                Some(e / h)
            } else {
                None
            }
        })?;
        if layers == 0 || heads_kv == 0 || head_dim == 0 {
            return None;
        }
        // 2 (K e V) * camadas * cabeças_kv * dim * 2 bytes (fp16)
        Some(2 * layers * heads_kv * head_dim * 2)
    }

    pub fn ctx_native(&self) -> Option<u32> {
        self.context_length
            .filter(|v| *v > 0)
            .map(|v| v.min(u32::MAX as u64) as u32)
    }

    /// Resumo curto para a UI: "32k ctx · 28 camadas · KV 112 MB/1k (fp16)".
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(c) = self.ctx_native() {
            parts.push(format!("ctx {}", fmt_ctx(c)));
        }
        if let Some(b) = self.block_count {
            parts.push(format!("{b} camadas"));
        }
        if let Some(kv) = self.kv_bytes_per_token_fp16() {
            parts.push(format!("KV {:.1} MB/1k fp16", kv as f64 * 1024.0 / 1_048_576.0));
        }
        if !self.arch.is_empty() {
            parts.push(self.arch.clone());
        }
        parts.join(" · ")
    }
}

pub fn fmt_ctx(ctx: u32) -> String {
    if ctx >= 1024 {
        let k = ctx as f32 / 1024.0;
        if (k - k.round()).abs() < 0.05 {
            format!("{:.0}k", k)
        } else {
            format!("{:.1}k", k)
        }
    } else {
        format!("{ctx}")
    }
}

pub fn parse_header(path: &Path) -> Result<GgufInfo, String> {
    let file = File::open(path).map_err(|e| format!("abrir {}: {e}", path.display()))?;
    let mut r = BufReader::with_capacity(64 * 1024, file);

    let magic = read_u32(&mut r)?;
    if magic != 0x4655_4747 {
        return Err("não é GGUF (magic inválido)".into());
    }
    let version = read_u32(&mut r)?;
    if !(1..=3).contains(&version) {
        return Err(format!("versão GGUF não suportada: {version}"));
    }
    let n_tensors = read_u64(&mut r)?;
    let n_kv = read_u64(&mut r)?;
    if n_kv > 10_000_000 {
        return Err("cabeçalho GGUF suspeito (kv_count enorme)".into());
    }

    let mut info = GgufInfo {
        version,
        n_tensors,
        n_kv,
        ..Default::default()
    };

    // Valores inteiros candidatos por sufixo (prefixados pela arquitetura).
    let mut ints: HashMap<String, u64> = HashMap::new();
    let mut arch = String::new();
    let mut name = String::new();

    for _ in 0..n_kv {
        let key = read_string_opt(&mut r, 512)?
            .ok_or_else(|| "chave GGUF grande demais".to_string())?;
        let vtype = read_u32(&mut r)?;
        let want_value = key == "general.architecture"
            || key == "general.name"
            || key == "tokenizer.chat_template"
            || key == "general.file_type"
            || key.ends_with(".context_length")
            || key.ends_with(".block_count")
            || key.ends_with(".attention.head_count")
            || key.ends_with(".attention.head_count_kv")
            || key.ends_with(".attention.key_length")
            || key.ends_with(".attention.value_length")
            || key.ends_with(".embedding_length")
            || key.ends_with(".rope.dimension_count");

        match vtype {
            0 | 1 | 7 => {
                let v = read_u8(&mut r)?;
                if want_value {
                    ints.insert(key, v as u64);
                }
            }
            2 => {
                let v = read_u16(&mut r)?;
                if want_value {
                    ints.insert(key, v as u64);
                }
            }
            3 => {
                let v = read_u16(&mut r)? as i16;
                if want_value {
                    ints.insert(key, v as u64);
                }
            }
            4 => {
                let v = read_u32(&mut r)?;
                if want_value {
                    ints.insert(key, v as u64);
                }
            }
            5 => {
                let v = read_u32(&mut r)? as i32;
                if want_value {
                    ints.insert(key, v as u64);
                }
            }
            6 => {
                let v = read_u32(&mut r)?;
                if want_value {
                    ints.insert(key, v as u64);
                }
            }
            10 => {
                let v = read_u64(&mut r)?;
                if want_value {
                    ints.insert(key, v);
                }
            }
            11 => {
                let v = read_u64(&mut r)?;
                if want_value {
                    ints.insert(key, v);
                }
            }
            12 => {
                let v = read_u64(&mut r)?;
                if want_value {
                    ints.insert(key, v);
                }
            }
            8 => {
                let s = read_string_opt(&mut r, MAX_STRING_KEEP)?;
                if let Some(s) = s {
                    if key == "general.architecture" {
                        arch = s;
                    } else if key == "general.name" {
                        name = s;
                    } else if key == "tokenizer.chat_template" {
                        info.chat_template = Some(s);
                    }
                }
            }
            9 => {
                // array: tipo do elemento + contagem + elementos
                let etype = read_u32(&mut r)?;
                let count = read_u64(&mut r)?;
                if count > MAX_ARRAY_LEN {
                    return Err("array GGUF grande demais".into());
                }
                skip_array(&mut r, etype, count, 0)?;
            }
            other => return Err(format!("tipo de metadado GGUF desconhecido: {other}")),
        }
    }

    info.arch = arch.clone();
    info.name = name;
    if let Some(v) = ints.get("general.file_type") {
        info.file_type = Some(*v);
    }
    if !arch.is_empty() {
        let get = |suffix: &str| -> Option<u64> {
            ints.get(&format!("{arch}.{suffix}")).copied()
        };
        info.context_length = get("context_length");
        info.block_count = get("block_count");
        info.head_count = get("attention.head_count");
        info.head_count_kv = get("attention.head_count_kv");
        info.key_length = get("attention.key_length");
        info.value_length = get("attention.value_length");
        info.embedding_length = get("embedding_length");
        info.rope_dim = get("rope.dimension_count");
    }
    Ok(info)
}

fn skip_array<R: Read + Seek>(r: &mut R, etype: u32, count: u64, depth: u32) -> Result<(), String> {
    if depth > 8 {
        return Err("array GGUF aninhado demais".into());
    }
    match etype {
        0 | 1 | 7 => skip_bytes(r, count),
        2 | 3 => skip_bytes(r, count.saturating_mul(2)),
        4 | 5 | 6 => skip_bytes(r, count.saturating_mul(4)),
        10 | 11 | 12 => skip_bytes(r, count.saturating_mul(8)),
        8 => {
            for _ in 0..count {
                let len = read_u64(r)?;
                skip_bytes(r, len)?;
            }
            Ok(())
        }
        9 => {
            for _ in 0..count {
                let inner_type = read_u32(r)?;
                let inner_count = read_u64(r)?;
                if inner_count > MAX_ARRAY_LEN {
                    return Err("array GGUF grande demais".into());
                }
                skip_array(r, inner_type, inner_count, depth + 1)?;
            }
            Ok(())
        }
        other => Err(format!("tipo de array GGUF desconhecido: {other}")),
    }
}

/// Pula `n` bytes:lê e descarta blocos pequenos (mantendo o buffer) e usa
/// seek para blocos grandes (ex.: arrays de merges com centenas de KB).
fn skip_bytes<R: Read + Seek>(r: &mut R, n: u64) -> Result<(), String> {
    if n <= 4096 {
        let copied = io::copy(&mut r.by_ref().take(n), &mut io::sink()).map_err(io_err)?;
        if copied != n {
            return Err("GGUF truncado".into());
        }
        return Ok(());
    }
    if n > i64::MAX as u64 {
        return Err("GGUF inválido (offset enorme)".into());
    }
    r.seek(SeekFrom::Current(n as i64)).map_err(io_err)?;
    Ok(())
}

fn io_err(e: io::Error) -> String {
    format!("erro de leitura GGUF: {e}")
}

fn read_exact<R: Read>(r: &mut R, buf: &mut [u8]) -> Result<(), String> {
    r.read_exact(buf).map_err(io_err)
}

fn read_u8<R: Read>(r: &mut R) -> Result<u8, String> {
    let mut b = [0u8; 1];
    read_exact(r, &mut b)?;
    Ok(b[0])
}
fn read_u16<R: Read>(r: &mut R) -> Result<u16, String> {
    let mut b = [0u8; 2];
    read_exact(r, &mut b)?;
    Ok(u16::from_le_bytes(b))
}
fn read_u32<R: Read>(r: &mut R) -> Result<u32, String> {
    let mut b = [0u8; 4];
    read_exact(r, &mut b)?;
    Ok(u32::from_le_bytes(b))
}
fn read_u64<R: Read>(r: &mut R) -> Result<u64, String> {
    let mut b = [0u8; 8];
    read_exact(r, &mut b)?;
    Ok(u64::from_le_bytes(b))
}

/// Lê string GGUF (len u64 + bytes). Se `max_keep` for excedido, pula e retorna None.
fn read_string_opt<R: Read + Seek>(r: &mut R, max_keep: u64) -> Result<Option<String>, String> {
    let len = read_u64(r)?;
    if len > max_keep {
        skip_bytes(r, len)?;
        return Ok(None);
    }
    if len > 160 * 1024 * 1024 {
        return Err("string GGUF absurda".into());
    }
    let mut buf = vec![0u8; len as usize];
    read_exact(r, &mut buf)?;
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

#[allow(dead_code)]
fn _seek(r: &mut BufReader<File>, pos: u64) -> Result<(), String> {
    r.seek(SeekFrom::Start(pos)).map_err(io_err)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kv_str(key: &str, value: &str) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(key.len() as u64).to_le_bytes());
        out.extend_from_slice(key.as_bytes());
        out.extend_from_slice(&8u32.to_le_bytes()); // tipo string
        out.extend_from_slice(&(value.len() as u64).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
        out
    }

    fn kv_u32(key: &str, value: u32) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(key.len() as u64).to_le_bytes());
        out.extend_from_slice(key.as_bytes());
        out.extend_from_slice(&4u32.to_le_bytes()); // tipo u32
        out.extend_from_slice(&value.to_le_bytes());
        out
    }

    fn synthetic_gguf() -> Vec<u8> {
        let mut kvs = Vec::new();
        kvs.extend(kv_str("general.architecture", "llama"));
        kvs.extend(kv_str("general.name", "Teste"));
        kvs.extend(kv_u32("llama.context_length", 4096));
        kvs.extend(kv_u32("llama.block_count", 32));
        kvs.extend(kv_u32("llama.attention.head_count", 32));
        kvs.extend(kv_u32("llama.attention.head_count_kv", 8));
        kvs.extend(kv_u32("llama.attention.key_length", 128));

        let n_kv = 7u64;
        let mut out = Vec::new();
        out.extend_from_slice(&0x4655_4747u32.to_le_bytes()); // "GGUF"
        out.extend_from_slice(&3u32.to_le_bytes()); // versão 3
        out.extend_from_slice(&0u64.to_le_bytes()); // n_tensors
        out.extend_from_slice(&n_kv.to_le_bytes());
        out.extend_from_slice(&kvs);
        out
    }

    #[test]
    fn parses_synthetic_gguf_v3() {
        let path = std::env::temp_dir().join(format!("xcution-test-{}.gguf", std::process::id()));
        std::fs::write(&path, synthetic_gguf()).unwrap();
        let info = parse_header(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(info.version, 3);
        assert_eq!(info.arch, "llama");
        assert_eq!(info.name, "Teste");
        assert_eq!(info.context_length, Some(4096));
        assert_eq!(info.block_count, Some(32));
        assert_eq!(info.head_count, Some(32));
        assert_eq!(info.head_count_kv, Some(8));
        assert_eq!(info.key_length, Some(128));
        assert_eq!(info.ctx_native(), Some(4096));
        // 2 (K+V) * 32 camadas * 8 cabeças_kv * 128 dim * 2 bytes = 131072
        assert_eq!(info.kv_bytes_per_token_fp16(), Some(131_072));
        let summary = info.summary();
        assert!(summary.contains("ctx 4k"));
        assert!(summary.contains("32 camadas"));
    }

    #[test]
    fn rejects_bad_magic_and_version() {
        let path = std::env::temp_dir().join(format!("xcution-test-bad-{}.gguf", std::process::id()));
        std::fs::write(&path, b"NOTGGUF\x00\x00\x00\x00").unwrap();
        assert!(parse_header(&path).is_err());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn ctx_formatting() {
        assert_eq!(fmt_ctx(512), "512");
        assert_eq!(fmt_ctx(4096), "4k");
        assert_eq!(fmt_ctx(32768), "32k");
        assert_eq!(fmt_ctx(1536), "1.5k");
    }
}
