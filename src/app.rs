//! UI do XCution: shell de chat local-first (egui/eframe).

use eframe::egui::{
    self, vec2, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::catalog::{Catalog, ModelStatus};
use crate::device::DeviceProfile;
use crate::icons::{self, Icon};
use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Main,
    Settings,
    Models,
    Stub,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Segment {
    Chat,
    Work,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    User,
    Assistant,
    System,
}

struct Message {
    role: Role,
    text: String,
}

pub struct XCutionApp {
    screen: Screen,
    stub_title: &'static str,
    stub_subtitle: &'static str,
    drawer_open: bool,
    segment: Segment,
    input: String,
    messages: Vec<Message>,
    profile: DeviceProfile,
    catalog: Catalog,
    selected_model: usize,
    skill_master: bool,
    notice: Option<String>,
}

impl XCutionApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let profile = DeviceProfile::probe();
        let catalog = Catalog::load();
        let selected_model = catalog
            .models
            .iter()
            .position(|m| catalog.status_for(m, &profile) == ModelStatus::Runs)
            .unwrap_or(0);
        log::info!(
            "device probe: {:.2} GB RAM total, {:.2} GB livres, tier {}",
            profile.total_ram_gb,
            profile.free_storage_gb,
            profile.tier_label()
        );
        Self {
            screen: Screen::Main,
            stub_title: "",
            stub_subtitle: "",
            drawer_open: false,
            segment: Segment::Chat,
            input: String::new(),
            messages: Vec::new(),
            profile,
            catalog,
            selected_model,
            skill_master: true,
            notice: None,
        }
    }

    fn model(&self) -> Option<&crate::catalog::ModelEntry> {
        self.catalog.models.get(self.selected_model)
    }

    fn model_name(&self) -> String {
        self.model()
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "Nenhum modelo".into())
    }

    fn model_label(&self) -> String {
        self.model()
            .map(|m| format!("{} • {:.1} GB", m.name, m.size_gb))
            .unwrap_or_else(|| "Nenhum modelo".into())
    }

    fn open_stub(&mut self, title: &'static str, subtitle: &'static str) {
        self.screen = Screen::Stub;
        self.stub_title = title;
        self.stub_subtitle = subtitle;
        self.drawer_open = false;
    }

    fn send_message(&mut self) {
        let text = self.input.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.input.clear();
        self.messages.push(Message {
            role: Role::User,
            text,
        });
        let model = self.model_name();
        self.messages.push(Message {
            role: Role::Assistant,
            text: format!(
                "[Fase 0 — shell de UI]\n\nRecebi tua mensagem. O motor local (llama.cpp via FFI) será conectado na Fase 1; o modelo selecionado é {model}.\n\nNada foi enviado para a nuvem: o XCution não tem backend, conta nem API key."
            ),
        });
    }
}

impl eframe::App for XCutionApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.screen == Screen::Main {
            self.top_bar(ctx);
            self.bottom_composer(ctx);
        }
        if self.drawer_open {
            self.drawer(ctx);
        }

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                match self.screen {
                    Screen::Main => self.main_content(ui),
                    Screen::Settings => self.settings_content(ui),
                    Screen::Models => self.models_content(ui),
                    Screen::Stub => self.stub_content(ui),
                }

                if let Some(msg) = self.notice.clone() {
                    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                        Frame::NONE
                            .fill(theme::SURFACE_2)
                            .stroke(Stroke::new(1.0, theme::CRIMSON_SOFT))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).size(12.5).color(theme::TEXT));
                            });
                    });
                }
            });
    }
}

