//! Tema XCution: dark + neon crimson.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

pub const BG: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0C);
pub const SURFACE: Color32 = Color32::from_rgb(0x14, 0x14, 0x18);
pub const SURFACE_2: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x22);
pub const SURFACE_3: Color32 = Color32::from_rgb(0x26, 0x26, 0x31);

pub const CRIMSON: Color32 = Color32::from_rgb(0xFF, 0x2E, 0x4D);
pub const CRIMSON_LIGHT: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x81);
pub const CRIMSON_SOFT: Color32 = Color32::from_rgb(0xB3, 0x1F, 0x3A);
pub const CRIMSON_DIM: Color32 = Color32::from_rgb(0x4A, 0x0E, 0x1C);

pub const TEXT: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF5);
pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA8);
pub const FAINT: Color32 = Color32::from_rgb(0x5E, 0x5E, 0x6C);

pub const OK: Color32 = Color32::from_rgb(0x3D, 0xD6, 0x8C);
pub const WARN: Color32 = Color32::from_rgb(0xF5, 0xB8, 0x3D);
pub const DISABLED: Color32 = Color32::from_rgb(0x4A, 0x4A, 0x56);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = SURFACE;
    visuals.faint_bg_color = SURFACE_2;
    visuals.code_bg_color = SURFACE_2;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = CRIMSON_DIM;
    visuals.selection.stroke = Stroke::new(1.0, CRIMSON);
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.window_stroke = Stroke::new(1.0, SURFACE_3);
    visuals.menu_corner_radius = CornerRadius::same(12);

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
    w.hovered.bg_stroke = Stroke::new(1.0, CRIMSON_SOFT);
    w.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    w.hovered.corner_radius = CornerRadius::same(12);

    w.active.bg_fill = CRIMSON_DIM;
    w.active.weak_bg_fill = CRIMSON_DIM;
    w.active.bg_stroke = Stroke::new(1.0, CRIMSON);
    w.active.fg_stroke = Stroke::new(1.0, TEXT);
    w.active.corner_radius = CornerRadius::same(12);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 8.0);
    style.spacing.window_margin = egui::Margin::same(12);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::new(15.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(26.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
    ctx.set_style(style);
}
