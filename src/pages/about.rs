use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::App;
use crate::data::{KEYS, FW_VERSION};
use crate::pages::offline_banner;
use crate::theme;
use crate::widgets::{self, Icon};

impl App {
    pub fn ui_about(&mut self, ui: &mut Ui) {
        offline_banner(self, ui);
        let zh = self.zh;
        let width = ui.available_width();

        widgets::card(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, CornerRadius::same(18), theme::accent());
                p.rect_filled(Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + rect.height() * 0.5)), CornerRadius::same(18), Color32::from_white_alpha(20));
                widgets::draw_icon(p, rect.shrink(14.0), Icon::Keyboard, Color32::WHITE);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("F87 Studio").font(theme::bold(22.0)).color(theme::text()));
                    ui.label(egui::RichText::new("v1.0.0 · native Rust · Windows").font(theme::body(12.0)).color(theme::dim()));
                    ui.label(
                        egui::RichText::new(if zh {
                            "AULA F87 PRO 的原生 Rust 控制中心：灯光、逐键、改键、宏、音乐律动。"
                        } else {
                            "Native Rust control center for AULA F87 PRO: lighting, per-key, keymap, macros and music sync."
                        })
                        .font(theme::body(12.0))
                        .color(theme::faint()),
                    );
                });
            });
        });
        ui.add_space(12.0);

        let gap = 12.0;
        let half = ((width - gap) / 2.0).max(300.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(Vec2::new(half, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(half - 38.0);
                    widgets::card_title(ui, if zh { "协议摘要" } else { "Protocol summary" }, "");
                    let rows: Vec<(String, String)> = vec![
                        ("USB 有线".into(), "258A:010C".into()),
                        (if zh { "有线报告" } else { "Wired report" }.into(), "Feature 0x06 · 520 B".into()),
                        ("2.4G".into(), "3554:FA09".into()),
                        (if zh { "无线报告" } else { "Wireless report" }.into(), "Output 0x13 · 20 B".into()),
                        (if zh { "配置块" } else { "Config block" }.into(), "0x04 / 0x84 · 128 B".into()),
                        (if zh { "色板" } else { "Palette" }.into(), "0x0A / 0x8A · 512 B".into()),
                        (if zh { "逐键" } else { "Per-key" }.into(), "0x06 / 0x86 · 126×3 B".into()),
                        (if zh { "按键层 / 宏" } else { "Layers / macros" }.into(), "0x03 / 0x05 · 512 B / 4 KiB".into()),
                    ];
                    for (k, v) in rows {
                        widgets::status_row(ui, &k, &v, None);
                    }
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(if zh {
                            format!(
                                "设备配置来自 OEM 的 KB.ini：{} 个按键、矩阵 {} 槽、固件 0x{FW_VERSION:02X}。自定义逐键使用硬件模式 18 + 配置位 9。",
                                KEYS.len(),
                                crate::data::MATRIX_LEN
                            )
                        } else {
                            format!(
                                "Profile data from the OEM KB.ini: {} keys, {} matrix slots, firmware 0x{FW_VERSION:02X}. Custom per-key uses mode 18 + config flag 9.",
                                KEYS.len(),
                                crate::data::MATRIX_LEN
                            )
                        })
                        .font(theme::body(10.5))
                        .color(theme::faint()),
                    );
                });
                ui.add_space(12.0);
                widgets::card(ui, |ui| {
                    ui.set_width(half - 38.0);
                    widgets::card_title(ui, if zh { "设备诊断" } else { "Diagnostics" }, "");
                    if widgets::ghost_button(ui, if zh { "扫描 AULA HID 接口" } else { "Scan AULA HID interfaces" }, true, false, 200.0).clicked() {
                        self.diag = crate::device::protocol::diagnostic_lines();
                    }
                    ui.add_space(4.0);
                    if self.diag.is_empty() {
                        ui.label(egui::RichText::new(if zh { "点击按钮列出当前系统的 F87 PRO 相关 HID 集合。" } else { "Click to list the F87 PRO related HID collections on this system." }).font(theme::body(11.0)).color(theme::faint()));
                    } else {
                        for line in &self.diag {
                            ui.label(egui::RichText::new(line).font(egui::FontId::monospace(11.0)).color(theme::dim()));
                        }
                    }
                    ui.add_space(6.0);
                    let dir = self.app_dir.display().to_string();
                    ui.label(egui::RichText::new(format!("{}: {dir}", if zh { "数据目录" } else { "Data folder" })).font(theme::body(10.5)).color(theme::faint()));
                });
            });
            ui.allocate_ui_with_layout(Vec2::new(half - 2.0, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(half - 38.0);
                    widgets::card_title(ui, if zh { "架构" } else { "Architecture" }, "");
                    let items = if zh {
                        vec![
                            "设备层：单线程 HID 工作者（worker）串行化所有读写，热插拔探测与读回校验。",
                            "协议层：有线 520 字节 Feature Report 分块 / 无线 20 字节 0x13 分片 + 校验和。",
                            "模型层：配置块、色板、逐键平面、四层按键矩阵与宏缓冲的纯函数编解码。",
                            "音频层：WASAPI 环回采集 → Hann 窗 FFT → 11 频段 → 逐键渲染 → 实时帧。",
                            "界面层：eframe/egui 自绘控件、矢量图标与 87 键虚拟键盘，零 WebView。",
                        ]
                    } else {
                        vec![
                            "Device: a single-owner HID worker serializes every transaction, hot-plug probing and read-back checks.",
                            "Protocol: 520-byte feature reports over USB, 20-byte 0x13 fragments with checksum over 2.4G.",
                            "Model: pure encode/decode for config, palette, per-key planes, four key layers and the macro buffer.",
                            "Audio: WASAPI loopback → Hann FFT → 11 bands → per-key render → live frames.",
                            "UI: eframe/egui custom widgets, vector icons and an 87-key canvas. No WebView.",
                        ]
                    };
                    for it in items {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 2.5, theme::accent());
                            ui.label(egui::RichText::new(it).font(theme::body(11.5)).color(theme::dim()));
                        });
                    }
                });
                ui.add_space(12.0);
                widgets::card(ui, |ui| {
                    ui.set_width(half - 38.0);
                    widgets::card_title(ui, if zh { "致谢与来源" } else { "Credits" }, "");
                    for (label, url) in [
                        ("marcoslor/Aula-F87-Controller — 2.4G 协议与音频流", "https://github.com/marcoslor/Aula-F87-Controller"),
                        ("RadianceADM/aula-f87-control-rs — F87 Pro 协议核对", "https://github.com/RadianceADM/aula-f87-control-rs"),
                        ("ErenHarmandal/taktil — CDevG5KB 按键/宏编码", "https://github.com/ErenHarmandal/taktil"),
                        ("OpenRGB Sinowealth — 直连实时帧", "https://gitlab.com/CalcProgrammer1/OpenRGB"),
                    ] {
                        ui.hyperlink_to(egui::RichText::new(label).font(theme::body(11.5)).color(theme::accent2()), url);
                    }
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(if zh {
                            "本应用与 AULA 官方无关。固件升级、云端配置与账号中心属于厂商在线服务，未包含在本地 HID 实现内。"
                        } else {
                            "Not affiliated with AULA. Firmware updates, cloud profiles and accounts are vendor online services and are outside this local HID implementation."
                        })
                        .font(theme::body(10.5))
                        .color(theme::faint()),
                    );
                });
            });
        });
    }
}
