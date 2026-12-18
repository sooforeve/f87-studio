use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::App;
use crate::audio::MusicStyle;
use crate::data::LED_COUNT;
use crate::pages::{hsv, offline_banner};
use crate::theme;
use crate::widgets;

impl App {
    pub fn ui_music(&mut self, ui: &mut Ui) {
        offline_banner(self, ui);
        let zh = self.zh;
        let width = ui.available_width();
        let (levels, bass, pulse, fps, running, error) = if let Some(rt) = self.music.as_ref() {
            let v = rt.visual.lock().unwrap();
            (v.levels, v.bass, v.pulse, v.fps, v.running, v.error.clone())
        } else {
            ([0f32; 11], 0.0, 0.0, 0.0, false, None)
        };

        // ── spectrum + transport ──
        widgets::card(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(if zh { "系统音频频谱" } else { "System audio spectrum" }).font(theme::semibold(14.0)).color(theme::text()));
                if self.music_running() {
                    widgets::pill(ui, if zh { "实时" } else { "Live" }, theme::accent2(), theme::pill_bg(theme::accent2()));
                } else {
                    widgets::pill(ui, if zh { "已停止" } else { "Stopped" }, theme::dim(), theme::card2());
                }
                ui.label(egui::RichText::new(format!("{fps:.0} FPS · 11 bands")).font(theme::body(10.5)).color(theme::faint()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.music_running() {
                        if widgets::ghost_button(ui, if zh { "停止" } else { "Stop" }, true, false, 96.0).clicked() {
                            self.stop_music();
                        }
                    } else if widgets::gradient_button(ui, if zh { "开始" } else { "Start" }, self.connected(), 118.0).clicked() {
                        self.start_music();
                    }
                });
            });
            ui.add_space(8.0);

            // bars
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 128.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(12), theme::canvas());
            painter.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0, theme::border()), StrokeKind::Inside);
            let n = 11usize;
            let pad = 14.0;
            let gap = 10.0;
            let bw = (rect.width() - pad * 2.0 - gap * (n as f32 - 1.0)) / n as f32;
            let bottom = rect.bottom() - 12.0;
            let maxh = rect.height() - 26.0;
            for i in 0..n {
                let x = rect.left() + pad + i as f32 * (bw + gap);
                let h = (levels[i] as f32 * maxh).clamp(2.0, maxh);
                let col = hsv(if i < 8 { 0.0 + 120.0 * i as f32 / 7.0 } else { 180.0 + (i - 8) as f32 * 25.0 }, 0.85, 1.0);
                let c = Color32::from_rgb((col[0] * 255.0) as u8, (col[1] * 255.0) as u8, (col[2] * 255.0) as u8);
                let bar = Rect::from_min_max(Pos2::new(x, bottom - h), Pos2::new(x + bw, bottom));
                painter.rect_filled(Rect::from_min_max(Pos2::new(x, rect.top() + 12.0), Pos2::new(x + bw, bottom)), CornerRadius::same(6), theme::card2());
                painter.rect_filled(bar, CornerRadius::same(6), c.gamma_multiply(0.85));
                painter.rect_filled(Rect::from_min_max(Pos2::new(x, bottom - h), Pos2::new(x + bw, bottom - h + (h * 0.5).min(6.0))), CornerRadius::same(6), Color32::from_white_alpha(40));
            }
            if let Some(err) = &error {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(err).font(theme::body(11.5)).color(theme::bad()));
            }
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(if zh {
                    "通过 WASAPI 环回捕获默认扬声器（无需虚拟声卡）。实时帧仅用于临时显示，不写入板载存储；停止约一秒后键盘恢复原灯效。"
                } else {
                    "Captures the default speaker via WASAPI loopback (no virtual cable). Live frames are never stored; the board restores its own lighting about a second after Stop."
                })
                .font(theme::body(11.0))
                .color(theme::faint()),
            );
        });
        ui.add_space(12.0);

        // ── styles ──
        let gap = 12.0;
        let styles: [(MusicStyle, &str, &str); 4] = [
            (MusicStyle::Bars, "均衡柱 · 渐变", "EQ bars · gradient"),
            (MusicStyle::Meter, "均衡柱 · 电平色", "EQ bars · meter"),
            (MusicStyle::Rainbow, "均衡柱 · 彩虹", "EQ bars · rainbow"),
            (MusicStyle::Pulse, "节拍脉冲", "Beat pulse"),
        ];
        let tw = ((width - gap * 3.0) / 4.0).max(150.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (style, z, e) in styles {
                let selected = self.music_style == style;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw, 58.0), Sense::click());
                let hover = resp.hovered();
                let p = ui.painter();
                p.rect(
                    rect,
                    CornerRadius::same(12),
                    if selected { theme::accent_soft() } else if hover { theme::card3() } else { theme::card() },
                    Stroke::new(if selected { 1.5 } else { 1.0 }, if selected { theme::accent() } else { theme::border() }),
                    StrokeKind::Inside,
                );
                // mini bars glyph
                for i in 0..4 {
                    let bh = [10.0f32, 20.0, 14.0, 24.0][i];
                    let bx = rect.left() + 14.0 + i as f32 * 5.0;
                    p.rect_filled(Rect::from_min_max(Pos2::new(bx, rect.center().y + 12.0 - bh), Pos2::new(bx + 3.0, rect.center().y + 12.0)), CornerRadius::same(2), if selected { theme::accent2() } else { theme::faint() });
                }
                p.text(Pos2::new(rect.left() + 44.0, rect.center().y), Align2::LEFT_CENTER, if zh { z } else { e }, theme::semibold(12.0), if selected { theme::text() } else { theme::dim() });
                if resp.clicked() {
                    self.music_style = style;
                    self.push_music_config();
                }
                if hover {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        });
        ui.add_space(12.0);

        // ── follow + sliders + preview ──
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let left_w = 330.0f32.min(width * 0.36);
            ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(left_w - 38.0);
                    widgets::card_title(ui, if zh { "跟随声音" } else { "Follow" }, if zh { "不勾选 = 全频段" } else { "Nothing ticked = full spectrum" });
                    let mut follow_changed = false;
                    ui.horizontal(|ui| {
                        let r = widgets::toggle(ui, &mut self.music_bass);
                        if r.changed() { follow_changed = true; }
                        ui.label(egui::RichText::new(if zh { "低音（30–300 Hz）" } else { "Bass (30–300 Hz)" }).font(theme::body(12.5)).color(theme::dim()));
                    });
                    ui.horizontal(|ui| {
                        let r = widgets::toggle(ui, &mut self.music_vocals);
                        if r.changed() { follow_changed = true; }
                        ui.label(egui::RichText::new(if zh { "人声 / 中频" } else { "Vocals / mids" }).font(theme::body(12.5)).color(theme::dim()));
                    });
                    ui.horizontal(|ui| {
                        let r = widgets::toggle(ui, &mut self.music_beat);
                        if r.changed() { follow_changed = true; }
                        ui.label(egui::RichText::new(if zh { "节拍（底鼓）" } else { "Beat (kick)" }).font(theme::body(12.5)).color(theme::dim()));
                    });
                    if follow_changed {
                        self.push_music_config();
                    }
                    ui.add_space(6.0);
                    widgets::hline(ui);
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("{} · {:.2}", if zh { "灵敏度" } else { "Sensitivity" }, self.music_sens)).font(theme::body(12.0)).color(theme::dim()));
                    let mut sens = self.music_sens;
                    if widgets::slider(ui, &mut sens, 0.2, 2.5, left_w - 40.0) {
                        self.music_sens = sens.clamp(0.2, 2.5);
                        self.push_music_config();
                    }
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(format!("{} · {:.2}", if zh { "亮度" } else { "Brightness" }, self.music_bright)).font(theme::body(12.0)).color(theme::dim()));
                    let mut bright = self.music_bright;
                    if widgets::slider(ui, &mut bright, 0.2, 1.0, left_w - 40.0) {
                        self.music_bright = bright.clamp(0.2, 1.0);
                        self.push_music_config();
                    }
                });
            });
            ui.allocate_ui_with_layout(Vec2::new((width - left_w - gap - 2.0).max(280.0), 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width((width - left_w - gap - 40.0).max(260.0));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if zh { "节拍与实时键位预览" } else { "Beat & live key preview" }).font(theme::semibold(14.0)).color(theme::text()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            widgets::pill(ui, &format!("bass {:.2} · pulse {:.2}", bass, pulse), theme::dim(), theme::card2());
                        });
                    });
                    ui.add_space(4.0);
                    let colors = self.music_preview(&levels, bass, pulse);
                    ui.vertical_centered(|ui| {
                        let kbw = (width - left_w - 110.0).clamp(300.0, 620.0);
                        widgets::keyboard(ui, kbw, &colors, None, &[], false);
                    });
                });
            });
        });
        let _ = running;
    }

    fn music_preview(&self, levels: &[f32; 11], bass: f32, pulse: f32) -> Vec<[f32; 3]> {
        let mut rgb = vec![0u8; LED_COUNT * 3];
        let t = self.time;
        let bright = self.music_bright.clamp(0.2, 1.0);
        match self.music_style {
            MusicStyle::Pulse => {
                let v = (bass * 1.1).max(pulse).clamp(0.0, 1.0) * bright;
                for led in 0..LED_COUNT {
                    let h = (t * 40.0 + led as f32 * 3.0) % 360.0;
                    let c = hsv(h, 0.85, v);
                    rgb[led * 3] = (c[0] * 255.0) as u8;
                    rgb[led * 3 + 1] = (c[1] * 255.0) as u8;
                    rgb[led * 3 + 2] = (c[2] * 255.0) as u8;
                }
            }
            style => {
                for (ci, column) in crate::audio_layout::AUDIO_COLUMNS.iter().enumerate() {
                    let frac = levels[ci.min(10)] * column.len() as f32;
                    let height = frac.floor() as usize;
                    let partial = frac - height as f32;
                    for (li, leds) in column.iter().enumerate() {
                        let inten = if li < height { 1.0 } else if li == height { partial } else { 0.0 };
                        if inten <= 0.01 {
                            continue;
                        }
                        let c = match style {
                            MusicStyle::Bars => {
                                let h = 120.0 * ci as f32 / 10.0;
                                let mut col = hsv(h, 0.9, inten * bright);
                                if ci >= 8 { col = hsv(180.0 + (ci - 8) as f32 * 25.0, 0.85, inten * bright); }
                                col
                            }
                            MusicStyle::Meter => {
                                let h = if li * 2 < column.len() / 2 { 130.0 } else if li * 2 < column.len() * 3 / 4 { 55.0 } else { 0.0 };
                                hsv(h, 0.9, inten * bright)
                            }
                            _ => hsv((ci as f32 * 32.0 + self.time * 60.0) % 360.0, 0.9, inten * bright),
                        };
                        for &led in *leds {
                            let o = led as usize * 3;
                            if o + 2 < rgb.len() {
                                rgb[o] = (c[0] * 255.0) as u8;
                                rgb[o + 1] = (c[1] * 255.0) as u8;
                                rgb[o + 2] = (c[2] * 255.0) as u8;
                            }
                        }
                    }
                }
            }
        }
        widgets::keyboard_from_rgb(&rgb, 1.0)
    }
}
