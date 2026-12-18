//! Pages of the control center. Each page is an `impl App` block.

mod about;
mod dashboard;
mod keymap;
mod lighting;
mod macro_page;
mod music;
mod perkey;
mod profiles;
mod settings;

use eframe::egui;

use crate::app::App;
use crate::data::{KEYS, LED_COUNT};
use crate::model::{effect_def, perkey_get, EFFECT_CUSTOM};
use crate::theme;
use crate::widgets;

impl App {
    /// Animated preview colours for the virtual keyboard (lighting draft).
    pub fn preview_colors(&self, t: f32) -> Vec<[f32; 3]> {
        let mut out = vec![[0.0f32; 3]; LED_COUNT];
        let effect = if self.light.preview { self.light.effect } else if self.state.is_custom() { EFFECT_CUSTOM } else { self.state.effect() };
        let bright = 0.12 + (self.light.brightness.min(4) as f32) * 0.22;
        let speed = 0.45 + self.light.speed as f32 * 0.28;
        let c0 = [self.light.color[0] as f32 / 255.0, self.light.color[1] as f32 / 255.0, self.light.color[2] as f32 / 255.0];
        if effect == EFFECT_CUSTOM {
            let b = 0.15 + (self.state.effect_brightness(EFFECT_CUSTOM) as f32) * 0.2;
            for led in 0..LED_COUNT {
                let c = perkey_get(&self.perkey.data, led);
                out[led] = [c[0] as f32 / 255.0 * b.max(0.85), c[1] as f32 / 255.0 * b.max(0.85), c[2] as f32 / 255.0 * b.max(0.85)];
            }
            return out;
        }
        let def = effect_def(effect);
        let rainbow = self.light.rainbow || def.map(|d| !d.color).unwrap_or(false);
        for k in KEYS {
            let led = k.led as usize;
            if led >= LED_COUNT {
                continue;
            }
            let xn = (k.x + k.w * 0.5) / 600.0;
            let yn = (k.y + k.h * 0.5) / 216.0;
            let hash = ((led as f32) * 0.6180339).fract();
            let c = match effect {
                0 => [0.0, 0.0, 0.0],
                1 => scaled(c0, bright),
                2 => {
                    let p = 0.3 + 0.7 * (0.5 + 0.5 * (t * 2.2 * speed + LED_PHASE(led)).sin());
                    if rainbow { hsv((led as f32 * 4.0 + t * 30.0) % 360.0, 0.85, p * bright * 1.4) } else { scaled(c0, p * bright * 1.4) }
                }
                3 => hsv((xn * 300.0 + t * 90.0 * speed) % 360.0, 0.9, bright * 1.4),
                4 => {
                    let p = (0.5 + 0.5 * (t * 3.0 * speed + hash * 6.28).sin()).powf(3.0);
                    if rainbow { hsv((led as f32 * 5.0 + t * 60.0) % 360.0, 0.85, p * bright * 1.5) } else { scaled(c0, p * bright * 1.5) }
                }
                5 => {
                    let p = ((hash + t * 0.5 * speed) % 1.0).powf(3.0);
                    if rainbow { hsv((led as f32 * 5.0) % 360.0, 0.8, p * bright * 1.6) } else { scaled(c0, p * bright * 1.6) }
                }
                7 => {
                    let dx = xn - 0.5;
                    let dy = yn - 0.5;
                    let d = (dx * dx + dy * dy).sqrt();
                    let p = (0.5 + 0.5 * (d * 14.0 - t * 3.0 * speed).sin()).powf(2.0);
                    if rainbow { hsv((d * 400.0 + t * 40.0) % 360.0, 0.85, p * bright * 1.4) } else { scaled(c0, p * bright * 1.4) }
                }
                8 => {
                    let p = (0.5 + 0.5 * (t * 2.6 * speed + hash * 25.0).sin()).powf(6.0);
                    if rainbow { hsv((hash * 360.0 + t * 20.0) % 360.0, 0.8, p * bright * 1.8) } else { scaled(c0, p * bright * 1.8) }
                }
                10 => {
                    let head = (t * 26.0 * speed) % 126.0;
                    let mut d = (led as f32 - head).abs();
                    if d > 63.0 { d = 126.0 - d; }
                    let p = (1.0 - d / 9.0).clamp(0.0, 1.0) + (1.0 - d / 24.0).clamp(0.0, 1.0) * 0.35;
                    if rainbow { hsv((led as f32 * 5.0) % 360.0, 0.85, p * bright * 1.5) } else { scaled(c0, p * bright * 1.5) }
                }
                11 => {
                    let p = 0.35 + 0.65 * (0.5 + 0.5 * (xn * 12.0 - t * 3.0 * speed).sin());
                    if rainbow { hsv((xn * 360.0 + t * 80.0) % 360.0, 0.9, p * bright * 1.4) } else { scaled(c0, p * bright * 1.4) }
                }
                12 => {
                    let slot = (t * 2.2 * speed).floor();
                    let active = ((slot as i32 * 7919) % 126 + 126) % 126;
                    let p = if led as i32 == active { 1.0 } else { 0.08 };
                    if rainbow { hsv((led as f32 * 5.0 + t * 50.0) % 360.0, 0.85, p * bright * 1.6) } else { scaled(c0, p * bright * 1.6) }
                }
                13 => {
                    let p = 0.55 + 0.45 * (xn * 9.0 - t * 2.0 * speed).sin();
                    if rainbow { hsv((xn * 360.0 + t * 90.0) % 360.0, 0.9, p * bright * 1.4) } else { scaled(c0, p * bright * 1.4) }
                }
                15 => {
                    let a = (yn - 0.5).atan2(xn - 0.5);
                    let p = (0.5 + 0.5 * (a * 5.0 + t * 2.5 * speed).sin()).powf(2.0);
                    hsv((a * 57.0 + t * 60.0 + 360.0) % 360.0, 0.85, p * bright * 1.5)
                }
                16 => {
                    let p = (1.0 - ((yn * 4.5 + t * 0.7 * speed) % 1.0)).powf(2.0);
                    hsv((yn * 300.0 + t * 40.0) % 360.0, 0.85, p * bright * 1.5)
                }
                17 => {
                    let dx = xn - 0.5;
                    let dy = yn - 0.5;
                    let d = (dx * dx + dy * dy).sqrt();
                    let p = (0.5 + 0.5 * (d * 22.0 - t * 3.2 * speed).sin()).powf(3.0);
                    hsv((d * 300.0 + t * 50.0 + 300.0) % 360.0, 0.85, p * bright * 1.6)
                }
                _ => scaled(c0, bright),
            };
            out[led] = c;
        }
        out
    }
}

