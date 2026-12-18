use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::App;
use crate::device::worker::{Request, ToastKind};
use crate::model::{macro_summary, usage_name, Macro, MacroStep};
use crate::pages::offline_banner;
use crate::theme;
use crate::widgets;

impl App {
    pub fn ui_macro(&mut self, ui: &mut Ui) {
        offline_banner(self, ui);
        let zh = self.zh;
        let width = ui.available_width();
        if self.connected() && !self.state.is_wired() {
            egui::Frame::new()
                .fill(theme::info_bg())
                .stroke(Stroke::new(1.0, theme::accent().gamma_multiply(0.4)))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(if zh {
                            "宏写入需要 USB 有线连接；2.4G 模式下可在本地录制和编辑，连接数据线后再写入。"
                        } else {
                            "Macro writing needs the USB cable. Over 2.4G you can record and edit locally, then write once wired."
                        })
                        .font(theme::body(12.0))
                        .color(theme::accent2()),
                    );
                });
            ui.add_space(8.0);
        }
        if self.macros.selected >= self.macros.macros.len() {
            self.macros.selected = self.macros.macros.len().saturating_sub(1);
        }

        let gap = 12.0;
        let left_w = 292.0f32;
        let right_w = (width - left_w - gap).max(320.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            // ── list ──
            ui.vertical(|ui| {
                ui.set_width(left_w);
                widgets::card(ui, |ui| {
                    ui.set_width(left_w - 36.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if zh { "宏列表" } else { "Macros" }).font(theme::semibold(14.0)).color(theme::text()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            widgets::pill(ui, &format!("{} / 32", self.macros.macros.len()), theme::dim(), theme::card2());
                        });
                    });
                    ui.add_space(6.0);
                    {
                        let mut select: Option<usize> = None;
                        let mut delete: Option<usize> = None;
                        for (i, m) in self.macros.macros.iter().enumerate() {
                            let selected = self.macros.selected == i;
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::click());
                            let hover = resp.hovered();
                            let p = ui.painter();
                            p.rect(
                                rect,
                                CornerRadius::same(10),
                                if selected { theme::accent_soft() } else if hover { theme::card3() } else { theme::card2() },
                                Stroke::new(1.0, if selected { theme::accent() } else { theme::border() }),
                                StrokeKind::Inside,
                            );
                            let name = if m.name.is_empty() { if zh { "未命名宏" } else { "Untitled" } } else { &m.name };
                            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 18.0), Align2::LEFT_CENTER, name, theme::semibold(13.0), theme::text());
                            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 36.0), Align2::LEFT_CENTER, macro_summary(m, zh), theme::body(10.5), theme::dim());
                            let del_rect = Rect::from_center_size(Pos2::new(rect.right() - 20.0, rect.center().y), Vec2::splat(24.0));
                            let del_resp = ui.interact(del_rect, ui.id().with(("mac_del", i)), Sense::click());
                            if del_resp.hovered() {
                                p.rect_filled(del_rect, CornerRadius::same(6), theme::card());
                            }
                            widgets::draw_icon(&p, del_rect.shrink(4.0), widgets::Icon::Trash, if del_resp.hovered() { theme::bad() } else { theme::faint() });
                            if del_resp.clicked() {
                                delete = Some(i);
                            } else if resp.clicked() {
                                select = Some(i);
                            }
                        }
                        if let Some(i) = select {
                            self.macros.selected = i;
                            self.macros.rec_last = None;
                        }
                        if let Some(i) = delete {
                            self.macros.macros.remove(i);
                            self.macros.dirty = true;
                            self.macros.selected = self.macros.selected.min(self.macros.macros.len().saturating_sub(1));
                        }
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if widgets::ghost_button(ui, if zh { "+ 新建宏" } else { "+ New macro" }, self.macros.macros.len() < 32, false, 132.0).clicked() {
                            let n = self.macros.macros.len() + 1;
                            self.macros.macros.push(Macro {
                                name: if zh { format!("宏 {n}") } else { format!("Macro {n}") },
                                steps: Vec::new(),
                            });
                            self.macros.selected = self.macros.macros.len() - 1;
                            self.macros.dirty = true;
                        }
                        if widgets::ghost_button(ui, if zh { "全部写入" } else { "Write all" }, self.connected() && self.state.is_wired(), false, 108.0).clicked() {
                            self.write_macros();
                        }
                    });
                });
            });

            // ── editor ──
            ui.vertical(|ui| {
                ui.set_width(right_w - 2.0);
                widgets::card(ui, |ui| {
                    ui.set_width(right_w - 38.0);
                    let Some(idx) = self.macros.macros.get(self.macros.selected).map(|_| self.macros.selected) else {
                        widgets::card_title(ui, if zh { "宏编辑" } else { "Macro editor" }, "");
                        ui.label(egui::RichText::new(if zh { "当前没有宏。点击左侧「新建宏」开始。" } else { "No macros yet. Click New macro on the left." }).font(theme::body(12.5)).color(theme::dim()));
                        return;
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if zh { "名称" } else { "Name" }).font(theme::body(12.0)).color(theme::dim()));
                        let mut name = self.macros.macros[idx].name.clone();
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut name)
                                .desired_width(220.0)
                                .font(theme::body(13.0))
                                .margin(Margin::symmetric(8, 6)),
                        );
                        if r.changed() {
                            self.macros.macros[idx].name = name;
                            self.macros.dirty = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.macros.recording {
                                if widgets::ghost_button(ui, if zh { "■ 停止录制" } else { "■ Stop" }, true, true, 124.0).clicked() {
                                    self.macros.recording = false;
                                }
                                widgets::pill(ui, if zh { "录制中" } else { "Recording" }, theme::bad(), theme::pill_bg(theme::bad()));
                            } else if widgets::ghost_button(ui, if zh { "● 开始录制" } else { "● Record" }, true, false, 124.0).clicked() {
                                self.macros.recording = true;
                                self.macros.rec_start = Some(std::time::Instant::now());
                                self.macros.rec_last = Some(std::time::Instant::now());
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if widgets::ghost_button(ui, if self.macros.listening { if zh { "请按键…（点击取消）" } else { "Press a key… (cancel)" } } else if zh { "添加按键" } else { "Add key" }, true, self.macros.listening, 150.0).clicked() {
                            self.macros.listening = !self.macros.listening;
                        }
                        if widgets::ghost_button(ui, if zh { "清空步骤" } else { "Clear steps" }, !self.macros.macros[idx].steps.is_empty(), false, 110.0).clicked() {
                            self.macros.macros[idx].steps.clear();
                            self.macros.dirty = true;
                        }
                        ui.label(
                            egui::RichText::new(if zh {
                                "录制会记录按下/抬起与时间间隔；双击延时数值可修改。"
                            } else {
                                "Recording captures press/release and timing; delay fields are editable."
                            })
                            .font(theme::body(10.5))
                            .color(theme::faint()),
                        );
                    });
                    ui.add_space(6.0);
                    widgets::hline(ui);
                    ui.add_space(4.0);
                    let steps_len = self.macros.macros[idx].steps.len();
                    if steps_len == 0 {
                        ui.add_space(16.0);
                        ui.vertical_centered(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(12), theme::card2());
                            widgets::draw_icon(ui.painter(), r.shrink(10.0), widgets::Icon::Record, theme::faint());
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(if zh { "还没有步骤" } else { "No steps yet" }).font(theme::semibold(13.5)).color(theme::dim()));
                            ui.label(egui::RichText::new(if zh { "点击「开始录制」在键盘上输入按键序列，或使用「添加按键」。" } else { "Press Record and type on the keyboard, or use Add key." }).font(theme::body(11.5)).color(theme::faint()));
                        });
                    } else {
                        {
                            let mut delete: Option<usize> = None;
                            let mut changes: Vec<(usize, u32)> = Vec::new();
                            for (si, step) in self.macros.macros[idx].steps.iter().enumerate() {
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
                                let d = step.delay_ms as f32;
                                let mut delay = d;
                                let delay_rect = Rect::from_min_size(Pos2::new(rect.left() + 38.0, rect.top() + 5.0), Vec2::new(74.0, 24.0));
                                let p = ui.painter().clone();
                                p.rect(rect, CornerRadius::same(8), if si % 2 == 0 { theme::card2() } else { theme::card() }, Stroke::NONE, StrokeKind::Inside);
                                p.text(Pos2::new(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, format!("{:02}", si + 1), theme::body(11.0), theme::faint());
                                ui.put(delay_rect, egui::DragValue::new(&mut delay).speed(1.0).range(0.0..=60000.0).suffix(" ms"));
                                if (delay.round() as u32) != step.delay_ms {
                                    changes.push((si, delay.round() as u32));
                                }
                                p.text(Pos2::new(rect.left() + 128.0, rect.center().y), Align2::LEFT_CENTER, macro_step_desc(step, zh), theme::body(12.0), theme::text());
                                let del_rect = Rect::from_center_size(Pos2::new(rect.right() - 20.0, rect.center().y), Vec2::splat(22.0));
                                let del_resp = ui.interact(del_rect, ui.id().with(("step_del", idx, si)), Sense::click());
                                if del_resp.hovered() {
                                    p.rect_filled(del_rect, CornerRadius::same(5), theme::card());
                                }
                                widgets::draw_icon(&p, del_rect.shrink(4.0), widgets::Icon::Trash, if del_resp.hovered() { theme::bad() } else { theme::faint() });
                                if del_resp.clicked() {
                                    delete = Some(si);
                                }
                            }
                            for (si, d) in changes {
                                if let Some(s) = self.macros.macros[idx].steps.get_mut(si) {
                                    s.delay_ms = d;
                                    self.macros.dirty = true;
                                }
                            }
                            if let Some(si) = delete {
                                self.macros.macros[idx].steps.remove(si);
                                self.macros.dirty = true;
                            }
                        }
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let can = self.connected() && self.state.is_wired() && self.macros.dirty;
                        if widgets::gradient_button(ui, if zh { "写入宏到键盘" } else { "Write macros" }, can, 170.0).clicked() {
                            self.write_macros();
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.macros.dirty {
                                widgets::pill(ui, if zh { "未写入" } else { "Unsaved" }, theme::warn(), theme::pill_bg(theme::warn()));
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(if zh {
                            "宏缓冲区 4096 字节：头部为记录偏移表，每条记录含 UTF-16 名称与 4 字节事件（延时 + 类型 + 码值 + 按下标志）。"
                        } else {
                            "Macro buffer is 4096 bytes: an offset table, UTF-16 names and 4-byte events (delay + kind + code + pressed)."
                        })
                        .font(theme::body(10.5))
                        .color(theme::faint()),
                    );
                });
            });
        });
    }

    pub fn write_macros(&mut self) {
        if !self.connected() {
            self.toast(ToastKind::Error, self.t("设备未连接", "Device is not connected"));
            return;
        }
        if !self.state.is_wired() {
            self.toast(ToastKind::Error, self.t("宏写入需要 USB 有线连接", "Macro writing needs the USB cable"));
            return;
        }
        let macros = self.macros.macros.clone();
        self.send(Request::WriteMacros { macros });
        self.macros.dirty = false;
    }
}

pub fn macro_step_desc(s: &MacroStep, zh: bool) -> String {
    match s.kind {
        1 => {
            let name = usage_name(s.code);
            if s.code >= 0xE0 && s.code <= 0xE7 {
                let m = if zh { "修饰键" } else { "Modifier" };
                format!("{m} {name} {}", if s.pressed { if zh { "按下" } else { "down" } } else { if zh { "抬起" } else { "up" } })
            } else {
                format!("{name} {}", if s.pressed { if zh { "按下" } else { "down" } } else { if zh { "抬起" } else { "up" } })
            }
        }
        2 => format!("{} {}", if zh { "鼠标键" } else { "Mouse button" }, s.code),
        3 => format!("X {} {}", s.code as i8, if zh { "移动" } else { "move" }),
        4 => format!("Y {} {}", s.code as i8, if zh { "移动" } else { "move" }),
        5 => format!("{} {}", if zh { "滚轮" } else { "Wheel" }, s.code as i8),
        _ => format!("{} 0x{:02X}", if zh { "事件" } else { "Event" }, s.code),
    }
}
