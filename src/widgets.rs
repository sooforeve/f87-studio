//! Custom-painted widgets and the interactive virtual keyboard.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Layout, Margin, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

use crate::data::{KEYS, LAYOUT_H, LAYOUT_W};
use crate::model::key_label;
use crate::theme;

pub const LEDS: usize = 126;

// ───────────────────────────── containers ────────────────────────────────

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme::card())
        .stroke(Stroke::new(1.0, theme::border()))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(18))
        .show(ui, add)
        .inner
}

pub fn inner_card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme::card2())
        .stroke(Stroke::new(1.0, theme::border()))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, add)
        .inner
}

pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).font(theme::body(11.5)).color(fg))
        })
        .inner
}

pub fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
}

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(title).font(theme::bold(27.0)).color(theme::text()));
            ui.add_space(1.0);
            ui.label(egui::RichText::new(subtitle).font(theme::body(13.0)).color(theme::dim()));
        });
    });
    ui.add_space(6.0);
}

pub fn hline(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::border());
}

// ───────────────────────────── buttons ───────────────────────────────────

pub fn gradient_button(ui: &mut Ui, label: &str, enabled: bool, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());
    let hovered = resp.hovered() && enabled;
    let painter = ui.painter();
    if !enabled {
        painter.rect_filled(rect, CornerRadius::same(10), theme::card3());
        painter.text(rect.center(), Align2::CENTER_CENTER, label, theme::semibold(13.5), theme::faint());
        return resp;
    }
    let t = if hovered { 0.65 } else { 0.35 };
    let fill = theme::lerp_color(theme::accent(), theme::accent2(), t);
    if hovered {
        painter.rect_filled(rect.expand(2.0), CornerRadius::same(12), fill.gamma_multiply(0.22));
    }
    painter.rect_filled(rect, CornerRadius::same(10), fill);
    let top = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + rect.height() * 0.5));
    painter.rect_filled(top, CornerRadius::same(10), Color32::from_white_alpha(14));
    painter.text(rect.center(), Align2::CENTER_CENTER, label, theme::semibold(13.5), Color32::WHITE);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn ghost_button(ui: &mut Ui, label: &str, enabled: bool, selected: bool, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
    let hovered = resp.hovered() && enabled;
    let painter = ui.painter();
    let (fill, stroke, fg) = if !enabled {
        (theme::card2(), theme::border(), theme::faint())
    } else if selected {
        (theme::accent_soft(), theme::accent(), theme::text())
    } else if hovered {
        (theme::card3(), theme::border_hi(), theme::text())
    } else {
        (theme::card2(), theme::border(), theme::dim())
    };
    painter.rect(rect, CornerRadius::same(9), fill, Stroke::new(1.0, stroke), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, theme::body(12.5), fg);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn link_button(ui: &mut Ui, label: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::body(12.5), theme::accent2());
    let (rect, resp) = ui.allocate_exact_size(galley.size() + Vec2::new(4.0, 4.0), Sense::click());
    ui.painter().galley(rect.min + Vec2::new(2.0, 2.0), galley, theme::accent2());
    resp
}

// ───────────────────────────── controls ──────────────────────────────────

pub fn toggle(ui: &mut Ui, value: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(44.0, 24.0), Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *value, 0.14);
    let painter = ui.painter();
    let track = if *value { theme::accent() } else { theme::card3() };
    painter.rect_filled(rect, CornerRadius::same(12), track);
    let knob_x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    painter.circle_filled(Pos2::new(knob_x, rect.center().y), 8.5, Color32::WHITE);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn segmented(ui: &mut Ui, value: &mut u8, labels: &[&str], cell_w: f32) -> bool {
    // Widgets inside one Ui share ui.id(); without a per-widget salt two
    // segmented controls with the same labels (brightness + speed) collide and
    // only one of them receives clicks.
    let base_id = ui.next_auto_id();
    let total_w = cell_w * labels.len() as f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 34.0), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, CornerRadius::same(9), theme::card2());
    let mut changed = false;
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * cell_w, rect.top()),
            Vec2::new(cell_w, rect.height()),
        );
        let resp = ui.interact(r, base_id.with(("seg", i, label)), Sense::click());
        let selected = *value == i as u8;
        if selected {
            painter.rect(
                r.shrink(2.0),
                CornerRadius::same(7),
                theme::accent_soft(),
                Stroke::new(1.0, theme::accent()),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            painter.rect_filled(r.shrink(2.0), CornerRadius::same(7), theme::card3());
        }
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            *label,
            theme::body(12.0),
            if selected { theme::text() } else { theme::dim() },
        );
        if resp.clicked() && !selected {
            *value = i as u8;
            changed = true;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }
    let _ = Shape::Noop;
    changed
}

