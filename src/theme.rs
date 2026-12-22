//! Tema XCution: dark + neon (crimson por padrão), com acento trocável em runtime.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};
use std::sync::atomic::{AtomicU32, Ordering};

pub const BG: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0C);
pub const SURFACE: Color32 = Color32::from_rgb(0x14, 0x14, 0x18);
pub const SURFACE_2: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x22);
pub const SURFACE_3: Color32 = Color32::from_rgb(0x26, 0x26, 0x31);

pub const TEXT: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF5);
pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA8);
pub const FAINT: Color32 = Color32::from_rgb(0x5E, 0x5E, 0x6C);

pub const OK: Color32 = Color32::from_rgb(0x3D, 0xD6, 0x8C);
pub const WARN: Color32 = Color32::from_rgb(0xF5, 0xB8, 0x3D);
pub const DISABLED: Color32 = Color32::from_rgb(0x4A, 0x4A, 0x56);

pub const ACCENTS: &[(&str, &str, u32, u32, u32, u32)] = &[
    ("crimson", "Crimson", 0xFF2E4D, 0xFF6B81, 0xB31F3A, 0x4A0E1C),
    ("magenta", "Magenta neon", 0xFF2ED4, 0xFF6BE3, 0xB31F94, 0x4A0E3C),
    ("violet", "Violeta", 0xA855F7, 0xC084FC, 0x6D28D9, 0x2E1065),
    ("cyan", "Ciano", 0x22D3EE, 0x67E8F9, 0x0E7490, 0x083344),
    ("amber", "Âmbar", 0xFF9F1C, 0xFFC15E, 0xB36B00, 0x4A2A00),
    ("green", "Verde neon", 0x2EE66B, 0x6BF08F, 0x1F9E4A, 0x0C3D1E),
];

static A: AtomicU32 = AtomicU32::new(0xFF2E4D);
static A_LIGHT: AtomicU32 = AtomicU32::new(0xFF6B81);
static A_SOFT: AtomicU32 = AtomicU32::new(0xB31F3A);
static A_DIM: AtomicU32 = AtomicU32::new(0x4A0E1C);

fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Aplica um preset de acento. Retorna o nome legível do preset aplicado.
pub fn set_accent(preset: &str) -> &'static str {
    let found = ACCENTS
        .iter()
        .find(|(id, ..)| *id == preset)
        .unwrap_or(&ACCENTS[0]);
    A.store(found.2, Ordering::Relaxed);
    A_LIGHT.store(found.3, Ordering::Relaxed);
    A_SOFT.store(found.4, Ordering::Relaxed);
    A_DIM.store(found.5, Ordering::Relaxed);
    found.1
}

pub fn accent_name(preset: &str) -> &'static str {
    ACCENTS
        .iter()
        .find(|(id, ..)| *id == preset)
        .map(|(_, name, ..)| *name)
        .unwrap_or("Crimson")
}

pub fn next_accent(preset: &str) -> &'static str {
    let idx = ACCENTS.iter().position(|(id, ..)| *id == preset).unwrap_or(0);
    ACCENTS[(idx + 1) % ACCENTS.len()].0
}

pub fn accent() -> Color32 {
    rgb(A.load(Ordering::Relaxed))
}
pub fn accent_light() -> Color32 {
    rgb(A_LIGHT.load(Ordering::Relaxed))
}
pub fn accent_soft() -> Color32 {
    rgb(A_SOFT.load(Ordering::Relaxed))
}
pub fn accent_dim() -> Color32 {
    rgb(A_DIM.load(Ordering::Relaxed))
}

pub fn accent_rgba(alpha: u8) -> Color32 {
    let v = A.load(Ordering::Relaxed);
    Color32::from_rgba_unmultiplied((v >> 16) as u8, (v >> 8) as u8, v as u8, alpha)
}

/// Aplica o estilo visual. `font_scale` (0.85–1.25) e `compact` mudam densidade.
pub fn apply(ctx: &egui::Context, font_scale: f32, compact: bool) {
    let s = font_scale.clamp(0.85, 1.3);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = SURFACE;
    visuals.faint_bg_color = SURFACE_2;
    visuals.code.bg_color = SURFACE_2;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = accent_dim();
    visuals.selection.stroke = Stroke::new(1.0, accent());
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.window_stroke = Stroke::new(1.0, SURFACE_3);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.hyperlink_color = accent_light();

    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = SURFACE;
    w.noninteractive.weak_bg_fill = SURFACE;
    w.noninteractive.bg_stroke = Stroke::new(1.0, SURFACE_3);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.noninteractive.corner_radius = CornerRadius::same(10);

    w.inactive.bg_fill = SURFACE_2;
    w.inactive.weak_bg_fill = SURFACE_2;
    w.inactive.bg_stroke = Stroke::new(1.0, SURFACE_3);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.corner_radius = CornerRadius::same(12);

    w.hovered.bg_fill = SURFACE_3;
    w.hovered.weak_bg_fill = SURFACE_3;
    w.hovered.bg_stroke = Stroke::new(1.0, accent_soft());
    w.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    w.hovered.corner_radius = CornerRadius::same(12);

    w.active.bg_fill = accent_dim();
    w.active.weak_bg_fill = accent_dim();
    w.active.bg_stroke = Stroke::new(1.0, accent());
    w.active.fg_stroke = Stroke::new(1.0, TEXT);
    w.active.corner_radius = CornerRadius::same(12);

    ctx.set_theme(egui::Theme::Dark);
    let gap = if compact { 5.0 } else { 8.0 };
    ctx.all_styles_mut(|style| {
        style.visuals = visuals.clone();
        style.spacing.item_spacing = egui::vec2(8.0, gap);
        style.spacing.button_padding = if compact {
            egui::vec2(10.0, 5.0)
        } else {
            egui::vec2(12.0, 8.0)
        };
        style.spacing.window_margin = egui::Margin::same(if compact { 8 } else { 12 });
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(15.0 * s, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::new(15.0 * s, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::new(24.0 * s, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::new(12.0 * s, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::new(13.0 * s, FontFamily::Monospace));
    });
}
