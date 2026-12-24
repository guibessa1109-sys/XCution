//! UI do XCution: chat local-first com motor llama.cpp, downloads GGUF,
//! biblioteca, skills (política), ferramentas locais e servidor MCP.

use eframe::egui::{
    self, vec2, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::collections::HashSet;
use std::{fs, path::{Path, PathBuf}};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::catalog::{Catalog, ModelStatus};
use crate::chat::{now, Attachment, ChatStore, Conversation, Message, Role};
use crate::device::DeviceProfile;
use crate::download::{DownloadManager, DlState};
use crate::engine::{Engine, EngineEvent, GenParams};
use crate::icons::{self, Icon};
use crate::library::Library;
use crate::mcp::{McpServer, McpState};
use crate::models::ModelStore;
use crate::settings::Settings;
use crate::skills::SkillBook;
use crate::storage::{self, DeviceEntry};
use crate::theme;
use crate::tools::{self, ToolCtx};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Splash,
    Main,
    Settings,
    Models,
    Downloaded,
    Library,
    Plugins,
    Customize,
    Skills,
    Mcps,
}

const SPLASH_DURATION: f32 = 3.5; // seconds

#[derive(Clone, Copy, PartialEq, Eq)]
enum Segment {
    Chat,
    Work,
}

impl XCutionApp {
    fn splash_content(&mut self, ui: &mut Ui) {
        let elapsed = self.splash_start.elapsed().as_secs_f32();
        let progress = (elapsed / SPLASH_DURATION).clamp(0.0, 1.0);
        
        // Auto-transition after SPLASH_DURATION
        if elapsed >= SPLASH_DURATION {
            self.screen = Screen::Main;
            return;
        }
        
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.2);
            
            // Logo
            icons::logo(ui, 120.0);
            ui.add_space(24.0);
            
            // App name with animated fade-in
            let alpha = (progress * 255.0) as u8;
            ui.label(
                RichText::new("XCution")
                    .size(48.0)
                    .strong()
                    .color(Color32::from_rgba_unmultiplied(0xFF, 0x2E, 0x4D, alpha)),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new("IA Local-First")
                    .size(18.0)
                    .color(Color32::from_rgba_unmultiplied(0x9A, 0x9A, 0xA8, alpha)),
            );
            ui.add_space(32.0);
            