// ---------------------------------------------------------------------------
// Barras
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .frame(
                Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(Margin::symmetric(10, 8)),
            )
            .show(ctx, |ui| {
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
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                        ui.painter()
                            .circle_filled(r.center(), 17.0, theme::SURFACE_3);
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            "X",
                            FontId::proportional(14.0),
                            theme::CRIMSON,
                        );
                        ui.add_space(2.0);
                        let label = self.model_label();
                        if pill(ui, &label, true).clicked() {
                            self.screen = Screen::Models;
                        }
                    });
                });
            });
    }

    fn bottom_composer(&mut self, ctx: &egui::Context) {
        let mut send = false;
        egui::TopBottomPanel::bottom("composer")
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
            .show(ctx, |ui| {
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
                    .stroke(Stroke::new(1.0, theme::CRIMSON_SOFT))
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let _ = icons::icon_button(ui, Icon::Plus, 36.0, false);
                            let edit = egui::TextEdit::multiline(&mut self.input)
                                .frame(Frame::NONE)
                                .desired_rows(1)
                                .desired_width(f32::INFINITY)
                                .hint_text(RichText::new("Pergunte ao XCution…").color(theme::FAINT))
                                .text_color(theme::TEXT)
                                .font(FontId::proportional(16.0));
                            ui.add(edit);
                            if icons::icon_button(ui, Icon::Send, 40.0, true).clicked() {
                                send = true;
                            }
                        });
                    });

                if self.segment == Segment::Work {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Trabalhos: tarefas longas com etapas, ferramentas locais e checkpoints.",
                        )
                        .size(11.0)
                        .color(theme::FAINT),
                    );
                }
            });
        if send {
            self.send_message();
        }
    }
}

// ---------------------------------------------------------------------------
// Drawer
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn drawer(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("drawer")
            .exact_width(304.0)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(theme::BG)
                    .inner_margin(Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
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
                        if icons::icon_button(ui, Icon::Search, 36.0, false).clicked() {
                            self.notice = Some("Busca no histórico chega na Fase 2.".into());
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
                            self.open_stub(
                                "Biblioteca",
                                "Documentos, notas e arquivos locais indexados. Indexação e busca local na Fase 3.",
                            );
                        }
                        if drawer_item(ui, Icon::Plugin, "Plugins", false).clicked() {
                            self.open_stub(
                                "Plugins",
                                "Ferramentas locais em Rust/WASM. Instalação e execução na Fase 3.",
                            );
                        }
                        if drawer_item(ui, Icon::Image, "Imagens", false).clicked() {
                            self.open_stub(
                                "Imagens",
                                "Visualização de imagens geradas ou anexadas.",
                            );
                        }
                        if drawer_item(ui, Icon::Palette, "Personalizar", false).clicked() {
                            self.open_stub(
                                "Personalizar",
                                "Tema, densidade e prompts de sistema.",
                            );
                        }

                        section_label(ui, "MODELOS");
                        if drawer_item(ui, Icon::Chip, "Gerenciar modelos", false).clicked() {
                            self.screen = Screen::Models;
                            self.drawer_open = false;
                        }
                        if drawer_item(ui, Icon::Download, "Baixados (0)", false).clicked() {
                            self.screen = Screen::Models;
                            self.drawer_open = false;
                        }

                        section_label(ui, "SKILLS");
                        let sm = if self.skill_master {
                            "Skill Master • on"
                        } else {
                            "Skill Master"
                        };
                        if drawer_item(ui, Icon::Shield, sm, false).clicked() {
                            self.open_stub(
                                "Skill Master",
                                "Camada de política que precede qualquer resposta do modelo. A skill final será instalada quando você enviar.",
                            );
                        }
                        if drawer_item(ui, Icon::Skill, "Instaladas", false).clicked() {
                            self.open_stub(
                                "Skills",
                                "Pacotes de instruções versionados, com pré-condições e validação.",
                            );
                        }

                        section_label(ui, "TRABALHOS");
                        if drawer_item(ui, Icon::Plus, "Novo trabalho", false).clicked() {
                            self.segment = Segment::Work;
                            self.screen = Screen::Main;
                            self.drawer_open = false;
                        }
                        if drawer_item(ui, Icon::Work, "Últimos", false).clicked() {
                            self.segment = Segment::Work;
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
                                let _ = icons::icon_button(ui, Icon::Filter, 28.0, false);
                            });
                        });
                        for title in ["Primeira conversa", "Ideias de projeto", "Revisão de código"] {
                            if drawer_item(ui, Icon::Work, title, false).clicked() {
                                self.segment = Segment::Chat;
                                self.screen = Screen::Main;
                                self.drawer_open = false;
                                self.notice =
                                    Some("O histórico local persistente entra na Fase 2.".into());
                            }
                        }
                    });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if icons::icon_button(ui, Icon::Gear, 38.0, false).clicked() {
                        self.screen = Screen::Settings;
                        self.drawer_open = false;
                    }
                    let short = self.model_name();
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
// Conteúdo principal
// ---------------------------------------------------------------------------

