use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::App;
use crate::data::KEYS;
use crate::device::worker::{Request, ToastKind};
use crate::model::{
    mods_text, usage_name, Action, CONSUMER_KEYS, LIGHT_KEYS, MOUSE_BUTTONS, SYSTEM_KEYS,
    USAGE_KEYS,
};
use crate::pages::offline_banner;
use crate::theme;
use crate::widgets;

const LAYER_NAMES_ZH: [&str; 4] = ["默认层", "FN1 层", "FN2 层", "Tap 层"];
const LAYER_NAMES_EN: [&str; 4] = ["Base", "FN1", "FN2", "Tap"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Disabled = 0,
    Key = 1,
    Consumer = 2,
    Macro = 3,
    Mouse = 4,
    System = 5,
    Light = 6,
    Raw = 7,
}

impl App {
    pub fn ui_keymap(&mut self, ui: &mut Ui) {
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
                            "2.4G 模式：可查看与编辑本地按键层，写入改键需要连接 USB 数据线。"
                        } else {
                            "2.4G mode: layers can be viewed and edited locally; writing keymaps needs the USB cable."
                        })
                        .font(theme::body(12.0))
                        .color(theme::accent2()),
                    );
                });
            ui.add_space(8.0);
        }

        // layer tabs
        widgets::card(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(if zh { "按键层" } else { "Layer" }).font(theme::semibold(13.5)).color(theme::text()));
                ui.add_space(8.0);
                for i in 0..4 {
                    let label = if zh { LAYER_NAMES_ZH[i] } else { LAYER_NAMES_EN[i] };
                    let selected = self.keymap.active == i;
                    let dirty = self.keymap.dirty[i];
                    let text = if dirty { format!("{label} ●") } else { label.to_string() };
                    if widgets::ghost_button(ui, &text, true, selected, 96.0).clicked() {
                        self.keymap.active = i;
                        self.keymap.listening = false;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::ghost_button(ui, if zh { "撤销" } else { "Undo" }, !self.keymap.undo.is_empty(), false, 76.0).clicked() {
                        if let Some((layer, codes)) = self.keymap.undo.pop() {
                            if layer < self.keymap.layers.len() {
                                self.keymap.layers[layer] = codes;
                                self.keymap.dirty[layer] = true;
                            }
                        }
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(if zh {
                    "点击键盘选择按键，在右侧指派功能；修改后点击「写入键盘」保存到板载存储。"
                } else {
                    "Pick a key on the board, assign its function on the right, then Write to keyboard."
                })
                .font(theme::body(11.0))
                .color(theme::faint()),
            );
        });
        ui.add_space(12.0);

        let gap = 12.0;
        let right_w = 340.0f32;
        let left_w = (width - right_w - gap).max(320.0);
        let default = crate::model::default_layers();
        let active = self.keymap.active;
        let layer = self.keymap.layers.get(active).cloned().unwrap_or_else(|| default[active].clone());
        let marks: Vec<u8> = KEYS
            .iter()
            .filter(|k| layer.get(k.led as usize).copied().unwrap_or(0) != default[active].get(k.led as usize).copied().unwrap_or(0))
            .map(|k| k.led)
            .collect();
        let colors = vec![[0.0f32; 3]; 126];

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(left_w - 36.0);
                    ui.vertical_centered(|ui| {
                        let kbw = (left_w - 70.0).clamp(360.0, 820.0);
                        let kb = widgets::keyboard(ui, kbw, &colors, self.keymap.selected, &marks, true);
                        if let Some(led) = kb.clicked {
                            self.keymap.selected = Some(led);
                            self.keymap.listening = false;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let modified = marks.len();
                        ui.label(
                            egui::RichText::new(if zh {
                                format!("本层共 {} 个按键 · {} 处与出厂不同", KEYS.len(), modified)
                            } else {
                                format!("{} keys · {} differ from factory", KEYS.len(), modified)
                            })
                            .font(theme::body(11.0))
                            .color(theme::dim()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            widgets::pill(ui, if zh { "黄色圆点 = 已修改" } else { "Yellow dot = modified" }, theme::warn(), theme::pill_bg(theme::warn()));
                        });
                    });
                });
            });

            ui.allocate_ui_with_layout(Vec2::new(right_w - 2.0, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(right_w - 38.0);
                    let Some(led) = self.keymap.selected else {
                        widgets::card_title(ui, if zh { "按键指派" } else { "Key assignment" }, "");
                        ui.label(
                            egui::RichText::new(if zh { "请先选择键盘上的一个按键。" } else { "Select a key on the board first." })
                                .font(theme::body(12.0))
                                .color(theme::dim()),
                        );
                        return;
                    };
                    let key = KEYS.iter().find(|k| k.led == led);
                    let label = key.map(|k| k.label).unwrap_or("?");
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(label).font(theme::bold(20.0)).color(theme::text()));
                        widgets::pill(ui, &format!("LED {led}"), theme::dim(), theme::card2());
                    });
                    ui.add_space(4.0);
                    let protected = active == 0 && led == 59;
                    if protected {
                        ui.label(
                            egui::RichText::new(if zh {
                                "Fn 键受保护：它是 Fn+Esc 复位路径的一部分，不能改派。"
                            } else {
                                "The Fn key is protected: it is part of the Fn+Esc recovery path."
                            })
                            .font(theme::body(11.5))
                            .color(theme::warn()),
                        );
                        return;
                    }
                    let mut code = layer.get(led as usize).copied().unwrap_or(0);
                    let orig_code = code;
                    let action = Action::decode(code);
                    widgets::card_title(
                        ui,
                        if zh { "当前功能" } else { "Current action" },
                        &action_summary(&action, zh, &self.macros.macros),
                    );
                    ui.add_space(2.0);

                    // kind selector
                    let kinds: [(Kind, &str, &str); 7] = [
                        (Kind::Key, "按键/组合", "Key/Combo"),
                        (Kind::Consumer, "多媒体", "Media"),
                        (Kind::Macro, "宏", "Macro"),
                        (Kind::Mouse, "鼠标", "Mouse"),
                        (Kind::Light, "灯光", "Lighting"),
                        (Kind::System, "系统", "System"),
                        (Kind::Disabled, "禁用", "Disable"),
                    ];
                    let mut kind_clicked = false;
                    ui.horizontal_wrapped(|ui| {
                        for (kind, z, e) in kinds {
                            let cur = action_kind(&action) == kind;
                            if widgets::ghost_button(ui, if zh { z } else { e }, true, cur, 96.0).clicked() && !cur {
                                kind_clicked = true;
                                code = match kind {
                                    Kind::Key => Action::Key { mods: 0, k1: 0x04, k2: 0 }.encode(),
                                    Kind::Consumer => Action::Consumer(0x00CD).encode(),
                                    Kind::Macro => Action::Macro { mode: 1, count: 1, index: 0 }.encode(),
                                    Kind::Mouse => Action::MouseClick(1).encode(),
                                    Kind::Light => Action::Light { field: 3, dir: 1, target: 0 }.encode(),
                                    Kind::System => Action::System(1).encode(),
                                    Kind::Disabled => Action::Disabled.encode(),
                                    Kind::Raw => Action::Raw(0).encode(),
                                };
                            }
                        }
                    });
                    ui.add_space(8.0);
                    let mut new_action = Action::decode(code);
                    let mut changed = false;
                    match new_action.clone() {
                        Action::Disabled => {
                            ui.label(egui::RichText::new(if zh { "此键不发送任何按键。" } else { "This key sends nothing." }).font(theme::body(12.0)).color(theme::dim()));
                        }
                        Action::Key { mut mods, mut k1, mut k2 } => {
                            ui.label(egui::RichText::new(if zh { "修饰键" } else { "Modifiers" }).font(theme::body(12.0)).color(theme::dim()));
                            ui.horizontal_wrapped(|ui| {
                                for (bit, name) in [(0x01u8, "Ctrl"), (0x02, "Shift"), (0x04, "Alt"), (0x08, "Win")] {
                                    let on = mods & bit != 0;
                                    if widgets::ghost_button(ui, name, true, on, 60.0).clicked() {
                                        mods ^= bit;
                                        changed = true;
                                    }
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(if zh { "主键" } else { "Key" }).font(theme::body(12.0)).color(theme::dim()));
                                egui::ComboBox::from_id_salt("km_k1")
                                    .selected_text(if k1 == 0 { if zh { "无" } else { "None" }.to_string() } else { usage_name(k1) })
                                    .width(120.0)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut k1, 0, if zh { "无" } else { "None" });
                                        for (u, n) in USAGE_KEYS {
                                            ui.selectable_value(&mut k1, *u, *n);
                                        }
                                    });
                                ui.label(egui::RichText::new(if zh { "组合键" } else { "Combo" }).font(theme::body(12.0)).color(theme::dim()));
                                egui::ComboBox::from_id_salt("km_k2")
                                    .selected_text(if k2 == 0 { if zh { "无" } else { "None" }.to_string() } else { usage_name(k2) })
                                    .width(110.0)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut k2, 0, if zh { "无" } else { "None" });
                                        for (u, n) in USAGE_KEYS {
                                            ui.selectable_value(&mut k2, *u, *n);
                                        }
                                    });
                            });
                            ui.add_space(4.0);
                            let listening = self.keymap.listening;
                            if widgets::ghost_button(ui, if listening { if zh { "请按键…（点击取消）" } else { "Press a key… (click to cancel)" } } else if zh { "捕获按键" } else { "Capture key" }, true, listening, 280.0).clicked() {
                                self.keymap.listening = !listening;
                            }
                            if listening {
                                ui.label(egui::RichText::new(if zh { "按下目标键；按住 Ctrl/Shift/Alt 可录制组合。" } else { "Press a key; hold Ctrl/Shift/Alt for combinations." }).font(theme::body(11.0)).color(theme::accent2()));
                            }
                            new_action = Action::Key { mods, k1, k2 };
                        }
                        Action::Consumer(mut u) => {
                            ui.label(egui::RichText::new(if zh { "多媒体功能" } else { "Media function" }).font(theme::body(12.0)).color(theme::dim()));
                            egui::ComboBox::from_id_salt("km_consumer")
                                .selected_text(format!("{u:#06X}"))
                                .width(280.0)
                                .show_ui(ui, |ui| {
                                    for (c, z, e) in CONSUMER_KEYS {
                                        ui.selectable_value(&mut u, *c, format!("{}  ·  {c:#06X}", if zh { z } else { e }));
                                    }
                                });
                            new_action = Action::Consumer(u);
                        }
                        Action::Macro { mut mode, mut count, mut index } => {
                            if self.macros.macros.is_empty() {
                                ui.label(egui::RichText::new(if zh { "还没有宏。请先到「宏编辑」页面创建并写入。" } else { "No macros yet. Create and write one on the Macros page first." }).font(theme::body(12.0)).color(theme::warn()));
                            } else {
                                ui.label(egui::RichText::new(if zh { "宏" } else { "Macro" }).font(theme::body(12.0)).color(theme::dim()));
                                let names: Vec<String> = self.macros.macros.iter().enumerate().map(|(i, m)| format!("{} · {}", i + 1, if m.name.is_empty() { if zh { "未命名宏" } else { "Untitled" } } else { &m.name })).collect();
                                egui::ComboBox::from_id_salt("km_macro")
                                    .selected_text(names.get(index as usize).cloned().unwrap_or_default())
                                    .width(280.0)
                                    .show_ui(ui, |ui| {
                                        for (i, n) in names.iter().enumerate() {
                                            ui.selectable_value(&mut index, i as u8, n);
                                        }
                                    });
                                ui.add_space(6.0);
                                ui.label(egui::RichText::new(if zh { "触发方式" } else { "Trigger mode" }).font(theme::body(12.0)).color(theme::dim()));
                                ui.horizontal(|ui| {
                                    for (m, z, e) in [(1u8, "执行次数", "Repeat"), (2, "按住循环", "While held"), (4, "直到任意键", "Until key")] {
                                        if widgets::ghost_button(ui, if zh { z } else { e }, true, mode == m, 92.0).clicked() {
                                            mode = m;
                                        }
                                    }
                                });
                                if mode == 1 {
                                    let mut c = count as f32;
                                    if widgets::slider(ui, &mut c, 1.0, 20.0, 240.0) {
                                        count = c.round().clamp(1.0, 20.0) as u8;
                                    }
                                    ui.label(egui::RichText::new(format!("{}: {}", if zh { "执行次数" } else { "Repeat count" }, count)).font(theme::body(12.0)).color(theme::dim()));
                                }
                                new_action = Action::Macro { mode, count, index };
                            }
                        }
                        Action::MouseClick(_) | Action::MouseWheelUp | Action::MouseWheelDown => {
                            ui.label(egui::RichText::new(if zh { "鼠标功能" } else { "Mouse function" }).font(theme::body(12.0)).color(theme::dim()));
                            ui.horizontal_wrapped(|ui| {
                                for (b, z, e) in MOUSE_BUTTONS {
                                    if widgets::ghost_button(ui, if zh { z } else { e }, true, matches!(new_action, Action::MouseClick(x) if x == *b), 104.0).clicked() {
                                        new_action = Action::MouseClick(*b);
                                    }
                                }
                                if widgets::ghost_button(ui, if zh { "滚轮上" } else { "Wheel up" }, true, matches!(new_action, Action::MouseWheelUp), 84.0).clicked() {
                                    new_action = Action::MouseWheelUp;
                                }
                                if widgets::ghost_button(ui, if zh { "滚轮下" } else { "Wheel down" }, true, matches!(new_action, Action::MouseWheelDown), 84.0).clicked() {
                                    new_action = Action::MouseWheelDown;
                                }
                            });
                        }
                        Action::System(_) => {
                            ui.label(egui::RichText::new(if zh { "系统功能" } else { "System function" }).font(theme::body(12.0)).color(theme::dim()));
                            ui.horizontal_wrapped(|ui| {
                                for (id, z, e) in SYSTEM_KEYS {
                                    if widgets::ghost_button(ui, if zh { z } else { e }, true, matches!(new_action, Action::System(x) if x == *id), 120.0).clicked() {
                                        new_action = Action::System(*id);
                                    }
                                }
                            });
                        }
                        Action::Light { .. } => {
                            ui.label(egui::RichText::new(if zh { "灯光控制" } else { "Lighting control" }).font(theme::body(12.0)).color(theme::dim()));
                            ui.horizontal_wrapped(|ui| {
                                for (f, d, t, z, e) in LIGHT_KEYS {
                                    let cur = matches!(new_action, Action::Light { field, dir, target } if field == *f && dir == *d && target == *t);
                                    if widgets::ghost_button(ui, if zh { z } else { e }, true, cur, 110.0).clicked() {
                                        new_action = Action::Light { field: *f, dir: *d, target: *t };
                                    }
                                }
                            });
                        }
                        Action::Fn(_) => {
                            ui.label(egui::RichText::new(if zh { "Fn 功能键。" } else { "Function key." }).font(theme::body(12.0)).color(theme::dim()));
                        }
                        Action::Raw(v) => {
                            let b = v.to_le_bytes();
                            ui.label(egui::RichText::new(format!("原始代码：{:02X} {:02X} {:02X} {:02X}", b[0], b[1], b[2], b[3])).font(theme::body(12.5)).color(theme::dim()));
                        }
                    }
                    if let Action::Disabled = new_action {
                        // handled above
                    }
                    let new_code = new_action.encode();
                    if new_code != orig_code && (!matches!(action, Action::Raw(_)) || kind_clicked) {
                        push_undo(&mut self.keymap, active);
                        if let Some(layer) = self.keymap.layers.get_mut(active) {
                            layer[led as usize] = new_code;
                        }
                        self.keymap.dirty[active] = true;
                    }
                    let _ = changed;
                });
                ui.add_space(4.0);
                widgets::card(ui, |ui| {
                    ui.set_width(right_w - 38.0);
                    ui.horizontal(|ui| {
                        if widgets::ghost_button(ui, if zh { "复位此键" } else { "Reset key" }, true, false, 120.0).clicked() {
                            push_undo(&mut self.keymap, active);
                            if let Some(led) = self.keymap.selected {
                                if let Some(layer) = self.keymap.layers.get_mut(active) {
                                    layer[led as usize] = default[active].get(led as usize).copied().unwrap_or(0);
                                }
                                self.keymap.dirty[active] = true;
                            }
                        }
                        if widgets::ghost_button(ui, if zh { "恢复整层默认" } else { "Reset layer" }, true, false, 140.0).clicked() {
                            push_undo(&mut self.keymap, active);
                            if let Some(layer) = self.keymap.layers.get_mut(active) {
                                *layer = default[active].clone();
                            }
                            self.keymap.dirty[active] = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let can_write = self.connected() && self.state.is_wired() && self.keymap.dirty[active];
                    if widgets::gradient_button(ui, if zh { "写入本层" } else { "Write layer" }, can_write, 170.0).clicked() {
                        if let Some(codes) = self.keymap.layers.get(active).cloned() {
                            self.send(Request::WriteKeymap { layer: active, codes });
                            self.keymap.dirty[active] = false;
                        }
                    }
                    if widgets::ghost_button(ui, if zh { "重新读取" } else { "Reload" }, self.connected(), false, 110.0).clicked() {
                        self.keymap.dirty = [false; 4];
                        self.send(Request::Refresh);
                    }
                });
                ui.add_space(3.0);
                ui.label(
                    egui::RichText::new(if zh {
                        "写入前会校验层数据；按键代码格式 4 字节：类型 / 修饰 / 主键 / 扩展。"
                    } else {
                        "The layer is validated before writing. Code format: type / mods / key / extra."
                    })
                    .font(theme::body(10.5))
                    .color(theme::faint()),
                );
            });
        });
    }
}