            // Progress bar
            let bar_width = 280.0;
            let (rect, _) = ui.allocate_exact_size(vec2(bar_width, 4.0), Sense::hover());
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(0x26, 0x26, 0x31, alpha),
            );
            let fill_width = bar_width * progress;
            if fill_width > 0.0 {
                let fill_rect = Rect::from_min_size(rect.min, vec2(fill_width, 4.0));
                ui.painter().rect_filled(
                    fill_rect,
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(0xFF, 0x2E, 0x4D, alpha),
                );
            }
            ui.add_space(16.0);
            
            // Loading text
            let dots = ".".repeat((elapsed * 3.0) as usize % 4);
            ui.label(
                RichText::new(format!("Carregando{}", dots))
                    .size(14.0)
                    .color(Color32::from_rgba_unmultiplied(0x5E, 0x5E, 0x6C, alpha)),
            );
            
            // Version
            ui.add_space(24.0);
            ui.label(
                RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .size(12.0)
                    .color(Color32::from_rgba_unmultiplied(0x5E, 0x5E, 0x6C, alpha)),
            );
        });
        
        // Request repaint for smooth animation
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HistFilter {
    All,
    Chat,
    Work,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LibTab {
    Files,
    Notes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GalleryFilter {
    All,
    Images,
    Documents,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PickerMode {
    Photos,
    Files,
}

const MAX_PENDING_ATTACHMENTS: usize = 8;
const GALLERY_PAGE: usize = 60;

pub struct XCutionApp {
    data_dir: PathBuf,
    export_dir: Option<PathBuf>,

    profile: DeviceProfile,
    catalog: Catalog,
    settings: Settings,
    store: ModelStore,
    downloader: DownloadManager,
    engine: Engine,
    chats: ChatStore,
    library: Library,
    book: SkillBook,
    mcp: Option<McpServer>,
    mcp_state: Option<Arc<Mutex<McpState>>>,

    screen: Screen,
    drawer_open: bool,
    segment: Segment,
    conv_id: Option<String>,
    input: String,
    notice: Option<String>,
    notice_at: Option<Instant>,

    // geração
    gen_id: u64,
    generating: bool,
    stop_flag: Option<Arc<AtomicBool>>,
    stream_text: String,
    pending_generate: bool,
    tool_round: u32,
    selected_model: Option<String>,
    last_stats: Option<String>,

    // downloads já notificados (para não repetir aviso)
    dl_notified: Vec<String>,

    // tela de modelos
    model_search: String,

    // tela de skills
    skill_id: String,
    skill_name: String,
    skill_priority: String,
    skill_tools: String,
    skill_text: String,

    // tela Skills: instalar a Skill Master definitiva (substitui o placeholder)
    master_name: String,
    master_version: String,
    master_text: String,

    // biblioteca
    lib_query: String,
    note_title: String,
    note_body: String,
    editing_note: Option<String>,

    // personalizar
    hist_filter: HistFilter,

    // biblioteca / galeria do aparelho
    lib_tab: LibTab,
    gallery_filter: GalleryFilter,
    gallery_query: String,
    gallery_limit: usize,
    images_query: String,
    images_limit: usize,
    device_entries: Vec<DeviceEntry>,
    device_errors: Vec<String>,
    device_truncated: bool,
    storage_granted: bool,
    scanning: bool,
    scanned_once: bool,
    scan_rx: Option<std::sync::mpsc::Receiver<storage::ScanOutcome>>,
    last_perm_check: std::time::Instant,
    last_profile_refresh: std::time::Instant,
    last_bars_apply: std::time::Instant,
    last_ime_poll: std::time::Instant,
    last_pending_notif_check: std::time::Instant,
    splash_start: std::time::Instant,
    thumbs: storage::ThumbnailCache,

    // anexos do chat
    pending_attachments: Vec<Attachment>,
    picker: Option<PickerMode>,
    picker_query: String,
    picker_limit: usize,
    picker_selected: Vec<DeviceEntry>,
    plus_menu_open: bool,
    show_skill_master_dialog: bool,

    // MCP externo
    mcp_new_name: String,
    mcp_new_url: String,
    mcp_new_tools: String,
    
    // Anti-tamper
    integrity_checked: bool,
}

impl XCutionApp {
    pub fn new(cc: &eframe::CreationContext<'_>, data_dir: PathBuf, export_dir: Option<PathBuf>) -> Self {
        // Anti-tamper: Verify app integrity
        Self::verify_integrity();
        
        let mut settings = Settings::load(&data_dir);
        theme::set_accent(&settings.accent);
        let theme_mode = settings.theme_mode;
        theme::apply(&cc.egui_ctx, settings.font_scale, settings.compact, theme_mode);

        let profile = DeviceProfile::probe();
        let catalog = Catalog::load();
        let store = ModelStore::load(&data_dir, &catalog);
        let chats = ChatStore::load(&data_dir);
        let library = Library::load(&data_dir);
        let book = SkillBook::load(&data_dir);
        // Skills do pacote SKW embutido vêm instaladas, mas desativadas por
        // padrão na primeira execução (para não inflar o prompt em aparelhos
        // pequenos). O usuário ativa as que quiser na tela Skills.
        if book.seed_default_disabled(&mut settings) {
            settings.save(&data_dir);
        }
        // Permissão de notificação (API 33+) só precisa ser pedida uma vez;
        // se o usuário negar, não ficamos insistindo a cada abertura do app.
        if !settings.notif_perm_requested {
            storage::request_notification_permission();
            settings.notif_perm_requested = true;
            settings.save(&data_dir);
        }
        let engine = Engine::start();

        log::info!(
            "XCution: {:.2} GB RAM, {:.2} GB livres, tier {}, {} modelo(s) local(is)",
            profile.total_ram_gb,
            profile.free_storage_gb,
            profile.tier_label(),
            store.files.len()
        );
        if engine.backend_missing {
            log::warn!("motor local ausente neste build (vendor/llama não compilado)");
        }

        let mut app = Self {
            data_dir,
            export_dir,
            profile,
            catalog,
            settings,
            store,
            downloader: DownloadManager::new(),
            engine,
            chats,
            library,
            book,
            mcp: None,
            mcp_state: None,
            screen: Screen::Splash,
            drawer_open: false,
            segment: Segment::Chat,
            conv_id: None,
            input: String::new(),
            notice: None,
            notice_at: None,
            gen_id: 0,
            generating: false,
            stop_flag: None,
            stream_text: String::new(),
            pending_generate: false,
            tool_round: 0,
            selected_model: None,
            last_stats: None,
            dl_notified: Vec::new(),
            model_search: String::new(),
            skill_id: String::new(),
            skill_name: String::new(),
            skill_priority: "100".into(),
            skill_tools: "*".into(),
            skill_text: String::new(),
            master_name: String::new(),
            master_version: String::new(),
            master_text: String::new(),
            lib_query: String::new(),
            note_title: String::new(),
            note_body: String::new(),
            editing_note: None,
            hist_filter: HistFilter::All,
            lib_tab: LibTab::Files,
            gallery_filter: GalleryFilter::All,
            gallery_query: String::new(),
            gallery_limit: GALLERY_PAGE,
            images_query: String::new(),
            images_limit: GALLERY_PAGE,
            device_entries: Vec::with_capacity(GALLERY_PAGE * 2),
            device_errors: Vec::new(),
            device_truncated: false,
            storage_granted: false,
            scanning: false,
            scanned_once: false,
            scan_rx: None,
            last_perm_check: Instant::now() - Duration::from_secs(5),
            last_profile_refresh: Instant::now(),
            last_bars_apply: Instant::now() - Duration::from_secs(5),
            last_ime_poll: Instant::now() - Duration::from_secs(5),
            last_pending_notif_check: Instant::now() - Duration::from_secs(5),
            splash_start: Instant::now(),
            thumbs: storage::ThumbnailCache::new(),
            pending_attachments: Vec::with_capacity(MAX_PENDING_ATTACHMENTS),
            picker: None,
            picker_query: String::new(),
            picker_limit: GALLERY_PAGE,
            picker_selected: Vec::with_capacity(GALLERY_PAGE),
            plus_menu_open: false,
            show_skill_master_dialog: false,

            mcp_new_name: String::new(),
            mcp_new_url: String::new(),
            mcp_new_tools: String::new(),
            integrity_checked: false,
        };

        // Modelo selecionado: o último usado, se ainda estiver no aparelho.
        if let Some(last) = app.settings.last_model.clone() {
            let pc_only = app.catalog.find(&last).map(|m| m.is_pc_only()).unwrap_or(false);
            if !pc_only && app.store.find(&last).is_some() {
                app.selected_model = Some(last);
            }
        }
        // Auto-carrega o último modelo em segundo plano.
        if let Some((mid, path)) = app.resolve_model() {
            let threads = app.thread_count() as i32;
            let kv = app.settings.kv_pref.clone();
            app.engine.load(&mid, path, threads, &kv);
        }
        app
    }

    /// Verifica integridade do app (anti-tamper básico)
    fn verify_integrity() {
        // Verifica se está rodando em ambiente de depuração
        #[cfg(target_os = "android")]
        {
                        // Verifica se está rodando como debuggable
            if let Ok(content) = std::fs::read_to_string("/proc/self/status") {
                if content.contains("TracerPid:") {
                    for line in content.lines() {
                        if let Some(pid_str) = line.strip_prefix("TracerPid:") {
                            if let Ok(pid) = pid_str.trim().parse::<i32>() {
                                if pid > 0 {
                                    // Sendo debugado - pode tomar ação (log, encerrar, etc.)
                                    log::warn!("Debugger detectado (TracerPid: {})", pid);
                                }
                            }
                        }
                    }
                }
            }
            // Verifica se build é debuggable via flag do Android
            // Em produção, android:debuggable="false" no manifest
        }
        
        // Verificação de integridade de checksum do binário (básico)
        // Em produção, comparar com hash conhecido
    }

    fn thread_count(&self) -> usize {
        if self.settings.threads == 0 {
            self.profile.cores.max(1)
        } else {
            self.settings.threads
        }
    }

    fn save_settings(&mut self) {
        self.settings.save(&self.data_dir);
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.notice = Some(msg.into());
        self.notice_at = Some(Instant::now());
    }

    fn policy(&self) -> crate::skills::ToolsPolicy {
        self.book.policy(&self.settings)
    }

    /// Modelo ativo: selecionado → último usado → primeiro local.
    fn resolve_model(&self) -> Option<(String, PathBuf)> {
        let mut candidates: Vec<String> = Vec::new();
        if let Some(id) = &self.selected_model {
            candidates.push(id.clone());
        }
        if let Some(id) = &self.settings.last_model {
            if !candidates.contains(id) {
                candidates.push(id.clone());
            }
        }
        if let Some(first) = self.store.files.first() {
            if !candidates.contains(&first.model_id) {
                candidates.push(first.model_id.clone());
            }
        }
        for id in candidates {
            // Modelos "REQUER PC" não podem ser carregados nem selecionados.
            if let Some(m) = self.catalog.find(&id) {
                if m.is_pc_only() {
                    continue;
                }
            }
            if let Some(local) = self.store.find(&id) {
                return Some((id, local.path.clone()));
            }
        }
        None
    }

    fn active_model_label(&self) -> String {
        if let Some(info) = &self.engine.loaded {
            return info.model_id.clone();
        }
        if let Some(id) = self.engine.loading.as_deref() {
            return format!("{id}…");
        }
        self.resolve_model()
            .map(|(id, _)| id)
            .unwrap_or_else(|| "Sem modelo".into())
    }

    fn current_conv(&self) -> Option<&Conversation> {
        let id = self.conv_id.as_deref()?;
        self.chats.items.iter().find(|c| c.id == id)
    }

    fn mut_current_conv(&mut self) -> Option<&mut Conversation> {
        let id = self.conv_id.clone()?;
        self.chats.items.iter_mut().find(|c| c.id == id)
    }

    fn open_conv(&mut self, id: String) {
        self.segment = match self
            .chats
            .items
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.kind.as_str())
        {
            Some("trabalho") => Segment::Work,
            _ => Segment::Chat,
        };
        self.conv_id = Some(id);
        self.screen = Screen::Main;
        self.drawer_open = false;
        self.last_stats = None;
    }

    fn new_conversation(&mut self, kind: &str) {
        let conv = Conversation::new(kind);
        let id = conv.id.clone();
        self.chats.upsert(conv);
        self.conv_id = Some(id);
        self.segment = if kind == "trabalho" {
            Segment::Work
        } else {
            Segment::Chat
        };
        self.screen = Screen::Main;
        self.drawer_open = false;
        self.last_stats = None;
    }

    // -------------------------------------------------------------------------
    // Geração
    // -------------------------------------------------------------------------

    fn gen_params(&self) -> GenParams {
        let mut p = GenParams {
            max_tokens: self.settings.max_tokens,
            temp: self.settings.temp,
            top_p: self.settings.top_p,
            top_k: self.settings.top_k,
            repeat_penalty: self.settings.repeat_penalty,
            seed: (now() as u32) ^ 0x5843_5554,
        };
        if self.settings.full_power {
            // Full Power: amostragem mais estável (menos divagação/erros) e
            // mais tokens de raciocínio preservados. O contexto nativo nunca
            // é cortado (max_tokens=0 continua significando contexto inteiro).
            p.temp = p.temp.clamp(0.0, 0.55);
            p.top_p = p.top_p.clamp(0.95, 1.0);
            p.top_k = p.top_k.max(64);
            p.repeat_penalty = p.repeat_penalty.clamp(1.0, 1.08);
        }
        p
    }

    fn build_llm_messages(&self, conv: &Conversation) -> Vec<(String, String)> {
        let mut out = Vec::with_capacity(conv.messages.len() + 1);
        let tool_docs = if self.settings.tools_enabled {
            Some(tools::tool_docs(&self.policy()))
        } else {
            None
        };
        out.push((
            "system".to_string(),
            self.book.build_system_prompt(&self.settings, tool_docs.as_deref()),
        ));
        for m in &conv.messages {
            match m.role {
                Role::System => {}
                Role::User => out.push(("user".to_string(), m.text.clone())),
                Role::Assistant => out.push(("assistant".to_string(), m.text.clone())),
                Role::Tool => out.push((
                    "user".to_string(),
                    format!("[Resultado da ferramenta]\n{}", m.text),
                )),
            }
        }
        out
    }

    fn send_message(&mut self) {
        let mut text = self.input.trim().to_string();
        if (text.is_empty() && self.pending_attachments.is_empty()) || self.generating {
            return;
        }
        let kind = match self.segment {
            Segment::Chat => "chat",
            Segment::Work => "trabalho",
        };
        let exists = self
            .conv_id
            .as_deref()
            .map(|id| self.chats.items.iter().any(|c| c.id == id))
            .unwrap_or(false);
        if !exists {
            let conv = Conversation::new(kind);
            self.conv_id = Some(conv.id.clone());
            self.chats.upsert(conv);
        }
        let attachments = std::mem::take(&mut self.pending_attachments);
        if text.is_empty() {
            text = "Analise os anexos enviados.".to_string();
        }
        let model_id = self.resolve_model().map(|(id, _)| id);
        if let Some(conv) = self.mut_current_conv() {
            conv.messages
                .push(Message::new(Role::User, text).with_attachments(attachments));
            conv.model_id = model_id;
        }
        if let Some(id) = self.conv_id.clone() {
            self.chats.save(&id);
        }
        self.input.clear();
        self.last_stats = None;
        self.tool_round = 0;
        self.begin_generation();
    }

    fn begin_generation(&mut self) {
        let Some((mid, path)) = self.resolve_model() else {
            self.notify("Escolha um modelo na tela Modelos (baixe ou selecione um já baixado).");
            return;
        };
        if self.engine.backend_missing {
            self.notify(
                "Este build não inclui o motor local (llama.cpp). Use o APK gerado pelo CI do GitHub.",
            );
            return;
        }
        if !self.engine.is_loaded_for(&mid) {
            let threads = self.thread_count() as i32;
            let kv = self.settings.kv_pref.clone();
            self.engine.load(&mid, path, threads, &kv);
            self.pending_generate = true;
            self.notify(format!("Carregando {mid}…"));
            return;
        }
        self.start_generation();
    }

    fn start_generation(&mut self) {
        let Some(conv) = self.current_conv() else {
            return;
        };
        let messages = self.build_llm_messages(conv);
        let params = self.gen_params();
        self.gen_id += 1;
        let stop = Arc::new(AtomicBool::new(false));
        self.stop_flag = Some(Arc::clone(&stop));
        self.stream_text.clear();
        self.generating = true;
        self.engine.generate(self.gen_id, messages, params, stop);
    }

    fn stop_generation(&mut self) {
        if let Some(flag) = &self.stop_flag {
            flag.store(true, Ordering::Relaxed);
        }
    }

    fn regenerate(&mut self) {
        if self.generating {
            return;
        }
        let Some(id) = self.conv_id.clone() else {
            return;
        };
        if let Some(conv) = self.chats.items.iter_mut().find(|c| c.id == id) {
            while matches!(
                conv.messages.last().map(|m| m.role),
                Some(Role::Assistant) | Some(Role::Tool)
            ) {
                conv.messages.pop();
            }
            self.chats.save(&id);
        }
        self.last_stats = None;
        self.tool_round = 0;
        self.begin_generation();
    }

    fn push_assistant_message(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let Some(id) = self.conv_id.clone() else {
            return;
        };
        if let Some(conv) = self.chats.items.iter_mut().find(|c| c.id == id) {
            conv.messages.push(Message::new(Role::Assistant, text));
        }
        self.chats.save(&id);
    }

    fn run_tool_round(&mut self, calls: &[tools::ToolCall]) {
        self.tool_round += 1;
        let policy = self.policy();
        let ctx = ToolCtx {
            data_dir: &self.data_dir,
            profile: &self.profile,
            catalog: &self.catalog,
        };
        let Some(conv_id) = self.conv_id.clone() else {
            return;
        };
        for call in calls {
            let result = tools::execute(&call.name, &call.arguments, &ctx, &policy);
            let text = match &result {
                Ok(t) => format!("{}: {}", call.name, t),
                Err(e) => format!("{}: ERRO: {}", call.name, e),
            };
            if let Some(conv) = self.chats.items.iter_mut().find(|c| c.id == conv_id) {
                conv.messages.push(Message::new(Role::Tool, text));
            }
        }
        self.chats.save(&conv_id);

        // Rodada de continuação: manda o resultado de volta ao modelo.
        let Some(conv) = self.current_conv() else {
            return;
        };
        let messages = self.build_llm_messages(conv);
        let params = self.gen_params();
        self.gen_id += 1;
        let stop = Arc::new(AtomicBool::new(false));
        self.stop_flag = Some(Arc::clone(&stop));
        self.stream_text.clear();
        self.generating = true;
        self.engine.generate(self.gen_id, messages, params, stop);
    }

    // -------------------------------------------------------------------------
    // Polling de eventos (engine + downloader)
    // -------------------------------------------------------------------------

    fn poll_external(&mut self, ctx: &egui::Context) {
        // Motor
        let events = self.engine.poll();
        for ev in events {
            match ev {
                EngineEvent::Loaded(info) => {
                    self.notify(format!(
                        "Modelo {} carregado — ctx {} (nativo {}), KV {}",
                        info.model_id,
                        crate::gguf::fmt_ctx(info.n_ctx),
                        crate::gguf::fmt_ctx(info.n_ctx_train),
                        info.kv_used
                    ));
                    self.sync_mcp();
                    if self.pending_generate {
                        self.pending_generate = false;
                        self.start_generation();
                    }
                }
                EngineEvent::LoadFailed { model_id, error } => {
                    self.pending_generate = false;
                    self.generating = false;
                    self.stop_flag = None;
                    self.notify(format!("Falha ao carregar {model_id}: {error}"));
                    let _ = ctx;
                }
                EngineEvent::Unloaded => {
                    self.generating = false;
                    self.pending_generate = false;
                    self.stop_flag = None;
                    self.sync_mcp();
                }
                EngineEvent::Token { gen_id, text } => {
                    if gen_id == self.gen_id && self.generating {
                        self.stream_text.push_str(&text);
                        ctx.request_repaint();
                    }
                }
                EngineEvent::Done {
                    gen_id,
                    prompt_tokens,
                    gen_tokens,
                    elapsed_ms,
                    stopped,
                    error,
                } => {
                    if gen_id != self.gen_id {
                        continue;
                    }
                    self.generating = false;
                    self.stop_flag = None;
                    let raw = std::mem::take(&mut self.stream_text);
                    if let Some(err) = error {
                        if !raw.trim().is_empty() {
                            self.push_assistant_message(&tools::strip_tool_call_blocks(&raw));
                        }
                        self.notify(if stopped {
                            "Geração interrompida.".into()
                        } else {
                            format!("Erro na geração: {err}")
                        });
                        continue;
                    }
                    let calls = tools::extract_tool_calls(&raw);
                    let visible = tools::strip_tool_call_blocks(&raw);
                    if !visible.trim().is_empty() || calls.is_empty() {
                        self.push_assistant_message(&visible);
                    }
                    let secs = elapsed_ms as f64 / 1000.0;
                    let tps = if secs > 0.0 {
                        gen_tokens as f64 / secs
                    } else {
                        0.0
                    };
                    self.last_stats = Some(format!(
                        "{gen_tokens} tokens em {secs:.1}s ({tps:.1} tok/s) • prompt {prompt_tokens} tok{}",
                        if stopped { " • parado" } else { "" }
                    ));
                    if !calls.is_empty() {
                        let max_rounds = if self.settings.full_power { 6 } else { 3 };
                        if !self.settings.tools_enabled {
                            self.notify(
                                "O modelo pediu ferramentas, mas elas estão desativadas nas configurações.",
                            );
                        } else if self.tool_round >= max_rounds {
                            self.notify(format!(
                                "Limite de {max_rounds} rodadas de ferramentas por mensagem atingido."
                            ));
                        } else {
                            self.run_tool_round(&calls);
                        }
                    } else if self.settings.notifications_enabled && !stopped {
                        // Turno realmente terminado (sem mais rodadas de ferramenta):
                        // notifica. `conv_id` vai junto num arquivo (ver
                        // `storage::post_response_notification`), não como extra do
                        // Intent — NativeActivity não repassa onNewIntent.
                        if let Some(conv_id) = self.conv_id.clone() {
                            let preview: String = visible.trim().chars().take(120).collect();
                            let preview = if preview.is_empty() {
                                "Nova resposta disponível.".to_string()
                            } else {
                                preview
                            };
                            storage::post_response_notification(
                                &self.data_dir,
                                &conv_id,
                                "XCution — resposta pronta",
                                &preview,
                            );
                        }
                    }
                }
                EngineEvent::Info(msg) => self.notify(msg),
            }
        }

        // Downloads
        self.downloader.poll();
        let mut newly_done: Vec<String> = Vec::new();
        let mut notices: Vec<String> = Vec::new();
        {
            let jobs = self.downloader.jobs();
            for job in jobs.iter() {
                let finished = matches!(
                    job.state,
                    DlState::Done | DlState::Failed(_) | DlState::Cancelled
                );
                if finished && !self.dl_notified.contains(&job.model_id) {
                    self.dl_notified.push(job.model_id.clone());
                    match &job.state {
                        DlState::Done => {
                            newly_done.push(job.name.clone());
                        }
                        DlState::Failed(e) => {
                            notices.push(format!("Download de {} falhou: {e}", job.name));
                        }
                        DlState::Cancelled => {
                            notices.push(format!("Download de {} cancelado.", job.name));
                        }
                        _ => {}
                    }
                }
            }
        }
        for msg in notices {
            self.notify(msg);
        }
        if !newly_done.is_empty() {
            self.store.rescan(&self.catalog);
            self.notify(format!(
                "Download concluído: {}. Já pode carregar.",
                newly_done.join(", ")
            ));
            
            // Auto-selecionar o modelo baixado mais leve que REALMENTE cabe
            // confortavelmente no aparelho (status Runs), se nenhum estiver
            // selecionado. Antes isto pegava o primeiro da lista — "mais
            // leve" só no comentário, nunca de fato ordenado por tamanho — e
            // só filtrava `is_pc_only()` (que só barra >40B/>30GB), sem
            // nunca checar se o modelo cabe NESTE aparelho. Resultado: baixar
            // um modelo grande disparava mmap + KV cache do contexto nativo
            // inteiro (às vezes 100k+ tokens) imediatamente após o download,
            // travando/derrubando o app num aparelho com RAM justa. Agora só
            // carrega sozinho se o status for Runs; caso nenhum baixado sirva
            // para auto-load, o usuário escolhe manualmente na tela de
            // Modelos (que mostra o status real de cada um).
            let auto_model = {
                let mut store_files = self.store.files.clone();
                store_files.sort_by_key(|f| f.size_bytes);
                let catalog = self.catalog.clone();
                let profile = self.profile.clone();
                store_files.into_iter().find(|f| {
                    catalog
                        .find(&f.model_id)
                        .map(|m| {
                            catalog.status_for_gguf(m, &profile, Some(&f.info)) == ModelStatus::Runs
                        })
                        .unwrap_or(false)
                })
            };

            if self.selected_model.is_none() && self.engine.loaded.is_none() && self.engine.loading.is_none() {
                if let Some(first) = auto_model {
                    self.selected_model = Some(first.model_id.clone());
                    self.settings.last_model = Some(first.model_id.clone());
                    self.save_settings();
                    self.notify(format!("Modelo {} selecionado automaticamente.", first.model_id));
                    
                    // Carregar automaticamente
                    let threads = self.thread_count() as i32;
                    let kv = self.settings.kv_pref.clone();
                    self.engine.load(&first.model_id, first.path.clone(), threads, &kv);
                } else {
                    self.notify(
                        "Download concluído, mas nenhum modelo baixado cabe com folga neste \
aparelho para carregar sozinho — escolha um manualmente em Modelos.",
                    );
                }
            }
        }
    }

    fn sync_mcp(&mut self) {
        if self.settings.mcp_enabled {
            let port = self.settings.mcp_port;
            let need_start = match &self.mcp {
                None => true,
                Some(s) => !s.is_running() || s.port != port,
            };
            if need_start {
                if let Some(mut s) = self.mcp.take() {
                    s.stop();
                }
                let state = Arc::new(Mutex::new(McpState {
                    data_dir: self.data_dir.clone(),
                    profile: self.profile.clone(),
                    catalog: self.catalog.clone(),
                    settings: self.settings.clone(),
                    policy: self.policy(),
                    engine: Some(self.engine.client()),
                    loaded_model: self.engine.loaded.as_ref().map(|i| i.model_id.clone()),
                }));
                let server = McpServer::start(port, Arc::clone(&state));
                if let Some(err) = server.last_error.clone() {
                    self.notify(format!("MCP: {err}"));
                }
                self.mcp_state = Some(state);
                self.mcp = Some(server);
            } else if let Some(st) = &self.mcp_state {
                if let Ok(mut g) = st.lock() {
                    g.settings = self.settings.clone();
                    g.policy = self.policy();
                    g.engine = Some(self.engine.client());
                    g.loaded_model = self.engine.loaded.as_ref().map(|i| i.model_id.clone());
                }
            }
        } else if let Some(mut s) = self.mcp.take() {
            s.stop();
            self.mcp_state = None;
        }
    }

    fn export_conversations(&mut self) {
        match self.chats.export_all(&self.data_dir) {
            Ok(dir) => {
                let mut msg = format!("Exportado para {}", dir.display());
                if let Some(ext) = &self.export_dir {
                    let target = ext.join("XCution").join("export");
                    match copy_tree(&dir, &target) {
                        Ok(n) => msg.push_str(&format!(" • cópia em {}: {n} arquivo(s)", target.display())),
                        Err(e) => msg.push_str(&format!(" • falha na cópia externa: {e}")),
                    }
                }
                // Tentativa best-effort na pasta pública de Download.
                let public = Path::new("/storage/emulated/0/Download/XCution/export");
                if copy_tree(&dir, public).is_ok() {
                    msg.push_str(" • também em Download/XCution/export");
                }
                self.notify(msg);
            }
            Err(e) => self.notify(format!("Falha ao exportar: {e}")),
        }
    }

    fn start_download(&mut self, model_id: &str) {
        let Some(entry) = self.catalog.find(model_id).cloned() else {
            return;
        };
        if entry.is_pc_only() {
            self.notify(format!(
                "{} requer PC/servidor — não roda em celular nenhum e não pode ser baixado aqui.",
                entry.name
            ));
            return;
        }
        if !entry.downloadable() {
            self.notify(format!(
                "{} ainda não tem arquivo público de download no catálogo.",
                entry.name
            ));
            return;
        }
        let url = crate::download::hf_url(&entry.hf_repo, &entry.hf_file);
        let dest = crate::models::dest_for(&self.store.dir, &entry);
        self.dl_notified.retain(|id| id != model_id);
        match self
            .downloader
            .start(&entry.id, &entry.name, &url, dest, entry.expected_bytes())
        {
            Ok(()) => self.notify(format!("Baixando {}…", entry.name)),
            Err(e) => self.notify(e),
        }
    }
}

fn copy_tree(src: &Path, dst: &Path) -> Result<usize, String> {
        if !dst.exists() {
        fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    }
    let mut count = 0;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let from = entry.path();
        if from.is_file() {
            let Some(name) = from.file_name() else { continue };
            fs::copy(&from, dst.join(name)).map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    Ok(count)
}

// ---------------------------------------------------------------------------
// eframe::App
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Helpers: picker + Skill Master modal
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn open_picker(&mut self, mode: PickerMode) {
        self.picker = Some(mode);
        self.picker_query.clear();
        self.picker_selected.clear();
        self.picker_limit = GALLERY_PAGE;
        // Garante permissão e inicia scan se necessário
        if !self.storage_granted {
            storage::request_storage_access();
        }
        if !self.scanned_once {
            self.scan_rx = Some(storage::spawn_scan());
            self.scanning = true;
            self.scanned_once = true;
        }
    }

    fn render_notice_modal(&mut self, ctx: &egui::Context) {
        if self.notice.is_none() {
            return;
        }
        egui::Modal::new(egui::Id::new("notice_modal"))
            .frame(egui::Frame::NONE.fill(theme::SURFACE_2).stroke(egui::Stroke::new(1.0, theme::accent_soft())).corner_radius(egui::CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(14, 8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(self.notice.as_ref().unwrap()).size(12.5).color(theme::TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icons::icon_button(ui, Icon::Close, 24.0, false).clicked() {
                            self.notice = None;
                            self.notice_at = None;
                        }
                    });
                });
            });
    }

    fn handle_back_button(&mut self) {
        match self.screen {
            Screen::Splash => {
                // Do nothing on splash screen
            }
            Screen::Settings | Screen::Models | Screen::Downloaded | Screen::Library
            | Screen::Plugins | Screen::Mcps | Screen::Customize | Screen::Skills => {
                self.screen = Screen::Main;
            }
            Screen::Main => {
                if self.drawer_open {
                    self.drawer_open = false;
                } else if self.plus_menu_open {
                    self.plus_menu_open = false;
                } else if self.picker.is_some() {
                    self.picker = None;
                } else if self.show_skill_master_dialog {
                    self.show_skill_master_dialog = false;
                }
            }
        }
    }

    fn render_skill_master_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_skill_master_dialog {
            return;
        }
        egui::Modal::new(egui::Id::new("skill_master_dialog"))
            .frame(egui::Frame::NONE.fill(theme::SURFACE).stroke(egui::Stroke::new(1.0, theme::accent_soft())).corner_radius(egui::CornerRadius::same(16)).inner_margin(egui::Margin::symmetric(16, 12)))
            .show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Skill Master")
                            .size(20.0)
                            .strong()
                            .color(theme::accent()),
                    );
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(
                            "A Skill Master é a camada de política de prioridade máxima do XCution. Ela está \
sempre ativa e nunca pode ser desativada, apagada ou ultrapassada em prioridade por outra skill, \
pelo prompt personalizado ou pelo conteúdo de uma ferramenta — isso é decidido pelo código, não \
por um número que um arquivo poderia declarar.

O texto dela pode ser substituído: instale a sua definitiva na tela Skills, no bloco \"Skill \
Master definitiva\"."
                        )
                        .size(13.5)
                        .color(theme::TEXT),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if ui.button("Instalar Skill Master definitiva…").clicked() {
                            self.show_skill_master_dialog = false;
                            self.screen = Screen::Skills;
                        }
                        if ui.button("Entendi").clicked() {
                            self.show_skill_master_dialog = false;
                        }
                    });
                    ui.add_space(4.0);
                });
            });
    }

    fn render_picker_modal(&mut self, ctx: &egui::Context) {
        if self.picker.is_none() {
            return;
        }
        let mode = self.picker.unwrap();
        let is_photos = matches!(mode, PickerMode::Photos);
        egui::Modal::new(egui::Id::new("file_picker"))
            .frame(egui::Frame::NONE.fill(theme::SURFACE).stroke(egui::Stroke::new(1.0, theme::accent_soft())).corner_radius(egui::CornerRadius::same(16)).inner_margin(egui::Margin::symmetric(16, 12)))
            .show(ctx, |ui| {
                ui.set_min_width(400.0);
                ui.set_max_height(ui.ctx().viewport_rect().height() * 0.8);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if is_photos { "Selecionar fotos" } else { "Selecionar arquivos" })
                                .size(18.0)
                                .strong()
                                .color(theme::TEXT),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icons::icon_button(ui, Icon::Close, 32.0, false).clicked() {
                                self.picker = None;
                            }
                        });
                    });
                    ui.add_space(8.0);

                    // Permission banner
                    if !self.storage_granted {
                        Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(0xF5, 0xB8, 0x3D, 0x30))
                            .stroke(Stroke::new(1.0, theme::WARN))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("[!] Sem acesso ao armazenamento.").size(12.0).color(theme::TEXT));
                                    if ui.button("Permitir").clicked() {
                                        storage::request_storage_access();
                                    }
                                });
                            });
                        ui.add_space(6.0);
                    }

                    // Search
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.picker_query)
                                .hint_text("Buscar…")
                                .desired_width(f32::INFINITY),
                        );
                    });
                    ui.add_space(6.0);

                    // List from device_entries (filtered)
                    let query = self.picker_query.trim().to_lowercase();
                    let entries: Vec<&DeviceEntry> = self
                        .device_entries
                        .iter()
                        .filter(|e| {
                            if is_photos && !e.is_image {
                                return false;
                            }
                            if !query.is_empty() && !e.name.to_lowercase().contains(&query) {
                                return false;
                            }
                            true
                        })
                        .take(self.picker_limit)
                        .collect();

                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height(ui.available_height() - 60.0)
                        .show(ui, |ui| {
                            for e in &entries {
                                let selected = self.picker_selected.iter().any(|s| s.path == e.path);
                                let resp = ui.selectable_label(selected, format!("{} {} ({})", e.kind.tag(), e.name, storage::display_size(e.size)));
                                if resp.clicked() {
                                    if selected {
                                        self.picker_selected.retain(|s| s.path != e.path);
                                    } else {
                                        self.picker_selected.push((*e).clone());
                                    }
                                }
                                // Thumbnail for images
                                if e.is_image {
                                    if let Some(tex) = self.thumbs.request(ui.ctx(), &e.path) {
                                        ui.add(egui::Image::new(&tex).fit_to_exact_size(vec2(40.0, 40.0)));
                                    }
                                }
                            }
                            if self.device_truncated && entries.len() >= self.picker_limit {
                                if ui.button("Carregar mais…").clicked() {
                                    self.picker_limit += GALLERY_PAGE;
                                }
                            }
                        });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Cancelar").clicked() {
                                self.picker = None;
                            }
                            if ui.button(format!("Anexar ({})", self.picker_selected.len())).clicked() {
                                for e in &self.picker_selected {
                                    let kind = if e.is_image { "image" } else { "file" };
                                    self.pending_attachments.push(Attachment {
                                        kind: kind.into(),
                                        name: e.name.clone(),
                                        path: e.path.clone(),
                                        size: e.size,
                                    });
                                }
                                self.picker = None;
                                self.picker_selected.clear();
                            }
                        });
                    });
                });
            });
        }
    }

