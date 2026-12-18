use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::{App, Confirm, ConfirmDialog};
use crate::device::worker::ToastKind;
use crate::model::DeviceState;
use crate::pages::offline_banner;
use crate::theme;
use crate::widgets::{self, Icon};

impl App {
    pub fn ui_profiles(&mut self, ui: &mut Ui) {
        offline_banner(self, ui);
        let zh = self.zh;
        let width = ui.available_width();
        let gap = 12.0;
        let left_w = 360.0f32.min(width * 0.4);
        let right_w = (width - left_w - gap).max(300.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(left_w - 38.0);
                    widgets::card_title(
                        ui,
                        if zh { "保存当前配置" } else { "Save current setup" },
                        if zh { "保存配置块、色板、逐键颜色、按键层与宏" } else { "Config, palette, per-key, layers and macros" },
                    );
                    ui.add_space(4.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.profile_name)
                            .hint_text(if zh { "输入档案名称，例如「电竞夜场」" } else { "Profile name, e.g. \"Night Gaming\"" })
                            .desired_width(left_w - 40.0)
                            .font(theme::body(13.0))
                            .margin(Margin::symmetric(10, 8)),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(6.0);
                    let can = !self.profile_name.trim().is_empty();
                    let clicked = widgets::gradient_button(ui, if zh { "保存为本地档案" } else { "Save profile" }, can, left_w - 38.0).clicked();
                    if clicked || (enter && can) {
                        let name = self.profile_name.trim().to_string();
                        if self.save_profile(&name) {
                            self.toast(ToastKind::Success, if zh { format!("已保存档案「{name}」") } else { format!("Saved profile \"{name}\"") });
                        } else {
                            self.toast(ToastKind::Error, self.t("档案保存失败", "Could not save the profile"));
                        }
                    }
                    ui.add_space(10.0);
                    widgets::hline(ui);
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(if zh { "导入 / 导出" } else { "Import / Export" }).font(theme::semibold(13.0)).color(theme::text()));
                    ui.horizontal(|ui| {
                        if widgets::ghost_button(ui, if zh { "导出当前配置…" } else { "Export current…" }, true, false, 160.0).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title(if zh { "导出配置档案" } else { "Export profile" })
                                .add_filter("F87 Studio JSON", &["json"])
                                .set_file_name("f87-profile.json")
                                .save_file()
                            {
                                let st = self.state.clone();
                                match serde_json::to_string_pretty(&st) {
                                    Ok(s) => {
                                        if std::fs::write(&path, s).is_ok() {
                                            self.toast(ToastKind::Success, if zh { "配置已导出" } else { "Profile exported" });
                                        } else {
                                            self.toast(ToastKind::Error, self.t("写入文件失败", "Could not write the file"));
                                        }
                                    }
                                    Err(e) => self.toast(ToastKind::Error, format!("{e}")),
                                }
                            }
                        }
                        if widgets::ghost_button(ui, if zh { "导入档案…" } else { "Import…" }, true, false, 124.0).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title(if zh { "导入配置档案" } else { "Import profile" })
                                .add_filter("F87 Studio JSON", &["json"])
                                .pick_file()
                            {
                                match std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<DeviceState>(&s).ok()) {
                                    Some(st) => {
                                        if valid_state(&st) {
                                            let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("imported").to_string();
                                            let file = self.app_dir.join("profiles").join(format!("{}.json", name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_")));
                                            let _ = std::fs::create_dir_all(self.app_dir.join("profiles"));
                                            if std::fs::write(&file, serde_json::to_string_pretty(&st).unwrap_or_default()).is_ok() {
                                                self.profiles = list_profiles(&self.app_dir);
                                                self.toast(ToastKind::Success, if zh { "档案已导入" } else { "Profile imported" });
                                            } else {
                                                self.toast(ToastKind::Error, self.t("档案保存失败", "Could not save the profile"));
                                            }
                                        } else {
                                            self.toast(ToastKind::Error, self.t("文件不是有效的 F87 PRO 配置", "Not a valid F87 PRO profile"));
                                        }
                                    }
                                    None => self.toast(ToastKind::Error, self.t("无法解析该 JSON 文件", "Could not parse that JSON file")),
                                }
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(if zh {
                            "档案 JSON 与 cache.json 格式一致，可直接查看或手工编辑（字段校验严格，建议从界面导出后再改）。"
                        } else {
                            "Profile JSON matches cache.json and can be inspected or hand-edited (validated before use)."
                        })
                        .font(theme::body(10.5))
                        .color(theme::faint()),
                    );
                });
            });

            ui.allocate_ui_with_layout(Vec2::new(right_w - 2.0, 0.0), Layout::top_down(Align::LEFT), |ui| {
                widgets::card(ui, |ui| {
                    ui.set_width(right_w - 38.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(if zh { "本地档案" } else { "Local profiles" }).font(theme::semibold(14.0)).color(theme::text()));
                        widgets::pill(ui, &format!("{}", self.profiles.len()), theme::dim(), theme::card2());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(egui::RichText::new(self.app_dir.join("profiles").display().to_string()).font(theme::body(10.0)).color(theme::faint()));
                        });
                    });
                    ui.add_space(8.0);
                    if self.profiles.is_empty() {
                        ui.add_space(26.0);
                        ui.vertical_centered(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(13), theme::card2());
                            widgets::draw_icon(ui.painter(), r.shrink(11.0), Icon::Folder, theme::faint());
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(if zh { "还没有本地档案" } else { "No local profiles yet" }).font(theme::semibold(14.0)).color(theme::dim()));
                            ui.label(egui::RichText::new(if zh { "在左侧输入名称并保存当前设备配置。" } else { "Name and save the current device setup on the left." }).font(theme::body(11.5)).color(theme::faint()));
                        });
                        ui.add_space(26.0);
                    } else {
                        egui::ScrollArea::vertical().id_salt("profiles_scroll").max_height(430.0).show(ui, |ui| {
                            let mut apply: Option<String> = None;
                            let mut delete: Option<String> = None;
                            let mut export: Option<String> = None;
                            for name in self.profiles.clone() {
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::hover());
                                let p = ui.painter();
                                p.rect(rect, CornerRadius::same(11), theme::card2(), Stroke::new(1.0, theme::border()), StrokeKind::Inside);
                                let icon_rect = Rect::from_center_size(Pos2::new(rect.left() + 26.0, rect.center().y), Vec2::splat(24.0));
                                p.rect_filled(icon_rect, CornerRadius::same(7), theme::accent_soft());
                                widgets::draw_icon(p, icon_rect.shrink(5.0), Icon::Profile, theme::accent2());
                                p.text(Pos2::new(rect.left() + 48.0, rect.center().y - 8.0), Align2::LEFT_CENTER, &name, theme::semibold(13.0), theme::text());
                                let file = self.app_dir.join("profiles").join(format!("{name}.json"));
                                let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
                                p.text(Pos2::new(rect.left() + 48.0, rect.center().y + 10.0), Align2::LEFT_CENTER, format!("{:.1} KB · JSON", size as f32 / 1024.0), theme::body(10.5), theme::faint());
                                let bw = 74.0;
                                let apply_rect = Rect::from_min_size(Pos2::new(rect.right() - bw * 3.0 - 10.0, rect.top() + 12.0), Vec2::new(bw, 32.0));
                                let exp_rect = apply_rect.translate(Vec2::new(bw + 6.0, 0.0));
                                let del_rect = apply_rect.translate(Vec2::new((bw + 6.0) * 2.0, 0.0));
                                let r1 = ui.interact(apply_rect, ui.id().with(("pf_apply", &name)), Sense::click());
                                let r2 = ui.interact(exp_rect, ui.id().with(("pf_exp", &name)), Sense::click());
                                let r3 = ui.interact(del_rect, ui.id().with(("pf_del", &name)), Sense::click());
                                let lbl1 = if zh { "应用" } else { "Apply" };
                                let lbl2 = if zh { "导出" } else { "Export" };
                                p.text(r1.rect.center(), Align2::CENTER_CENTER, lbl1, theme::body(12.0), if r1.hovered() { theme::accent2() } else { theme::text() });
                                p.text(r2.rect.center(), Align2::CENTER_CENTER, lbl2, theme::body(12.0), if r2.hovered() { theme::accent2() } else { theme::dim() });
                                widgets::draw_icon(p, Rect::from_center_size(r3.rect.center(), Vec2::splat(18.0)), Icon::Trash, if r3.hovered() { theme::bad() } else { theme::faint() });
                                if r1.clicked() { apply = Some(name.clone()); }
                                if r2.clicked() { export = Some(name.clone()); }
                                if r3.clicked() { delete = Some(name.clone()); }
                            }
                            if let Some(name) = apply {
                                self.confirm = Some(ConfirmDialog {
                                    title: if zh { "应用配置档案" } else { "Apply profile" }.into(),
                                    body: if zh {
                                        format!("将把档案「{name}」的灯光、逐键颜色、按键层与宏写入键盘（无线模式只同步可写部分）。继续？")
                                    } else {
                                        format!("Write profile \"{name}\" (lighting, per-key, layers, macros) to the keyboard? Wireless mode applies only what it can write.")
                                    }
                                    .into(),
                                    action: Confirm::ApplyProfile(name),
                                });
                            }
                            if let Some(name) = export {
                                if let Some(path) = rfd::FileDialog::new().add_filter("F87 Studio JSON", &["json"]).set_file_name(format!("{name}.json")).save_file() {
                                    let file = self.app_dir.join("profiles").join(format!("{name}.json"));
                                    if let Ok(data) = std::fs::read(&file) {
                                        if std::fs::write(&path, data).is_ok() {
                                            self.toast(ToastKind::Success, if zh { "档案已导出" } else { "Profile exported" });
                                        }
                                    }
                                }
                            }
                            if let Some(name) = delete {
                                let file = self.app_dir.join("profiles").join(format!("{name}.json"));
                                let _ = std::fs::remove_file(file);
                                self.profiles = list_profiles(&self.app_dir);
                                self.toast(ToastKind::Info, if zh { format!("已删除档案「{name}」") } else { format!("Deleted \"{name}\"") });
                            }
                        });
                    }
                });
            });
        });
    }
}

fn valid_state(st: &DeviceState) -> bool {
    crate::model::validate_config(&st.config)
        && crate::model::validate_palette(&st.palette)
        && st.perkey.len() == crate::model::PERKEY_LEN
        && st.layers.len() == 4
}

fn list_profiles(dir: &std::path::PathBuf) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir.join("profiles")) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "json").unwrap_or(false) {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    out.push(stem.to_string());
                }
            }
        }
    }
    out.sort();
    out
}
