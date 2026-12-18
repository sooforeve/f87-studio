use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::{App, PerKeyDraft};
use crate::data::{KEYS, LED_COUNT};
use crate::model::perkey_set;
use crate::pages::offline_banner;
use crate::theme;
use crate::widgets;

const PRESETS: [[u8; 3]; 10] = [
    [255, 59, 59],
    [255, 138, 0],
    [255, 214, 10],
    [52, 211, 153],
    [34, 211, 238],
    [96, 165, 250],
    [124, 108, 255],
    [244, 114, 182],
    [255, 255, 255],
    [0, 0, 0],
];

impl App {
    pub fn ui_perkey(&mut self, ui: &mut Ui) {
        offline_banner(self, ui);
        let zh = self.zh;
        let width = ui.available_width();
        let mut rgb = vec![0u8; LED_COUNT * 3];
        for led in 0..LED_COUNT {
            let c = crate::model::perkey_get(&self.perkey.data, led);
            rgb[led * 3..led * 3 + 3].copy_from_slice(&c);
        }
        let colors = widgets::keyboard_from_rgb(&rgb, 1.0);

        widgets::card(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(if zh { "画笔颜色" } else { "Brush colour" }).font(theme::semibold(13.5)).color(theme::text()));
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.x = 7.0;
                let mut picked: Option<[u8; 3]> = None;
                for p in PRESETS {
                    if widgets::color_swatch(ui, p, self.perkey.brush == p, 24.0).clicked() {
                        picked = Some(p);
                    }
                }
                let mut c = self.perkey.brush;
                if ui.color_edit_button_srgb(&mut c).changed() {
                    picked = Some(c);
                }
                if let Some(c) = picked {
                    self.perkey.brush = c;
                    self.perkey.hex = widgets::hex_string(c);
                }
                ui.add_space(4.0);
                let mut hex = self.perkey.hex.clone();
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut hex)
                        .desired_width(82.0)
                        .font(theme::body(12.0))
                        .margin(Margin::symmetric(8, 5)),
                );
                if resp.changed() {
                    self.perkey.hex = hex.clone();
                    if let Some(c) = widgets::parse_hex(&hex) {
                        self.perkey.brush = c;
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if widgets::ghost_button(ui, if zh { "全部填充" } else { "Fill all" }, true, false, 104.0).clicked() {
                    for k in KEYS {
                        perkey_set(&mut self.perkey.data, k.led as usize, self.perkey.brush);
                    }
                    self.perkey.dirty = true;
                }
                if widgets::ghost_button(ui, if zh { "全部清空" } else { "Clear all" }, true, false, 104.0).clicked() {
                    for b in self.perkey.data.iter_mut() {
                        *b = 0;
                    }
                    self.perkey.dirty = true;
                }
                if widgets::ghost_button(ui, if zh { "还原" } else { "Revert" }, true, false, 84.0).clicked() {
                    self.perkey = PerKeyDraft::from_state(&self.state);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::gradient_button(ui, if zh { "写入键盘" } else { "Write to keyboard" }, self.connected(), 148.0).clicked() {
                        self.apply_perkey();
                    }
                    if self.perkey.dirty {
                        widgets::pill(ui, if zh { "未写入" } else { "Unsaved" }, theme::warn(), theme::pill_bg(theme::warn()));
                    }
                });
            });
        });
        ui.add_space(12.0);

        widgets::card(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(if zh { "87 键画布" } else { "87-key canvas" }).font(theme::semibold(13.5)).color(theme::text()));
                ui.label(
                    egui::RichText::new(if zh { "左键涂色 · 右键擦除 · 支持拖动连续上色" } else { "Left click paints · right click clears · drag to paint" })
                        .font(theme::body(11.0))
                        .color(theme::faint()),
                );
            });
            ui.add_space(8.0);
            let kbw = (width - 90.0).clamp(420.0, 900.0);
            ui.horizontal(|ui| {
                ui.add_space(((width - 36.0 - kbw) * 0.5).max(0.0));
                let kb = widgets::keyboard(ui, kbw, &colors, self.perkey_hover, &[], true);
                let mut changed_led: Option<u8> = None;
                if let Some(led) = kb.clicked {
                    changed_led = Some(led);
                }
                if let Some(pos) = kb.drag_pos {
                    if let Some(led) = widgets::led_at(kb.rect, kbw, pos) {
                        if kb.response.dragged() {
                            changed_led = Some(led);
                        }
                    }
                }
                let sec_down = ui.ctx().input(|i| i.pointer.secondary_down());
                if sec_down && kb.response.hovered() {
                    if let Some(pos) = ui.ctx().pointer_interact_pos() {
                        if let Some(led) = widgets::led_at(kb.rect, kbw, pos) {
                            perkey_set(&mut self.perkey.data, led as usize, [0, 0, 0]);
                            self.perkey.dirty = true;
                        }
                    }
                }
                if let Some(led) = changed_led {
                    if kb.response.secondary_clicked() {
                        perkey_set(&mut self.perkey.data, led as usize, [0, 0, 0]);
                    } else {
                        perkey_set(&mut self.perkey.data, led as usize, self.perkey.brush);
                    }
                    self.perkey.dirty = true;
                }
                self.perkey_hover = kb.hovered;
            });
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(if zh {
                    "写入后键盘会切换到「自定义逐键」灯效。颜色保存在键盘的 3×126 平面映射里，拔线不丢。"
                } else {
                    "Writing switches the board to Custom per-key. Colours live in the keyboard's 3 x 126 plane map and survive unplugging."
                })
                .font(theme::body(11.0))
                .color(theme::faint()),
            );
        });
    }
}