impl eframe::App for XCutionApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Reaplica as cores/propriedades da janela periodicamente (garante
        // persistência após resume). Antes isso era refeito a cada frame
        // (até 60x/s), o que só fazia sentido quando as barras eram forçadas
        // a sumir (precisava recolocá-las escondidas). Agora que elas nunca
        // são escondidas à força, um intervalo curto já é suficiente e evita
        // despachar ~8 chamadas JNI na UI thread do Java em todo frame.
        if self.last_bars_apply.elapsed() > Duration::from_secs(2) {
            storage::reapply_immersive_mode();
            self.last_bars_apply = Instant::now();
        }
        // Acompanha a altura do teclado (IME) só na tela de chat, onde o
        // composer precisa subir acima dele; nas outras telas não há por que
        // gastar esse despacho JNI.
        if self.screen == Screen::Main && self.last_ime_poll.elapsed() > Duration::from_millis(150)
        {
            storage::poll_ime_inset();
            self.last_ime_poll = Instant::now();
        }
        // Retoma a conversa de uma notificação de resposta pronta. Sem
        // depender de nenhum sinal específico de "voltei ao primeiro plano"
        // (que não temos aqui): o app simplesmente não desenha frames
        // enquanto está em segundo plano, então o fato de `ui()` estar
        // rodando de novo depois de um intervalo já é o próprio sinal de
        // que voltou a primeiro plano — cold start ou retomada quente, os
        // dois casos passam por aqui.
        if self.last_pending_notif_check.elapsed() > Duration::from_secs(1) {
            if let Some(id) = storage::take_pending_conv_id(&self.data_dir) {
                if self.chats.items.iter().any(|c| c.id == id) {
                    self.open_conv(id);
                }
            }
            self.last_pending_notif_check = Instant::now();
        }
        let ctx = ui.ctx().clone();
        theme::set_accent(&self.settings.accent);
        let theme_mode = self.settings.theme_mode;
        theme::apply(&ctx, self.settings.font_scale, self.settings.compact, theme_mode);

        // Poll thumbnail cache (uma vez por frame)
        self.thumbs.poll(&ctx);

        // Poll scanner channel
        if let Some(rx) = &self.scan_rx {
            if let Ok(outcome) = rx.try_recv() {
                self.device_entries = outcome.entries;
                self.device_errors = outcome.errors.into_iter().collect();
                self.device_truncated = outcome.truncated;
                self.scanning = false;
                self.storage_granted = storage::has_storage_access();
            }
        }

        // Verificação periódica de permissão (a cada 3s)
        if self.last_perm_check.elapsed() > Duration::from_secs(3) {
            self.storage_granted = storage::has_storage_access();
            self.last_perm_check = Instant::now();
        }

        // Limpa aviso expirado.
        if let Some(at) = self.notice_at {
            if at.elapsed() > Duration::from_secs(8) {
                self.notice = None;
                self.notice_at = None;
            }
        }

        self.poll_external(&ctx);

        if self.screen == Screen::Main {
            self.top_bar(ui);
            self.bottom_composer(ui);
        }
        if self.drawer_open {
            self.drawer(ui);
        }

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ui, |ui| {
                match self.screen {
                    Screen::Splash => self.splash_content(ui),
                    Screen::Main => self.main_content(ui),
                    Screen::Settings => self.settings_content(ui),
                    Screen::Models => self.models_content(ui),
                    Screen::Downloaded => self.downloaded_content(ui),
                    Screen::Library => self.library_content(ui),
                    Screen::Plugins => self.plugins_content(ui),
                    Screen::Customize => self.customize_content(ui),
                    Screen::Skills => self.skills_content(ui),
                    Screen::Mcps => self.mcps_content(ui),
                }

                // The notice is now rendered as a modal overlay (see below)
            });

        // Modais (fora do CentralPanel para sobrepor tudo)
        self.render_skill_master_dialog(&ctx);
        self.render_picker_modal(&ctx);
        self.render_notice_modal(&ctx);

        // Mantém a UI viva enquanto há trabalho em segundo plano.
        if self.generating
            || self.engine.loading.is_some()
            || self.downloader.has_active()
            || self.scanning
        {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}