fn push_undo(k: &mut crate::app::KeymapDraft, layer: usize) {
    if let Some(codes) = k.layers.get(layer).cloned() {
        k.undo.push((layer, codes));
        if k.undo.len() > 30 {
            k.undo.remove(0);
        }
    }
}

fn action_kind(a: &Action) -> Kind {
    match a {
        Action::Disabled => Kind::Disabled,
        Action::Key { .. } => Kind::Key,
        Action::Consumer(_) => Kind::Consumer,
        Action::Macro { .. } => Kind::Macro,
        Action::MouseClick(_) | Action::MouseWheelUp | Action::MouseWheelDown => Kind::Mouse,
        Action::System(_) => Kind::System,
        Action::Light { .. } => Kind::Light,
        Action::Fn(_) => Kind::Key,
        Action::Raw(_) => Kind::Raw,
    }
}

pub fn action_summary(a: &Action, zh: bool, macros: &[crate::model::Macro]) -> String {
    match a {
        Action::Disabled => if zh { "无功能 / 禁用".into() } else { "Disabled".into() },
        Action::Key { mods, k1, k2 } => {
            let mut parts = Vec::new();
            if *mods != 0 {
                parts.push(mods_text(*mods, zh));
            }
            if *k1 != 0 {
                parts.push(usage_name(*k1));
            }
            if *k2 != 0 {
                parts.push(usage_name(*k2));
            }
            if parts.is_empty() { if zh { "未指定".into() } else { "Unassigned".into() } } else { parts.join(" + ") }
        }
        Action::Consumer(u) => CONSUMER_KEYS
            .iter()
            .find(|(c, _, _)| c == u)
            .map(|(_, z, e)| if zh { (*z).to_string() } else { (*e).to_string() })
            .unwrap_or_else(|| format!("媒体 {u:#06X}")),
        Action::Macro { mode, count, index } => {
            let name = macros.get(*index as usize).map(|m| m.name.clone()).unwrap_or_else(|| format!("#{}", *index + 1));
            if zh {
                match mode {
                    1 => format!("宏「{name}」× {count}"),
                    2 => format!("宏「{name}」按住循环"),
                    _ => format!("宏「{name}」直到任意键"),
                }
            } else {
                match mode {
                    1 => format!("Macro \"{name}\" x{count}"),
                    2 => format!("Macro \"{name}\" while held"),
                    _ => format!("Macro \"{name}\" until key"),
                }
            }
        }
        Action::MouseClick(b) => MOUSE_BUTTONS
            .iter()
            .find(|(k, _, _)| k == b)
            .map(|(_, z, e)| if zh { (*z).to_string() } else { (*e).to_string() })
            .unwrap_or_else(|| format!("鼠标键 {b}")),
        Action::MouseWheelUp => if zh { "滚轮上".into() } else { "Wheel up".into() },
        Action::MouseWheelDown => if zh { "滚轮下".into() } else { "Wheel down".into() },
        Action::System(id) => SYSTEM_KEYS
            .iter()
            .find(|(k, _, _)| k == id)
            .map(|(_, z, e)| if zh { (*z).to_string() } else { (*e).to_string() })
            .unwrap_or_else(|| format!("系统 {id}")),
        Action::Light { field, dir, target } => LIGHT_KEYS
            .iter()
            .find(|(f, d, t, _, _)| f == field && d == dir && t == target)
            .map(|(_, _, _, z, e)| if zh { (*z).to_string() } else { (*e).to_string() })
            .unwrap_or_else(|| format!("灯光 {field}/{dir}/{target}")),
        Action::Fn(_) => "Fn".into(),
        Action::Raw(v) => format!("原始 {v:08X}"),
    }
}
