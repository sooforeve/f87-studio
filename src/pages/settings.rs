use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::{App, Confirm, ConfirmDialog};
use crate::device::worker::{Request, ToastKind};
use crate::model::{
    config_set_debounce, config_set_sleep, config_set_tap, config_tap, default_config,
    validate_config, SLEEP_SECONDS,
};
use crate::pages::{fw_text, offline_banner};
use crate::platform;
use crate::theme;
use crate::widgets::{self, Icon};

impl App {
    pub fn ui_settings(&mut self, ui: &mut Ui) {
        offline_banner(self, ui);
        let zh = self.zh;
        let width = ui.available_width();
        let gap = 12.0;
        let half = ((width - gap) / 2.0).max(300.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // ── keyboard settings ──
            ui.allocate_ui_with_layout(Vec2::new(half, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(half - 38.0);
                    widgets::card_title(
                        ui,
                        if zh { "键盘硬件设置" } else { "Keyboard settings" },
                        if zh { "直接写入键盘配置块" } else { "Written into the keyboard config block" },
                    );
                    ui.add_space(4.0);

                    // debounce
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if zh { "按键去抖" } else { "Debounce" }).font(theme::semibold(13.0)).color(theme::text()));
                        ui.label(egui::RichText::new(if zh { "消除轴体弹片抖动，档位越高越稳" } else { "Filters switch chatter; higher is steadier" }).font(theme::body(11.0)).color(theme::faint()));
                    });
                    ui.add_space(4.0);
                    let mut stage = self.state.debounce().min(4);
                    if widgets::segmented(ui, &mut stage, &["1 ms", "2 ms", "3 ms", "4 ms", "5 ms"], 66.0) {
                        if let Some(mut c) = self.cfg_snapshot() {
                            config_set_debounce(&mut c, stage);
                            if self.connected() {
                                self.send(Request::WriteConfig { config: c });
                            } else {
                                self.toast(ToastKind::Error, self.t("设备未连接", "Device is not connected"));
                            }
                        }
                    }
                    ui.add_space(12.0);
                    widgets::hline(ui);
                    ui.add_space(10.0);

