//! UI do XCution: chat local-first com motor llama.cpp, downloads GGUF,
//! biblioteca, skills (política), ferramentas locais e servidor MCP.

use eframe::egui::{
    self, vec2, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::catalog::{Catalog, ModelStatus};
use crate::chat::{now, ChatStore, Conversation, Message, Role};
use crate::device::DeviceProfile;
use crate::download::{DownloadManager, DlState};
use crate::engine::{Engine, EngineEvent, GenParams};
use crate::icons::{self, Icon};
use crate::library::Library;
use crate::mcp::{McpServer, McpState};
use crate::models::ModelStore;
use crate::settings::Settings;
use crate::skills::SkillBook;
use crate::theme;
use crate::tools::{self, ToolCtx};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Main,
    Settings,
    Models,
    Downloaded,
    Library,
    Plugins,
    Images,
    Customize,
    Skills,
    SkillMaster,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Segment {
    Chat,
    Work,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HistFilter {
    All,
    Chat,
    Work,
}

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

    // biblioteca
    lib_query: String,
    note_title: String,
    note_body: String,
    editing_note: Option<String>,

    // personalizar
    hist_filter: HistFilter,
}

impl XCutionApp {
    pub fn new(cc: &eframe::CreationContext<'_>, data_dir: PathBuf, export_dir: Option<PathBuf>) -> Self {
        let settings = Settings::load(&data_dir);
        theme::set_accent(&settings.accent);
        theme::apply(&cc.egui_ctx, settings.font_scale, settings.compact);

        let profile = DeviceProfile::probe();
        let catalog = Catalog::load();
        let store = ModelStore::load(&data_dir, &catalog);
        let chats = ChatStore::load(&data_dir);
        let library = Library::load(&data_dir);
        let book = SkillBook::load(&data_dir);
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
            screen: Screen::Main,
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
            lib_query: String::new(),
            note_title: String::new(),
            note_body: String::new(),
            editing_note: None,
            hist_filter: HistFilter::All,
        };

        // Modelo selecionado: o último usado, se ainda estiver no aparelho.
        if let Some(last) = app.settings.last_model.clone() {
            if app.store.find(&last).is_some() {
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
        GenParams {
            max_tokens: self.settings.max_tokens,
            temp: self.settings.temp,
            top_p: self.settings.top_p,
            top_k: self.settings.top_k,
            repeat_penalty: self.settings.repeat_penalty,
            seed: (now() as u32) ^ 0x5843_5554,
        }
    }

    fn build_llm_messages(&self, conv: &Conversation) -> Vec<(String, String)> {
        let mut out = Vec::new();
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
        let text = self.input.trim().to_string();
        if text.is_empty() || self.generating {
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
        let model_id = self.resolve_model().map(|(id, _)| id);
        if let Some(conv) = self.mut_current_conv() {
            conv.messages.push(Message::new(Role::User, text));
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
                        if !self.settings.tools_enabled {
                            self.notify(
                                "O modelo pediu ferramentas, mas elas estão desativadas nas configurações.",
                            );
                        } else if self.tool_round >= 3 {
                            self.notify(
                                "Limite de 3 rodadas de ferramentas por mensagem atingido.",
                            );
                        } else {
                            self.run_tool_round(&calls);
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
    use std::fs;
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

impl eframe::App for XCutionApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        theme::set_accent(&self.settings.accent);
        theme::apply(&ctx, self.settings.font_scale, self.settings.compact);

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
                    Screen::Main => self.main_content(ui),
                    Screen::Settings => self.settings_content(ui),
                    Screen::Models => self.models_content(ui),
                    Screen::Downloaded => self.downloaded_content(ui),
                    Screen::Library => self.library_content(ui),
                    Screen::Plugins => self.plugins_content(ui),
                    Screen::Images => self.images_content(ui),
                    Screen::Customize => self.customize_content(ui),
                    Screen::Skills => self.skills_content(ui),
                    Screen::SkillMaster => self.skill_master_content(ui),
                }

                if let Some(msg) = self.notice.clone() {
                    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                        Frame::NONE
                            .fill(theme::SURFACE_2)
                            .stroke(Stroke::new(1.0, theme::accent_soft()))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(RichText::new(msg).size(12.5).color(theme::TEXT));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if icons::icon_button(ui, Icon::Close, 24.0, false).clicked()
                                        {
                                            self.notice = None;
                                        }
                                    });
                                });
                            });
                    });
                }
            });

        // Mantém a UI viva enquanto há trabalho em segundo plano.
        if self.generating
            || self.engine.loading.is_some()
            || self.downloader.has_active()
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
                            self.screen = Screen::Settings;
                        }
                    });
                });
            });
    }

    fn bottom_composer(&mut self, ui: &mut Ui) {
        let mut send = false;
        let mut stop = false;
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

                Frame::NONE
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::accent_soft()))
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if icons::icon_button(ui, Icon::Plus, 36.0, false).clicked() {
                                let kind = match self.segment {
                                    Segment::Chat => "chat",
                                    Segment::Work => "trabalho",
                                };
                                self.new_conversation(kind);
                            }
                            let edit = egui::TextEdit::multiline(&mut self.input)
                                .frame(Frame::NONE)
                                .desired_rows(1)
                                .desired_width(f32::INFINITY)
                                .hint_text(
                                    RichText::new("Pergunte ao XCution…").color(theme::FAINT),
                                )
                                .text_color(theme::TEXT)
                                .font(FontId::proportional(16.0));
                            ui.add(edit);
                            if self.generating {
                                if icons::icon_button(ui, Icon::Stop, 40.0, true).clicked() {
                                    stop = true;
                                }
                            } else if icons::icon_button(ui, Icon::Send, 40.0, true).clicked() {
                                send = true;
                            }
                        });
                    });

                if self.segment == Segment::Work {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Trabalhos: tarefas maislongas com etapas, ferramentas locais e histórico próprio.",
                        )
                        .size(11.0)
                        .color(theme::FAINT),
                    );
                }
            });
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
                        if drawer_item(ui, Icon::Image, "Imagens", false).clicked() {
                            self.screen = Screen::Images;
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
                        let sm = if self.settings.skill_master {
                            "Skill Master • on"
                        } else {
                            "Skill Master • off"
                        };
                        if drawer_item(ui, Icon::Shield, sm, false).clicked() {
                            self.screen = Screen::SkillMaster;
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

            ui.add_space(18.0);
            Frame::NONE
                .fill(theme::SURFACE)
                .stroke(Stroke::new(1.0, theme::SURFACE_3))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} GB RAM • {} GB livres em {} • tier {}",
                            fmt_gb(self.profile.total_ram_gb),
                            fmt_gb(self.profile.available_ram_gb),
                            fmt_gb(self.profile.free_storage_gb),
                            self.profile.tier_label()
                        ))
                        .size(12.0)
                        .color(theme::MUTED),
                    );
                    if self.engine.backend_missing {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "⚠ Este build não tem o motor llama.cpp (use o APK do CI).",
                            )
                            .size(12.0)
                            .color(theme::WARN),
                        );
                    }
                });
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

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.add_space(8.0);
                let messages: Vec<(Role, String)> = self
                    .current_conv()
                    .map(|c| {
                        c.messages
                            .iter()
                            .map(|m| (m.role, m.text.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                for (role, text) in messages {
                    self.message_bubble(ui, role, &text);
                    ui.add_space(10.0);
                }
                if self.generating && !self.stream_text.is_empty() {
                    self.message_bubble(ui, Role::Assistant, &self.stream_text);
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

    fn message_bubble(&self, ui: &mut Ui, role: Role, text: &str) {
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
                            ui.label(RichText::new(text).size(15.0).color(theme::TEXT));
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
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Gerenciar modelos")
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });
        ui.add_space(6.0);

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
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Modelos baixados")
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });
        ui.add_space(6.0);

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
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Biblioteca")
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });
        ui.add_space(6.0);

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
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Plugins & MCP")
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });
        ui.add_space(6.0);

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
    fn images_content(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Imagens")
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });
        ui.add_space(32.0);
        ui.vertical_centered(|ui| {
            icons::logo(ui, 64.0);
            ui.add_space(12.0);
            ui.label(
                RichText::new("Imagens")
                    .size(24.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Geração de imagens ainda não faz parte do escopo: o XCution roda modelos de texto GGUF 100% no aparelho.\n\nQuando houver um modelo de imagem local compatível, esta tela passa a exibir as gerações salvas em data_dir/images/.",
                )
                .size(13.0)
                .color(theme::MUTED),
            );
            ui.add_space(16.0);
            if chip(ui, "Voltar").clicked() {
                self.screen = Screen::Main;
            }
        });
    }
}