fn LED_PHASE(led: usize) -> f32 {
    led as f32 * 0.35
}

fn scaled(c: [f32; 3], v: f32) -> [f32; 3] {
    [c[0] * v, c[1] * v, c[2] * v]
}

pub fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = (h % 360.0 + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [(r + m).clamp(0.0, 1.0), (g + m).clamp(0.0, 1.0), (b + m).clamp(0.0, 1.0)]
}

/// A small warning strip shown when the keyboard is not reachable.
pub fn offline_banner(app: &mut App, ui: &mut egui::Ui) {
    if app.connected() {
        return;
    }
    egui::Frame::new()
        .fill(theme::warn_bg())
        .stroke(egui::Stroke::new(1.0, theme::warn().gamma_multiply(0.5)))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(16.0), egui::Sense::hover());
                widgets::draw_icon(ui.painter(), r, widgets::Icon::Info, theme::warn());
                ui.label(
                    egui::RichText::new(app.t(
                        "未检测到键盘。请连接 USB 数据线或 2.4G 接收器；无线模式下按任意键唤醒。",
                        "No keyboard found. Connect the USB cable or 2.4G receiver; press a key to wake a sleeping board.",
                    ))
                    .font(theme::body(12.0))
                    .color(theme::warn()),
                );
            });
        });
    ui.add_space(8.0);
}

/// Human readable firmware string from the OEM Fw value (0x24 → 2.04? keep hex).
pub fn fw_text(fw: Option<u8>) -> String {
    match fw {
        Some(v) => format!("0x{v:02X} ({v})"),
        None => "—".into(),
    }
}
