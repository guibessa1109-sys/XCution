//! Ícones e logo desenhados via painter (sem assets, sem fontes de ícone).

use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use crate::theme;

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Menu,
    Search,
    Close,
    Plus,
    Send,
    Gear,
    ChevronRight,
    Back,
    Library,
    Plugin,
    Image,
    Palette,
    Chip,
    Skill,
    Work,
    Filter,
    Download,
    Trash,
    Info,
    Shield,
    Check,
    Stop,
    Refresh,
    Edit,
    Folder,
    Play,
    Copy,
}

pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, primary: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let painter = ui.painter();
    if primary {
        let bg = if resp.hovered() {
            theme::accent_light()
        } else {
            theme::accent()
        };
        painter.circle_filled(rect.center(), size * 0.5, bg);
    } else if resp.hovered() {
        painter.circle_filled(rect.center(), size * 0.5, theme::SURFACE_3);
    }
    let color = if primary {
        Color32::WHITE
    } else if resp.hovered() {
        theme::TEXT
    } else {
        theme::MUTED
    };
    draw_icon(painter, rect.shrink(size * 0.22), icon, color);
    resp
}

pub fn draw_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width();
    let st = Stroke::new((s * 0.085).max(1.3), color);
    let pt = |x: f32, y: f32| -> Pos2 { c + egui::vec2(x * s, y * s) };

    match icon {
        Icon::Menu => {
            for y in [-0.2_f32, 0.0, 0.2] {
                painter.line_segment([pt(-0.32, y), pt(0.32, y)], st);
            }
        }
        Icon::Search => {
            painter.circle_stroke(pt(-0.06, -0.06), s * 0.24, st);
            painter.line_segment([pt(0.13, 0.13), pt(0.34, 0.34)], st);
        }
        Icon::Close => {
            painter.line_segment([pt(-0.25, -0.25), pt(0.25, 0.25)], st);
            painter.line_segment([pt(-0.25, 0.25), pt(0.25, -0.25)], st);
        }
        Icon::Plus => {
            painter.line_segment([pt(-0.28, 0.0), pt(0.28, 0.0)], st);
            painter.line_segment([pt(0.0, -0.28), pt(0.0, 0.28)], st);
        }
        Icon::Send => {
            painter.line_segment([pt(0.0, 0.32), pt(0.0, -0.28)], st);
            painter.line_segment([pt(-0.22, -0.05), pt(0.0, -0.28)], st);
            painter.line_segment([pt(0.22, -0.05), pt(0.0, -0.28)], st);
        }
        Icon::Gear => {
            painter.circle_stroke(c, s * 0.19, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = egui::vec2(a.cos(), a.sin());
                painter.line_segment([c + d * s * 0.27, c + d * s * 0.37], st);
            }
        }
        Icon::ChevronRight => {
            painter.line_segment([pt(-0.08, -0.24), pt(0.16, 0.0)], st);
            painter.line_segment([pt(0.16, 0.0), pt(-0.08, 0.24)], st);
        }
        Icon::Back => {
            painter.line_segment([pt(0.3, 0.0), pt(-0.28, 0.0)], st);
            painter.line_segment([pt(-0.02, -0.26), pt(-0.28, 0.0)], st);
            painter.line_segment([pt(-0.02, 0.26), pt(-0.28, 0.0)], st);
        }
        Icon::Library => {
            let q = s * 0.17;
            for (x, y) in [(-0.29, -0.29), (0.02, -0.29), (-0.29, 0.02), (0.02, 0.02)] {
                let r = Rect::from_min_size(pt(x, y), Vec2::splat(q));
                painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            }
        }
        Icon::Plugin => {
            let r = Rect::from_center_size(pt(-0.08, -0.02), Vec2::splat(s * 0.4));
            painter.rect_stroke(r, CornerRadius::same(4), st, StrokeKind::Inside);
            painter.line_segment([pt(0.24, 0.08), pt(0.24, 0.34)], st);
            painter.line_segment([pt(0.11, 0.21), pt(0.37, 0.21)], st);
        }
        Icon::Image => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.66, s * 0.52));
            painter.rect_stroke(r, CornerRadius::same(4), st, StrokeKind::Inside);
            painter.circle_filled(pt(-0.14, -0.11), s * 0.055, color);
            painter.line_segment([pt(-0.3, 0.2), pt(-0.08, 0.0)], st);
            painter.line_segment([pt(-0.08, 0.0), pt(0.06, 0.12)], st);
            painter.line_segment([pt(0.06, 0.12), pt(0.18, 0.02)], st);
            painter.line_segment([pt(0.18, 0.02), pt(0.32, 0.18)], st);
        }
        Icon::Palette => {
            painter.circle_stroke(c, s * 0.32, st);
            painter.circle_filled(pt(-0.14, -0.06), s * 0.05, color);
            painter.circle_filled(pt(0.0, -0.16), s * 0.05, color);
            painter.circle_filled(pt(0.14, -0.06), s * 0.05, color);
            painter.circle_filled(pt(-0.04, 0.12), s * 0.05, color);
        }
        Icon::Chip => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 0.46));
            painter.rect_stroke(r, CornerRadius::same(4), st, StrokeKind::Inside);
            let inner = Rect::from_center_size(c, Vec2::splat(s * 0.2));
            painter.rect_stroke(inner, CornerRadius::same(2), st, StrokeKind::Inside);
            for d in [-0.14_f32, 0.14] {
                painter.line_segment([pt(d, -0.38), pt(d, -0.23)], st);
                painter.line_segment([pt(d, 0.23), pt(d, 0.38)], st);
                painter.line_segment([pt(-0.38, d), pt(-0.23, d)], st);
                painter.line_segment([pt(0.23, d), pt(0.38, d)], st);
            }
        }
        Icon::Skill => {
            let d = 0.36;
            let pts = vec![pt(0.0, -d), pt(d, 0.0), pt(0.0, d), pt(-d, 0.0)];
            painter.add(Shape::closed_line(pts, st));
            painter.circle_filled(c, s * 0.07, color);
        }
        Icon::Work => {
            let r = Rect::from_center_size(pt(0.0, 0.06), Vec2::new(s * 0.62, s * 0.44));
            painter.rect_stroke(r, CornerRadius::same(4), st, StrokeKind::Inside);
            painter.line_segment([pt(-0.14, -0.16), pt(-0.14, -0.3)], st);
            painter.line_segment([pt(-0.14, -0.3), pt(0.14, -0.3)], st);
            painter.line_segment([pt(0.14, -0.3), pt(0.14, -0.16)], st);
            painter.line_segment([pt(-0.3, 0.02), pt(0.3, 0.02)], st);
        }
        Icon::Filter => {
            painter.line_segment([pt(-0.3, -0.18), pt(0.3, -0.18)], st);
            painter.line_segment([pt(-0.2, 0.0), pt(0.2, 0.0)], st);
            painter.line_segment([pt(-0.09, 0.18), pt(0.09, 0.18)], st);
        }
        Icon::Download => {
            painter.line_segment([pt(0.0, -0.3), pt(0.0, 0.12)], st);
            painter.line_segment([pt(-0.2, -0.06), pt(0.0, 0.14)], st);
            painter.line_segment([pt(0.2, -0.06), pt(0.0, 0.14)], st);
            painter.line_segment([pt(-0.28, 0.3), pt(0.28, 0.3)], st);
        }
        Icon::Trash => {
            painter.line_segment([pt(-0.28, -0.22), pt(0.28, -0.22)], st);
            painter.line_segment([pt(-0.1, -0.22), pt(-0.1, -0.32)], st);
            painter.line_segment([pt(-0.1, -0.32), pt(0.1, -0.32)], st);
            painter.line_segment([pt(0.1, -0.32), pt(0.1, -0.22)], st);
            painter.line_segment([pt(-0.2, -0.22), pt(-0.16, 0.3)], st);
            painter.line_segment([pt(0.2, -0.22), pt(0.16, 0.3)], st);
            painter.line_segment([pt(-0.16, 0.3), pt(0.16, 0.3)], st);
        }
        Icon::Info => {
            painter.circle_stroke(c, s * 0.32, st);
            painter.line_segment([pt(0.0, -0.02), pt(0.0, 0.18)], st);
            painter.circle_filled(pt(0.0, -0.14), s * 0.045, color);
        }
        Icon::Shield => {
            let pts = vec![
                pt(0.0, -0.34),
                pt(0.27, -0.22),
                pt(0.24, 0.08),
                pt(0.0, 0.34),
                pt(-0.24, 0.08),
                pt(-0.27, -0.22),
            ];
            painter.add(Shape::closed_line(pts, st));
        }
        Icon::Check => {
            painter.line_segment([pt(-0.26, 0.02), pt(-0.06, 0.22)], st);
            painter.line_segment([pt(-0.06, 0.22), pt(0.28, -0.22)], st);
        }
        Icon::Stop => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 0.46));
            painter.rect_filled(r, CornerRadius::same(3), color);
        }
        Icon::Refresh => {
            painter.circle_stroke(c, s * 0.28, st);
            painter.line_segment([pt(0.18, -0.2), pt(0.3, -0.06)], st);
            painter.line_segment([pt(0.18, -0.2), pt(0.02, -0.16)], st);
        }
        Icon::Edit => {
            painter.line_segment([pt(-0.24, 0.24), pt(0.18, -0.18)], st);
            painter.line_segment([pt(0.18, -0.18), pt(0.28, -0.28)], st);
            painter.line_segment([pt(-0.24, 0.24), pt(-0.12, 0.26)], st);
        }
        Icon::Folder => {
            let pts = vec![
                pt(-0.32, -0.2),
                pt(-0.06, -0.2),
                pt(0.0, -0.1),
                pt(0.32, -0.1),
                pt(0.32, 0.24),
                pt(-0.32, 0.24),
            ];
            painter.add(Shape::closed_line(pts, st));
        }
        Icon::Play => {
            let pts = vec![pt(-0.2, -0.28), pt(0.28, 0.0), pt(-0.2, 0.28)];
            painter.add(Shape::closed_line(pts, st));
        }
        Icon::Copy => {
            let a = Rect::from_center_size(pt(-0.08, -0.08), Vec2::splat(s * 0.38));
            let b = Rect::from_center_size(pt(0.08, 0.08), Vec2::splat(s * 0.38));
            painter.rect_stroke(a, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.rect_stroke(b, CornerRadius::same(2), st, StrokeKind::Inside);
        }
    }
}

