//! Motor de inferência local: thread de trabalho que possui o handle do
//! llama.cpp (via ponte C++ `native/xcution_llama.cpp`) e canais para a UI.
//!
//! - Contexto nativo: `n_ctx = 0` (o llama.cpp usa o contexto de treino do GGUF).
//! - KV cache: f16 / q8_0 / q4_0 (auto tenta q8_0 e cai para q4_0 se faltar RAM).
//! - Streaming de tokens por callback C -> canal de eventos.
//! - Sem backend, sem rede: só o arquivo GGUF local em `data_dir/models`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct LoadedInfo {
    pub model_id: String,
    pub n_ctx_train: u32,
    pub n_ctx: u32,
    pub model_size_bytes: u64,
    /// "f16" | "q8_0" | "q4_0"
    pub kv_used: &'static str,
}

#[derive(Clone, Debug)]
pub struct GenParams {
    /// 0 = até o limite do contexto nativo.
    pub max_tokens: i32,
    pub temp: f32,
    pub top_p: f32,
    pub top_k: i32,
    pub repeat_penalty: f32,
    pub seed: u32,
}

impl Default for GenParams {
    fn default() -> Self {
        Self {
            max_tokens: 0,
            temp: 0.7,
            top_p: 0.9,
            top_k: 40,
            repeat_penalty: 1.1,
            seed: 0x5843_5554,
        }
    }
}

#[derive(Clone, Debug)]
pub enum EngineEvent {
    Loaded(LoadedInfo),
    LoadFailed { model_id: String, error: String },
    Unloaded,
    Token { gen_id: u64, text: String },
    Done {
        gen_id: u64,
        prompt_tokens: u32,
        gen_tokens: u32,
        elapsed_ms: u64,
        stopped: bool,
        error: Option<String>,
    },
    /// Aviso do motor (ex.: MCP concluiu uma geração em segundo plano).
    Info(String),
}

enum Cmd {
    Load {
        model_id: String,
        path: PathBuf,
        n_threads: i32,
        kv_pref: String,
    },
    Generate {
        gen_id: u64,
        messages: Vec<(String, String)>,
        params: GenParams,
        stop: Arc<AtomicBool>,
    },
    /// Geração one-shot usada pelo servidor MCP local (não emite eventos p/ UI).
    Complete {
        messages: Vec<(String, String)>,
        params: GenParams,
        stop: Arc<AtomicBool>,
        reply: Sender<Result<String, String>>,
    },
    Unload,
    Shutdown,
}

/// Cliente clonável para pedir uma conclusão ao motor (usado pelo MCP local).
#[derive(Clone)]
pub struct EngineClient {
    tx: Sender<Cmd>,
}

impl EngineClient {
    pub fn complete(
        &self,
        messages: Vec<(String, String)>,
        params: GenParams,
        timeout: Duration,
    ) -> Result<String, String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(Cmd::Complete {
                messages,
                params,
                stop: Arc::new(AtomicBool::new(false)),
                reply: reply_tx,
            })
            .map_err(|_| "motor local indisponível".to_string())?;
        match reply_rx.recv_timeout(timeout) {
            Ok(r) => r,
            Err(_) => Err("tempo esgotado aguardando o motor local (ocupado?)".into()),
        }
    }
}

pub struct Engine {
    cmd_tx: Sender<Cmd>,
    events: Receiver<EngineEvent>,
    pub loaded: Option<LoadedInfo>,
    pub loading: Option<String>,
    /// true quando o binário foi compilado sem o llama.cpp (ex.: CI sem cache).
    pub backend_missing: bool,
}