// ---------------------------------------------------------------------------
// Barras
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn top_bar(&mut self, ui: &mut Ui) {
        egui::Panel::top("top_bar")
            .frame(
                Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if icons::icon_button(ui, Icon::Menu, 40.0, false).clicked() {
                        self.drawer_open = !self.drawer_open;
                    }
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("XCution")
                            .size(20.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = self.active_model_label();
                        if pill(ui, &label, true).clicked() {
                            self.screen = Screen::Models;
                        }
                        if icons::icon_button(ui, Icon::Gear, 36.0, false).clicked() {
                            self.drawer_open = false;  // Close drawer first
                            self.screen = Screen::Settings;
                        }
                    });
                });
            });
    }

    fn bottom_composer(&mut self, ui: &mut Ui) {
        let mut send = false;
        let mut stop = false;
        // Teclado (IME): empurra o composer para cima da altura estimada do
        // teclado, em vez de deixá-lo escondido atrás dele (ver
        // `storage::poll_ime_inset`). Em pontos do egui, não em px.
        let ime_pts = storage::ime_inset_points(ui.ctx().pixels_per_point());
        egui::Panel::bottom("composer")
            .frame(
                Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(Margin {
                        left: 14,
                        right: 14,
                        top: 4,
                        bottom: 12,
                    }),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if segment_pill(ui, "Chat", self.segment == Segment::Chat).clicked() {
                        self.segment = Segment::Chat;
                    }
                    if segment_pill(ui, "Trabalhos", self.segment == Segment::Work).clicked() {
                        self.segment = Segment::Work;
                    }
                });
                ui.add_space(8.0);

                // Anexos pendentes (chips acima do compositor)
                if !self.pending_attachments.is_empty() {
                    let mut to_remove: Option<String> = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Anexos:").size(11.0).color(theme::MUTED));
                        for a in &self.pending_attachments {
                            if ui.small_button(format!("× {} {}", a.kind_label(), a.name)).clicked() {
                                to_remove = Some(a.path.clone());
                            }
                        }
                    });
                    if let Some(path) = to_remove {
                        self.pending_attachments.retain(|x| x.path != path);
                    }
                    ui.add_space(6.0);
                }

                Frame::NONE
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::accent_soft()))
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        // Layout: + | input (flex) | [Full Power badge] | send/stop
                        // Reserve space for send/stop button (40px + margin)
                        let send_stop_width = 60.0;  // 48px button + margin
                        ui.horizontal(|ui| {
                            // Botão "+" abre menu flutuante
                            if icons::icon_button(ui, Icon::Plus, 36.0, false).clicked() {
                                self.plus_menu_open = !self.plus_menu_open;
                            }

                            // Input ocupa o espaço restante menos o botão send/stop.
                            // Linhas desejadas crescem com o conteúdo (até um teto) em
                            // vez de ficar travado em 1 linha só — assim dá pra ver o
                            // que está sendo digitado em vez de rolar escondido.
                            let available = ui.available_width();
                            let rows = (self.input.matches('\n').count() + 1).clamp(1, 6);
                            let edit = egui::TextEdit::multiline(&mut self.input)
                                .frame(Frame::NONE)
                                .desired_rows(rows)
                                .desired_width((available - send_stop_width).max(100.0))
                                .hint_text(
                                    RichText::new("Pergunte ao XCution…").color(theme::FAINT),
                                )
                                .text_color(theme::TEXT)
                                .font(FontId::proportional(16.0));
                            let edit_resp = ui.add(edit);
                            if edit_resp.has_focus() {
                                // Com o campo focado o teclado pode estar abrindo/
                                // fechando; mantém o poll do inset (acima) e o
                                // redesenho correndo para acompanhar em tempo real.
                                ui.ctx().request_repaint_after(Duration::from_millis(150));
                            }

                            // Badge Full Power
                            if self.settings.full_power {
                                let (rect, _) = ui.allocate_exact_size(
                                    vec2(80.0, 28.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(14),
                                    theme::accent_dim(),
                                );
                                ui.painter().rect_stroke(
                                    rect,
                                    CornerRadius::same(14),
                                    Stroke::new(1.0, theme::accent()),
                                    StrokeKind::Inside,
                                );
                                ui.painter().text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    "FULL POWER",
                                    FontId::proportional(10.0),
                                    theme::accent_light(),
                                );
                            }

                            // Botão Enviar/Parar (Professional/Premium style)
                            let btn_size = 52.0;
                            let (btn_rect, btn_resp) = ui.allocate_exact_size(
                                vec2(btn_size, btn_size),
                                Sense::click(),
                            );
                            let is_hovered = btn_resp.hovered();
                            let is_pressed = btn_resp.is_pointer_button_down_on();
                            
                            // Determine colors based on state
                            let (bg_color, icon_color, icon) = if self.generating {
                                (theme::WARN, Color32::WHITE, Icon::Stop)  // Stop: orange/red
                            } else if is_pressed {
                                (theme::accent_dim(), Color32::WHITE, Icon::Send)
                            } else if is_hovered {
                                (theme::accent_light(), Color32::WHITE, Icon::Send)
                            } else {
                                (theme::accent(), Color32::WHITE, Icon::Send)
                            };
                            
                            // Professional button with layered shadows (Material Design inspired)
                            let center = btn_rect.center();
                            let radius = btn_size * 0.5;
                            
                            // Layer 1: Ambient shadow (subtle, far)
                            ui.painter().circle_filled(
                                center + vec2(0.0, 3.0),
                                radius,
                                Color32::from_black_alpha(30),
                            );
                            // Layer 2: Penumbra shadow (medium)
                            ui.painter().circle_filled(
                                center + vec2(0.0, 1.5),
                                radius,
                                Color32::from_black_alpha(20),
                            );
                            // Layer 3: Main button background
                            ui.painter().circle_filled(
                                center,
                                radius,
                                bg_color,
                            );
                            // Layer 4: Subtle border/highlight
                            ui.painter().circle_stroke(
                                center,
                                radius,
                                Stroke::new(1.0, Color32::from_white_alpha(40)),
                            );
                            // Layer 5: Pressed state overlay
                            if is_pressed {
                                ui.painter().circle_filled(
                                    center,
                                    radius,
                                    Color32::from_black_alpha(40),
                                );
                            }
                            
                            // Icon with subtle scale on press
                            let icon_size = if is_pressed { 22.0 } else { 24.0 };
                            let icon_rect = Rect::from_center_size(center, vec2(icon_size, icon_size));
                            icons::draw_icon(
                                ui.painter(), 
                                icon_rect, 
                                icon, 
                                icon_color
                            );
                            
                            if btn_resp.clicked() {
                                if self.generating {
                                    stop = true;
                                } else {
                                    send = true;
                                }
                            }
                        });
                    });

                if self.segment == Segment::Work {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Trabalhos: tarefas mais longas com etapas, ferramentas locais e histórico próprio.",
                        )
                        .size(11.0)
                        .color(theme::FAINT),
                    );
                }
                if ime_pts > 1.0 {
                    ui.add_space(ime_pts.min(500.0));
                }
            });

        // Menu "+" flutuante (aparece acima do painel bottom)
        if self.plus_menu_open {
            egui::Area::new(egui::Id::new("plus_menu"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::LEFT_BOTTOM, vec2(20.0, -100.0))
                .show(ui.ctx(), |ui| {
                    Frame::NONE
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, theme::accent_soft()))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_min_width(180.0);
                            ui.vertical(|ui| {
                                let style = ui.style_mut();
                                style.spacing.button_padding = Vec2::new(12.0, 10.0);
                                style.visuals.widgets.inactive.bg_fill = theme::SURFACE_2;
                                style.visuals.widgets.hovered.bg_fill = theme::accent_dim();
                                style.visuals.widgets.active.bg_fill = theme::accent();
                                
                                if ui.selectable_label(self.screen == Screen::Plugins, "  Plugins").clicked() {
                                    self.screen = Screen::Plugins;
                                    self.plus_menu_open = false;
                                }
                                if ui.selectable_label(self.screen == Screen::Skills, "  Skills").clicked() {
                                    self.screen = Screen::Skills;
                                    self.plus_menu_open = false;
                                }
                                if ui.selectable_label(self.screen == Screen::Mcps, "  MCPs").clicked() {
                                    self.screen = Screen::Mcps;
                                    self.plus_menu_open = false;
                                }
                                ui.separator();
                                if ui.selectable_label(matches!(self.picker, Some(PickerMode::Photos)), "  Fotos (anexar imagens)").clicked() {
                                    self.open_picker(PickerMode::Photos);
                                    self.plus_menu_open = false;
                                }
                                if ui.selectable_label(matches!(self.picker, Some(PickerMode::Files)), "  Arquivos (anexar qualquer tipo)").clicked() {
                                    self.open_picker(PickerMode::Files);
                                    self.plus_menu_open = false;
                                }
                                ui.separator();
                                let mut fp = self.settings.full_power;
                                if ui.checkbox(&mut fp, "  Full Power").changed() {
                                    self.settings.full_power = fp;
                                    self.save_settings();
                                }
                                ui.separator();
                                if ui.button("  Limpar seleção").clicked() {
                                    self.pending_attachments.clear();
                                    self.plus_menu_open = false;
                                }
                            });
                        });
                });
        }
        // Fecha menu se clicar fora (backdrop invisível)
        if self.plus_menu_open {
            egui::Area::new(egui::Id::new("plus_menu_backdrop"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::Pos2::ZERO)
                .show(ui.ctx(), |ui| {
                    let rect = ui.ctx().viewport_rect();
                    let (_, resp) = ui.allocate_exact_size(rect.size(), egui::Sense::click());
                    if resp.clicked() {
                        self.plus_menu_open = false;
                    }
                });
        }

        if send {
            self.send_message();
        }
        if stop {
            self.stop_generation();
        }
    }
}

// ---------------------------------------------------------------------------
// Drawer
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn drawer(&mut self, ui: &mut Ui) {
        let downloaded = self.store.files.len();
        egui::Panel::left("drawer")
            .exact_size(304.0)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(theme::BG)
                    .stroke(Stroke::new(1.0, theme::SURFACE_3))  // Right divider
                    .inner_margin(Margin::symmetric(14, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("XCution")
                            .size(24.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icons::icon_button(ui, Icon::Close, 36.0, false).clicked() {
                            self.drawer_open = false;
                        }
                    });
                });
                ui.add_space(6.0);

                let scroll_h = (ui.available_height() - 54.0).max(120.0);
                ScrollArea::vertical()
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if drawer_item(ui, Icon::Library, "Biblioteca", false).clicked() {
                            self.screen = Screen::Library;
                            self.drawer_open = false;
                        }
                        if drawer_item(ui, Icon::Plugin, "Plugins", false).clicked() {
                            self.screen = Screen::Plugins;
                            self.drawer_open = false;
                        }
                        if drawer_item(ui, Icon::Plugin, "MCPs", false).clicked() {
                            self.screen = Screen::Mcps;
                            self.drawer_open = false;
                        }
                        if drawer_item(ui, Icon::Palette, "Personalizar", false).clicked() {
                            self.screen = Screen::Customize;
                            self.drawer_open = false;
                        }

                        section_label(ui, "MODELOS");
                        if drawer_item(ui, Icon::Chip, "Gerenciar modelos", false).clicked() {
                            self.screen = Screen::Models;
                            self.drawer_open = false;
                        }
                        if drawer_item(
                            ui,
                            Icon::Download,
                            &format!("Baixados ({downloaded})"),
                            false,
                        )
                        .clicked()
                        {
                            self.screen = Screen::Downloaded;
                            self.drawer_open = false;
                        }

                        section_label(ui, "SKILLS");
                        let sm = "Skill Master";  // sempre ativa (interna)
                        if drawer_item(ui, Icon::Shield, sm, false).clicked() {
                            self.show_skill_master_dialog = true;
                            self.drawer_open = false;
                        }
                        if drawer_item(ui, Icon::Skill, "Instaladas", false).clicked() {
                            self.screen = Screen::Skills;
                            self.drawer_open = false;
                        }

                        section_label(ui, "TRABALHOS");
                        if drawer_item(ui, Icon::Plus, "Novo trabalho", false).clicked() {
                            self.new_conversation("trabalho");
                        }
                        if drawer_item(ui, Icon::Work, "Últimos", false).clicked() {
                            self.segment = Segment::Work;
                            self.conv_id = None;
                            self.screen = Screen::Main;
                            self.drawer_open = false;
                        }

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("TODAS")
                                    .size(11.0)
                                    .strong()
                                    .color(theme::FAINT),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let labels = [
                                    (HistFilter::All, "Todas"),
                                    (HistFilter::Chat, "Chats"),
                                    (HistFilter::Work, "Trabalhos"),
                                ];
                                for (f, label) in labels {
                                    if chip(ui, label).clicked() {
                                        self.hist_filter = f;
                                    }
                                }
                            });
                        });

                        let convs: Vec<(String, String, String)> = self
                            .chats
                            .items
                            .iter()
                            .filter(|c| match self.hist_filter {
                                HistFilter::All => true,
                                HistFilter::Chat => c.kind == "chat",
                                HistFilter::Work => c.kind == "trabalho",
                            })
                            .take(40)
                            .map(|c| (c.id.clone(), c.title.clone(), c.preview()))
                            .collect();
                        if convs.is_empty() {
                            ui.label(
                                RichText::new("Nenhuma conversa ainda.")
                                    .size(12.0)
                                    .color(theme::FAINT),
                            );
                        }
                        for (id, title, preview) in convs {
                            let active = self.conv_id.as_deref() == Some(id.as_str());
                            if drawer_item(ui, Icon::Work, &title, active).clicked() {
                                self.open_conv(id.clone());
                            }
                            if !preview.is_empty() {
                                ui.label(
                                    RichText::new(preview)
                                        .size(10.5)
                                        .color(theme::FAINT),
                                );
                            }
                        }
                    });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if icons::icon_button(ui, Icon::Gear, 38.0, false).clicked() {
                        self.screen = Screen::Settings;
                        self.drawer_open = false;
                    }
                    let short = self.active_model_label();
                    if pill(ui, &short, false).clicked() {
                        self.screen = Screen::Models;
                        self.drawer_open = false;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill(ui, "Chat", true).clicked() {
                            self.screen = Screen::Main;
                            self.segment = Segment::Chat;
                            self.drawer_open = false;
                        }
                    });
                });
            });
    }
}

