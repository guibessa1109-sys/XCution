//! Download de GGUF direto do Hugging Face (sem conta, sem token), com
//! retomada via HTTP Range, progresso, cancelamento e SHA-256 ao final.
//!
//! Só faz requisições HTTPS para `huggingface.co` a partir de URLs montadas
//! pelo catálogo embutido.

use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum DlState {
    Running,
    Verifying,
    Done,
    Failed(String),
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct DownloadJob {
    pub model_id: String,
    pub name: String,
    pub url: String,
    pub dest: PathBuf,
    pub expected_bytes: u64,
    pub downloaded: u64,
    pub total_bytes: u64,
    pub state: DlState,
    pub speed_bps: f64,
    pub sha256: Option<String>,
}

impl DownloadJob {
    pub fn fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.downloaded as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(self.state, DlState::Running | DlState::Verifying)
    }
}

enum DlEvent {
    Started {
        model_id: String,
        total: u64,
    },
    Progress {
        model_id: String,
        downloaded: u64,
        total: u64,
        speed_bps: f64,
    },
    Verifying {
        model_id: String,
        hashed: u64,
        total: u64,
    },
    Finished {
        model_id: String,
        size: u64,
        sha256: String,
    },
    Failed {
        model_id: String,
        error: String,
    },
    Cancelled {
        model_id: String,
    },
}

pub struct DownloadManager {
    jobs: Vec<DownloadJob>,
    cancel: HashMap<String, Arc<AtomicBool>>,
    tx: Sender<DlEvent>,
    rx: Receiver<DlEvent>,
}

impl DownloadManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            jobs: Vec::new(),
            cancel: HashMap::new(),
            tx,
            rx,
        }
    }

    pub fn get(&self, model_id: &str) -> Option<&DownloadJob> {
        self.jobs.iter().find(|j| j.model_id == model_id)
    }

    pub fn jobs(&self) -> &[DownloadJob] {
        &self.jobs
    }

    pub fn active_count(&self) -> usize {
        self.jobs.iter().filter(|j| j.is_active()).count()
    }

    pub fn has_active(&self) -> bool {
        self.active_count() > 0
    }

    /// Inicia (ou reinicia) o download de um modelo. Retorna erro se já houver
    /// 2 downloads ativos.
    pub fn start(
        &mut self,
        model_id: &str,
        name: &str,
        url: &str,
        dest: PathBuf,
        expected_bytes: u64,
    ) -> Result<(), String> {
        if self.active_count() >= 2 {
            return Err("Já existem 2 downloads ativos. Aguarde ou cancele um deles.".into());
        }
        if self.get(model_id).map(|j| j.is_active()).unwrap_or(false) {
            return Err("Este modelo já está sendo baixado.".into());
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("criar pasta de modelos: {e}"))?;
        }
        let part = part_path(&dest);
        let existing = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let flag = Arc::new(AtomicBool::new(false));
        self.cancel.insert(model_id.to_string(), Arc::clone(&flag));

        let job = DownloadJob {
            model_id: model_id.to_string(),
            name: name.to_string(),
            url: url.to_string(),
            dest: dest.clone(),
            expected_bytes,
            downloaded: existing,
            total_bytes: expected_bytes,
            state: DlState::Running,
            speed_bps: 0.0,
            sha256: None,
        };
        if let Some(pos) = self.jobs.iter().position(|j| j.model_id == model_id) {
            self.jobs[pos] = job;
        } else {
            self.jobs.insert(0, job);
        }

        let tx = self.tx.clone();
        let mid = model_id.to_string();
        let url = url.to_string();
        let _ = std::thread::Builder::new()
            .name(format!("xcution-dl-{model_id}"))
            .spawn(move || run_download(mid, url, dest, expected_bytes, flag, tx));
        Ok(())
    }

    pub fn cancel(&mut self, model_id: &str) {
        if let Some(flag) = self.cancel.get(model_id) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    /// Remove o registro de um job já finalizado (não apaga arquivos).
    pub fn dismiss(&mut self, model_id: &str) {
        self.jobs
            .retain(|j| j.model_id != model_id || j.is_active());
    }

    pub fn poll(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                DlEvent::Started { model_id, total } => {
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.model_id == model_id) {
                        if total > 0 {
                            j.total_bytes = total;
                        }
                    }
                }
                DlEvent::Progress {
                    model_id,
                    downloaded,
                    total,
                    speed_bps,
                } => {
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.model_id == model_id) {
                        j.downloaded = downloaded;
                        if total > 0 {
                            j.total_bytes = total;
                        }
                        j.speed_bps = speed_bps;
                        j.state = DlState::Running;
                    }
                }
                DlEvent::Verifying {
                    model_id,
                    hashed,
                    total,
                } => {
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.model_id == model_id) {
                        j.downloaded = hashed;
                        j.total_bytes = total.max(1);
                        j.speed_bps = 0.0;
                        j.state = DlState::Verifying;
                    }
                }
                DlEvent::Finished {
                    model_id,
                    size,
                    sha256,
                } => {
                    self.cancel.remove(&model_id);
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.model_id == model_id) {
                        j.downloaded = size;
                        j.total_bytes = size;
                        j.speed_bps = 0.0;
                        j.sha256 = Some(sha256);
                        j.state = DlState::Done;
                    }
                }
                DlEvent::Failed { model_id, error } => {
                    self.cancel.remove(&model_id);
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.model_id == model_id) {
                        j.speed_bps = 0.0;
                        j.state = DlState::Failed(error);
                    }
                }
                DlEvent::Cancelled { model_id } => {
                    self.cancel.remove(&model_id);
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.model_id == model_id) {
                        j.speed_bps = 0.0;
                        j.state = DlState::Cancelled;
                    }
                }
            }
        }
    }
}