/// Horizontal value slider (f32 in `min..=max`).
pub fn slider(ui: &mut Ui, value: &mut f32, min: f32, max: f32, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click_and_drag());
    let t = ((*value - min) / (max - min)).clamp(0.0, 1.0);
    let mut changed = false;
    if resp.dragged() || (resp.clicked() && resp.hovered()) {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let nt = ((pos.x - rect.left() - 8.0) / (rect.width() - 16.0)).clamp(0.0, 1.0);
            let nv = min + nt * (max - min);
            if (nv - *value).abs() > 0.0001 {
                *value = nv;
                changed = true;
            }
        }
    }
    let painter = ui.painter();
    let cy = rect.center().y;
    let track = Rect::from_min_max(Pos2::new(rect.left() + 8.0, cy - 2.0), Pos2::new(rect.right() - 8.0, cy + 2.0));
    painter.rect_filled(track, CornerRadius::same(2), theme::card3());
    let fill_to = track.left() + (track.width() * t);
    if fill_to > track.left() {
        painter.rect_filled(
            Rect::from_min_max(track.min, Pos2::new(fill_to, track.max.y)),
            CornerRadius::same(2),
            theme::lerp_color(theme::accent(), theme::accent2(), t),
        );
    }
    let knob = Pos2::new(track.left() + track.width() * t, cy);
    if resp.hovered() || resp.dragged() {
        painter.circle_filled(knob, 8.0, Color32::from_white_alpha(26));
    }
    painter.circle_filled(knob, 6.0, Color32::WHITE);
    painter.circle_stroke(knob, 6.0, Stroke::new(1.5, theme::accent()));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    changed
}

pub fn color_swatch(ui: &mut Ui, rgb: [u8; 3], selected: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let painter = ui.painter();
    let r = CornerRadius::same((size * 0.28) as u8);
    if selected {
        painter.rect_stroke(rect.expand(2.5), r, Stroke::new(2.0, theme::accent2()), StrokeKind::Outside);
    }
    painter.rect_filled(rect, r, theme::rgb(rgb));
    painter.rect_stroke(rect, r, Stroke::new(1.0, Color32::from_white_alpha(40)), StrokeKind::Inside);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&t[0..2], 16).ok()?;
    let g = u8::from_str_radix(&t[2..4], 16).ok()?;
    let b = u8::from_str_radix(&t[4..6], 16).ok()?;
    Some([r, g, b])
}

pub fn hex_string(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Section heading inside a card.
pub fn card_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(egui::RichText::new(title).font(theme::semibold(15.0)).color(theme::text()));
    if !subtitle.is_empty() {
        ui.label(egui::RichText::new(subtitle).font(theme::body(12.0)).color(theme::dim()));
    }
    ui.add_space(4.0);
}

pub fn labeled(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.label(egui::RichText::new(label).font(theme::body(12.0)).color(theme::dim()));
    add(ui);
}

pub fn status_row(ui: &mut Ui, label: &str, value: &str, accent: Option<Color32>) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).font(theme::body(12.5)).color(theme::dim()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                egui::RichText::new(value)
                    .font(theme::semibold(12.5))
                    .color(accent.unwrap_or(theme::text())),
            );
        });
    });
}

// ───────────────────────────── icons ─────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Dashboard,
    Light,
    Palette,
    Keymap,
    Macro,
    Music,
    Settings,
    Profile,
    Info,
    Plug,
    Battery,
    Refresh,
    Record,
    Stop,
    Play,
    Plus,
    Trash,
    Check,
    Close,
    Save,
    Undo,
    Folder,
    Keyboard,
    Mouse,
    Chip,
    Export,
    Import,
    Edit,
}