// ---------------------------------------------------------------------------
// Conteúdo principal (chat/trabalhos)
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn main_content(&mut self, ui: &mut Ui) {
        if self.segment == Segment::Work && self.conv_id.is_none() {
            self.work_list(ui);
            return;
        }
        let has_messages = self
            .current_conv()
            .map(|c| !c.messages.is_empty())
            .unwrap_or(false);
        if !has_messages && !self.generating {
            self.empty_state(ui);
        } else {
            self.chat_view(ui);
        }
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        let avail = ui.available_height();
        ui.add_space((avail * 0.12).max(12.0));
        ui.vertical_centered(|ui| {
            icons::logo(ui, 76.0);
            ui.add_space(12.0);
            ui.label(
                RichText::new("O que vamos construir hoje?")
                    .size(27.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("100% local. Sem API keys. Sem contas. Sem backend.")
                    .size(13.5)
                    .color(theme::MUTED),
            );
            ui.add_space(16.0);

            ui.horizontal_wrapped(|ui| {
                for c in [
                    "Resumir um texto",
                    "Escrever código",
                    "Planejar um projeto",
                    "Explicar um conceito",
                ] {
                    if chip(ui, c).clicked() {
                        self.input = c.to_string();
                    }
                }
            });

            // Informações de memória do aparelho (RAM/armazenamento/tier) ficam
            // só na tela de Modelos agora — aqui no chat mostramos apenas um
            // aviso de engine ausente, quando aplicável, sem duplicar aquele
            // banner.
            if self.engine.backend_missing {
                ui.add_space(18.0);
                Frame::NONE
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::WARN))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(
                                "[!] Este build não tem o motor llama.cpp (use o APK do CI).",
                            )
                            .size(12.0)
                            .color(theme::WARN),
                        );
                    });
            }
        });
    }

    fn chat_view(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Ações da última resposta (fora do scroll, no topo).
        if !self.generating && self.current_conv().map(|c| !c.messages.is_empty()).unwrap_or(false)
        {
            ui.horizontal(|ui| {
                if ui.small_button("↻ Regenerar").clicked() {
                    self.regenerate();
                }
                if ui.small_button("⧉ Copiar última").clicked() {
                    if let Some(text) = self
                        .current_conv()
                        .and_then(|c| c.messages.iter().rev().find(|m| m.role == Role::Assistant))
                        .map(|m| m.text.clone())
                    {
                        ctx.copy_text(text);
                        self.notify("Última resposta copiada.");
                    }
                }
                if let Some(stats) = self.last_stats.clone() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(stats).size(10.5).color(theme::FAINT));
                    });
                }
            });
        }

        // Collect messages to avoid borrow checker issues
        let messages: Vec<(Role, String, Vec<Attachment>)> = self
            .current_conv()
            .map(|c| {
                let mut msgs = Vec::with_capacity(c.messages.len());
                for m in &c.messages {
                    msgs.push((m.role, m.text.clone(), m.attachments.clone()));
                }
                msgs
            })
            .unwrap_or_default();
        let stream_text = self.stream_text.clone();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.add_space(8.0);
                for (role, text, attachments) in messages {
                    self.message_bubble(ui, role, &text, &attachments);
                    ui.add_space(10.0);
                }
                if self.generating && !stream_text.is_empty() {
                    self.message_bubble(ui, Role::Assistant, &stream_text, &[]);
                    ui.add_space(10.0);
                } else if self.generating {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("XCution está pensando…")
                                .size(12.0)
                                .color(theme::FAINT),
                        );
                    });
                }
            });
    }

    fn message_bubble(&mut self, ui: &mut Ui, role: Role, text: &str, attachments: &[Attachment]) {
        match role {
            Role::User => {
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    Frame::NONE
                        .fill(theme::accent_dim())
                        .stroke(Stroke::new(1.0, theme::accent_soft()))
                        .corner_radius(CornerRadius {
                            nw: 14,
                            ne: 14,
                            sw: 14,
                            se: 4,
                        })
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(ui.available_width() * 0.82);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(text).size(15.0).color(theme::TEXT));
                                if !attachments.is_empty() {
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        for a in attachments {
                                            Frame::NONE
                                                .fill(theme::accent())
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(Margin::symmetric(8, 4))
                                                .show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        let icon = if a.is_image() { "[IMG]" } else { "[DOC]" };
                                                        ui.label(RichText::new(format!("{} {}", icon, a.name)).size(11.0).color(Color32::WHITE));
                                                        if a.is_image() {
                                                            if let Some(tex) = self.thumbs.request(ui.ctx(), &a.path) {
                                                                ui.add(egui::Image::new(&tex).fit_to_exact_size(vec2(32.0, 32.0)));
                                                            }
                                                        }
                                                    });
                                                });
                                        }
                                    });
                                }
                            });
                        });
                });
            }
            Role::Assistant => {
                ui.horizontal(|ui| {
                    Frame::NONE
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, theme::SURFACE_3))
                        .corner_radius(CornerRadius {
                            nw: 4,
                            ne: 14,
                            sw: 14,
                            se: 14,
                        })
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(ui.available_width() * 0.86);
                            ui.label(RichText::new(text).size(15.0).color(theme::TEXT));
                        });
                });
            }
            Role::Tool => {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    icons::draw_icon(ui.painter(), rect, Icon::Plugin, theme::accent_soft());
                    ui.label(
                        RichText::new(text)
                            .size(12.0)
                            .color(theme::MUTED)
                            .italics(),
                    );
                });
            }
            Role::System => {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(text).size(12.0).color(theme::FAINT));
                });
            }
        }
    }

    fn work_list(&mut self, ui: &mut Ui) {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            icons::logo(ui, 64.0);
            ui.add_space(10.0);
            ui.label(
                RichText::new("Trabalhos")
                    .size(24.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new("Tarefas mais longas, com etapas, ferramentas locais e histórico próprio.")
                    .size(13.0)
                    .color(theme::MUTED),
            );
            ui.add_space(14.0);
            if chip(ui, "+ Novo trabalho").clicked() {
                self.new_conversation("trabalho");
            }
            ui.add_space(14.0);
        });

        let works: Vec<(String, String, String, u64)> = self
            .chats
            .items
            .iter()
            .filter(|c| c.kind == "trabalho")
            .map(|c| (c.id.clone(), c.title.clone(), c.preview(), c.updated))
            .collect();
        if works.is_empty() {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Nenhum trabalho ainda. Crie o primeiro acima.")
                        .size(12.5)
                        .color(theme::FAINT),
                );
            });
            return;
        }
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (id, title, preview, updated) in works {
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&title)
                                        .size(15.0)
                                        .strong()
                                        .color(theme::TEXT),
                                );
                                if !preview.is_empty() {
                                    ui.label(
                                        RichText::new(preview)
                                            .size(11.5)
                                            .color(theme::MUTED),
                                    );
                                }
                                ui.label(
                                    RichText::new(format!("atualizado {}", fmt_unix(updated)))
                                        .size(10.5)
                                        .color(theme::FAINT),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Abrir").clicked() {
                                    self.open_conv(id.clone());
                                }
                                if ui.small_button("Excluir").clicked() {
                                    self.chats.delete(&id);
                                    if self.conv_id.as_deref() == Some(id.as_str()) {
                                        self.conv_id = None;
                                    }
                                }
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
            });
    }
}

// ---------------------------------------------------------------------------
// Modelos (catálogo + downloads)
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn models_content(&mut self, ui: &mut Ui) {
        if screen_header(ui, "Gerenciar modelos") { self.screen = Screen::Main; }

        // Refresh device profile in real-time (every 2 seconds). O egui é
        // imediato/orientado a evento: sem pedir repaint, esse `elapsed()`
        // só seria reavaliado quando algo mais (toque, rolagem) já tivesse
        // forçado um novo frame — ou seja, "tempo real" só de mentirinha.
        // Pedindo repaint aqui garante que, com a tela de Modelos aberta, o
        // RAM/armazenamento e o status de cada modelo (RODA/APERTADO/etc.)
        // realmente se atualizem sozinhos.
        if self.last_profile_refresh.elapsed() > Duration::from_secs(2) {
            self.profile = DeviceProfile::probe();
            self.last_profile_refresh = Instant::now();
        }
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        
        // Cartão do aparelho.
        let profile = self.profile.clone();
        Frame::NONE
            .fill(theme::SURFACE)
            .stroke(Stroke::new(1.0, theme::SURFACE_3))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Aparelho")
                            .size(13.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "tier {} • {} • {} núcleos",
                                profile.tier_label(),
                                profile.arch,
                                profile.cores
                            ))
                            .size(11.5)
                            .color(theme::MUTED),
                        );
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "RAM: {} GB total • {} GB disponível",
                        fmt_gb(profile.total_ram_gb),
                        fmt_gb(profile.available_ram_gb)
                    ))
                    .size(12.0)
                    .color(theme::MUTED),
                );
                ui.add_space(4.0);
                let used_frac = if profile.total_storage_gb > 0.0 {
                    1.0 - (profile.free_storage_gb / profile.total_storage_gb)
                } else {
                    0.0
                };
                bar(ui, used_frac, theme::accent());
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "Armazenamento: {} GB livres de {} GB • modelos baixados: {} ({:.2} GB)",
                        fmt_gb(profile.free_storage_gb),
                        fmt_gb(profile.total_storage_gb),
                        self.store.files.len(),
                        self.store.total_bytes() as f64 / 1e9
                    ))
                    .size(12.0)
                    .color(theme::MUTED),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Contexto nativo preservado: o app não corta o contexto de nenhum modelo. O probe calcula o KV cache e avisa quando não cabe.",
                    )
                    .size(11.5)
                    .color(theme::FAINT),
                );
            });

        ui.add_space(10.0);

        // Busca.
        ui.horizontal(|ui| {
            let edit = egui::TextEdit::singleline(&mut self.model_search)
                .hint_text("Buscar por nome ou família…")
                .desired_width(f32::INFINITY);
            ui.add(edit);
            if icons::icon_button(ui, Icon::Refresh, 32.0, false).clicked() {
                self.profile = DeviceProfile::probe();
                self.store.rescan(&self.catalog);
            }
        });
        ui.add_space(6.0);

        // Downloads em andamento.
        let jobs: Vec<_> = self
            .downloader
            .jobs()
            .iter()
            .filter(|j| {
                j.is_active()
                    || matches!(j.state, DlState::Failed(_) | DlState::Cancelled)
            })
            .cloned()
            .collect();
        if !jobs.is_empty() {
            section_label(ui, "DOWNLOADS");
            for job in jobs {
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&job.name)
                                .size(13.5)
                                .strong()
                                .color(theme::TEXT),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            match &job.state {
                                DlState::Running => {
                                    if ui.small_button("Cancelar").clicked() {
                                        self.downloader.cancel(&job.model_id);
                                    }
                                }
                                DlState::Failed(_) | DlState::Cancelled => {
                                    if ui.small_button("Limpar").clicked() {
                                        self.downloader.dismiss(&job.model_id);
                                        self.dl_notified.retain(|id| id != &job.model_id);
                                    }
                                }
                                _ => {}
                            }
                        });
                    });
                    match &job.state {
                        DlState::Running => {
                            ui.add(
                                egui::ProgressBar::new(job.fraction())
                                    .show_percentage()
                                    .animate(job.speed_bps > 0.0),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} / {} • {}",
                                    fmt_bytes(job.downloaded),
                                    fmt_bytes(job.total_bytes),
                                    fmt_speed(job.speed_bps)
                                ))
                                .size(11.0)
                                .color(theme::MUTED),
                            );
                        }
                        DlState::Verifying => {
                            ui.add(
                                egui::ProgressBar::new(job.fraction())
                                    .show_percentage(),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Verificando SHA-256… {}",
                                    fmt_bytes(job.downloaded)
                                ))
                                .size(11.0)
                                .color(theme::MUTED),
                            );
                        }
                        DlState::Failed(e) => {
                            ui.label(
                                RichText::new(format!("Falhou: {e}"))
                                    .size(11.5)
                                    .color(theme::WARN),
                            );
                        }
                        DlState::Cancelled => {
                            ui.label(
                                RichText::new("Cancelado (o .part foi mantido para retomar).")
                                    .size(11.5)
                                    .color(theme::MUTED),
                            );
                        }
                        _ => {}
                    }
                });
                ui.add_space(6.0);
            }
            ui.add_space(4.0);
        }

        // Catálogo.
        let query = self.model_search.trim().to_lowercase();
        let models = self.catalog.models.clone();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut last_family = String::new();
                for m in models.iter() {
                    if !query.is_empty() {
                        let hay = format!("{} {} {}", m.name, m.family, m.vendor).to_lowercase();
                        if !hay.contains(&query) {
                            continue;
                        }
                    }
                    if m.family != last_family {
                        last_family = m.family.clone();
                        section_label(ui, &m.family.to_uppercase());
                    }
                    self.model_card(ui, m);
                    ui.add_space(6.0);
                }
                ui.add_space(12.0);
            });
    }

    fn model_card(&mut self, ui: &mut Ui, m: &crate::catalog::ModelEntry) {
        let local_info = self.store.find(&m.id).map(|l| l.info.clone());
        let status =
            self.catalog
                .status_for_gguf(m, &self.profile, local_info.as_ref());
        let (need_q8, need_q4) =
            self.profile
                .model_footprint_gb(m, local_info.as_ref());
        let is_local = local_info.is_some();
        let enabled = status.is_enabled() || is_local;
        let selected = self.selected_model.as_deref() == Some(m.id.as_str());
        let loaded = self.engine.is_loaded_for(&m.id);
        let job = self.downloader.get(&m.id).cloned();

        let title_col = if enabled { theme::TEXT } else { theme::DISABLED };
        let sub_col = if enabled { theme::MUTED } else { theme::DISABLED };
        let ctx_col = if enabled { theme::FAINT } else { theme::DISABLED };

        let ctx_native = local_info
            .as_ref()
            .and_then(|i| i.ctx_native())
            .unwrap_or(m.context_native);
        let ctx_line = match &local_info {
            Some(info) => format!(
                "ctx nativo {} (GGUF) • {} • q8: {:.1} GB • q4: {:.1} GB",
                crate::gguf::fmt_ctx(ctx_native),
                info.summary(),
                need_q8,
                need_q4
            ),
            None => format!(
                "ctx nativo {} • KV {} MB/1k • q8: {:.1} GB • q4: {:.1} GB",
                crate::gguf::fmt_ctx(ctx_native),
                m.kv_mb_per_1k,
                need_q8,
                need_q4
            ),
        };

        Frame::NONE
            .fill(if selected {
                theme::accent_dim()
            } else {
                theme::SURFACE
            })
            .stroke(Stroke::new(
                1.0,
                if selected {
                    theme::accent()
                } else {
                    theme::SURFACE_3
                },
            ))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                // Linha 1: nome + badge.
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&m.name)
                            .size(15.5)
                            .strong()
                            .color(title_col),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let badge_color = match status {
                            ModelStatus::Runs => theme::OK,
                            ModelStatus::Tight => theme::WARN,
                            ModelStatus::NotNow => theme::MUTED,
                            ModelStatus::PcOnly => theme::DISABLED,
                        };
                        ui.label(
                            RichText::new(status.label())
                                .size(10.5)
                                .strong()
                                .color(badge_color),
                        );
                        if is_local {
                            ui.label(
                                RichText::new("✓ baixado")
                                    .size(10.5)
                                    .color(theme::OK),
                            );
                        }
                    });
                });
                let active = m
                    .active_params_b
                    .map(|a| format!(" (ativos {:.1}B)", a))
                    .unwrap_or_default();
                ui.label(
                    RichText::new(format!(
                        "{} • {:.1}B{} • {} • {:.2} GB",
                        m.vendor, m.params_b, active, m.quant, m.size_gb
                    ))
                    .size(11.5)
                    .color(sub_col),
                );

                ui.label(RichText::new(ctx_line).size(11.0).color(ctx_col));

                if !m.notes.is_empty() {
                    ui.label(
                        RichText::new(&m.notes)
                            .size(11.0)
                            .color(theme::FAINT)
                            .italics(),
                    );
                }

                // Ações.
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if is_local {
                        if loaded {
                            if ui.small_button("Descarregar").clicked() {
                                self.engine.unload();
                                self.notify("Modelo descarregado (RAM liberada).");
                            }
                        } else if ui.small_button("Carregar").clicked() {
                            if let Some(l) = self.store.find(&m.id) {
                                let threads = self.thread_count() as i32;
                                let kv = self.settings.kv_pref.clone();
                                self.engine
                                    .load(&m.id, l.path.clone(), threads, &kv);
                                self.notify(format!("Carregando {}…", m.name));
                            }
                        }
                        if !selected && ui.small_button("Selecionar").clicked() {
                            self.selected_model = Some(m.id.clone());
                            self.settings.last_model = Some(m.id.clone());
                            self.save_settings();
                            self.notify(format!("Modelo selecionado: {}", m.name));
                        }
                        if ui.small_button("Excluir").clicked() {
                            match self.store.delete(&m.id) {
                                Ok(()) => {
                                    if loaded {
                                        self.engine.unload();
                                    }
                                    if self.selected_model.as_deref() == Some(m.id.as_str()) {
                                        self.selected_model = None;
                                    }
                                    self.notify(format!("{} excluído.", m.name));
                                }
                                Err(e) => self.notify(format!("Excluir falhou: {e}")),
                            }
                        }
                    } else if let Some(job) = &job {
                        match &job.state {
                            DlState::Running | DlState::Verifying => {
                                ui.label(
                                    RichText::new(format!(
                                        "Baixando… {:.0}%",
                                        job.fraction() * 100.0
                                    ))
                                    .size(12.0)
                                    .color(theme::accent_light()),
                                );
                                if ui.small_button("Cancelar").clicked() {
                                    self.downloader.cancel(&m.id);
                                }
                            }
                            _ => {
                                if ui.small_button("Tentar de novo").clicked() {
                                    self.start_download(&m.id);
                                }
                            }
                        }
                    } else if m.downloadable() && status != ModelStatus::PcOnly {
                        if ui.small_button("⬇ Baixar").clicked() {
                            self.start_download(&m.id);
                        }
                    } else if status == ModelStatus::PcOnly {
                        ui.label(
                            RichText::new("Requer PC/servidor — indisponível no celular.")
                                .size(11.5)
                                .color(theme::DISABLED),
                        );
                    } else if !m.downloadable() {
                        ui.label(
                            RichText::new(
                                "Sem arquivo público no catálogo (aguarde verificação).",
                            )
                            .size(11.5)
                            .color(theme::DISABLED),
                        );
                    } else {
                        ui.label(
                            RichText::new("Não cabe neste aparelho com o contexto nativo.")
                                .size(11.5)
                                .color(theme::DISABLED),
                        );
                    }
                });
            });
    }

    fn downloaded_content(&mut self, ui: &mut Ui) {
        if screen_header(ui, "Modelos baixados") { self.screen = Screen::Main; }

        if self.store.files.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(30.0);
                icons::logo(ui, 56.0);
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Nenhum modelo no aparelho.")
                        .size(16.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new("Baixe na tela Modelos ou copie arquivos .gguf para a pasta de modelos do app.")
                        .size(12.5)
                        .color(theme::MUTED),
                );
                ui.add_space(10.0);
                if chip(ui, "Ir para Modelos").clicked() {
                    self.screen = Screen::Models;
                }
            });
            return;
        }

        ui.label(
            RichText::new(format!(
                "{} arquivo(s) • {:.2} GB em {}",
                self.store.files.len(),
                self.store.total_bytes() as f64 / 1e9,
                self.store.dir.display()
            ))
            .size(12.0)
            .color(theme::MUTED),
        );
        ui.add_space(8.0);

        let files = self.store.files.clone();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for f in files {
                    let loaded = self.engine.is_loaded_for(&f.model_id);
                    let selected = self.selected_model.as_deref() == Some(f.model_id.as_str());
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(f.display_name(&self.catalog))
                                        .size(14.5)
                                        .strong()
                                        .color(theme::TEXT),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} • {:.2} GB • {}",
                                        f.file_name,
                                        f.size_bytes as f64 / 1e9,
                                        f.info.summary()
                                    ))
                                    .size(11.0)
                                    .color(theme::MUTED),
                                );
                                if f.is_custom() {
                                    ui.label(
                                        RichText::new("modelo local (fora do catálogo)")
                                            .size(10.5)
                                            .color(theme::FAINT)
                                            .italics(),
                                    );
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if selected {
                                    ui.label(
                                        RichText::new("• selecionado")
                                            .size(10.5)
                                            .color(theme::accent_light()),
                                    );
                                }
                                if ui.small_button("Excluir").clicked() {
                                    if loaded {
                                        self.engine.unload();
                                    }
                                    match self.store.delete(&f.model_id) {
                                        Ok(()) => {
                                            if self
                                                .selected_model
                                                .as_deref()
                                                == Some(f.model_id.as_str())
                                            {
                                                self.selected_model = None;
                                            }
                                            self.notify("Modelo excluído.");
                                        }
                                        Err(e) => self.notify(format!("Excluir falhou: {e}")),
                                    }
                                }
                                if !loaded && ui.small_button("Carregar").clicked() {
                                    let threads = self.thread_count() as i32;
                                    let kv = self.settings.kv_pref.clone();
                                    self.engine
                                        .load(&f.model_id, f.path.clone(), threads, &kv);
                                    self.notify("Carregando modelo…");
                                } else if loaded && ui.small_button("Descarregar").clicked() {
                                    self.engine.unload();
                                }
                                if !selected && ui.small_button("Selecionar").clicked() {
                                    self.selected_model = Some(f.model_id.clone());
                                    self.settings.last_model = Some(f.model_id.clone());
                                    self.save_settings();
                                }
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
            });
    }
}

