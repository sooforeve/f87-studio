use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::{App, LightDraft};
use crate::model::{
    effect_def, effect_name, palette_get, Action, CFG_COLOR_MODE, EFFECT_CUSTOM, EFFECTS,
    FACTORY_COLORS, SIDE_MODES,
};
use crate::pages::offline_banner;
use crate::theme;
use crate::widgets;

const PRESETS: [[u8; 3]; 8] = [
    [255, 59, 59],
    [255, 138, 0],
    [255, 214, 10],
    [52, 211, 153],
    [34, 211, 238],
    [96, 165, 250],
    [124, 108, 255],
    [244, 114, 182],
];

impl App {
    pub fn ui_lighting(&mut self, ui: &mut Ui) {
        offline_banner(self, ui);
        let zh = self.zh;
        let width = ui.available_width();
        let colors = self.preview_colors(self.time);

        // preview card
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(if zh { "灯效预览" } else { "Effect preview" }).font(theme::semibold(14.0)).color(theme::text()));
                ui.label(
                    egui::RichText::new(if zh {
                        "键盘同步预览所选灯效（仅界面预览，不改变键盘）"
                    } else {
                        "The board previews the selected effect (visual only)"
                    })
                    .font(theme::body(11.0))
                    .color(theme::faint()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let on = self.light.preview;
                    let mut preview = on;
                    let resp = widgets::toggle(ui, &mut preview);
                    ui.label(egui::RichText::new(if zh { "动画预览" } else { "Animation" }).font(theme::body(11.5)).color(theme::dim()));
                    if resp.changed() || preview != on {
                        self.light.preview = preview;
                        self.light.dirty = true;
                    }
                });
            });
            ui.add_space(6.0);
            ui.vertical_centered(|ui| {
                let kbw = (width - 80.0).clamp(360.0, 760.0);
                widgets::keyboard(ui, kbw, &colors, None, &[], false);
            });
        });
        ui.add_space(12.0);

        // main two-column area
        let gap = 12.0;
        let right_w = 332.0f32;
        let left_w = (width - right_w - gap).max(320.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            // ── left: effect grid ──
            ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(left_w - 36.0);
                    widgets::card_title(
                        ui,
                        if zh { "硬件灯效" } else { "Hardware effects" },
                        if zh { "点击立即切换；灯效直接由键盘固件渲染" } else { "Click to switch; rendered by keyboard firmware" },
                    );
                    ui.add_space(4.0);
                    let tile_w = ((left_w - 36.0 - 10.0 * 2.0) / 3.0).max(120.0);
                    let mut chosen: Option<u8> = None;
                    // OFF tile first
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                        if effect_tile(ui, 0, if zh { "关闭" } else { "Off" }, if zh { "关灯" } else { "Lights off" }, self.light.effect == 0, [60.0, 60.0, 70.0], tile_w, zh).clicked() {
                            chosen = Some(0);
                        }
                        for def in EFFECTS {
                            let name = if zh { def.zh } else { def.en };
                            let sub = if def.hw == EFFECT_CUSTOM {
                                if zh { "逐键灯效" } else { "per-key map" }
                            } else if def.speed && def.color {
                                if zh { "可调速度与颜色" } else { "speed · colour" }
                            } else if def.speed {
                                if zh { "彩虹 · 可调速度" } else { "rainbow · speed" }
                            } else {
                                if zh { "单色常亮" } else { "steady colour" }
                            };
                            let dot = if def.hw == EFFECT_CUSTOM { [124.0, 108.0, 255.0] } else if def.color { [34.0, 211.0, 238.0] } else { [244.0, 114.0, 182.0] };
                            if effect_tile(ui, def.hw, name, sub, self.light.effect == def.hw, dot, tile_w, zh).clicked() {
                                chosen = Some(def.hw);
                            }
                        }
                    });
                    if let Some(hw) = chosen {
                        self.select_effect(hw);
                    }
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(if zh {
                            "隐藏灯效（6/9/14/18）按出厂配置屏蔽；自定义逐键使用硬件模式 18 + 逐键标志。"
                        } else {
                            "Hidden modes (6/9/14/18) stay masked as in the OEM profile; custom per-key uses hardware mode 18 + flag."
                        })
                        .font(theme::body(10.5))
                        .color(theme::faint()),
                    );
                });
            });

            // ── right: settings ──
            ui.allocate_ui_with_layout(Vec2::new(right_w - 2.0, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(right_w - 38.0);
                    let hw = self.light.effect;
                    let is_custom = hw == EFFECT_CUSTOM;
                    let is_off = hw == 0;
                    let def = effect_def(hw);
                    widgets::card_title(ui, if zh { "参数" } else { "Parameters" }, "");
                    if is_off || is_custom {
                        ui.label(
                            egui::RichText::new(if is_off {
                                if zh { "灯光已关闭。" } else { "Lighting is off." }
                            } else if zh {
                                "自定义逐键颜色由「逐键灯效」页面编辑和写入。"
                            } else {
                                "Per-key colours are edited and written on the Per-key page."
                            })
                            .font(theme::body(12.0))
                            .color(theme::dim()),
                        );
                    } else if let Some(def) = def {
                        let labels = ["0", "1", "2", "3", "4"];
                        ui.label(egui::RichText::new(if zh { "亮度" } else { "Brightness" }).font(theme::body(12.0)).color(theme::dim()));
                        let mut b = self.light.brightness;
                        if widgets::segmented(ui, &mut b, &labels, 50.0) {
                            self.light.brightness = b.min(4);
                            self.light.dirty = true;
                        }
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(if zh { "速度" } else { "Speed" }).font(theme::body(12.0)).color(theme::dim()));
                        let mut s = self.light.speed;
                        let speed_enabled = def.speed;
                        ui.add_enabled_ui(speed_enabled, |ui| {
                            if widgets::segmented(ui, &mut s, &labels, 50.0) {
                                self.light.speed = s.min(4);
                                self.light.dirty = true;
                            }
                        });
                        ui.add_space(8.0);
                        if def.color {
                            ui.label(egui::RichText::new(if zh { "颜色" } else { "Colour" }).font(theme::body(12.0)).color(theme::dim()));
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                let mut clicked: Option<[u8; 3]> = None;
                                for p in PRESETS {
                                    if widgets::color_swatch(ui, p, self.light.color == p, 26.0).clicked() {
                                        clicked = Some(p);
                                    }
                                }
                                let mut c = self.light.color;
                                if ui.color_edit_button_srgb(&mut c).changed() {
                                    clicked = Some(c);
                                }
                                if let Some(c) = clicked {
                                    self.light.color = c;
                                    self.light.hex = widgets::hex_string(c);
                                    self.light.rainbow = false;
                                    self.light.dirty = true;
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("#").font(theme::body(12.0)).color(theme::faint()));
                                let mut hex = self.light.hex.clone();
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut hex)
                                        .desired_width(86.0)
                                        .font(theme::body(12.5))
                                        .margin(Margin::symmetric(8, 5)),
                                );
                                if resp.changed() {
                                    self.light.hex = hex.clone();
                                    if let Some(c) = widgets::parse_hex(&hex) {
                                        self.light.color = c;
                                        self.light.rainbow = false;
                                        self.light.dirty = true;
                                    }
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let mut r = self.light.rainbow;
                                let resp = widgets::toggle(ui, &mut r);
                                ui.label(
                                    egui::RichText::new(if def.color && def.random {
                                        if zh { "混彩（随机取色）" } else { "Rainbow (random colour)" }
                                    } else if zh {
                                        "混彩 / 彩虹"
                                    } else {
                                        "Rainbow"
                                    })
                                    .font(theme::body(12.0))
                                    .color(theme::dim()),
                                );
                                if resp.changed() || r != self.light.rainbow {
                                    self.light.rainbow = r;
                                    self.light.dirty = true;
                                }
                            });
                        } else {
                            ui.label(
                                egui::RichText::new(if zh { "该灯效固定为混彩，无需选择颜色。" } else { "This effect is always rainbow." })
                                    .font(theme::body(12.0))
                                    .color(theme::dim()),
                            );
                        }
                    }
                });
                ui.add_space(12.0);
                widgets::card(ui, |ui| {
                    ui.set_width(right_w - 38.0);
                    widgets::card_title(ui, if zh { "氛围侧灯" } else { "Side lights" }, "");
                    let labels = ["关", "彩虹波", "同辉", "常亮", "呼吸"];
                    let labels_en = ["Off", "Wave", "Together", "Solid", "Breathing"];
                    let ls: Vec<&str> = if zh { labels.to_vec() } else { labels_en.to_vec() };
                    let mut mode = self.light.side_mode;
                    if widgets::segmented(ui, &mut mode, &ls, 56.0) {
                        self.light.side_mode = mode.min(4);
                        self.light.dirty = true;
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(if zh { "颜色" } else { "Colour" }).font(theme::body(12.0)).color(theme::dim()));
                    ui.horizontal(|ui| {
                        let mut clicked: Option<u8> = None;
                        for (i, c) in FACTORY_COLORS.iter().enumerate() {
                            if widgets::color_swatch(ui, *c, self.light.side_color == i as u8, 22.0).clicked() {
                                clicked = Some(i as u8);
                            }
                        }
                        if let Some(c) = clicked {
                            self.light.side_color = c;
                            self.light.dirty = true;
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(if zh { "亮度" } else { "Brightness" }).font(theme::body(12.0)).color(theme::dim()));
                    let mut b = self.light.side_brightness;
                    if widgets::segmented(ui, &mut b, &["0", "1", "2", "3", "4"], 50.0) {
                        self.light.side_brightness = b.min(4);
                        self.light.dirty = true;
                    }
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(if zh { "速度" } else { "Speed" }).font(theme::body(12.0)).color(theme::dim()));
                    let mut s = self.light.side_speed;
                    if widgets::segmented(ui, &mut s, &["0", "1", "2", "3", "4"], 50.0) {
                        self.light.side_speed = s.min(4);
                        self.light.dirty = true;
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if widgets::gradient_button(ui, if zh { "立即应用" } else { "Apply now" }, self.connected(), 178.0).clicked() {
                        self.apply_lighting();
                    }
                    if widgets::ghost_button(ui, if zh { "还原" } else { "Revert" }, true, false, 110.0).clicked() {
                        self.light = LightDraft::from_state(&self.state);
                        self.light.preview = true;
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(if zh {
                        "修改后约 0.3 秒自动写入键盘；写入时先校验配置块再回读确认。"
                    } else {
                        "Changes are written about 0.3 s after you stop; the block is validated and read back."
                    })
                    .font(theme::body(10.5))
                    .color(theme::faint()),
                );
            });
        });
    }

    fn select_effect(&mut self, hw: u8) {
        self.light.effect = hw;
        if hw == 0 {
            self.light.brightness = 0;
            self.light.speed = 0;
            self.light.rainbow = false;
        } else if hw == EFFECT_CUSTOM {
            self.light.brightness = 4;
            self.light.speed = 2;
            self.light.rainbow = false;
        } else {
            let (sp, nibble) = self.state.effect_speed_color(hw);
            let current_b = self.state.effect_brightness(hw);
            self.light.brightness = if current_b <= 4 && current_b > 0 { current_b } else if current_b == 0 { 0 } else { 4 };
            if self.light.brightness == 0 && self.state.effect() != hw {
                self.light.brightness = 4;
            }
            self.light.speed = sp.min(4);
            self.light.rainbow = nibble == 7;
            let slot = if nibble <= 6 { nibble } else { 0 };
            let mut c = palette_get(&self.light.palette, hw, slot);
            if c == [0, 0, 0] {
                c = palette_get(&self.light.palette, hw, 0);
            }
            if c == [0, 0, 0] {
                c = [124, 108, 255];
            }
            self.light.color = c;
            self.light.hex = widgets::hex_string(c);
        }
        self.light.dirty = true;
        self.last_debounce = std::time::Instant::now();
    }
}