pub fn logo(ui: &mut Ui, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_logo(ui.painter(), rect);
    resp
}

pub fn paint_logo(painter: &egui::Painter, rect: Rect) {
    let c = rect.center();
    let r = rect.width() * 0.5;

    painter.circle_filled(c, r * 0.95, theme::accent_rgba(14));

    let w = (r * 0.2).max(2.0);
    painter.line_segment(
        [
            c + egui::vec2(-r * 0.6, -r * 0.6),
            c + egui::vec2(r * 0.6, r * 0.6),
        ],
        Stroke::new(w, theme::accent()),
    );
    painter.line_segment(
        [
            c + egui::vec2(r * 0.6, -r * 0.6),
            c + egui::vec2(-r * 0.6, r * 0.6),
        ],
        Stroke::new(w, theme::accent_light()),
    );

    let d = r * 0.86;
    let pts = vec![
        c + egui::vec2(0.0, -d),
        c + egui::vec2(d, 0.0),
        c + egui::vec2(0.0, d),
        c + egui::vec2(-d, 0.0),
    ];
    painter.add(Shape::closed_line(
        pts,
        Stroke::new((r * 0.055).max(1.0), theme::accent_rgba(140)),
    ));

    painter.circle_filled(c, r * 0.1, theme::BG);
    painter.circle_stroke(
        c,
        r * 0.1,
        Stroke::new((r * 0.05).max(1.0), theme::accent()),
    );
}