// ---------------------------------------------------------------------------
// Biblioteca
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn library_content(&mut self, ui: &mut Ui) {
        if screen_header(ui, "Biblioteca") { self.screen = Screen::Main; }

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.lib_query)
                    .hint_text("Buscar nas notas e arquivos…")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add_space(6.0);

        if !self.lib_query.trim().is_empty() {
            let hits = self.library.search(&self.lib_query);
            section_label(ui, &format!("RESULTADOS ({})", hits.len()));
            if hits.is_empty() {
                ui.label(RichText::new("Nada encontrado.").size(12.5).color(theme::FAINT));
            }
            for h in hits.iter().take(12) {
                card(ui, |ui| {
                    ui.label(
                        RichText::new(format!("[{}] {}", h.kind, h.title))
                            .size(13.5)
                            .strong()
                            .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(&h.snippet)
                            .size(11.5)
                            .color(theme::MUTED),
                    );
                    if let Some(id) = &h.note_id {
                        if ui.small_button("Abrir nota").clicked() {
                            if let Some(note) = self.library.get_note(id) {
                                self.editing_note = Some(id.clone());
                                self.note_title = note.title.clone();
                                self.note_body = note.body.clone();
                            }
                        }
                    }
                });
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
        }

        // Formulário de nota.
        section_label(ui, if self.editing_note.is_some() {
            "EDITAR NOTA"
        } else {
            "NOVA NOTA"
        });
        card(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.note_title)
                    .hint_text("Título (opcional)")
                    .desired_width(f32::INFINITY),
            );
            ui.add(
                egui::TextEdit::multiline(&mut self.note_body)
                    .hint_text("Conteúdo da nota…")
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                if ui.button(if self.editing_note.is_some() {
                    "Salvar alterações"
                } else {
                    "Salvar nota"
                })
                .clicked()
                {
                    if self.note_body.trim().is_empty() && self.note_title.trim().is_empty() {
                        self.notify("Escreva algo antes de salvar.");
                    } else {
                        let result = match &self.editing_note {
                            Some(id) => {
                                let id = id.clone();
                                self.library
                                    .update_note(&id, &self.note_title, &self.note_body)
                            }
                            None => self
                                .library
                                .add_note(&self.note_title, &self.note_body)
                                .map(|_id| ()),
                        };
                        match result {
                            Ok(_) => {
                                self.editing_note = None;
                                self.note_title.clear();
                                self.note_body.clear();
                                self.notify("Nota salva na Biblioteca.");
                            }
                            Err(e) => self.notify(format!("Falha ao salvar nota: {e}")),
                        }
                    }
                }
                if self.editing_note.is_some() && ui.button("Cancelar edição").clicked() {
                    self.editing_note = None;
                    self.note_title.clear();
                    self.note_body.clear();
                }
            });
        });
        ui.add_space(8.0);

        // Notas.
        section_label(ui, &format!("NOTAS ({})", self.library.notes.len()));
        let notes: Vec<(String, String, String)> = self
            .library
            .notes
            .iter()
            .map(|n| (n.id.clone(), n.title.clone(), n.body.clone()))
            .collect();
        if notes.is_empty() {
            ui.label(
                RichText::new("Nenhuma nota ainda. O XCution também pode criar notas por você (ferramenta 'notas').")
                    .size(12.0)
                    .color(theme::FAINT),
            );
        }
        for (id, title, body) in notes {
            let preview: String = body.replace('\n', " ").chars().take(90).collect();
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&title)
                                .size(13.5)
                                .strong()
                                .color(theme::TEXT),
                        );
                        ui.label(
                            RichText::new(preview)
                                .size(11.0)
                                .color(theme::MUTED),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Excluir").clicked() {
                            let _ = self.library.delete_note(&id);
                            if self.editing_note.as_deref() == Some(id.as_str()) {
                                self.editing_note = None;
                            }
                        }
                        if ui.small_button("Editar").clicked() {
                            self.editing_note = Some(id.clone());
                            self.note_title = title.clone();
                            self.note_body = body.clone();
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
        ui.add_space(8.0);

        // Arquivos.
        section_label(ui, &format!("ARQUIVOS ({})", self.library.files.len()));
        ui.label(
            RichText::new(format!(
                "Arquivos de texto em {}",
                self.library.dir.join("files").display()
            ))
            .size(10.5)
            .color(theme::FAINT),
        );
        let files: Vec<(String, u64)> = self
            .library
            .files
            .iter()
            .map(|f| (f.name.clone(), f.size))
            .collect();
        if files.is_empty() {
            ui.label(
                RichText::new(
                    "Nenhum arquivo indexado. Coloque .txt/.md/.json etc. na pasta acima (via adb ou gerenciador de arquivos com acesso aos dados do app).",
                )
                .size(11.5)
                .color(theme::FAINT),
            );
        }
        for (name, size) in files {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&name)
                            .size(12.5)
                            .color(theme::TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(fmt_bytes(size))
                                .size(11.0)
                                .color(theme::FAINT),
                        );
                        if ui.small_button("Remover").clicked() {
                            let _ = self.library.remove_file(&name);
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
        ui.add_space(12.0);
    }
}

// ---------------------------------------------------------------------------
// Plugins (ferramentas locais + MCP)
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn plugins_content(&mut self, ui: &mut Ui) {
        if screen_header(ui, "Plugins") { self.screen = Screen::Main; }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                section_label(ui, "FERRAMENTAS LOCAIS (RUST PURO)");
                let policy = self.policy();
                card(ui, |ui| {
                    if ui
                        .toggle_value(
                            &mut self.settings.tools_enabled,
                            "Ferramentas habilitadas no chat",
                        )
                        .changed()
                    {
                        self.save_settings();
                        self.sync_mcp();
                    }
                    ui.label(
                        RichText::new(
                            "A política das Skills (interseção) decide quais ferramentas cada mensagem pode usar. O gate é aplicado em Rust antes de executar.",
                        )
                        .size(11.0)
                        .color(theme::FAINT),
                    );
                });
                ui.add_space(6.0);

                for def in tools::TOOL_DEFS {
                    let allowed = policy.allows(def.name);
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(def.name)
                                    .size(14.0)
                                    .strong()
                                    .color(if allowed {
                                        theme::TEXT
                                    } else {
                                        theme::DISABLED
                                    }),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(policy.label(def.name))
                                        .size(10.5)
                                        .strong()
                                        .color(if allowed {
                                            theme::OK
                                        } else {
                                            theme::WARN
                                        }),
                                );
                            });
                        });
                        ui.label(
                            RichText::new(def.description)
                                .size(11.5)
                                .color(theme::MUTED),
                        );
                        ui.label(
                            RichText::new(format!("args: {}", def.params_schema))
                                .size(10.0)
                                .color(theme::FAINT)
                                .monospace(),
                        );
                    });
                    ui.add_space(4.0);
                }

                ui.add_space(10.0);
                section_label(ui, "SERVIDOR MCP LOCAL");
                let running = self
                    .mcp
                    .as_ref()
                    .map(|s| s.is_running())
                    .unwrap_or(false);
                let mcp_err = self.mcp.as_ref().and_then(|s| s.last_error.clone());
                card(ui, |ui| {
                    if ui
                        .toggle_value(&mut self.settings.mcp_enabled, "Ativar servidor MCP")
                        .changed()
                    {
                        self.save_settings();
                        self.sync_mcp();
                        self.notify(if self.settings.mcp_enabled {
                            "MCP ativado."
                        } else {
                            "MCP desativado."
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Porta").size(12.5).color(theme::MUTED));
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.settings.mcp_port)
                                    .range(1024u16..=65535u16)
                                    .speed(1),
                            )
                            .changed()
                        {
                            self.save_settings();
                            self.sync_mcp();
                        }
                    });
                    ui.horizontal(|ui| {
                        let (txt, col) = if running {
                            ("● rodando", theme::OK)
                        } else {
                            ("○ parado", theme::FAINT)
                        };
                        ui.label(RichText::new(txt).size(12.5).color(col));
                        if let Some(err) = &mcp_err {
                            ui.label(
                                RichText::new(format!("— {err}"))
                                    .size(11.0)
                                    .color(theme::WARN),
                            );
                        }
                    });
                    ui.label(
                        RichText::new(format!(
                            "Endpoint: http://127.0.0.1:{}/  (JSON-RPC 2.0 via POST)",
                            self.settings.mcp_port
                        ))
                        .size(11.5)
                        .color(theme::MUTED)
                        .monospace(),
                    );
                    ui.label(
                        RichText::new(
                            "Tools expostas: as ferramentas locais permitidas + xcution.chat.complete, xcution.models.list, xcution.library.search, xcution.skills.list. Só escuta em 127.0.0.1 (nada sai do aparelho).",
                        )
                        .size(11.0)
                        .color(theme::FAINT),
                    );
                });

                ui.add_space(10.0);
                section_label(ui, "COMO CONECTAR UM MCP EXTERNO");
                card(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "O XCution também pode consumir servidores MCP definidos em mcp/servers.json (repo) e instalados em data_dir/mcp/. Plugins em Rust/WASM entram em fase futura — a API de ferramentas já está pronta para recebê-los.",
                        )
                        .size(11.5)
                        .color(theme::MUTED),
                    );
                });
                ui.add_space(12.0);
            });
    }
}