fn effect_tile(ui: &mut Ui, hw: u8, name: &str, sub: &str, selected: bool, dot: [f32; 3], width: f32, zh: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 62.0), Sense::click());
    let hover = resp.hovered();
    let p = ui.painter();
    let (fill, stroke) = if selected {
        (theme::accent_soft(), theme::accent())
    } else if hover {
        (theme::card3(), theme::border_hi())
    } else {
        (theme::card2(), theme::border())
    };
    p.rect(rect, CornerRadius::same(12), fill, Stroke::new(if selected { 1.5 } else { 1.0 }, stroke), StrokeKind::Inside);
    let dot_c = Color32::from_rgb((dot[0]) as u8, (dot[1]) as u8, (dot[2]) as u8);
    let dot_pos = Pos2::new(rect.right() - 16.0, rect.top() + 16.0);
    p.circle_filled(dot_pos, 8.0, Color32::from_rgba_unmultiplied(dot_c.r(), dot_c.g(), dot_c.b(), 36));
    p.circle_filled(dot_pos, 4.0, dot_c);
    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 19.0), Align2::LEFT_CENTER, name, theme::semibold(13.0), if selected { theme::text() } else { theme::text() });
    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 41.0), Align2::LEFT_CENTER, sub, theme::body(10.5), if selected { theme::accent_text() } else { theme::faint() });
    if selected {
        p.circle_filled(Pos2::new(rect.left() + 8.0, rect.center().y), 2.5, theme::accent2());
    }
    if hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let _ = (hw, zh);
    resp
}