pub fn part_path(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "modelo.gguf".into());
    dest.with_file_name(format!("{name}.part"))
}

/// Monta a URL de download no Hugging Face, codificando cada segmento do caminho.
pub fn hf_url(repo: &str, file: &str) -> String {
    let encoded: Vec<String> = file.split('/').map(percent_encode_segment).collect();
    format!(
        "https://huggingface.co/{}/resolve/main/{}",
        repo.trim_matches('/'),
        encoded.join("/")
    )
}

pub fn percent_encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        let keep = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

enum DlErr {
    Cancelled,
    RangeNotSatisfiable,
    Msg(String),
}

fn run_download(
    model_id: String,
    url: String,
    dest: PathBuf,
    expected: u64,
    cancel: Arc<AtomicBool>,
    tx: Sender<DlEvent>,
) {
    let part = part_path(&dest);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent("XCution/0.4 (+https://github.com/guibessa1109-sys/XCution)")
        .build();

    let mut attempt = 0;
    loop {
        attempt += 1;
        match download_once(&agent, &url, &part, expected, &cancel, &tx, &model_id) {
            Ok(()) => break,
            Err(DlErr::Cancelled) => {
                let _ = tx.send(DlEvent::Cancelled { model_id });
                return;
            }
            Err(DlErr::RangeNotSatisfiable) if attempt == 1 => {
                // .part inconsistente com o servidor: recomeça do zero uma vez.
                let _ = fs::remove_file(&part);
                continue;
            }
            Err(DlErr::RangeNotSatisfiable) => {
                let _ = tx.send(DlEvent::Failed {
                    model_id,
                    error: "o servidor recusou a retomada (HTTP 416)".into(),
                });
                return;
            }
            Err(DlErr::Msg(error)) => {
                let _ = tx.send(DlEvent::Failed { model_id, error });
                return;
            }
        }
    }

    if let Err(e) = fs::rename(&part, &dest) {
        let _ = tx.send(DlEvent::Failed {
            model_id,
            error: format!("falha ao renomear o arquivo baixado: {e}"),
        });
        return;
    }

    let size = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    match sha256_file(&dest, size, &cancel, &tx, &model_id) {
        Ok(sha256) => {
            let _ = tx.send(DlEvent::Finished {
                model_id,
                size,
                sha256,
            });
        }
        Err(DlErr::Cancelled) => {
            let _ = tx.send(DlEvent::Cancelled { model_id });
        }
        Err(DlErr::Msg(error)) => {
            let _ = tx.send(DlEvent::Failed { model_id, error });
        }
        Err(DlErr::RangeNotSatisfiable) => {}
    }
}