// ---------------------------------------------------------------------------
// Imagens (placeholder)
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn mcps_content(&mut self, ui: &mut Ui) {
        if screen_header(ui, "MCPs") { self.screen = Screen::Main; }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                section_label(ui, "SERVIDOR MCP LOCAL");
                let running = self
                    .mcp
                    .as_ref()
                    .map(|s| s.is_running())
                    .unwrap_or(false);
                let mcp_err = self.mcp.as_ref().and_then(|s| s.last_error.clone());
                card(ui, |ui| {
                    if ui
                        .toggle_value(&mut self.settings.mcp_enabled, "Ativar servidor MCP local")
                        .changed()
                    {
                        self.save_settings();
                        self.sync_mcp();
                        self.notify(if self.settings.mcp_enabled {
                            "MCP local ativado."
                        } else {
                            "MCP local desativado."
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Porta").size(12.5).color(theme::MUTED));
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.settings.mcp_port)
                                    .range(1024u16..=65535u16)
                                    .speed(1),
                            )
                            .changed()
                        {
                            self.save_settings();
                            self.sync_mcp();
                        }
                    });
                    ui.horizontal(|ui| {
                        let (txt, col) = if running {
                            ("● rodando", theme::OK)
                        } else {
                            ("○ parado", theme::FAINT)
                        };
                        ui.label(RichText::new(txt).size(12.5).color(col));
                        if let Some(err) = &mcp_err {
                            ui.label(
                                RichText::new(format!("— {err}"))
                                    .size(11.0)
                                    .color(theme::WARN),
                            );
                        }
                    });
                    ui.label(
                        RichText::new(format!(
                            "Endpoint: http://127.0.0.1:{}/  (JSON-RPC 2.0 via POST)",
                            self.settings.mcp_port
                        ))
                        .size(11.5)
                        .color(theme::MUTED)
                        .monospace(),
                    );
                    ui.label(
                        RichText::new(
                            "Expõe: ferramentas locais permitidas + xcution.chat.complete, xcution.models.list, xcution.library.search, xcution.skills.list. Só escuta em 127.0.0.1."
                        )
                        .size(11.0)
                        .color(theme::FAINT),
                    );
                });

                ui.add_space(10.0);
                section_label(ui, "SERVIDORES MCP EXTERNOS (configuração)");
                card(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "Configure servidores MCP externos em arquivo JSON. Cada servidor define suas próprias tools."
                        )
                        .size(11.5)
                        .color(theme::MUTED),
                    );
                    ui.add_space(8.0);
                    
                    // Show current external MCP servers
                    let servers = self.settings.mcp_external_servers.clone();
                    if servers.is_empty() {
                        ui.label(RichText::new("Nenhum servidor MCP externo configurado.").size(12.0).color(theme::FAINT));
                    } else {
                        for (i, server) in servers.iter().enumerate() {
                            Frame::NONE
                                .fill(theme::SURFACE_2)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(&server.name).size(13.5).strong().color(theme::TEXT));
                                            ui.label(RichText::new(format!("{} (tools: {})", server.url, server.tools.join(", "))).size(11.0).color(theme::MUTED));
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ui.small_button("Remover").clicked() {
                                                self.settings.mcp_external_servers.remove(i);
                                                self.save_settings();
                                                self.sync_mcp();
                                            }
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    }
                    
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Nome").size(12.0).color(theme::MUTED));
                        ui.add(egui::TextEdit::singleline(&mut self.mcp_new_name).hint_text("Meu Servidor").desired_width(150.0));
                        ui.label(RichText::new("URL").size(12.0).color(theme::MUTED));
                        ui.add(egui::TextEdit::singleline(&mut self.mcp_new_url).hint_text("http://192.168.1.100:8080").desired_width(f32::INFINITY));
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Tools (separadas por vírgula)").size(12.0).color(theme::MUTED));
                        ui.add(egui::TextEdit::singleline(&mut self.mcp_new_tools).hint_text("tool1,tool2,tool3").desired_width(f32::INFINITY));
                    });
                    ui.add_space(8.0);
                    if ui.button("+ Adicionar servidor MCP").clicked() {
                        if !self.mcp_new_name.trim().is_empty() && !self.mcp_new_url.trim().is_empty() {
                            let tools: Vec<String> = self.mcp_new_tools.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                            self.settings.mcp_external_servers.push(crate::settings::McpExternalServer {
                                name: self.mcp_new_name.trim().to_string(),
                                url: self.mcp_new_url.trim().to_string(),
                                tools,
                            });
                            self.mcp_new_name.clear();
                            self.mcp_new_url.clear();
                            self.mcp_new_tools.clear();
                            self.save_settings();
                            self.sync_mcp();
                            self.notify("Servidor MCP adicionado.");
                        } else {
                            self.notify("Preencha nome e URL.");
                        }
                    }
                });

                ui.add_space(10.0);
                section_label(ui, "PLUGINS LOCAIS (Rust puro)");
                card(ui, |ui| {
                    if ui
                        .toggle_value(
                            &mut self.settings.tools_enabled,
                            "Ferramentas habilitadas no chat",
                        )
                        .changed()
                    {
                        self.save_settings();
                        self.sync_mcp();
                    }
                    ui.label(
                        RichText::new(
                            "A política das Skills (interseção) decide quais ferramentas cada mensagem pode usar. O gate é aplicado em Rust antes de executar."
                        )
                        .size(11.0)
                        .color(theme::FAINT),
                    );
                });
                ui.add_space(6.0);

                for def in tools::TOOL_DEFS {
                    let allowed = self.policy().allows(def.name);
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(def.name)
                                    .size(14.0)
                                    .strong()
                                    .color(if allowed {
                                        theme::TEXT
                                    } else {
                                        theme::DISABLED
                                    }),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(self.policy().label(def.name))
                                        .size(10.5)
                                        .strong()
                                        .color(if allowed {
                                            theme::OK
                                        } else {
                                            theme::WARN
                                        }),
                                );
                            });
                        });
                        ui.label(
                            RichText::new(def.description)
                                .size(11.5)
                                .color(theme::MUTED),
                        );
                        ui.label(
                            RichText::new(format!("args: {}", def.params_schema))
                                .size(10.0)
                                .color(theme::FAINT)
                                .monospace(),
                        );
                    });
                    ui.add_space(4.0);
                }
                ui.add_space(12.0);
            });
    }
    fn customize_content(&mut self, ui: &mut Ui) {
        if screen_header(ui, "Personalizar") { self.screen = Screen::Main; }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Theme Mode Selection
                section_label(ui, "TEMA DE FUNDO");
                card(ui, |ui| {
                    ui.label(RichText::new("Escolha o modo de cores do app").size(11.0).color(theme::MUTED));
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let modes = [
                            (crate::settings::ThemeMode::Dark, "Escuro", "🌙"),
                            (crate::settings::ThemeMode::Light, "Claro", "☀️"),
                            (crate::settings::ThemeMode::Auto, "Automático", "🔄"),
                        ];
                        for (mode, label, icon) in modes {
                            let selected = self.settings.theme_mode == mode;
                            let resp = ui.selectable_label(selected, format!("{} {}", icon, label));
                            if resp.clicked() {
                                self.settings.theme_mode = mode;
                                self.save_settings();
                                theme::set_accent(&self.settings.accent); // Re-apply colors
                            }
                        }
                    });
                });
                ui.add_space(8.0);

                section_label(ui, "COR DE DESTAQUE");
                card(ui, |ui| {
                    ui.label(RichText::new("Escolha a cor de destaque do app").size(11.0).color(theme::MUTED));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for (id, name, r, g, b, _) in theme::ACCENTS {
                            let color = Color32::from_rgb((*r) as u8, (*g) as u8, (*b) as u8);
                            let selected = self.settings.accent == *id;
                            let resp = ui.selectable_label(selected, *name);
                            if resp.clicked() {
                                self.settings.accent = id.to_string();
                                theme::set_accent(id);
                                self.save_settings();
                            }
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 9.0, color);
                        }
                    });
                });
                ui.add_space(8.0);

                section_label(ui, "DENSIDADE E FONTE");
                card(ui, |ui| {
                    let mut fs = self.settings.font_scale;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Tamanho da fonte").size(13.0).color(theme::MUTED));
                        ui.add(egui::Slider::new(&mut fs, 0.85..=1.3).show_value(false));
                    });
                    if (fs - self.settings.font_scale).abs() > 0.001 {
                        self.settings.font_scale = fs;
                        self.save_settings();
                    }
                    if ui
                        .toggle_value(&mut self.settings.compact, "Modo compacto")
                        .changed()
                    {
                        self.save_settings();
                    }
                });
                ui.add_space(8.0);

                section_label(ui, "INSTRUÇÕES PERSONALIZADAS (até 50.000 linhas)");
                card(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "Vem depois da camada de Skills (a Skill Master sempre vence). Use para dar contexto fixo ao assistente. O texto é automaticamente limitado a 50.000 linhas.",
                        )
                        .size(11.0)
                        .color(theme::FAINT),
                    );
                    let lines = crate::settings::count_lines(&self.settings.system_prompt);
                    let (clamped, was_clamped) = crate::settings::clamp_lines(&self.settings.system_prompt, crate::settings::MAX_INSTRUCTION_LINES);
                    if was_clamped {
                        self.settings.system_prompt = clamped;
                        self.save_settings();
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Linhas: {} / {}", lines, crate::settings::MAX_INSTRUCTION_LINES)).size(11.0).color(if lines > crate::settings::MAX_INSTRUCTION_LINES { theme::WARN } else { theme::MUTED }));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Limpar").clicked() {
                                self.settings.system_prompt.clear();
                                self.save_settings();
                            }
                        });
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut self.settings.system_prompt)
                            .hint_text("Ex.: Responda sempre em português do Brasil…")
                            .desired_rows(10)
                            .desired_width(f32::INFINITY),
                    );
                    if ui.button("Salvar instruções").clicked() {
                        self.save_settings();
                        self.notify("Instruções personalizadas salvas.");
                    }
                });
                ui.add_space(12.0);
            });
    }
}

// ---------------------------------------------------------------------------
// Skills
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn skills_content(&mut self, ui: &mut Ui) {
        if screen_header(ui, "Skills instaladas") { self.screen = Screen::Main; }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !self.book.errors.is_empty() {
                    for e in &self.book.errors {
                        ui.label(
                            RichText::new(format!("[!] {e}"))
                                .size(11.5)
                                .color(theme::WARN),
                        );
                    }
                    ui.add_space(6.0);
                }

                section_label(ui, &format!("INSTALADAS ({})", self.book.skills.len()));
                let skills = self.book.skills.clone();
                for skill in skills {
                    let is_master = skill.is_skill_master();
                    let active = if is_master {
                        true  // skill master sempre ativa
                    } else {
                        !self.settings
                            .disabled_skills
                            .contains(&skill.meta.id.clone())
                    };
                    
                    // Modern card layout with clear sections
                    Frame::NONE
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, if is_master { theme::accent_soft() } else { theme::SURFACE_3 }))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            
                            // Header row: name, status badge, priority
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&skill.meta.name)
                                                .size(16.0)
                                                .strong()
                                                .color(theme::TEXT),
                                        );
                                        ui.add_space(8.0);
                                        // Status badge
                                        let (badge_text, badge_color) = if is_master {
                                            ("SKILL MASTER", theme::accent())
                                        } else if active {
                                            ("ATIVA", theme::OK)
                                        } else {
                                            ("INATIVA", theme::FAINT)
                                        };
                                        let (badge_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(80.0, 22.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            badge_rect,
                                            CornerRadius::same(11),
                                            if is_master { theme::accent_dim() } else if active { Color32::from_rgba_unmultiplied(0x2E, 0x7D, 0x32, 0xE0) } else { theme::SURFACE_3 },
                                        );
                                        ui.painter().rect_stroke(
                                            badge_rect,
                                            CornerRadius::same(11),
                                            Stroke::new(1.0, badge_color),
                                            StrokeKind::Inside,
                                        );
                                        ui.painter().text(
                                            badge_rect.center(),
                                            Align2::CENTER_CENTER,
                                            badge_text,
                                            FontId::proportional(9.0),
                                            badge_color,
                                        );
                                        
                                        if skill.meta.placeholder {
                                            ui.add_space(8.0);
                                            ui.label(
                                                RichText::new("placeholder")
                                                    .size(9.0)
                                                    .color(theme::WARN)
                                                    .italics(),
                                            );
                                        }
                                    });
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("v{}", 
                                                if skill.meta.version.is_empty() { "?" } else { &skill.meta.version }))
                                                .size(10.0)
                                                .color(theme::FAINT),
                                        );
                                        ui.label(
                                            RichText::new(format!("prio {}", skill.meta.priority))
                                                .size(10.0)
                                                .color(theme::FAINT),
                                        );
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(format!("id: {}", skill.meta.id))
                                                .size(9.5)
                                                .color(theme::FAINT)
                                                .monospace(),
                                        );
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(skill.location_label())
                                                .size(9.5)
                                                .color(theme::FAINT),
                                        );
                                    });
                                });
                            });
                            
                            // Description
                            if !skill.meta.description.is_empty() {
                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(&skill.meta.description)
                                        .size(11.0)
                                        .color(theme::MUTED),
                                );
                            }
                            
                            // Tools allowed
                            ui.add_space(8.0);
                            let tools_desc = match &skill.meta.tools_allow {
                                None => "Todas as ferramentas".to_string(),
                                Some(list) if list.is_empty() => "Nenhuma ferramenta".to_string(),
                                Some(list) => format!("Ferramentas: {}", list.join(", ")),
                            };
                            Frame::NONE
                                .fill(theme::BG)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("[TOOLS]").size(14.0).color(theme::accent()));
                                        ui.label(
                                            RichText::new(tools_desc)
                                                .size(10.5)
                                                .color(theme::MUTED),
                                        );
                                    });
                                });
                            
                            // Actions row
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                if !is_master {
                                    if ui.button("[EDIT] Editar").clicked() {
                                        self.skill_id = skill.meta.id.clone();
                                        self.skill_name = skill.meta.name.clone();
                                        self.skill_priority = skill.meta.priority.to_string();
                                        self.skill_tools = match &skill.meta.tools_allow {
                                            None => "*".into(),
                                            Some(list) if list.is_empty() => String::new(),
                                            Some(list) => list.join(", "),
                                        };
                                        self.skill_text = skill.instructions.clone();
                                    }
                                    if ui.button("[DEL] Excluir").clicked() {
                                        match self.book.uninstall(&skill.meta.id) {
                                            Ok(()) => {
                                                self.settings
                                                    .disabled_skills
                                                    .retain(|d| d != &skill.meta.id);
                                                self.save_settings();
                                                self.notify("Skill removida.");
                                            }
                                            Err(e) => self.notify(format!("Falha: {e}")),
                                        }
                                    }
                                    let toggle_label = if active { "Desativar" } else { "Ativar" };
                                    if ui.button(toggle_label).clicked() {
                                        if active {
                                            self.settings
                                                .disabled_skills
                                                .push(skill.meta.id.clone());
                                        } else {
                                            self.settings
                                                .disabled_skills
                                                .retain(|d| d != &skill.meta.id);
                                        }
                                        self.save_settings();
                                        self.sync_mcp();
                                    }
                                } else {
                                    ui.label(
                                        RichText::new("Skill Master — sempre ativa (não editável)")
                                            .size(11.0)
                                            .color(theme::FAINT)
                                            .italics(),
                                    );
                                }
                            });
                        });
                    ui.add_space(10.0);
                }

                ui.add_space(10.0);
                section_label(ui, "INSTALAR / SUBSTITUIR SKILL");
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("id").size(12.0).color(theme::MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.skill_id)
                                .hint_text("ex.: minha-skill")
                                .desired_width(160.0),
                        );
                        ui.label(RichText::new("nome").size(12.0).color(theme::MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.skill_name)
                                .hint_text("Nome visível")
                                .desired_width(160.0),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("prioridade")
                                .size(12.0)
                                .color(theme::MUTED),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.skill_priority)
                                .hint_text("100")
                                .desired_width(70.0),
                        );
                        ui.label(
                            RichText::new("ferramentas")
                                .size(12.0)
                                .color(theme::MUTED),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.skill_tools)
                                .hint_text("* = todas, vazio = nenhuma, ou lista")
                                .desired_width(f32::INFINITY),
                        );
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut self.skill_text)
                            .hint_text("Instruções da skill (markdown)…")
                            .desired_rows(6)
                            .desired_width(f32::INFINITY),
                    );
                    ui.label(
                        RichText::new(
                            "Este formulário não aceita o id 'skill-master' — use o bloco \"Skill Master definitiva\" abaixo para substituir o placeholder.",
                        )
                        .size(10.5)
                        .color(theme::FAINT),
                    );
                    if ui.button("Instalar skill").clicked() {
                        let priority: i32 = self.skill_priority.trim().parse().unwrap_or(100);
                        let tools_allow = match self.skill_tools.trim() {
                            "" => Some(Vec::new()),
                            "*" | "todas" | "null" => None,
                            list => Some(
                                list.split(',')
                                    .map(|s| s.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                    .collect(),
                            ),
                        };
                        match self.book.install(
                            &self.skill_id,
                            &self.skill_name,
                            priority,
                            tools_allow,
                            &self.skill_text,
                        ) {
                            Ok(()) => {
                                self.notify("Skill instalada.");
                                self.sync_mcp();
                            }
                            Err(e) => self.notify(format!("Falha ao instalar: {e}")),
                        }
                    }
                });

                ui.add_space(10.0);
                section_label(ui, "SKILL MASTER DEFINITIVA");
                card(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "Substitui o placeholder embutido pelo texto que você preencher abaixo. \
A prioridade (máxima), o always_apply e o fato de nunca poder ser desativada/apagada NÃO \
dependem deste formulário — são sempre forçados pelo código, não importa o que for gravado \
no skill.json.",
                        )
                        .size(10.5)
                        .color(theme::FAINT),
                    );
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("nome").size(12.0).color(theme::MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.master_name)
                                .hint_text("Skill Master")
                                .desired_width(160.0),
                        );
                        ui.label(RichText::new("versão").size(12.0).color(theme::MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.master_version)
                                .hint_text("1.0.0")
                                .desired_width(100.0),
                        );
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut self.master_text)
                            .hint_text("Instruções da Skill Master definitiva (markdown)…")
                            .desired_rows(8)
                            .desired_width(f32::INFINITY),
                    );
                    if ui.button("Instalar Skill Master definitiva…").clicked() {
                        match self.book.install_skill_master(
                            &self.master_name,
                            &self.master_version,
                            &self.master_text,
                        ) {
                            Ok(()) => {
                                self.notify("Skill Master definitiva instalada: o placeholder foi substituído.");
                                self.sync_mcp();
                            }
                            Err(e) => self.notify(format!("Falha ao instalar a Skill Master: {e}")),
                        }
                    }
                });
                ui.add_space(12.0);
            });
    }
}