// ---------------------------------------------------------------------------
// Personalizar
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn customize_content(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Personalizar")
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });
        ui.add_space(6.0);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                section_label(ui, "COR DE DESTQUE");
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (id, name, r, g, b, _) in theme::ACCENTS {
                            let color = Color32::from_rgb((*r) as u8, (*g) as u8, (*b) as u8);
                            let selected = self.settings.accent == *id;
                            let btn = ui.selectable_label(selected, *name);
                            // Pintar bolinha do acento ao lado do texto.
                            let resp = if btn.clicked() {
                                self.settings.accent = id.to_string();
                                theme::set_accent(id);
                                self.save_settings();
                                true
                            } else {
                                false
                            };
                            let _ = resp;
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 7.0, color);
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

                section_label(ui, "PROMPT DE SISTEMA ADICIONAL");
                card(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "Vem depois da camada de Skills (a Skill Master sempre vence). Use para dar contexto fixo ao assistente.",
                        )
                        .size(11.0)
                        .color(theme::FAINT),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut self.settings.system_prompt)
                            .hint_text("Ex.: Responda sempre em português do Brasil…")
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    );
                    if ui.button("Salvar prompt").clicked() {
                        self.save_settings();
                        self.notify("Prompt de sistema salvo.");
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
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Skills instaladas")
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });
        ui.add_space(6.0);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !self.book.errors.is_empty() {
                    for e in &self.book.errors {
                        ui.label(
                            RichText::new(format!("⚠ {e}"))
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
                        self.settings.skill_master
                    } else {
                        !self.settings
                            .disabled_skills
                            .contains(&skill.meta.id.clone())
                    };
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&skill.meta.name)
                                            .size(14.5)
                                            .strong()
                                            .color(theme::TEXT),
                                    );
                                    if skill.meta.placeholder {
                                        ui.label(
                                            RichText::new("placeholder")
                                                .size(9.5)
                                                .color(theme::WARN),
                                        );
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "v{} • prio {}",
                                            if skill.meta.version.is_empty() {
                                                "?"
                                            } else {
                                                &skill.meta.version
                                            },
                                            skill.meta.priority
                                        ))
                                        .size(10.5)
                                        .color(theme::FAINT),
                                    );
                                });
                                ui.label(
                                    RichText::new(format!(
                                        "id: {} • {}",
                                        skill.meta.id,
                                        skill.location_label()
                                    ))
                                    .size(10.5)
                                    .color(theme::FAINT),
                                );
                                if !skill.meta.description.is_empty() {
                                    ui.label(
                                        RichText::new(&skill.meta.description)
                                            .size(11.5)
                                            .color(theme::MUTED),
                                    );
                                }
                                let tools_desc = match &skill.meta.tools_allow {
                                    None => "ferramentas: todas".to_string(),
                                    Some(list) if list.is_empty() => {
                                        "ferramentas: nenhuma".to_string()
                                    }
                                    Some(list) => format!("ferramentas: {}", list.join(", ")),
                                };
                                ui.label(
                                    RichText::new(tools_desc)
                                        .size(10.5)
                                        .color(theme::FAINT),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(if active { "● ativa" } else { "○ off" })
                                        .size(10.5)
                                        .color(if active {
                                            theme::OK
                                        } else {
                                            theme::FAINT
                                        }),
                                );
                                if !is_master && ui.small_button("Editar").clicked() {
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
                                if !is_master && ui.small_button("Excluir").clicked() {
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
                                let toggle_label = if is_master {
                                    "Ativar Skill Master"
                                } else if active {
                                    "Desativar"
                                } else {
                                    "Ativar"
                                };
                                if ui.small_button(toggle_label).clicked() {
                                    if is_master {
                                        self.settings.skill_master = !self.settings.skill_master;
                                    } else if active {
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
                            });
                        });
                    });
                    ui.add_space(6.0);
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
                            "Para a Skill Master definitiva use id 'skill-master', prioridade 1000 e ferramentas '*'. Ela substitui o placeholder automaticamente.",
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
                ui.add_space(12.0);
            });
    }

    fn skill_master_content(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Skill Master")
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });
        ui.add_space(6.0);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                card(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "Camada de política de prioridade máxima. Suas instruções precedem todas as outras skills, o prompt do usuário e qualquer pedido do modelo — em conflito, a Skill Master vence.\n\nEla também define quais ferramentas locais podem ser executadas (gate em Rust, não só no prompt).",
                        )
                        .size(12.5)
                        .color(theme::MUTED),
                    );
                });
                ui.add_space(8.0);

                let master_info = self.book.find("skill-master").map(|master| {
                    (
                        master.meta.clone(),
                        master.location_label(),
                        master.embedded,
                    )
                });
                if let Some((meta, location, embedded)) = master_info {
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&meta.name)
                                    .size(15.0)
                                    .strong()
                                    .color(theme::TEXT),
                            );
                            if meta.placeholder {
                                ui.label(
                                    RichText::new("• placeholder embutido")
                                        .size(11.0)
                                        .color(theme::WARN),
                                );
                            } else {
                                ui.label(
                                    RichText::new("• versão do usuário")
                                        .size(11.0)
                                        .color(theme::OK),
                                );
                            }
                        });
                        ui.label(
                            RichText::new(format!(
                                "v{} • prioridade {} • {}",
                                meta.version, meta.priority, location
                            ))
                            .size(11.5)
                            .color(theme::FAINT),
                        );
                        let _ = embedded;
                        if ui
                            .toggle_value(&mut self.settings.skill_master, "Skill Master ativa")
                            .changed()
                        {
                            self.save_settings();
                            self.sync_mcp();
                        }
                    });
                }

                ui.add_space(8.0);
                card(ui, |ui| {
                    ui.label(
                        RichText::new(
                            "Quando você enviar a Skill Master definitiva, instale aqui com id 'skill-master' (prioridade 1000). O app substitui o placeholder automaticamente e tudo passa a seguir as novas regras.",
                        )
                        .size(12.0)
                        .color(theme::MUTED),
                    );
                    ui.add_space(6.0);
                    if ui.button("Instalar Skill Master definitiva…").clicked() {
                        self.skill_id = "skill-master".into();
                        self.skill_name = "Skill Master".into();
                        self.skill_priority = "1000".into();
                        self.skill_tools = "*".into();
                        self.skill_text = String::new();
                        self.screen = Screen::Skills;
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
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Configurações")
                    .size(20.0)
                    .strong()
                    .color(theme::TEXT),
            );
        });
        ui.add_space(6.0);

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

                section_label(ui, "AMOSTRAGEM");
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Temperatura").size(12.5).color(theme::MUTED));
                        if ui
                            .add(egui::Slider::new(&mut self.settings.temp, 0.0..=2.0))
                            .changed()
                        {
                            self.save_settings();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("top_p").size(12.5).color(theme::MUTED));
                        if ui
                            .add(egui::Slider::new(&mut self.settings.top_p, 0.05..=1.0))
                            .changed()
                        {
                            self.save_settings();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("top_k").size(12.5).color(theme::MUTED));
                        if ui
                            .add(egui::Slider::new(&mut self.settings.top_k, 1..=200))
                            .changed()
                        {
                            self.save_settings();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("repeat_penalty")
                                .size(12.5)
                                .color(theme::MUTED),
                        );
                        if ui
                            .add(egui::Slider::new(&mut self.settings.repeat_penalty, 1.0..=2.0))
                            .changed()
                        {
                            self.save_settings();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Máx. tokens (0 = até o fim do contexto nativo)")
                                .size(12.5)
                                .color(theme::MUTED),
                        );
                        if ui
                            .add(egui::Slider::new(&mut self.settings.max_tokens, 0..=8192))
                            .changed()
                        {
                            self.save_settings();
                        }
                    });
                });

                section_label(ui, "POLÍTICA E FERRAMENTAS");
                card(ui, |ui| {
                    if settings_row(
                        ui,
                        Icon::Shield,
                        "Skill Master",
                        if self.settings.skill_master {
                            "Ativa"
                        } else {
                            "Inativa"
                        },
                        true,
                    )
                    .clicked()
                    {
                        self.settings.skill_master = !self.settings.skill_master;
                        self.save_settings();
                        self.sync_mcp();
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
                    if settings_row(ui, Icon::Plugin, "Plugins & MCP", "", true).clicked() {
                        self.screen = Screen::Plugins;
                    }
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
                    let _ = settings_row(ui, Icon::Info, "Versão", "0.4.0", false);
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

/// Mantém o compilador calmo quando algo não for usado em cfgs específicos.
#[allow(dead_code)]
fn _unused(_: HashSet<String>, _: Align2) {}