fn download_once(
    agent: &ureq::Agent,
    url: &str,
    part: &Path,
    expected: u64,
    cancel: &AtomicBool,
    tx: &Sender<DlEvent>,
    model_id: &str,
) -> Result<(), DlErr> {
    let existing = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    let mut req = agent.get(url).set("Accept-Encoding", "identity");
    if existing > 0 {
        req = req.set("Range", &format!("bytes={existing}-"));
    }
    let resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            if code == 416 {
                return Err(DlErr::RangeNotSatisfiable);
            }
            if code == 404 {
                return Err(DlErr::Msg(
                    "arquivo não encontrado no Hugging Face (HTTP 404)".into(),
                ));
            }
            return Err(DlErr::Msg(format!("o servidor respondeu HTTP {code}")));
        }
        Err(e) => return Err(DlErr::Msg(format!("falha de rede: {e}"))),
    };

    let status = resp.status();
    let content_len: u64 = resp
        .header("Content-Length")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    let range_total: Option<u64> = resp
        .header("Content-Range")
        .and_then(|v| v.rsplit('/').next())
        .and_then(|s| s.trim().parse().ok());

    let resuming = status == 206 && existing > 0;
    let mut downloaded = if resuming { existing } else { 0 };
    let total = if resuming {
        range_total.unwrap_or(existing + content_len)
    } else {
        content_len
    };
    let total_for_ui = if total > 0 { total } else { expected };
    let _ = tx.send(DlEvent::Started {
        model_id: model_id.to_string(),
        total: total_for_ui,
    });

    let mut file = if resuming {
        OpenOptions::new()
            .append(true)
            .open(part)
            .map_err(|e| DlErr::Msg(format!("abrir .part: {e}")))?
    } else {
        File::create(part).map_err(|e| DlErr::Msg(format!("criar .part: {e}")))?
    };

    let _ = tx.send(DlEvent::Progress {
        model_id: model_id.to_string(),
        downloaded,
        total: total_for_ui,
        speed_bps: 0.0,
    });

    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 128 * 1024];
    let mut last_emit = Instant::now();
    let mut last_bytes = downloaded;

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DlErr::Cancelled);
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                // Mantém o .part para retomar depois.
                return Err(DlErr::Msg(format!("erro de leitura da rede: {e}")));
            }
        };
        file.write_all(&buf[..n])
            .map_err(|e| DlErr::Msg(format!("erro ao gravar o arquivo: {e}")))?;
        downloaded += n as u64;

        let elapsed = last_emit.elapsed();
        if elapsed >= Duration::from_millis(250) {
            let dt = elapsed.as_secs_f64().max(0.001);
            let speed = downloaded.saturating_sub(last_bytes) as f64 / dt;
            last_emit = Instant::now();
            last_bytes = downloaded;
            let _ = tx.send(DlEvent::Progress {
                model_id: model_id.to_string(),
                downloaded,
                total: total_for_ui,
                speed_bps: speed,
            });
        }
    }
    let _ = file.flush();
    drop(file);

    let _ = tx.send(DlEvent::Progress {
        model_id: model_id.to_string(),
        downloaded,
        total: total_for_ui,
        speed_bps: 0.0,
    });

    if total > 0 && downloaded < total {
        return Err(DlErr::Msg(format!(
            "download incompleto: {downloaded} de {total} bytes (tente de novo para retomar)"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hf_url_builds_resolve_link() {
        let url = hf_url("unsloth/Qwen3-4B-GGUF", "Qwen3-4B-Q4_K_M.gguf");
        assert_eq!(
            url,
            "https://huggingface.co/unsloth/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf"
        );
    }

    #[test]
    fn percent_encoding_keeps_safe_chars() {
        assert_eq!(percent_encode_segment("modelo-1_v2.gguf"), "modelo-1_v2.gguf");
        assert_eq!(percent_encode_segment("a b&c=d"), "a%20b%26c%3Dd");
        assert_eq!(percent_encode_segment("ç"), "%C3%A7");
    }

    #[test]
    fn part_path_suffix() {
        let p = part_path(Path::new("/data/models/qwen.gguf"));
        assert_eq!(p.to_str().unwrap(), "/data/models/qwen.gguf.part");
    }
}

fn sha256_file(
    path: &Path,
    size: u64,
    cancel: &AtomicBool,
    tx: &Sender<DlEvent>,
    model_id: &str,
) -> Result<String, DlErr> {
    let mut file = File::open(path).map_err(|e| DlErr::Msg(format!("abrir arquivo: {e}")))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    let mut hashed: u64 = 0;
    let mut last_emit = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DlErr::Cancelled);
        }
        let n = file
            .read(&mut buf)
            .map_err(|e| DlErr::Msg(format!("ler arquivo: {e}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        hashed += n as u64;
        if last_emit.elapsed() >= Duration::from_millis(250) {
            last_emit = Instant::now();
            let _ = tx.send(DlEvent::Verifying {
                model_id: model_id.to_string(),
                hashed,
                total: size,
            });
        }
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    Ok(hex)
}