impl Engine {
    pub fn start() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<EngineEvent>();
        let _ = std::thread::Builder::new()
            .name("xcution-engine".into())
            .spawn(move || worker_loop(cmd_rx, evt_tx));
        Self {
            cmd_tx,
            events: evt_rx,
            loaded: None,
            loading: None,
            backend_missing: cfg!(xcution_no_llama),
        }
    }

    pub fn client(&self) -> EngineClient {
        EngineClient {
            tx: self.cmd_tx.clone(),
        }
    }

    pub fn is_loaded_for(&self, model_id: &str) -> bool {
        self.loaded
            .as_ref()
            .map(|i| i.model_id == model_id)
            .unwrap_or(false)
    }

    /// Pede ao worker para carregar um modelo (substitui o atual, se houver).
    pub fn load(&mut self, model_id: &str, path: PathBuf, n_threads: i32, kv_pref: &str) {
        // O worker responde Loaded ou LoadFailed (inclusive no build sem motor).
        self.loading = Some(model_id.to_string());
        let _ = self.cmd_tx.send(Cmd::Load {
            model_id: model_id.to_string(),
            path,
            n_threads,
            kv_pref: kv_pref.to_string(),
        });
    }

    pub fn unload(&mut self) {
        let _ = self.cmd_tx.send(Cmd::Unload);
    }

    pub fn generate(
        &self,
        gen_id: u64,
        messages: Vec<(String, String)>,
        params: GenParams,
        stop: Arc<AtomicBool>,
    ) {
        let _ = self.cmd_tx.send(Cmd::Generate {
            gen_id,
            messages,
            params,
            stop,
        });
    }

    /// Drena eventos e mantém `loaded`/`loading` coerentes.
    pub fn poll(&mut self) -> Vec<EngineEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.events.try_recv() {
            match &ev {
                EngineEvent::Loaded(info) => {
                    self.loaded = Some(info.clone());
                    self.loading = None;
                }
                EngineEvent::LoadFailed { .. } => {
                    self.loaded = None;
                    self.loading = None;
                }
                EngineEvent::Unloaded => {
                    self.loaded = None;
                }
                _ => {}
            }
            out.push(ev);
        }
        out
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(Cmd::Shutdown);
    }
}

fn worker_loop(rx: Receiver<Cmd>, tx: Sender<EngineEvent>) {
    backend::init();
    let mut handle: backend::Handle = backend::null_handle();
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Load {
                model_id,
                path,
                n_threads,
                kv_pref,
            } => {
                if !backend::is_null(handle) {
                    backend::free(handle);
                    handle = backend::null_handle();
                    let _ = tx.send(EngineEvent::Unloaded);
                }
                match backend::load(&path, n_threads, &kv_pref) {
                    Ok((h, mut info)) => {
                        info.model_id = model_id;
                        handle = h;
                        let _ = tx.send(EngineEvent::Loaded(info));
                    }
                    Err(error) => {
                        let _ = tx.send(EngineEvent::LoadFailed { model_id, error });
                    }
                }
            }
            Cmd::Generate {
                gen_id,
                messages,
                params,
                stop,
            } => {
                if backend::is_null(handle) {
                    let _ = tx.send(EngineEvent::Done {
                        gen_id,
                        prompt_tokens: 0,
                        gen_tokens: 0,
                        elapsed_ms: 0,
                        stopped: false,
                        error: Some("nenhum modelo carregado".into()),
                    });
                    continue;
                }
                let started = std::time::Instant::now();
                let res = backend::generate(handle, &messages, &params, &stop, &tx, gen_id);
                let elapsed_ms = started.elapsed().as_millis() as u64;
                let stopped = stop.load(Ordering::Relaxed);
                match res {
                    Ok(o) => {
                        let _ = tx.send(EngineEvent::Done {
                            gen_id,
                            prompt_tokens: o.prompt_tokens,
                            gen_tokens: o.gen_tokens,
                            elapsed_ms,
                            stopped,
                            error: None,
                        });
                    }
                    Err(error) => {
                        let _ = tx.send(EngineEvent::Done {
                            gen_id,
                            prompt_tokens: 0,
                            gen_tokens: 0,
                            elapsed_ms,
                            stopped,
                            error: Some(error),
                        });
                    }
                }
            }
            Cmd::Complete {
                messages,
                params,
                stop,
                reply,
            } => {
                if backend::is_null(handle) {
                    let _ = reply.send(Err("nenhum modelo carregado".into()));
                    continue;
                }
                // Canal local para capturar os tokens sem enviar eventos à UI.
                let (ltx, lrx) = mpsc::channel();
                let res = backend::generate(handle, &messages, &params, &stop, &ltx, 0);
                let mut text = String::new();
                while let Ok(ev) = lrx.try_recv() {
                    if let EngineEvent::Token { text: t, .. } = ev {
                        text.push_str(&t);
                    }
                }
                let out = match res {
                    Ok(o) => {
                        if stop.load(Ordering::Relaxed) && text.is_empty() {
                            Err("geração cancelada".into())
                        } else if o.gen_tokens == 0 && text.is_empty() {
                            Err("o modelo não gerou texto".into())
                        } else {
                            Ok(text)
                        }
                    }
                    Err(e) => Err(e),
                };
                let _ = reply.send(out);
            }
            Cmd::Unload => {
                if !backend::is_null(handle) {
                    backend::free(handle);
                    handle = backend::null_handle();
                }
                let _ = tx.send(EngineEvent::Unloaded);
            }
            Cmd::Shutdown => break,
        }
    }
    if !backend::is_null(handle) {
        backend::free(handle);
    }
    backend::shutdown();
}

