//! Tema XCution: dark + neon (crimson por padrão), com acento trocável em runtime.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};
use std::sync::atomic::{AtomicU32, Ordering};

// Dark theme colors
pub const BG_DARK: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0C);
pub const SURFACE_DARK: Color32 = Color32::from_rgb(0x14, 0x14, 0x18);
pub const SURFACE_2_DARK: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x22);
pub const SURFACE_3_DARK: Color32 = Color32::from_rgb(0x26, 0x26, 0x31);

pub const TEXT_DARK: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF5);
pub const MUTED_DARK: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA8);
pub const FAINT_DARK: Color32 = Color32::from_rgb(0x5E, 0x5E, 0x6C);

// Light theme colors
pub const BG_LIGHT: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFC);
pub const SURFACE_LIGHT: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const SURFACE_2_LIGHT: Color32 = Color32::from_rgb(0xF1, 0xF3, 0xF5);
pub const SURFACE_3_LIGHT: Color32 = Color32::from_rgb(0xE4, 0xE6, 0xEB);

pub const TEXT_LIGHT: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x2E);
pub const MUTED_LIGHT: Color32 = Color32::from_rgb(0x6E, 0x6E, 0x7E);
pub const FAINT_LIGHT: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA8);

// Active colors (will be set based on theme_mode)
pub const BG: Color32 = BG_DARK;
pub const SURFACE: Color32 = SURFACE_DARK;
pub const SURFACE_2: Color32 = SURFACE_2_DARK;
pub const SURFACE_3: Color32 = SURFACE_3_DARK;

pub const TEXT: Color32 = TEXT_DARK;
pub const MUTED: Color32 = MUTED_DARK;
pub const FAINT: Color32 = FAINT_DARK;

pub const OK: Color32 = Color32::from_rgb(0x3D, 0xD6, 0x8C);
pub const WARN: Color32 = Color32::from_rgb(0xF5, 0xB8, 0x3D);
pub const DISABLED: Color32 = Color32::from_rgb(0x4A, 0x4A, 0x56);

pub const ACCENTS: &[(&str, &str, u32, u32, u32, u32)] = &[
    // Red family
    ("crimson", "Crimson", 0xFF2E4D, 0xFF6B81, 0xB31F3A, 0x4A0E1C),
    ("rose", "Rosa", 0xF43F5E, 0xFB7185, 0xBE123C, 0x4C0519),
    ("red", "Vermelho", 0xEF4444, 0xF87171, 0xB91C1C, 0x450A0A),
    ("orange", "Laranja", 0xF97316, 0xFB923C, 0xC2410C, 0x431407),
    
    // Purple family
    ("magenta", "Magenta neon", 0xFF2ED4, 0xFF6BE3, 0xB31F94, 0x4A0E3C),
    ("fuchsia", "Fúcsia", 0xD946EF, 0xF0ABFC, 0xA21CAF, 0x3B0764),
    ("violet", "Violeta", 0xA855F7, 0xC084FC, 0x6D28D9, 0x2E1065),
    ("purple", "Roxo", 0x9333EA, 0xA855F7, 0x7C3AED, 0x2E1065),
    ("indigo", "Índigo", 0x6366F1, 0x818CF8, 0x4F46E5, 0x1E1B4B),
    
    // Blue family
    ("cyan", "Ciano", 0x22D3EE, 0x67E8F9, 0x0E7490, 0x083344),
    ("sky", "Azul céu", 0x38BDF8, 0x7DD3FC, 0x0284C7, 0x073344),
    ("blue", "Azul", 0x3B82F6, 0x60A5FA, 0x2563EB, 0x1E3A8A),
    ("navy", "Azul marinho", 0x1E3A8A, 0x3B82F6, 0x1E40AF, 0x0F172A),
    
    // Green family
    ("amber", "Âmbar", 0xFF9F1C, 0xFFC15E, 0xB36B00, 0x4A2A00),
    ("yellow", "Amarelo", 0xEAB308, 0xFDE047, 0xCA8A04, 0x422006),
    ("green", "Verde neon", 0x2EE66B, 0x6BF08F, 0x1F9E4A, 0x0C3D1E),
    ("emerald", "Esmeralda", 0x10B981, 0x34D399, 0x059669, 0x064E3B),
    ("teal", "Turquesa", 0x14B8A6, 0x2DD4BF, 0x0D9488, 0x0F4E4A),
    
    // Neutral/Monochrome
    ("slate", "Cinza ardósia", 0x64748B, 0x94A3B8, 0x475569, 0x1E293B),
    ("zinc", "Cinza zinco", 0x71717A, 0xA1A1AA, 0x52525B, 0x18181B),
    ("neutral", "Neutro", 0x737373, 0xA3A3A3, 0x525252, 0x1A1A1A),
];

static A: AtomicU32 = AtomicU32::new(0xFF2E4D);
static A_LIGHT: AtomicU32 = AtomicU32::new(0xFF6B81);
static A_SOFT: AtomicU32 = AtomicU32::new(0xB31F3A);
static A_DIM: AtomicU32 = AtomicU32::new(0x4A0E1C);

fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Temas de fundo disponíveis
pub enum ThemeMode {
    Dark,
    Light,
    Auto,
}

impl Default for ThemeMode {
    fn default() -> Self { ThemeMode::Dark }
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

/// Get background color based on theme mode
pub fn bg_color(theme_mode: crate::settings::ThemeMode) -> Color32 {
    match theme_mode {
        crate::settings::ThemeMode::Light => BG_LIGHT,
        crate::settings::ThemeMode::Auto => {
            // Could detect system theme here, default to dark
            BG_DARK
        }
        _ => BG_DARK,
    }
}

pub fn surface_color(theme_mode: crate::settings::ThemeMode) -> Color32 {
    match theme_mode {
        crate::settings::ThemeMode::Light => SURFACE_LIGHT,
        _ => SURFACE_DARK,
    }
}

pub fn surface_2_color(theme_mode: crate::settings::ThemeMode) -> Color32 {
    match theme_mode {
        crate::settings::ThemeMode::Light => SURFACE_2_LIGHT,
        _ => SURFACE_2_DARK,
    }
}

pub fn surface_3_color(theme_mode: crate::settings::ThemeMode) -> Color32 {
    match theme_mode {
        crate::settings::ThemeMode::Light => SURFACE_3_LIGHT,
        _ => SURFACE_3_DARK,
    }
}

pub fn text_color(theme_mode: crate::settings::ThemeMode) -> Color32 {
    match theme_mode {
        crate::settings::ThemeMode::Light => TEXT_LIGHT,
        _ => TEXT_DARK,
    }
}

pub fn muted_color(theme_mode: crate::settings::ThemeMode) -> Color32 {
    match theme_mode {
        crate::settings::ThemeMode::Light => MUTED_LIGHT,
        _ => MUTED_DARK,
    }
}

pub fn faint_color(theme_mode: crate::settings::ThemeMode) -> Color32 {
    match theme_mode {
        crate::settings::ThemeMode::Light => FAINT_LIGHT,
        _ => FAINT_DARK,
    }
}

pub fn accent_rgba(alpha: u8) -> Color32 {
    let v = A.load(Ordering::Relaxed);
    Color32::from_rgba_unmultiplied((v >> 16) as u8, (v >> 8) as u8, v as u8, alpha)
}

/// Aplica o estilo visual. `font_scale` (0.85–1.25), `compact` e `theme_mode` mudam densidade e cores.
pub fn apply(ctx: &egui::Context, font_scale: f32, compact: bool, theme_mode: crate::settings::ThemeMode) {
    let s = font_scale.clamp(0.85, 1.3);
    let mut visuals = egui::Visuals::dark();
    
    // Set colors based on theme mode
    let bg = bg_color(theme_mode);
    let surface = surface_color(theme_mode);
    let surface_2 = surface_2_color(theme_mode);
    let surface_3 = surface_3_color(theme_mode);
    let text = text_color(theme_mode);
    let muted = muted_color(theme_mode);
    let faint = faint_color(theme_mode);
    
    visuals.panel_fill = bg;
    visuals.window_fill = surface;
    visuals.extreme_bg_color = surface;
    visuals.faint_bg_color = surface_2;
    visuals.code.bg_color = surface_2;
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
    let surface = surface_color(theme_mode);
    let surface_2 = surface_2_color(theme_mode);
    let surface_3 = surface_3_color(theme_mode);
    let text = text_color(theme_mode);
    let muted = muted_color(theme_mode);
    
    w.noninteractive.bg_fill = surface;
    w.noninteractive.weak_bg_fill = surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, surface_3);
    w.noninteractive.fg_stroke = Stroke::new(1.0, text);
    w.noninteractive.corner_radius = CornerRadius::same(10);

    w.inactive.bg_fill = surface_2;
    w.inactive.weak_bg_fill = surface_2;
    w.inactive.bg_stroke = Stroke::new(1.0, surface_3);
    w.inactive.fg_stroke = Stroke::new(1.0, text);
    w.inactive.corner_radius = CornerRadius::same(12);

    w.hovered.bg_fill = surface_3;
    w.hovered.weak_bg_fill = surface_3;
    w.hovered.bg_stroke = Stroke::new(1.0, accent_soft());
    w.hovered.fg_stroke = Stroke::new(1.0, text);
    w.hovered.corner_radius = CornerRadius::same(12);

    w.active.bg_fill = accent_dim();
    w.active.weak_bg_fill = accent_dim();
    w.active.bg_stroke = Stroke::new(1.0, accent());
    w.active.fg_stroke = Stroke::new(1.0, text);
    w.active.corner_radius = CornerRadius::same(12);

    // Force dark/light theme based on mode
    match theme_mode {
        crate::settings::ThemeMode::Light => ctx.set_theme(egui::Theme::Light),
        _ => ctx.set_theme(egui::Theme::Dark),
    }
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