                    // sleep
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if zh { "背光休眠" } else { "Backlight sleep" }).font(theme::semibold(13.0)).color(theme::text()));
                        ui.label(egui::RichText::new(if zh { "无线模式空闲后自动关灯省电" } else { "Turns the backlight off when idle (2.4G)" }).font(theme::body(11.0)).color(theme::faint()));
                    });
                    ui.add_space(4.0);
                    let cur_sleep = self.state.sleep_seconds();
                    let mut new_sleep: Option<u32> = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        if widgets::ghost_button(ui, if zh { "常亮" } else { "Always on" }, true, cur_sleep == 0, 86.0).clicked() {
                            new_sleep = Some(0);
                        }
                        for s in [60u32, 90, 120, 180, 240, 300, 600, 900, 1200] {
                            let label = if s < 60 {
                                format!("{s}s")
                            } else if s % 60 == 0 {
                                if zh { format!("{} 分钟", s / 60) } else { format!("{} min", s / 60) }
                            } else {
                                if zh { format!("{} 分 {} 秒", s / 60, s % 60) } else { format!("{}m {}s", s / 60, s % 60) }
                            };
                            if widgets::ghost_button(ui, &label, true, cur_sleep == s, 82.0).clicked() {
                                new_sleep = Some(s);
                            }
                        }
                    });
                    if let Some(s) = new_sleep {
                        if let Some(mut c) = self.cfg_snapshot() {
                            config_set_sleep(&mut c, s);
                            if self.connected() {
                                self.send(Request::WriteConfig { config: c });
                            } else {
                                self.toast(ToastKind::Error, self.t("设备未连接", "Device is not connected"));
                            }
                        }
                    }
                    ui.add_space(12.0);
                    widgets::hline(ui);
                    ui.add_space(10.0);

                    // Tap layer (config byte 22: 0 = off, 1..127 = sensitivity)
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if zh { "Tap 层" } else { "Tap layer" }).font(theme::semibold(13.0)).color(theme::text()));
                        ui.label(egui::RichText::new(if zh { "短按触发 Tap 层，长按走默认层" } else { "Short press = Tap layer, hold = default layer" }).font(theme::body(11.0)).color(theme::faint()));
                    });
                    ui.add_space(4.0);
                    let (tap_on, cfg_sens) = config_tap(&self.state.config);
                    let mut on = tap_on;
                    let toggle_resp = widgets::toggle(ui, &mut on);
                    if toggle_resp.changed() {
                        let sens = if on {
                            if cfg_sens == 0 { 127 } else { cfg_sens }
                        } else {
                            0
                        };
                        self.tap_draft = None;
                        self.settings_dirty = false;
                        if let Some(mut c) = self.cfg_snapshot() {
                            config_set_tap(&mut c, on, sens);
                            if self.connected() {
                                self.send(Request::WriteConfig { config: c });
                            } else {
                                self.toast(ToastKind::Error, self.t("设备未连接", "Device is not connected"));
                            }
                        }
                    }
                    if tap_on {
                        ui.add_space(4.0);
                        let shown = self.tap_draft.unwrap_or(cfg_sens.max(1));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · {}",
                                if zh { "灵敏度" } else { "Sensitivity" },
                                shown
                            ))
                            .font(theme::body(12.0))
                            .color(theme::dim()),
                        );
                        let mut s = shown as f32;
                        if widgets::slider(ui, &mut s, 1.0, 127.0, half - 78.0) {
                            self.tap_draft = Some(s.round().clamp(1.0, 127.0) as u8);
                            self.settings_dirty = true;
                            self.last_settings_edit = std::time::Instant::now();
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(if zh {
                            "去抖、休眠与 Tap 会从当前配置块读-改-写，其他字节保持不变。"
                        } else {
                            "Debounce, sleep and Tap use read-modify-write on the live config block."
                        })
                        .font(theme::body(10.5))
                        .color(theme::faint()),
                    );
                });
                ui.add_space(12.0);
                widgets::card(ui, |ui| {
                    ui.set_width(half - 38.0);
                    widgets::card_title(ui, if zh { "键盘快捷键" } else { "On-board shortcuts" }, "");
                    for (k, z, e) in [
                        ("Fn + Esc (hold 3s)", "恢复出厂设置", "Factory reset"),
                        ("Fn + Win", "锁定 / 解锁 Win 键", "Lock / unlock the Win key"),
                        ("Fn + ← / →", "切换灯效速度", "Effect speed down / up"),
                        ("Fn + ↑ / ↓", "切换灯效亮度", "Brightness up / down"),
                        ("Fn + Right Shift", "切换侧灯效果", "Cycle side lights"),
                        ("Fn + Left Shift", "切换箭头上方灯条", "Cycle the arrow light bar"),
                        ("Fn + W", "切换 Windows 模式", "Switch to Windows mode"),
                    ] {
                        widgets::status_row(ui, if zh { z } else { e }, k, Some(theme::dim()));
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(if zh {
                            "这些组合由键盘固件直接处理；其中 Fn+Esc 在改键时受保护，避免锁死恢复路径。"
                        } else {
                            "Handled by firmware. The Fn+Esc recovery path is protected by the keymap editor."
                        })
                        .font(theme::body(10.5))
                        .color(theme::faint()),
                    );
                });
            });

            // ── app settings ──
            ui.allocate_ui_with_layout(Vec2::new(half - 2.0, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(half - 38.0);
                    widgets::card_title(ui, if zh { "软件设置" } else { "Application" }, "");
                    ui.add_space(2.0);

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if zh { "界面语言" } else { "Language" }).font(theme::semibold(13.0)).color(theme::text()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let mut en = !self.zh;
                            let resp = widgets::toggle(ui, &mut en);
                            ui.label(egui::RichText::new(if en { "English" } else { "简体中文" }).font(theme::body(12.0)).color(theme::dim()));
                            if resp.changed() {
                                self.zh = !en;
                                self.save_settings();
                            }
                        });
                    });
                    ui.add_space(8.0);
                    widgets::hline(ui);
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(if zh { "外观主题" } else { "Appearance" }).font(theme::semibold(13.0)).color(theme::text()));
                    ui.add_space(4.0);
                    let theme_labels: [&str; 3] = if zh {
                        ["深色", "浅色", "跟随系统"]
                    } else {
                        ["Dark", "Light", "System"]
                    };
                    let mut theme_idx = match self.theme_mode {
                        theme::ThemeMode::Dark => 0u8,
                        theme::ThemeMode::Light => 1,
                        theme::ThemeMode::System => 2,
                    };
                    if widgets::segmented(ui, &mut theme_idx, &theme_labels, 112.0) {
                        self.theme_mode = match theme_idx {
                            1 => theme::ThemeMode::Light,
                            2 => theme::ThemeMode::System,
                            _ => theme::ThemeMode::Dark,
                        };
                        self.save_settings();
                        self.apply_theme(ui.ctx());
                    }
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(if zh {
                            "跟随系统会读取 Windows 的「应用模式」设置，并在系统切换时自动更新。"
                        } else {
                            "System follows the Windows app mode setting and updates live."
                        })
                        .font(theme::body(10.5))
                        .color(theme::faint()),
                    );
                    ui.add_space(8.0);
                    widgets::hline(ui);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if zh { "开机自动运行" } else { "Start with Windows" }).font(theme::semibold(13.0)).color(theme::text()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let mut v = platform::autostart_enabled();
                            let resp = widgets::toggle(ui, &mut v);
                            ui.label(egui::RichText::new(if v { if zh { "开" } else { "On" } } else { if zh { "关" } else { "Off" } }).font(theme::body(12.0)).color(theme::dim()));
                            if resp.changed() {
                                if platform::set_autostart(v) {
                                    self.settings.start_with_windows = v;
                                    self.save_settings();
                                    self.toast(ToastKind::Success, if self.zh { "已更新开机启动设置" } else { "Startup setting updated" });
                                } else {
                                    self.toast(ToastKind::Error, self.t("无法写入开机启动项", "Could not update the startup entry"));
                                }
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(if zh {
                            "开机启动写入 HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run。"
                        } else {
                            "Startup uses HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run."
                        })
                        .font(theme::body(10.5))
                        .color(theme::faint()),
                    );
                });
                ui.add_space(12.0);
                widgets::card(ui, |ui| {
                    ui.set_width(half - 38.0);
                    widgets::card_title(ui, if zh { "设备信息" } else { "Device information" }, "");
                    widgets::status_row(ui, if zh { "设备型号" } else { "Model" }, "AULA F87 PRO", None);
                    widgets::status_row(ui, if zh { "固件版本" } else { "Firmware" }, &fw_text(self.state.info.firmware), None);
                    widgets::status_row(
                        ui,
                        if zh { "连接方式" } else { "Connection" },
                        match self.state.info.connection {
                            Some(crate::model::Connection::Wired) => if zh { "USB 有线（258A:010C）" } else { "USB cable (258A:010C)" },
                            Some(crate::model::Connection::Wireless) => "2.4G (3554:FA09)",
                            None => "—",
                        },
                        None,
                    );
                    let batt = match self.state.info.battery {
                        Some(b) => {
                            if self.state.info.charging {
                                format!("{b}% · {}", if zh { "充电中" } else { "charging" })
                            } else {
                                format!("{b}%")
                            }
                        }
                        None => if zh { "有线模式不报告电量" } else { "Not reported over USB" }.to_string(),
                    };
                    widgets::status_row(ui, if zh { "剩余电量" } else { "Battery" }, &batt, Some(theme::accent2()));
                    ui.add_space(8.0);
                    widgets::hline(ui);
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(if zh { "恢复默认" } else { "Reset" }).font(theme::semibold(13.0)).color(theme::text()));
                    ui.label(
                        egui::RichText::new(if zh {
                            "把配置文件、色板、逐键映射、按键层与宏恢复为出厂默认后写入键盘。不会发送固件复位指令 0x11。"
                        } else {
                            "Writes factory defaults for config, palette, per-key map, layers and macros. Does not send firmware reset 0x11."
                        })
                        .font(theme::body(11.0))
                        .color(theme::dim()),
                    );
                    ui.add_space(6.0);
                    if widgets::ghost_button(ui, if zh { "恢复键盘默认设置…" } else { "Restore defaults…" }, self.connected(), false, 190.0).clicked() {
                        self.confirm = Some(ConfirmDialog {
                            title: if zh { "恢复默认设置" } else { "Restore defaults" }.into(),
                            body: if zh {
                                "将把当前键盘的灯光、逐键颜色、按键层与宏恢复为出厂默认并写入板载存储。确定继续？"
                            } else {
                                "Lighting, per-key colours, layers and macros will be reset to factory defaults and written to the board. Continue?"
                            }
                            .into(),
                            action: Confirm::ResetDefaults,
                        });
                    }
                });
            });
        });
    }

    pub fn cfg_snapshot(&self) -> Option<Vec<u8>> {
        let mut c = self.state.config.clone();
        if c.len() != 128 {
            c = default_config();
        }
        if !validate_config(&c) {
            // repair the marker/shape from defaults, keeping user fields is not safe here
            c = default_config();
        }
        Some(c)
    }
}