#[derive(Debug)]
pub struct GenOutcome {
    pub prompt_tokens: u32,
    pub gen_tokens: u32,
}

// ---------------------------------------------------------------------------
// Backend real (llama.cpp via shim C++)
// ---------------------------------------------------------------------------

#[cfg(not(xcution_no_llama))]
mod backend {
    use super::{fallback_chat, EngineEvent, GenOutcome, GenParams, LoadedInfo};
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int, c_void};
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::Arc;

    pub type Handle = *mut c_void;

    #[repr(C)]
    struct XcLoadInfo {
        ok: i32,
        n_ctx_train: i32,
        n_ctx: i32,
        reserved: i32,
        model_size: i64,
        error: [c_char; 256],
    }

    type PieceCb = extern "C" fn(user: *mut c_void, piece: *const c_char, len: i32);
    type StopCb = extern "C" fn(user: *mut c_void) -> i32;
    type LogCb = extern "C" fn(user: *mut c_void, level: i32, msg: *const c_char, len: i32);

    extern "C" {
        fn xc_set_log_callback(cb: LogCb, user: *mut c_void);
        fn xc_backend_init();
        fn xc_backend_free();
        fn xc_load(
            path: *const c_char,
            n_threads: i32,
            kv_type: i32,
            n_ctx: u32,
            out: *mut XcLoadInfo,
        ) -> *mut c_void;
        fn xc_free(handle: *mut c_void);
        fn xc_format_chat(
            handle: *mut c_void,
            roles: *const *const c_char,
            contents: *const *const c_char,
            n_msg: i32,
            add_assistant: i32,
            out: *mut c_char,
            out_len: i32,
        ) -> i32;
        fn xc_count_tokens(handle: *mut c_void, text: *const c_char, text_len: i32) -> i32;
        fn xc_generate(
            handle: *mut c_void,
            prompt: *const c_char,
            prompt_len: i32,
            max_tokens: i32,
            temp: f32,
            top_p: f32,
            top_k: i32,
            repeat_penalty: f32,
            seed: u32,
            on_piece: PieceCb,
            user: *mut c_void,
            should_stop: StopCb,
            out_prompt_tokens: *mut i32,
            out_gen_tokens: *mut i32,
            err: *mut c_char,
            err_len: i32,
        ) -> i32;
    }

    extern "C" fn log_cb(_user: *mut c_void, level: i32, msg: *const c_char, len: i32) {
        if msg.is_null() || len <= 0 {
            return;
        }
        let bytes = unsafe { std::slice::from_raw_parts(msg as *const u8, len as usize) };
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        match level {
            4 => log::error!(target: "llama", "{text}"),
            3 => log::warn!(target: "llama", "{text}"),
            _ => log::debug!(target: "llama", "{text}"),
        }
    }

    pub fn init() {
        unsafe {
            xc_set_log_callback(log_cb, std::ptr::null_mut());
            xc_backend_init();
        }
    }

    pub fn shutdown() {
        unsafe { xc_backend_free() };
    }

    pub fn null_handle() -> Handle {
        std::ptr::null_mut()
    }

    pub fn is_null(h: Handle) -> bool {
        h.is_null()
    }

    pub fn free(h: Handle) {
        unsafe { xc_free(h) };
    }

    fn cstr(s: &str) -> CString {
        let cleaned: String = s
            .chars()
            .map(|c| if c == '\0' { ' ' } else { c })
            .collect();
        CString::new(cleaned).unwrap_or_else(|_| CString::new("").unwrap())
    }

    pub fn load(
        path: &Path,
        n_threads: i32,
        kv_pref: &str,
    ) -> Result<(Handle, LoadedInfo), String> {
        use std::os::unix::ffi::OsStrExt;
        let raw = path.as_os_str().as_bytes();
        if raw.contains(&0) {
            return Err("caminho inválido".into());
        }
        let cpath = CString::new(raw).map_err(|_| "caminho inválido".to_string())?;

        // (código, nome) — 0=f16, 1=q8_0, 2=q4_0
        let attempts: &[(i32, &'static str)] = match kv_pref {
            "f16" => &[(0, "f16")],
            "q8" => &[(1, "q8_0")],
            "q4" => &[(2, "q4_0")],
            _ => &[(1, "q8_0"), (2, "q4_0")],
        };

        let mut last_err = String::from("falha ao carregar o modelo");
        for (kv_code, kv_name) in attempts {
            let mut info: XcLoadInfo = unsafe { std::mem::zeroed() };
            let h = unsafe { xc_load(cpath.as_ptr(), n_threads, *kv_code, 0, &mut info) };
            if !h.is_null() && info.ok != 0 {
                let loaded = LoadedInfo {
                    model_id: String::new(),
                    n_ctx_train: info.n_ctx_train.max(0) as u32,
                    n_ctx: info.n_ctx.max(0) as u32,
                    model_size_bytes: info.model_size.max(0) as u64,
                    kv_used: kv_name,
                };
                return Ok((h, loaded));
            }
            if !h.is_null() {
                unsafe { xc_free(h) };
            }
            let msg = unsafe { CStr::from_ptr(info.error.as_ptr()) }
                .to_string_lossy()
                .trim()
                .to_string();
            if !msg.is_empty() {
                last_err = msg;
            }
        }
        Err(last_err)
    }

    pub fn format_chat(handle: Handle, messages: &[(String, String)]) -> String {
        let roles: Vec<CString> = messages.iter().map(|(r, _)| cstr(r)).collect();
        let contents: Vec<CString> = messages.iter().map(|(_, c)| cstr(c)).collect();
        let role_ptrs: Vec<*const c_char> = roles.iter().map(|c| c.as_ptr()).collect();
        let content_ptrs: Vec<*const c_char> = contents.iter().map(|c| c.as_ptr()).collect();
        let n = messages.len() as i32;
        let needed = unsafe {
            xc_format_chat(
                handle,
                role_ptrs.as_ptr(),
                content_ptrs.as_ptr(),
                n,
                1,
                std::ptr::null_mut(),
                0,
            )
        };
        if needed > 0 && needed < 64 * 1024 * 1024 {
            let mut buf = vec![0u8; needed as usize + 1];
            let written = unsafe {
                xc_format_chat(
                    handle,
                    role_ptrs.as_ptr(),
                    content_ptrs.as_ptr(),
                    n,
                    1,
                    buf.as_mut_ptr() as *mut c_char,
                    buf.len() as i32,
                )
            };
            if written > 0 {
                buf.truncate(written as usize);
                if let Ok(s) = String::from_utf8(buf) {
                    return s;
                }
            }
        }
        fallback_chat(messages)
    }

    #[allow(dead_code)]
    pub fn count_tokens(handle: Handle, text: &str) -> i32 {
        unsafe { xc_count_tokens(handle, text.as_ptr() as *const c_char, text.len() as i32) }
    }

    struct GenCtx {
        gen_id: u64,
        tx: Sender<EngineEvent>,
        stop: Arc<AtomicBool>,
    }

    extern "C" fn on_piece(user: *mut c_void, piece: *const c_char, len: i32) {
        if user.is_null() || piece.is_null() || len <= 0 {
            return;
        }
        let ctx = unsafe { &*(user as *const GenCtx) };
        let bytes = unsafe { std::slice::from_raw_parts(piece as *const u8, len as usize) };
        let text = String::from_utf8_lossy(bytes).into_owned();
        let _ = ctx.tx.send(EngineEvent::Token {
            gen_id: ctx.gen_id,
            text,
        });
    }

    extern "C" fn on_stop(user: *mut c_void) -> i32 {
        if user.is_null() {
            return 1;
        }
        let ctx = unsafe { &*(user as *const GenCtx) };
        if ctx.stop.load(Ordering::Relaxed) {
            1
        } else {
            0
        }
    }

    pub fn generate(
        handle: Handle,
        messages: &[(String, String)],
        params: &GenParams,
        stop: &Arc<AtomicBool>,
        tx: &Sender<EngineEvent>,
        gen_id: u64,
    ) -> Result<GenOutcome, String> {
        let prompt = format_chat(handle, messages);
        let cprompt = cstr(&prompt);
        let mut out_prompt: c_int = 0;
        let mut out_gen: c_int = 0;
        let mut err = [0 as c_char; 256];

        // Ponteiro para GenCtx vive durante toda a chamada síncrona.
        let ctx = GenCtx {
            gen_id,
            tx: tx.clone(),
            stop: Arc::clone(stop),
        };
        let user = &ctx as *const GenCtx as *mut c_void;

        let rc = unsafe {
            xc_generate(
                handle,
                cprompt.as_ptr(),
                prompt.len() as i32,
                params.max_tokens,
                params.temp,
                params.top_p,
                params.top_k,
                params.repeat_penalty,
                params.seed,
                on_piece,
                user,
                on_stop,
                &mut out_prompt,
                &mut out_gen,
                err.as_mut_ptr(),
                err.len() as i32,
            )
        };
        if rc == 0 {
            Ok(GenOutcome {
                prompt_tokens: out_prompt.max(0) as u32,
                gen_tokens: out_gen.max(0) as u32,
            })
        } else {
            let msg = unsafe { CStr::from_ptr(err.as_ptr()) }
                .to_string_lossy()
                .trim()
                .to_string();
            Err(if msg.is_empty() {
                format!("falha na geração (código {rc})")
            } else {
                msg
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Backend ausente (cargo check local / build sem vendor/llama)
// ---------------------------------------------------------------------------

#[cfg(xcution_no_llama)]
mod backend {
    use super::{EngineEvent, GenOutcome, GenParams, LoadedInfo};
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::Sender;
    use std::sync::Arc;

    pub type Handle = ();

    const NO_ENGINE: &str =
        "motor local não incluído neste build (o APK do CI compila o llama.cpp; veja docs/BUILD.md)";

    pub fn init() {}
    pub fn shutdown() {}
    pub fn null_handle() -> Handle {}
    pub fn is_null(_h: Handle) -> bool {
        true
    }
    pub fn free(_h: Handle) {}
    pub fn load(
        _path: &Path,
        _n_threads: i32,
        _kv_pref: &str,
    ) -> Result<(Handle, LoadedInfo), String> {
        Err(NO_ENGINE.into())
    }
    pub fn generate(
        _handle: Handle,
        _messages: &[(String, String)],
        _params: &GenParams,
        _stop: &Arc<AtomicBool>,
        _tx: &Sender<EngineEvent>,
        _gen_id: u64,
    ) -> Result<GenOutcome, String> {
        Err(NO_ENGINE.into())
    }
}

/// Formatação de emergência quando o GGUF não tem template de chat aplicável.
pub fn fallback_chat(messages: &[(String, String)]) -> String {
    let mut s = String::new();
    for (role, content) in messages {
        let who = match role.as_str() {
            "system" => "Sistema",
            "assistant" => "XCution",
            _ => "Usuário",
        };
        s.push_str("### ");
        s.push_str(who);
        s.push('\n');
        s.push_str(content);
        s.push_str("\n\n");
    }
    s.push_str("### XCution\n");
    s
}
