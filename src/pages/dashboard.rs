use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::{App, Page};
use crate::device::worker::{Request, ToastKind};
use crate::model::{effect_def, effect_name, Connection};
use crate::pages::{fw_text, offline_banner};
use crate::theme;
use crate::widgets::{self, Icon};

impl App {
    pub fn ui_dashboard(&mut self, ui: &mut Ui) {
        offline_banner(self, ui);
        let zh = self.zh;
        let width = ui.available_width();
        let colors = self.preview_colors(self.time);

        // ── hero ─────────────────────────────────────────────
        egui::Frame::new()
            .fill(theme::card())
            .stroke(Stroke::new(1.0, theme::border()))
            .corner_radius(CornerRadius::same(20))
            .inner_margin(Margin::same(22))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let left_w = 330.0f32.min(width * 0.34);
                    ui.vertical(|ui| {
                        ui.set_width(left_w);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("AULA F87 PRO").font(theme::bold(24.0)).color(theme::text()));
                        });
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(if zh {
                                "87 键 TKL · RGB 机械键盘 · 板载配置"
                            } else {
                                "87-key TKL · RGB mechanical board · on-board memory"
                            })
                            .font(theme::body(12.0))
                            .color(theme::dim()),
                        );
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if self.connected() {
                                let wired = self.state.is_wired();
                                let (label, bg) = if wired {
                                    (if zh { "USB 已连接" } else { "USB connected" }, theme::pill_bg(theme::good()))
                                } else {
                                    (if zh { "2.4G 已连接" } else { "2.4G connected" }, theme::pill_bg(theme::accent2()))
                                };
                                widgets::pill(ui, label, theme::good(), bg);
                            } else {
                                widgets::pill(ui, if zh { "未连接" } else { "Disconnected" }, theme::dim(), theme::card2());
                            }
                            widgets::pill(ui, if zh { "固件 0x24" } else { "Firmware 0x24" }, theme::dim(), theme::card2());
                            if let Some(b) = self.state.info.battery {
                                let txt = if self.state.info.charging {
                                    format!("{} {b}%", if zh { "充电" } else { "Charging" })
                                } else {
                                    format!("{b}%")
                                };
                                widgets::pill(ui, &txt, theme::accent2(), theme::pill_bg(theme::accent2()));
                            }
                        });
                        ui.add_space(14.0);
                        let (eff, bright, speed, mode_txt) = if self.light.effect == 0 {
                            (if zh { "关闭" } else { "Off" }.to_string(), 0, 0, String::new())
                        } else if self.light.effect == crate::model::EFFECT_CUSTOM {
                            (effect_name(self.light.effect, zh), 4, 0, String::new())
                        } else {
                            let def = effect_def(self.light.effect);
                            let rainbow = self.light.rainbow || def.map(|d| !d.color).unwrap_or(false);
                            (
                                effect_name(self.light.effect, zh),
                                self.light.brightness,
                                self.light.speed,
                                if rainbow {
                                    if zh { "混彩" } else { "Rainbow" }.to_string()
                                } else {
                                    if zh { "单色" } else { "Single colour" }.to_string()
                                },
                            )
                        };
                        widgets::status_row(ui, if zh { "当前灯效" } else { "Effect" }, &eff, Some(theme::accent2()));
                        let bs = if mode_txt.is_empty() {
                            format!("{bright} / {speed}")
                        } else {
                            format!("{bright} / {speed}  ·  {mode_txt}")
                        };
                        widgets::status_row(ui, if zh { "亮度 / 速度" } else { "Brightness / speed" }, &bs, None);
                        widgets::status_row(
                            ui,
                            if zh { "连接方式" } else { "Connection" },
                            match self.state.info.connection {
                                Some(Connection::Wired) => if zh { "USB 数据线" } else { "USB cable" },
                                Some(Connection::Wireless) => "2.4G",
                                None => "—",
                            },
                            None,
                        );
                        ui.add_space(12.0);
                        let bw = (left_w - 10.0).max(160.0);
                        ui.horizontal(|ui| {
                            if widgets::gradient_button(ui, if zh { "调整灯光" } else { "Lighting" }, true, bw * 0.54).clicked() {
                                self.page = Page::Lighting;
                            }
                            if widgets::ghost_button(ui, if zh { "逐键上色" } else { "Per-key" }, true, false, bw * 0.42).clicked() {
                                self.page = Page::PerKey;
                            }
                        });
                    });
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.with_layout(Layout::top_down(Align::Center), |ui| {
                            let kbw = (width - left_w - 90.0).max(330.0).min(620.0);
                            widgets::keyboard(ui, kbw, &colors, None, &[], false);
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(if zh {
                                    "实时预览 · 与键盘上的灯效同步模拟"
                                } else {
                                    "Live preview · mirrors the effect on the keyboard"
                                })
                                .font(theme::body(11.0))
                                .color(theme::faint()),
                            );
                        });
                    });
                });
            });
        ui.add_space(14.0);

        // ── quick cards ───────────────────────────────────────
        let gap = 12.0;
        let col_w = ((width - gap * 2.0 - 10.0) / 3.0).max(180.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            // effect card
            egui::Frame::new()
                .fill(theme::card())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w - 38.0);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(9), theme::accent_soft());
                            widgets::draw_icon(ui.painter(), r.shrink(6.0), Icon::Light, theme::accent());
                            ui.label(egui::RichText::new(if zh { "当前灯效" } else { "Current effect" }).font(theme::body(12.0)).color(theme::dim()));
                        });
                        ui.add_space(8.0);
                        let name = effect_name(self.light.effect, zh);
                        ui.label(egui::RichText::new(name).font(theme::bold(18.0)).color(theme::text()));
                        ui.add_space(2.0);
                        let sw = self.light.color;
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(4), theme::rgb(sw));
                            let desc = if self.light.rainbow {
                                if zh { "混彩流动" } else { "Rainbow" }.to_string()
                            } else {
                                widgets::hex_string(sw)
                            };
                            ui.label(egui::RichText::new(desc).font(theme::body(11.5)).color(theme::dim()));
                        });
                    });
                });
            // music card
            egui::Frame::new()
                .fill(theme::card())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w - 38.0);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(9), theme::pill_bg(theme::accent2()));
                            widgets::draw_icon(ui.painter(), r.shrink(6.0), Icon::Music, theme::accent2());
                            ui.label(egui::RichText::new(if zh { "音乐律动" } else { "Music sync" }).font(theme::body(12.0)).color(theme::dim()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let on = self.music_running();
                                widgets::pill(
                                    ui,
                                    if on { if zh { "运行中" } else { "Live" } } else { if zh { "已停止" } else { "Idle" } },
                                    if on { theme::accent2() } else { theme::dim() },
                                    theme::card2(),
                                );
                            });
                        });
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(if zh { "随系统声音起舞" } else { "Follows your speakers" }).font(theme::bold(17.0)).color(theme::text()));
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new(self.music_style.zh_or_en(zh)).font(theme::body(11.5)).color(theme::dim()));
                    });
                });
            // profiles card
            egui::Frame::new()
                .fill(theme::card())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(col_w - 38.0);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(9), theme::pill_bg(theme::pink()));
                            widgets::draw_icon(ui.painter(), r.shrink(6.0), Icon::Profile, theme::pink());
                            ui.label(egui::RichText::new(if zh { "配置档案" } else { "Profiles" }).font(theme::body(12.0)).color(theme::dim()));
                        });
                        ui.add_space(8.0);
                        let profile_text = if zh {
                            format!("{} 个本地档案", self.profiles.len())
                        } else {
                            format!("{} local profiles", self.profiles.len())
                        };
                        ui.label(egui::RichText::new(profile_text).font(theme::bold(17.0)).color(theme::text()));
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new(if zh { "备份与迁移整套键盘配置" } else { "Back up and move whole keyboard setups" }).font(theme::body(11.5)).color(theme::dim()));
                    });
                });
        });
        ui.add_space(14.0);

        // ── quick tiles ───────────────────────────────────────
        ui.label(egui::RichText::new(if zh { "快捷入口" } else { "Shortcuts" }).font(theme::semibold(14.0)).color(theme::text()));
        ui.add_space(2.0);
        let tiles: [(Icon, &str, &str, Page); 6] = [
            (Icon::Light, "灯光效果", "Lighting", Page::Lighting),
            (Icon::Palette, "逐键灯效", "Per-key colours", Page::PerKey),
            (Icon::Keymap, "按键映射", "Key remapping", Page::Keymap),
            (Icon::Macro, "宏编辑", "Macros", Page::Macro),
            (Icon::Music, "音乐律动", "Music sync", Page::Music),
            (Icon::Profile, "配置档案", "Profiles", Page::Profiles),
        ];
        let tile_w = ((width - gap * 2.0 - 10.0) / 3.0).max(180.0);
        for chunk in tiles.chunks(3) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (icon, zh_t, en_t, page) in chunk {
                    let title = if zh { *zh_t } else { *en_t };
                    let sub = match page {
                        Page::Lighting => if zh { "15 种硬件灯效 · 亮度/速度/色彩" } else { "15 hardware effects · colour, speed" },
                        Page::PerKey => if zh { "87 键独立 LED 着色" } else { "Paint 87 individual LEDs" },
                        Page::Keymap => if zh { "基础 / FN1 / FN2 / Tap 四层" } else { "Base / FN1 / FN2 / Tap layers" },
                        Page::Macro => if zh { "按键与延时时间线编辑" } else { "Key + delay timeline editor" },
                        Page::Music => if zh { "WASAPI 环回采集 · FFT 频谱" } else { "WASAPI loopback · FFT spectrum" },
                        _ => if zh { "整套配置的保存与恢复" } else { "Save and restore full setups" },
                    };
                    if action_tile(ui, *icon, title, sub, tile_w - 2.0).clicked() {
                        self.page = *page;
                        self.keymap.listening = false;
                        self.macros.listening = false;
                        self.save_settings();
                    }
                }
            });
            ui.add_space(4.0);
        }

        // ── status strip ──────────────────────────────────────
        ui.add_space(10.0);
        let notes = if zh {
            vec![
                "固件更新与云端同步属于厂商在线服务，本应用只接管本地 HID 配置通道。",
                "修改会直接写入键盘板载存储；写前校验，写后读回确认。",
            ]
        } else {
            vec![
                "Firmware updates and cloud sync belong to the vendor's online service; this app controls the local HID channel only.",
                "Changes are written to on-board memory with validation and read-back checks.",
            ]
        };
        for n in notes {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                widgets::draw_icon(ui.painter(), r, Icon::Info, theme::faint());
                ui.label(egui::RichText::new(n).font(theme::body(11.0)).color(theme::faint()));
            });
        }
    }
}

impl crate::audio::MusicStyle {
    pub fn zh_or_en(self, zh: bool) -> &'static str {
        if zh { self.zh() } else { self.en() }
    }
}

fn action_tile(ui: &mut Ui, icon: Icon, title: &str, sub: &str, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 74.0), Sense::click());
    let hover = resp.hovered();
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(14),
        if hover { theme::card3() } else { theme::card() },
        Stroke::new(1.0, if hover { theme::border_hi() } else { theme::border() }),
        StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(Pos2::new(rect.left() + 32.0, rect.center().y), Vec2::splat(34.0));
    p.rect_filled(icon_rect, CornerRadius::same(10), if hover { theme::accent_soft() } else { theme::card2() });
    widgets::draw_icon(p, icon_rect.shrink(8.0), icon, if hover { theme::accent2() } else { theme::accent() });
    p.text(
        Pos2::new(rect.left() + 58.0, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        title,
        theme::semibold(14.0),
        theme::text(),
    );
    p.text(
        Pos2::new(rect.left() + 58.0, rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        sub,
        theme::body(11.0),
        theme::dim(),
    );
    if hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