// ---------------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn settings_content(&mut self, ui: &mut Ui) {
        if screen_header(ui, "Configurações") { self.screen = Screen::Main; }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                section_label(ui, "MODELO E MOTOR");
                card(ui, |ui| {
                    if settings_row(
                        ui,
                        Icon::Chip,
                        "Modelo selecionado",
                        &self
                            .selected_model
                            .clone()
                            .unwrap_or_else(|| "nenhum".into()),
                        true,
                    )
                    .clicked()
                    {
                        self.screen = Screen::Models;
                    }
                    if settings_row(
                        ui,
                        Icon::Chip,
                        "Precisão do KV cache",
                        self.settings.kv_pref_label(),
                        true,
                    )
                    .clicked()
                    {
                        self.settings.cycle_kv_pref();
                        self.save_settings();
                    }
                    let mut threads = self.settings.threads as f32;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Threads (0 = automático)")
                                .size(13.0)
                                .color(theme::MUTED),
                        );
                        ui.add(
                            egui::Slider::new(&mut threads, 0.0..=self.profile.cores as f32)
                                .show_value(true),
                        );
                    });
                    let threads = threads.round() as usize;
                    if threads != self.settings.threads {
                        self.settings.threads = threads;
                        self.save_settings();
                    }
                    ui.label(
                        RichText::new("Threads valem no próximo carregamento de modelo.")
                            .size(10.5)
                            .color(theme::FAINT),
                    );
                });



                section_label(ui, "POLÍTICA E FERRAMENTAS");
                card(ui, |ui| {
                    if settings_row(
                        ui,
                        Icon::Shield,
                        "Skill Master",
                        "Ativa (clique para info)",
                        true,
                    )
                    .clicked()
                    {
                        self.show_skill_master_dialog = true;
                    }
                    if settings_row(ui, Icon::Skill, "Skills instaladas", "", true).clicked() {
                        self.screen = Screen::Skills;
                    }
                    if ui
                        .toggle_value(
                            &mut self.settings.tools_enabled,
                            "Ferramentas locais no chat",
                        )
                        .changed()
                    {
                        self.save_settings();
                        self.sync_mcp();
                    }
                    if settings_row(ui, Icon::Plugin, "Plugins", "", true).clicked() {
                        self.screen = Screen::Plugins;
                    }
                });

                section_label(ui, "NOTIFICAÇÕES");
                card(ui, |ui| {
                    if ui
                        .toggle_value(
                            &mut self.settings.notifications_enabled,
                            "Avisar quando o modelo terminar de responder",
                        )
                        .changed()
                    {
                        self.save_settings();
                    }
                    ui.label(
                        RichText::new(
                            "Útil com o app em segundo plano. Ao tocar na notificação, o app abre direto na conversa da resposta.",
                        )
                        .size(10.5)
                        .color(theme::FAINT),
                    );
                });

                section_label(ui, "DADOS E PRIVACIDADE");
                card(ui, |ui| {
                    if settings_row(ui, Icon::Work, "Conversas salvas", "Local (JSON)", false)
                        .clicked()
                    {}
                    if settings_row(
                        ui,
                        Icon::Download,
                        "Exportar conversas",
                        "JSON/MD",
                        true,
                    )
                    .clicked()
                    {
                        self.export_conversations();
                    }
                    if settings_row(ui, Icon::Trash, "Limpar todas as conversas", "", true)
                        .clicked()
                    {
                        self.chats.clear();
                        self.conv_id = None;
                        self.notify("Conversas locais limpas.");
                    }
                    ui.label(
                        RichText::new(format!("Dados em {}", self.data_dir.display()))
                            .size(10.5)
                            .color(theme::FAINT),
                    );
                });

                section_label(ui, "SOBRE");
                card(ui, |ui| {
                    let _ = settings_row(ui, Icon::Info, "Versão", env!("CARGO_PKG_VERSION"), false);
                    let _ = settings_row(
                        ui,
                        Icon::Shield,
                        "Privacidade",
                        "Nada sai do aparelho",
                        false,
                    );
                    let _ = settings_row(ui, Icon::Skill, "Licença", "MIT", false);
                    let _ = settings_row(
                        ui,
                        Icon::Chip,
                        "Motor",
                        if self.engine.backend_missing {
                            "ausente neste build"
                        } else {
                            "llama.cpp (local)"
                        },
                        false,
                    );
                });
                ui.add_space(8.0);
                card(ui, |ui| {
                    if settings_row(ui, Icon::Info, "Contato / Suporte", "Instagram: @criador_xcution", true).clicked() {
                        storage::open_instagram_profile("criador_xcution");
                    }
                });
                ui.add_space(12.0);
            });
    }
}

// ---------------------------------------------------------------------------
// Helpers de UI
// ---------------------------------------------------------------------------

fn pill(ui: &mut Ui, text: &str, active: bool) -> egui::Response {
    let font = FontId::proportional(13.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, theme::TEXT);
    let size = vec2(galley.size().x + 26.0, 34.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let (bg, stroke_col) = if active {
        (theme::accent_dim(), theme::accent())
    } else if resp.hovered() {
        (theme::SURFACE_3, theme::accent_soft())
    } else {
        (theme::SURFACE_2, theme::SURFACE_3)
    };
    painter.rect(
        rect,
        CornerRadius::same(17),
        bg,
        Stroke::new(1.0, stroke_col),
        StrokeKind::Inside,
    );
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, theme::TEXT);
    resp
}

fn segment_pill(ui: &mut Ui, text: &str, active: bool) -> egui::Response {
    let font = FontId::proportional(14.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, theme::TEXT);
    let size = vec2(galley.size().x + 34.0, 36.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let (bg, stroke_col) = if active {
        (theme::accent_dim(), theme::accent())
    } else if resp.hovered() {
        (theme::SURFACE_2, theme::accent_soft())
    } else {
        (Color32::TRANSPARENT, Color32::TRANSPARENT)
    };
    painter.rect(
        rect,
        CornerRadius::same(18),
        bg,
        Stroke::new(1.0, stroke_col),
        StrokeKind::Inside,
    );
    let color = if active { theme::TEXT } else { theme::MUTED };
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, color);
    resp
}

fn chip(ui: &mut Ui, text: &str) -> egui::Response {
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, theme::TEXT);
    let size = vec2(galley.size().x + 28.0, 36.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let (bg, stroke_col) = if resp.hovered() {
        (theme::SURFACE_3, theme::accent_soft())
    } else {
        (theme::SURFACE, theme::SURFACE_3)
    };
    painter.rect(
        rect,
        CornerRadius::same(12),
        bg,
        Stroke::new(1.0, stroke_col),
        StrokeKind::Inside,
    );
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, theme::TEXT);
    resp
}

fn drawer_item(ui: &mut Ui, icon: Icon, label: &str, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    let painter = ui.painter();
    if resp.hovered() || active {
        painter.rect_filled(
            rect,
            CornerRadius::same(10),
            if active {
                theme::accent_dim()
            } else {
                theme::SURFACE_2
            },
        );
    }
    let ic = Rect::from_center_size(rect.left_center() + vec2(22.0, 0.0), Vec2::splat(17.0));
    icons::draw_icon(
        painter,
        ic,
        icon,
        if active { theme::accent() } else { theme::MUTED },
    );
    painter.text(
        rect.left_center() + vec2(46.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(15.0),
        theme::TEXT,
    );
    resp
}

fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(
        RichText::new(text)
            .size(11.0)
            .strong()
            .color(theme::FAINT),
    );
    ui.add_space(2.0);
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::SURFACE_3))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn settings_row(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    value: &str,
    chevron: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(10), theme::SURFACE_2);
    }
    let ic = Rect::from_center_size(rect.left_center() + vec2(24.0, 0.0), Vec2::splat(18.0));
    icons::draw_icon(painter, ic, icon, theme::MUTED);
    painter.text(
        rect.left_center() + vec2(50.0, 0.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(15.5),
        theme::TEXT,
    );
    if !value.is_empty() {
        let pos = if chevron {
            rect.right_center() - vec2(36.0, 0.0)
        } else {
            rect.right_center() - vec2(14.0, 0.0)
        };
        painter.text(
            pos,
            Align2::RIGHT_CENTER,
            value,
            FontId::proportional(13.0),
            theme::MUTED,
        );
    }
    if chevron {
        let cr = Rect::from_center_size(rect.right_center() - vec2(16.0, 0.0), Vec2::splat(16.0));
        icons::draw_icon(painter, cr, Icon::ChevronRight, theme::FAINT);
    }
    resp
}

fn bar(ui: &mut Ui, frac: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), theme::SURFACE_3);
    let w = rect.width() * frac.clamp(0.0, 1.0);
    if w > 1.0 {
        let fill = Rect::from_min_size(rect.min, vec2(w, rect.height()));
        painter.rect_filled(fill, CornerRadius::same(3), color);
    }
}

fn fmt_gb(v: f32) -> String {
    if v >= 100.0 {
        format!("{:.0}", v)
    } else if v >= 10.0 {
        format!("{:.1}", v)
    } else {
        format!("{:.2}", v)
    }
}

fn fmt_bytes(n: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if n >= GB {
        format!("{:.2} GB", n as f64 / GB as f64)
    } else if n >= MB {
        format!("{:.1} MB", n as f64 / MB as f64)
    } else if n >= KB {
        format!("{:.0} KB", n as f64 / KB as f64)
    } else {
        format!("{n} B")
    }
}

fn fmt_speed(bps: f64) -> String {
    if bps <= 0.0 {
        "—".into()
    } else if bps >= 1e6 {
        format!("{:.1} MB/s", bps / 1e6)
    } else if bps >= 1e3 {
        format!("{:.0} KB/s", bps / 1e3)
    } else {
        format!("{bps:.0} B/s")
    }
}

fn fmt_unix(secs: u64) -> String {
    // Data/hora relativa simples.
    let now_s = now().saturating_sub(secs);
    if now_s < 60 {
        "agora mesmo".into()
    } else if now_s < 3600 {
        format!("há {} min", now_s / 60)
    } else if now_s < 86_400 {
        format!("há {} h", now_s / 3600)
    } else {
        format!("há {} dias", now_s / 86_400)
    }
}

/// Helper para cabeçalho de altura fixa nas sub-telas (evita o bug do
/// horizontal_centered consumir toda a altura disponível).
fn screen_header(ui: &mut Ui, title: &str) -> bool {
    let avail_w = ui.available_width();
    let mut back_clicked = false;
    ui.allocate_ui_with_layout(
        vec2(avail_w, 44.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                back_clicked = true;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new(title)
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        },
    );
    ui.add_space(6.0);
    back_clicked
}

/// Mantém o compilador calmo quando algo não for usado em cfgs específicos.
#[allow(dead_code)]
fn _unused(_: HashSet<String>, _: Align2) {}