impl XCutionApp {
    fn main_content(&mut self, ui: &mut Ui) {
        if self.segment == Segment::Work {
            self.work_view(ui);
            return;
        }
        if self.messages.is_empty() {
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
                            "{} GB RAM • {} GB livres • tier {}",
                            fmt_gb(self.profile.total_ram_gb),
                            fmt_gb(self.profile.free_storage_gb),
                            self.profile.tier_label()
                        ))
                        .size(12.0)
                        .color(theme::MUTED),
                    );
                });
        });
    }

    fn chat_view(&mut self, ui: &mut Ui) {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.add_space(8.0);
                for m in &self.messages {
                    match m.role {
                        Role::User => {
                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                Frame::NONE
                                    .fill(theme::CRIMSON_DIM)
                                    .stroke(Stroke::new(1.0, theme::CRIMSON_SOFT))
                                    .corner_radius(CornerRadius {
                                        nw: 14,
                                        ne: 14,
                                        sw: 14,
                                        se: 4,
                                    })
                                    .inner_margin(Margin::symmetric(14, 10))
                                    .show(ui, |ui| {
                                        ui.set_max_width(ui.available_width() * 0.82);
                                        ui.label(
                                            RichText::new(&m.text).size(15.0).color(theme::TEXT),
                                        );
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
                                        ui.label(
                                            RichText::new(&m.text).size(15.0).color(theme::TEXT),
                                        );
                                    });
                            });
                        }
                        Role::System => {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(&m.text).size(12.0).color(theme::FAINT),
                                );
                            });
                        }
                    }
                    ui.add_space(10.0);
                }
            });
    }

    fn work_view(&mut self, ui: &mut Ui) {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            icons::logo(ui, 64.0);
            ui.add_space(10.0);
            ui.label(RichText::new("Trabalhos").size(24.0).strong().color(theme::TEXT));
            ui.label(
                RichText::new("Tarefas longas com etapas, ferramentas locais e checkpoints.")
                    .size(13.0)
                    .color(theme::MUTED),
            );
            ui.add_space(14.0);
            if chip(ui, "Criar plano de projeto").clicked() {
                self.segment = Segment::Chat;
                self.input = "Crie um plano de projeto para ".into();
            }
            if chip(ui, "Pesquisar nos meus arquivos").clicked() {
                self.open_stub(
                    "Biblioteca",
                    "Indexação local de documentos chega na Fase 3.",
                );
            }
        });
    }

    fn stub_content(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new(self.stub_title)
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
                RichText::new(self.stub_title)
                    .size(24.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(self.stub_subtitle)
                    .size(13.5)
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
// Configurações e Modelos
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
                card(ui, |ui| {
                    if settings_row(ui, Icon::Chip, "Modelo padrão", &self.model_label(), true)
                        .clicked()
                    {
                        self.screen = Screen::Models;
                    }
                    if settings_row(
                        ui,
                        Icon::Shield,
                        "Skill Master",
                        if self.skill_master { "Ativa" } else { "Inativa" },
                        true,
                    )
                    .clicked()
                    {
                        self.skill_master = !self.skill_master;
                    }
                });

                section_label(ui, "PREFERÊNCIAS");
                card(ui, |ui| {
                    let _ = settings_row(ui, Icon::Palette, "Tema", "XCution Dark", false);
                    let _ = settings_row(ui, Icon::Info, "Contexto", "Nativo (sem corte)", false);
                    let _ = settings_row(ui, Icon::Chip, "Precisão do KV", "Auto (q8 → q4)", false);
                });

                section_label(ui, "DADOS E PRIVACIDADE");
                card(ui, |ui| {
                    if settings_row(ui, Icon::Work, "Histórico", "Local", true).clicked() {
                        self.notice =
                            Some("Histórico local: persistência em JSON entra na Fase 2.".into());
                    }
                    if settings_row(ui, Icon::Download, "Exportar conversas", "JSON/MD", true)
                        .clicked()
                    {
                        self.notice = Some("Exportação chega na Fase 2.".into());
                    }
                    if settings_row(ui, Icon::Trash, "Limpar conversas", "", true).clicked() {
                        self.messages.clear();
                        self.notice = Some("Conversas locais limpas.".into());
                    }
                });

                section_label(ui, "SOBRE");
                card(ui, |ui| {
                    let _ = settings_row(ui, Icon::Info, "Versão", "0.1.0 (Fase 0)", false);
                    let _ =
                        settings_row(ui, Icon::Shield, "Privacidade", "Nada sai do aparelho", false);
                    let _ = settings_row(ui, Icon::Skill, "Licença", "MIT", false);
                });
                ui.add_space(12.0);
            });
    }

    fn models_content(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            if icons::icon_button(ui, Icon::Back, 40.0, false).clicked() {
                self.screen = Screen::Main;
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Modelos").size(20.0).strong().color(theme::TEXT));
        });
        ui.add_space(6.0);

        let profile = self.profile.clone();
        Frame::NONE
            .fill(theme::SURFACE)
            .stroke(Stroke::new(1.0, theme::SURFACE_3))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Aparelho").size(13.0).strong().color(theme::TEXT));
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
                bar(ui, used_frac, theme::CRIMSON);
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "Armazenamento: {} GB livres de {} GB",
                        fmt_gb(profile.free_storage_gb),
                        fmt_gb(profile.total_storage_gb)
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

        let models = self.catalog.models.clone();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut last_family = String::new();
                for (i, m) in models.iter().enumerate() {
                    if m.family != last_family {
                        last_family = m.family.clone();
                        section_label(ui, &m.family.to_uppercase());
                    }
                    let status = self.catalog.status_for(m, &self.profile);
                    let (need_q8, need_q4) = self.profile.model_footprint_gb(m);
                    let enabled = status.is_enabled();
                    let selected = i == self.selected_model;

                    let (rect, resp) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 92.0),
                        Sense::click(),
                    );
                    let painter = ui.painter();
                    let bg = if selected {
                        theme::CRIMSON_DIM
                    } else if resp.hovered() && enabled {
                        theme::SURFACE_2
                    } else {
                        theme::SURFACE
                    };
                    let stroke_col = if selected {
                        theme::CRIMSON
                    } else {
                        theme::SURFACE_3
                    };
                    painter.rect(
                        rect,
                        CornerRadius::same(14),
                        bg,
                        Stroke::new(1.0, stroke_col),
                        StrokeKind::Inside,
                    );

                    let title_col = if enabled { theme::TEXT } else { theme::DISABLED };
                    let sub_col = if enabled { theme::MUTED } else { theme::DISABLED };
                    let ctx_col = if enabled { theme::FAINT } else { theme::DISABLED };

                    painter.text(
                        rect.left_top() + vec2(14.0, 12.0),
                        Align2::LEFT_TOP,
                        &m.name,
                        FontId::proportional(15.5),
                        title_col,
                    );

                    let active = m
                        .active_params_b
                        .map(|a| format!(" (ativos {:.1}B)", a))
                        .unwrap_or_default();
                    let sub = format!(
                        "{} • {:.1}B{} • {} • {:.2} GB",
                        m.vendor, m.params_b, active, m.quant, m.size_gb
                    );
                    painter.text(
                        rect.left_top() + vec2(14.0, 35.0),
                        Align2::LEFT_TOP,
                        sub,
                        FontId::proportional(11.5),
                        sub_col,
                    );

                    let ctx = format!(
                        "ctx nativo {} • KV {} MB/1k • q8: {:.1} GB • q4: {:.1} GB",
                        format_ctx(m.context_native),
                        m.kv_mb_per_1k,
                        need_q8,
                        need_q4
                    );
                    painter.text(
                        rect.left_top() + vec2(14.0, 55.0),
                        Align2::LEFT_TOP,
                        ctx,
                        FontId::proportional(11.0),
                        ctx_col,
                    );

                    let badge_color = match status {
                        ModelStatus::Runs => theme::OK,
                        ModelStatus::Tight => theme::WARN,
                        ModelStatus::NotNow => theme::MUTED,
                        ModelStatus::PcOnly => theme::DISABLED,
                    };
                    let badge_txt = status.label();
                    let galley = painter.layout_no_wrap(
                        badge_txt.to_owned(),
                        FontId::proportional(10.5),
                        badge_color,
                    );
                    let bsize = vec2(galley.size().x + 16.0, 22.0);
                    let brect =
                        Rect::from_min_size(rect.right_top() + vec2(-bsize.x - 12.0, 12.0), bsize);
                    painter.rect(
                        brect,
                        CornerRadius::same(8),
                        theme::BG,
                        Stroke::new(1.0, badge_color),
                        StrokeKind::Inside,
                    );
                    let bpos = brect.center() - galley.size() / 2.0;
                    painter.galley(bpos, galley, badge_color);

                    if resp.clicked() {
                        if enabled {
                            self.selected_model = i;
                            self.notice = Some(format!(
                                "Modelo selecionado: {}. Download e execução local entram na Fase 1.",
                                m.name
                            ));
                        } else if status == ModelStatus::PcOnly {
                            self.notice = Some(format!(
                                "{} exige PC/servidor — fica listado e desabilitado no celular.",
                                m.name
                            ));
                        } else {
                            self.notice = Some(format!(
                                "{} não cabe neste aparelho com o contexto nativo de {}.",
                                m.name,
                                format_ctx(m.context_native)
                            ));
                        }
                    }

                    ui.add_space(2.0);
                }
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
        (theme::CRIMSON_DIM, theme::CRIMSON)
    } else if resp.hovered() {
        (theme::SURFACE_3, theme::CRIMSON_SOFT)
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
        (theme::CRIMSON_DIM, theme::CRIMSON)
    } else if resp.hovered() {
        (theme::SURFACE_2, theme::CRIMSON_SOFT)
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
        (theme::SURFACE_3, theme::CRIMSON_SOFT)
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
            if active { theme::CRIMSON_DIM } else { theme::SURFACE_2 },
        );
    }
    let ic = Rect::from_center_size(rect.left_center() + vec2(22.0, 0.0), Vec2::splat(17.0));
    icons::draw_icon(
        painter,
        ic,
        icon,
        if active { theme::CRIMSON } else { theme::MUTED },
    );
    painter.text(
        rect.left_center() + vec2(46.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(15.0),
        if active { theme::TEXT } else { theme::TEXT },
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
        .inner_margin(Margin::symmetric(6, 4))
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

fn format_ctx(ctx: u32) -> String {
    if ctx >= 1024 {
        let k = ctx as f32 / 1024.0;
        if (k - k.round()).abs() < 0.05 {
            format!("{:.0}k", k)
        } else {
            format!("{:.0}k", k)
        }
    } else {
        format!("{ctx}")
    }
}