pub fn draw_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let sw = (s * 0.085).clamp(1.4, 2.2);
    let stroke = Stroke::new(sw, color);
    let r = |w: f32, h: f32| Rect::from_center_size(c, Vec2::new(w * s, h * s));
    match icon {
        Icon::Dashboard => {
            for (dx, dy) in [(-0.24, -0.24), (0.24, -0.24), (-0.24, 0.24), (0.24, 0.24)] {
                let rr = Rect::from_center_size(c + Vec2::new(dx * s, dy * s), Vec2::splat(s * 0.32));
                painter.rect_stroke(rr, CornerRadius::same(3), stroke, StrokeKind::Inside);
            }
        }
        Icon::Light => {
            painter.circle_stroke(c + Vec2::new(0.0, -0.08 * s), s * 0.24, stroke);
            painter.line_segment([c + Vec2::new(-0.14 * s, 0.22 * s), c + Vec2::new(0.14 * s, 0.22 * s)], stroke);
            painter.line_segment([c + Vec2::new(-0.09 * s, 0.32 * s), c + Vec2::new(0.09 * s, 0.32 * s)], stroke);
            for (dx, dy) in [(-0.42, -0.3), (0.42, -0.3), (0.0, -0.5)] {
                painter.line_segment(
                    [c + Vec2::new(dx * 0.8 * s, dy * s), c + Vec2::new(dx * s, dy * s)],
                    Stroke::new(sw * 0.8, color),
                );
            }
        }
        Icon::Palette => {
            painter.circle_stroke(c, s * 0.34, stroke);
            for (dx, dy) in [(-0.13, -0.08), (0.06, -0.15), (0.16, 0.05), (-0.04, 0.16)] {
                painter.circle_filled(c + Vec2::new(dx * s, dy * s), s * 0.06, color);
            }
        }
        Icon::Keymap => {
            painter.rect_stroke(r(0.72, 0.48), CornerRadius::same(4), stroke, StrokeKind::Inside);
            for i in 0..3 {
                painter.circle_filled(c + Vec2::new((-0.18 + i as f32 * 0.18) * s, -0.02 * s), s * 0.04, color);
            }
            painter.line_segment([c + Vec2::new(-0.18 * s, 0.14 * s), c + Vec2::new(0.18 * s, 0.14 * s)], stroke);
        }
        Icon::Macro => {
            painter.circle_stroke(c, s * 0.34, stroke);
            painter.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(-0.1 * s, -0.15 * s),
                    c + Vec2::new(0.17 * s, 0.0),
                    c + Vec2::new(-0.1 * s, 0.15 * s),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Music => {
            let n = c + Vec2::new(0.1 * s, -0.08 * s);
            painter.circle_stroke(c + Vec2::new(-0.1 * s, 0.24 * s), s * 0.13, stroke);
            painter.line_segment([c + Vec2::new(0.02 * s, 0.24 * s), n + Vec2::new(0.0, -0.34 * s)], stroke);
            painter.line_segment([n + Vec2::new(0.0, -0.34 * s), n + Vec2::new(0.22 * s, -0.26 * s)], stroke);
        }
        Icon::Settings => {
            painter.circle_stroke(c, s * 0.16, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let v = Vec2::new(a.cos(), a.sin());
                painter.line_segment([c + v * s * 0.26, c + v * s * 0.38], stroke);
            }
        }
        Icon::Profile => {
            for i in 0..3 {
                let y = (-0.2 + i as f32 * 0.2) * s;
                painter.line_segment([c + Vec2::new(-0.3 * s, y), c + Vec2::new(0.3 * s, y)], stroke);
            }
        }
        Icon::Info => {
            painter.circle_stroke(c, s * 0.34, stroke);
            painter.line_segment([c + Vec2::new(0.0, -0.02 * s), c + Vec2::new(0.0, 0.2 * s)], stroke);
            painter.circle_filled(c + Vec2::new(0.0, -0.17 * s), sw * 0.85, color);
        }
        Icon::Plug => {
            painter.line_segment([c + Vec2::new(-0.14 * s, 0.26 * s), c + Vec2::new(0.04 * s, 0.06 * s)], stroke);
            painter.circle_stroke(c + Vec2::new(0.1 * s, -0.04 * s), s * 0.18, stroke);
            painter.line_segment([c + Vec2::new(0.14 * s, -0.22 * s), c + Vec2::new(0.24 * s, -0.32 * s)], stroke);
            painter.line_segment([c + Vec2::new(0.3 * s, -0.08 * s), c + Vec2::new(0.4 * s, -0.18 * s)], stroke);
        }
        Icon::Battery => {
            let b = Rect::from_center_size(c + Vec2::new(-0.04 * s, 0.0), Vec2::new(0.62 * s, 0.36 * s));
            painter.rect_stroke(b, CornerRadius::same(3), stroke, StrokeKind::Inside);
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(b.left() + 2.0, b.top() + 2.0),
                    Pos2::new(b.left() + b.width() * 0.55, b.bottom() - 2.0),
                ),
                CornerRadius::same(2),
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(c + Vec2::new(0.32 * s, 0.0), Vec2::new(0.08 * s, 0.16 * s)),
                CornerRadius::same(1),
                color,
            );
        }
        Icon::Refresh => {
            let rr = s * 0.26;
            painter.add(Shape::circle_stroke(c, rr, stroke));
            let tip = c + Vec2::new(rr * 0.72, -rr * 0.72);
            painter.line_segment([tip, tip + Vec2::new(-rr * 0.55, 0.1)], stroke);
            painter.line_segment([tip, tip + Vec2::new(0.1, rr * 0.55)], stroke);
        }
        Icon::Record => {
            painter.circle_filled(c, s * 0.22, theme::bad());
        }
        Icon::Stop => {
            painter.rect_filled(r(0.4, 0.4), CornerRadius::same(3), color);
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(-0.16 * s, -0.24 * s),
                    c + Vec2::new(0.26 * s, 0.0),
                    c + Vec2::new(-0.16 * s, 0.24 * s),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Plus => {
            painter.line_segment([c + Vec2::new(-0.24 * s, 0.0), c + Vec2::new(0.24 * s, 0.0)], stroke);
            painter.line_segment([c + Vec2::new(0.0, -0.24 * s), c + Vec2::new(0.0, 0.24 * s)], stroke);
        }
        Icon::Trash => {
            let b = Rect::from_center_size(c + Vec2::new(0.0, 0.06 * s), Vec2::new(0.42 * s, 0.46 * s));
            painter.rect_stroke(b, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment([c + Vec2::new(-0.26 * s, -0.2 * s), c + Vec2::new(0.26 * s, -0.2 * s)], stroke);
            painter.line_segment([c + Vec2::new(-0.1 * s, -0.32 * s), c + Vec2::new(0.1 * s, -0.32 * s)], stroke);
        }
        Icon::Check => {
            painter.line_segment([c + Vec2::new(-0.22 * s, 0.02 * s), c + Vec2::new(-0.05 * s, 0.19 * s)], stroke);
            painter.line_segment([c + Vec2::new(-0.05 * s, 0.19 * s), c + Vec2::new(0.26 * s, -0.18 * s)], stroke);
        }
        Icon::Close => {
            painter.line_segment([c + Vec2::new(-0.2 * s, -0.2 * s), c + Vec2::new(0.2 * s, 0.2 * s)], stroke);
            painter.line_segment([c + Vec2::new(0.2 * s, -0.2 * s), c + Vec2::new(-0.2 * s, 0.2 * s)], stroke);
        }
        Icon::Save => {
            let b = r(0.5, 0.5);
            painter.rect_stroke(b, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.rect_stroke(r(0.24, 0.18).translate(Vec2::new(0.0, -0.1 * s)), CornerRadius::same(1), stroke, StrokeKind::Inside);
        }
        Icon::Undo => {
            painter.line_segment([c + Vec2::new(0.24 * s, 0.16 * s), c + Vec2::new(-0.22 * s, 0.16 * s)], stroke);
            painter.line_segment([c + Vec2::new(-0.22 * s, 0.16 * s), c + Vec2::new(-0.06 * s, 0.0)], stroke);
            painter.line_segment([c + Vec2::new(-0.22 * s, 0.16 * s), c + Vec2::new(-0.06 * s, 0.32 * s)], stroke);
        }
        Icon::Folder | Icon::Export | Icon::Import => {
            let b = r(0.6, 0.4).translate(Vec2::new(0.0, 0.06 * s));
            painter.rect_stroke(b, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment([c + Vec2::new(-0.22 * s, -0.2 * s), c + Vec2::new(0.04 * s, -0.34 * s)], stroke);
            painter.line_segment([c + Vec2::new(0.04 * s, -0.34 * s), c + Vec2::new(0.28 * s, -0.2 * s)], stroke);
        }
        Icon::Keyboard => {
            let b = r(0.72, 0.44);
            painter.rect_stroke(b, CornerRadius::same(4), stroke, StrokeKind::Inside);
            for i in 0..4 {
                painter.circle_filled(c + Vec2::new((-0.21 + i as f32 * 0.14) * s, 0.0), s * 0.035, color);
            }
            painter.line_segment([c + Vec2::new(-0.16 * s, 0.14 * s), c + Vec2::new(0.16 * s, 0.14 * s)], stroke);
        }
        Icon::Mouse => {
            let b = r(0.36, 0.54);
            painter.rect_stroke(b, CornerRadius::same(9), stroke, StrokeKind::Inside);
            painter.line_segment([c + Vec2::new(0.0, -0.27 * s), c + Vec2::new(0.0, -0.05 * s)], stroke);
        }
        Icon::Chip => {
            let b = r(0.4, 0.4);
            painter.rect_stroke(b, CornerRadius::same(3), stroke, StrokeKind::Inside);
            for i in 0..2 {
                let off = (-0.1 + i as f32 * 0.2) * s;
                painter.line_segment([c + Vec2::new(off, -0.3 * s), c + Vec2::new(off, -0.2 * s)], stroke);
                painter.line_segment([c + Vec2::new(off, 0.2 * s), c + Vec2::new(off, 0.3 * s)], stroke);
                painter.line_segment([c + Vec2::new(-0.3 * s, off), c + Vec2::new(-0.2 * s, off)], stroke);
                painter.line_segment([c + Vec2::new(0.2 * s, off), c + Vec2::new(0.3 * s, off)], stroke);
            }
        }
        Icon::Edit => {
            painter.line_segment([c + Vec2::new(-0.22 * s, 0.22 * s), c + Vec2::new(0.16 * s, -0.16 * s)], stroke);
            painter.line_segment([c + Vec2::new(-0.22 * s, 0.22 * s), c + Vec2::new(-0.26 * s, 0.3 * s)], stroke);
            painter.line_segment([c + Vec2::new(-0.26 * s, 0.3 * s), c + Vec2::new(-0.16 * s, 0.28 * s)], stroke);
        }
    }
}

pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, enabled: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hover = resp.hovered() && enabled;
    if hover {
        ui.painter().rect_filled(rect, CornerRadius::same(8), theme::card3());
    }
    draw_icon(
        ui.painter(),
        rect.shrink(size * 0.26),
        icon,
        if !enabled { theme::faint() } else if hover { theme::text() } else { theme::dim() },
    );
    let resp = if tooltip.is_empty() { resp } else { resp.on_hover_text(tooltip) };
    if hover {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

// ───────────────────────────── keyboard ──────────────────────────────────

pub struct KeyboardResponse {
    pub clicked: Option<u8>,
    pub hovered: Option<u8>,
    pub response: Response,
    pub rect: Rect,
    pub drag_pos: Option<Pos2>,
}

/// Draw the 87-key board from the OEM coordinates. `colors` is a 126-entry
/// array of linear-ish RGB in 0..1; `selected` gets an accent ring; `marks`
/// get a small warning dot.
pub fn keyboard(
    ui: &mut Ui,
    max_width: f32,
    colors: &[[f32; 3]],
    selected: Option<u8>,
    marks: &[u8],
    interactive: bool,
) -> KeyboardResponse {
    let scale = (max_width / (LAYOUT_W + 16.0)).clamp(0.5, 1.6);
    let w = (LAYOUT_W + 16.0) * scale;
    let h = (LAYOUT_H + 14.0) * scale;
    let sense = if interactive { Sense::click_and_drag() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);
    let origin = Pos2::new(rect.left() + 8.0 * scale, rect.top() + 7.0 * scale);
    let painter = ui.painter_at(rect);
    // base plate
    let plate = Rect::from_min_size(rect.min, rect.size());
    painter.rect_filled(plate, CornerRadius::same((14.0 * scale) as u8), theme::card2());
    painter.rect_stroke(
        plate,
        CornerRadius::same((14.0 * scale) as u8),
        Stroke::new(1.0, theme::border()),
        StrokeKind::Inside,
    );

    let pointer = ui.ctx().pointer_interact_pos();
    let mut hovered = None;
    let mut hovered_led = None;
    for k in KEYS {
        let kr = Rect::from_min_size(
            origin + Vec2::new(k.x * scale, k.y * scale),
            Vec2::new(k.w * scale, k.h * scale),
        )
        .shrink(2.0 * scale);
        if pointer.map(|p| kr.contains(p)).unwrap_or(false) {
            hovered_led = Some(k.led);
        }
    }

    for k in KEYS {
        let kr = Rect::from_min_size(
            origin + Vec2::new(k.x * scale, k.y * scale),
            Vec2::new(k.w * scale, k.h * scale),
        )
        .shrink(2.0 * scale);
        let c = colors.get(k.led as usize).copied().unwrap_or([0.0; 3]);
        let lum = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
        let is_hover = hovered == Some(k.led);
        let is_sel = selected == Some(k.led);
        let is_mark = marks.contains(&k.led);
        let radius = CornerRadius::same((5.0 * scale).max(2.0) as u8);
        let lit = lum > 0.02;
        let fill = if lit {
            let base = Color32::from_rgb(
                (c[0].clamp(0.0, 1.0) * 255.0) as u8,
                (c[1].clamp(0.0, 1.0) * 255.0) as u8,
                (c[2].clamp(0.0, 1.0) * 255.0) as u8,
            );
            theme::lerp_color(base, Color32::WHITE, 0.10)
        } else if is_hover {
            theme::card3()
        } else {
            theme::key_empty()
        };
        if lit {
            painter.rect_filled(kr.expand(1.5 * scale), CornerRadius::same((7.0 * scale) as u8), Color32::from_rgba_unmultiplied(b_fill(c, 0), b_fill(c, 1), b_fill(c, 2), 36));
        }
        painter.rect_filled(kr, radius, fill);
        painter.rect_stroke(
            kr,
            radius,
            Stroke::new(
                if is_sel { 1.8 } else { 1.0 },
                if is_sel {
                    theme::accent2()
                } else if is_hover {
                    theme::accent()
                } else if lit {
                    Color32::from_white_alpha(38)
                } else {
                    theme::key_border()
                },
            ),
            StrokeKind::Inside,
        );
        let label = key_label(k.label);
        if !label.is_empty() {
            let font_size = if label.chars().count() > 4 {
                8.0 * scale
            } else {
                10.5 * scale
            };
            let text_color = if lit && lum > 0.42 {
                Color32::from_rgb(16, 18, 26)
            } else if lit {
                Color32::from_white_alpha(235)
            } else {
                theme::dim()
            };
            painter.text(kr.center(), Align2::CENTER_CENTER, label, theme::body(font_size.max(7.0)), text_color);
        }
        if is_mark {
            painter.circle_filled(kr.right_top() + Vec2::new(-6.0 * scale, 6.0 * scale), 2.6 * scale, theme::warn());
        }
    }

    let clicked = if resp.clicked() || resp.drag_started() {
        hovered_led
    } else {
        None
    };
    let is_active = resp.hovered() || resp.dragged();
    let drag_pos = if resp.dragged() || resp.clicked() { pointer } else { None };
    if interactive && is_active {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    KeyboardResponse {
        clicked,
        hovered: hovered_led,
        response: resp,
        rect,
        drag_pos,
    }
}

fn b_fill(c: [f32; 3], i: usize) -> u8 {
    (c[i].clamp(0.0, 1.0) * 255.0) as u8
}

/// Map a pointer position on the keyboard rect to an LED.
pub fn led_at(rect: Rect, max_width: f32, pos: Pos2) -> Option<u8> {
    let scale = (max_width / (LAYOUT_W + 16.0)).clamp(0.5, 1.6);
    let origin = Pos2::new(rect.left() + 8.0 * scale, rect.top() + 7.0 * scale);
    for k in KEYS {
        let kr = Rect::from_min_size(
            origin + Vec2::new(k.x * scale, k.y * scale),
            Vec2::new(k.w * scale, k.h * scale),
        );
        if kr.contains(pos) {
            return Some(k.led);
        }
    }
    None
}

pub fn keyboard_from_rgb(rgb: &[u8], brightness: f32) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; LEDS];
    for i in 0..LEDS {
        let o = i * 3;
        if o + 2 < rgb.len() {
            out[i] = [
                rgb[o] as f32 / 255.0 * brightness,
                rgb[o + 1] as f32 / 255.0 * brightness,
                rgb[o + 2] as f32 / 255.0 * brightness,
            ];
        }
    }
    out
}
