//! Application shell: state, event pump, navigation and shared drafts.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::audio::MusicRuntime;
use crate::data::KEYS;
use crate::device::worker::{Event, Request, ToastKind, WorkerHandle};
use crate::model::{
    config_effect_brightness, config_effect_speed_color, config_set_effect, config_set_side,
    default_config, default_layers, default_palette, effect_def, palette_get, palette_set,
    Action, Connection, DeviceState, Macro, EFFECT_CUSTOM, EFFECTS, PERKEY_LEN,
};
use crate::platform;
use crate::theme;
use crate::widgets::{self, Icon};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Dashboard,
    Lighting,
    PerKey,
    Keymap,
    Macro,
    Music,
    Profiles,
    Settings,
    About,
}

impl Page {
    pub const ALL: [Page; 9] = [
        Page::Dashboard,
        Page::Lighting,
        Page::PerKey,
        Page::Keymap,
        Page::Macro,
        Page::Music,
        Page::Profiles,
        Page::Settings,
        Page::About,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Page::Dashboard => "dashboard",
            Page::Lighting => "lighting",
            Page::PerKey => "perkey",
            Page::Keymap => "keymap",
            Page::Macro => "macro",
            Page::Music => "music",
            Page::Profiles => "profiles",
            Page::Settings => "settings",
            Page::About => "about",
        }
    }
    pub fn from_key(s: &str) -> Page {
        Page::ALL.iter().copied().find(|p| p.key() == s).unwrap_or(Page::Dashboard)
    }
    pub fn icon(self) -> Icon {
        match self {
            Page::Dashboard => Icon::Dashboard,
            Page::Lighting => Icon::Light,
            Page::PerKey => Icon::Palette,
            Page::Keymap => Icon::Keymap,
            Page::Macro => Icon::Macro,
            Page::Music => Icon::Music,
            Page::Profiles => Icon::Profile,
            Page::Settings => Icon::Settings,
            Page::About => Icon::Info,
        }
    }
    pub fn zh(self) -> &'static str {
        match self {
            Page::Dashboard => "概览",
            Page::Lighting => "灯光效果",
            Page::PerKey => "逐键灯效",
            Page::Keymap => "按键映射",
            Page::Macro => "宏编辑",
            Page::Music => "音乐律动",
            Page::Profiles => "配置档案",
            Page::Settings => "设备设置",
            Page::About => "关于",
        }
    }
    pub fn en(self) -> &'static str {
        match self {
            Page::Dashboard => "Overview",
            Page::Lighting => "Lighting",
            Page::PerKey => "Per-key",
            Page::Keymap => "Keymap",
            Page::Macro => "Macros",
            Page::Music => "Music sync",
            Page::Profiles => "Profiles",
            Page::Settings => "Settings",
            Page::About => "About",
        }
    }
    pub fn sub_zh(self) -> &'static str {
        match self {
            Page::Dashboard => "设备状态、当前灯效与快捷操作",
            Page::Lighting => "硬件灯效、亮度、速度与色彩",
            Page::PerKey => "为每一颗 LED 单独上色",
            Page::Keymap => "四层按键映射与功能指派",
            Page::Macro => "录制、编辑并写入板载宏",
            Page::Music => "让键盘跟随系统声音律动",
            Page::Profiles => "备份、恢复与迁移整套配置",
            Page::Settings => "去抖、休眠与系统集成",
            Page::About => "版本、协议与致谢",
        }
    }
    pub fn sub_en(self) -> &'static str {
        match self {
            Page::Dashboard => "Device status, current look and quick actions",
            Page::Lighting => "Hardware effects, brightness, speed and colour",
            Page::PerKey => "Paint every LED individually",
            Page::Keymap => "Four layers of keys and functions",
            Page::Macro => "Record, edit and store macros on-board",
            Page::Music => "Let the board follow system audio",
            Page::Profiles => "Back up, restore and move full configurations",
            Page::Settings => "Debounce, sleep and system integration",
            Page::About => "Version, protocol and credits",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LightDraft {
    pub effect: u8,
    pub brightness: u8,
    pub speed: u8,
    pub rainbow: bool,
    pub color: [u8; 3],
    pub hex: String,
    pub side_mode: u8,
    pub side_color: u8,
    pub side_brightness: u8,
    pub side_speed: u8,
    pub palette: Vec<u8>,
    pub dirty: bool,
    pub preview: bool,
}

impl LightDraft {
    pub fn from_state(state: &DeviceState) -> Self {
        let cfg = &state.config;
        let mut effect = state.effect();
        if state.is_custom() || effect == EFFECT_CUSTOM {
            effect = EFFECT_CUSTOM;
        }
        if effect != 0 && effect_def(effect).is_none() {
            effect = 0;
        }
        let (brightness, speed, nibble) = if effect == 0 {
            (0, 0, 0)
        } else if effect == EFFECT_CUSTOM {
            (4, 2, 0)
        } else {
            let (sp, c) = state.effect_speed_color(effect);
            (state.effect_brightness(effect).min(4), sp.min(4), c)
        };
        let rainbow = nibble == 7;
        let slot = if nibble <= 6 { nibble } else { 0 };
        let color = if effect == 0 {
            [124, 108, 255]
        } else {
            palette_get(&state.palette, effect, slot)
        };
        let color = if color == [0, 0, 0] { [124, 108, 255] } else { color };
        Self {
            effect,
            brightness,
            speed,
            rainbow,
            color,
            hex: widgets::hex_string(color),
            side_mode: cfg.get(18).copied().unwrap_or(0).min(4),
            side_color: cfg.get(19).copied().unwrap_or(0).min(7),
            side_brightness: cfg.get(20).copied().unwrap_or(4).min(4),
            side_speed: cfg.get(21).copied().unwrap_or(2).min(4),
            palette: if state.palette.len() == 512 { state.palette.clone() } else { default_palette() },
            dirty: false,
            preview: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PerKeyDraft {
    pub data: Vec<u8>,
    pub dirty: bool,
    pub brush: [u8; 3],
    pub hex: String,
    pub preset: usize,
}

impl PerKeyDraft {
    pub fn from_state(state: &DeviceState) -> Self {
        let mut d = Self::default();
        d.data = if state.perkey.len() == PERKEY_LEN { state.perkey.clone() } else { vec![0; PERKEY_LEN] };
        d.brush = [124, 108, 255];
        d.hex = widgets::hex_string(d.brush);
        d
    }
    pub fn colors_rgb(&self) -> Vec<u8> {
        let mut out = vec![0u8; 126 * 3];
        for led in 0..126 {
            let c = crate::model::perkey_get(&self.data, led);
            out[led * 3..led * 3 + 3].copy_from_slice(&c);
        }
        out
    }
}

pub struct KeymapDraft {
    pub layers: Vec<Vec<u32>>,
    pub active: usize,
    pub selected: Option<u8>,
    pub dirty: [bool; 4],
    pub listening: bool,
    pub undo: Vec<(usize, Vec<u32>)>,
}

impl KeymapDraft {
    pub fn from_state(state: &DeviceState) -> Self {
        Self {
            layers: if state.layers.len() == 4 { state.layers.clone() } else { default_layers() },
            active: 0,
            selected: None,
            dirty: [false; 4],
            listening: false,
            undo: Vec::new(),
        }
    }
}

pub struct MacroDraft {
    pub macros: Vec<Macro>,
    pub selected: usize,
    pub dirty: bool,
    pub recording: bool,
    pub rec_start: Option<Instant>,
    pub rec_last: Option<Instant>,
    pub listening: bool,
}

impl MacroDraft {
    pub fn from_state(state: &DeviceState) -> Self {
        Self {
            macros: state.macros.clone(),
            selected: 0,
            dirty: false,
            recording: false,
            rec_start: None,
            rec_last: None,
            listening: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub born: Instant,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AppSettings {
    pub zh: bool,
    pub page: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    pub start_with_windows: bool,
    pub close_to_tray: bool,
    pub music_style: u8,
    pub music_follow_bass: bool,
    pub music_follow_vocals: bool,
    pub music_follow_beat: bool,
    pub music_sensitivity: f32,
    pub music_brightness: f32,
}

fn default_theme() -> String {
    "dark".into()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            zh: true,
            page: "dashboard".into(),
            theme: default_theme(),
            start_with_windows: false,
            close_to_tray: false,
            music_style: 0,
            music_follow_bass: false,
            music_follow_vocals: false,
            music_follow_beat: false,
            music_sensitivity: 1.0,
            music_brightness: 1.0,
        }
    }
}

pub enum Confirm {
    ResetDefaults,
    ApplyProfile(String),
}

pub struct ConfirmDialog {
    pub title: String,
    pub body: String,
    pub action: Confirm,
}

pub struct App {
    pub zh: bool,
    pub page: Page,
    pub state: DeviceState,
    pub worker: WorkerHandle,
    pub rx: Receiver<Event>,
    pub busy: bool,
    pub toasts: Vec<Toast>,
    pub time: f32,
    pub light: LightDraft,
    pub perkey: PerKeyDraft,
    pub perkey_hover: Option<u8>,
    pub keymap: KeymapDraft,
    pub macros: MacroDraft,
    pub settings: AppSettings,
    pub app_dir: PathBuf,
    pub profiles: Vec<String>,
    pub profile_name: String,
    pub confirm: Option<ConfirmDialog>,
    pub music: Option<MusicRuntime>,
    pub music_style: crate::audio::MusicStyle,
    pub music_bass: bool,
    pub music_vocals: bool,
    pub music_beat: bool,
    pub music_sens: f32,
    pub music_bright: f32,
    pub music_error: Option<String>,
    pub hwnd: isize,
    pub last_state_save: Instant,
    pub key_capture_note: String,
    pub page_anim: f32,
    pub settings_dirty: bool,
    pub last_debounce: Instant,
    pub tap_draft: Option<u8>,
    pub last_settings_edit: Instant,
    pub diag: Vec<String>,
    pub dwm_frames: u8,
    pub theme_mode: theme::ThemeMode,
    pub sys_dark: bool,
    pub last_theme_poll: Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, app_dir: PathBuf, settings: AppSettings, cache: DeviceState, tx: Sender<Event>, rx: Receiver<Event>, worker: WorkerHandle) -> Self {
        self::setup_window(cc);
        let hwnd = window_hwnd(cc);
        let zh = settings.zh;
        let page = Page::from_key(&settings.page);
        if settings.start_with_windows != platform::autostart_enabled() {
            platform::set_autostart(settings.start_with_windows);
        }
        let mut light = LightDraft::from_state(&cache);
        light.preview = true;
        let perkey = PerKeyDraft::from_state(&cache);
        let keymap = KeymapDraft::from_state(&cache);
        let macros = MacroDraft::from_state(&cache);
        let music_style = match settings.music_style {
            1 => crate::audio::MusicStyle::Meter,
            2 => crate::audio::MusicStyle::Rainbow,
            3 => crate::audio::MusicStyle::Pulse,
            _ => crate::audio::MusicStyle::Bars,
        };
        let profiles = list_profiles(&app_dir);
        let _ = tx;
        let mut app = Self {
            zh,
            page,
            state: cache,
            worker,
            rx,
            busy: false,
            toasts: Vec::new(),
            time: 0.0,
            light,
            perkey,
            perkey_hover: None,
            keymap,
            macros,
            settings: settings.clone(),
            app_dir,
            profiles,
            profile_name: String::new(),
            confirm: None,
            music: None,
            music_style,
            music_bass: settings.music_follow_bass,
            music_vocals: settings.music_follow_vocals,
            music_beat: settings.music_follow_beat,
            music_sens: settings.music_sensitivity.clamp(0.2, 2.5),
            music_bright: settings.music_brightness.clamp(0.2, 1.0),
            music_error: None,
            hwnd,
            last_state_save: Instant::now(),
            key_capture_note: String::new(),
            page_anim: 1.0,
            settings_dirty: false,
            last_debounce: Instant::now() - Duration::from_secs(1),
            tap_draft: None,
            last_settings_edit: Instant::now(),
            diag: Vec::new(),
            dwm_frames: 30,
            theme_mode: theme::ThemeMode::from_key(&settings.theme),
            sys_dark: platform::system_dark_mode(),
            last_theme_poll: Instant::now(),
        };
        let ctx = cc.egui_ctx.clone();
        app.apply_theme(&ctx);
        app.refresh();
        app
    }

    pub fn t<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        if self.zh { zh } else { en }
    }

    pub fn toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        self.toasts.push(Toast { text: text.into(), kind, born: Instant::now() });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn send(&self, req: Request) {
        let _ = self.worker.tx.send(req);
    }

    pub fn connected(&self) -> bool {
        self.state.connected
    }

    pub fn sync_drafts(&mut self) {
        if !self.light.dirty {
            let preview = self.light.preview;
            let mut l = LightDraft::from_state(&self.state);
            l.preview = preview;
            self.light = l;
        }
        if !self.perkey.dirty {
            let data = if self.state.perkey.len() == PERKEY_LEN { self.state.perkey.clone() } else { vec![0; PERKEY_LEN] };
            self.perkey.data = data;
        }
        if self.keymap.dirty.iter().all(|d| !d) {
            if self.state.layers.len() == 4 {
                self.keymap.layers = self.state.layers.clone();
            }
        }
        if !self.macros.dirty {
            self.macros.macros = self.state.macros.clone();
        }
    }

    pub fn poll_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::State(st) => {
                    self.state = st;
                    self.sync_drafts();
                    self.save_cache();
                }
                Event::Busy(b) => self.busy = b,
                Event::Toast(k, t) => self.toast(k, t),
            }
        }
    }

    pub fn save_cache(&mut self) {
        if self.last_state_save.elapsed() < Duration::from_millis(800) {
            return;
        }
        self.last_state_save = Instant::now();
        let path = self.app_dir.join("cache.json");
        if let Ok(s) = serde_json::to_string_pretty(&self.state) {
            let _ = std::fs::write(path, s);
        }
    }

    pub fn save_settings(&mut self) {
        self.settings = AppSettings {
            zh: self.zh,
            page: self.page.key().to_string(),
            theme: self.theme_mode.key().to_string(),
            start_with_windows: self.settings.start_with_windows,
            close_to_tray: self.settings.close_to_tray,
            music_style: match self.music_style {
                crate::audio::MusicStyle::Bars => 0,
                crate::audio::MusicStyle::Meter => 1,
                crate::audio::MusicStyle::Rainbow => 2,
                crate::audio::MusicStyle::Pulse => 3,
            },
            music_follow_bass: self.music_bass,
            music_follow_vocals: self.music_vocals,
            music_follow_beat: self.music_beat,
            music_sensitivity: self.music_sens,
            music_brightness: self.music_bright,
        };
        let path = self.app_dir.join("settings.json");
        if let Ok(s) = serde_json::to_string_pretty(&self.settings) {
            let _ = std::fs::write(path, s);
        }
    }

    /// Apply the current appearance mode (also updates the native title bar).
    pub fn apply_theme(&mut self, ctx: &egui::Context) {
        let dark = theme::apply(ctx, self.theme_mode);
        self.sys_dark = platform::system_dark_mode();
        self.last_theme_poll = Instant::now();
        if self.hwnd != 0 {
            platform::set_title_bar(self.hwnd as *mut std::ffi::c_void, dark);
        }
    }

    // ── lighting helpers ──────────────────────────────────────────────

    pub fn build_light(&self) -> (Vec<u8>, Vec<u8>) {
        let mut c = self.state.config.clone();
        if c.len() != 128 {
            c = default_config();
        }
        let mut pal = self.light.palette.clone();
        if pal.len() != 512 {
            pal = default_palette();
        }
        let effect = self.light.effect;
        if effect == 0 {
            config_set_effect(&mut c, 0);
        } else if let Some(def) = effect_def(effect) {
            config_set_effect(&mut c, effect);
            if effect != EFFECT_CUSTOM {
                config_effect_brightness(&mut c, effect, self.light.brightness);
                let nibble = if self.light.rainbow || !def.color { 7 } else { 0 };
                config_effect_speed_color(&mut c, effect, self.light.speed, nibble);
                if def.color && !self.light.rainbow {
                    palette_set(&mut pal, effect, 0, self.light.color);
                }
                c[crate::model::CFG_COLOR_MODE] = 1;
            }
        }
        config_set_side(
            &mut c,
            self.light.side_mode,
            self.light.side_color,
            self.light.side_brightness,
            self.light.side_speed,
        );
        (c, pal)
    }

    pub fn apply_lighting(&mut self) {
        if !self.connected() {
            self.toast(ToastKind::Error, self.t("设备未连接", "Device is not connected"));
            return;
        }
        let (config, palette) = self.build_light();
        self.light.palette = palette.clone();
        self.light.dirty = false;
        self.send(Request::WriteLighting { config, palette: Some(palette) });
    }

    pub fn apply_perkey(&mut self) {
        if !self.connected() {
            self.toast(ToastKind::Error, self.t("设备未连接", "Device is not connected"));
            return;
        }
        let mut c = self.state.config.clone();
        if c.len() != 128 {
            c = default_config();
        }
        config_set_effect(&mut c, EFFECT_CUSTOM);
        config_effect_brightness(&mut c, 1, self.state.effect_brightness(1));
        self.send(Request::WritePerKey { config: c, perkey: self.perkey.data.clone() });
        self.perkey.dirty = false;
    }

    pub fn apply_settings_config(&mut self, new_cfg: Vec<u8>) {
        if !self.connected() {
            self.toast(ToastKind::Error, self.t("设备未连接", "Device is not connected"));
            return;
        }
        self.send(Request::WriteConfig { config: new_cfg });
    }

    pub fn refresh(&mut self) {
        self.send(Request::Refresh);
    }

    // ── music ─────────────────────────────────────────────────────────

    pub fn music_running(&self) -> bool {
        self.music.is_some()
    }

    pub fn start_music(&mut self) {
        if self.music.is_some() {
            return;
        }
        if !self.connected() {
            self.toast(ToastKind::Error, self.t("设备未连接，无法开启音乐律动", "Device is not connected"));
            return;
        }
        let wireless = self.state.info.connection != Some(Connection::Wired);
        let rt = crate::audio::start(self.worker.clone(), wireless);
        {
            let mut c = rt.config.lock().unwrap();
            c.style = self.music_style;
            c.follow_bass = self.music_bass;
            c.follow_vocals = self.music_vocals;
            c.follow_beat = self.music_beat;
            c.sensitivity = self.music_sens;
            c.brightness = self.music_bright;
        }
        self.music = Some(rt);
        self.music_error = None;
    }

    pub fn stop_music(&mut self) {
        if let Some(rt) = self.music.take() {
            rt.stop();
        }
    }

    pub fn push_music_config(&mut self) {
        if let Some(rt) = self.music.as_ref() {
            if let Ok(mut c) = rt.config.lock() {
                c.style = self.music_style;
                c.follow_bass = self.music_bass;
                c.follow_vocals = self.music_vocals;
                c.follow_beat = self.music_beat;
                c.sensitivity = self.music_sens;
                c.brightness = self.music_bright;
            }
        }
    }

    // ── profiles ──────────────────────────────────────────────────────

    pub fn save_profile(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let safe: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).take(40).collect();
        if safe.is_empty() {
            return false;
        }
        let file = self.app_dir.join("profiles").join(format!("{safe}.json"));
        let _ = std::fs::create_dir_all(self.app_dir.join("profiles"));
        let _ = std::fs::write(&file, serde_json::to_string_pretty(&self.state).unwrap_or_default());
        self.profiles = list_profiles(&self.app_dir);
        self.profile_name.clear();
        true
    }

    pub fn load_profile(&mut self, name: &str) -> Option<DeviceState> {
        let file = self.app_dir.join("profiles").join(format!("{name}.json"));
        let s = std::fs::read_to_string(file).ok()?;
        serde_json::from_str::<DeviceState>(&s).ok()
    }

    pub fn apply_state_to_device(&mut self, st: &DeviceState) {
        if !self.connected() {
            self.toast(ToastKind::Error, self.t("设备未连接", "Device is not connected"));
            return;
        }
        self.send(Request::WriteLighting { config: st.config.clone(), palette: Some(st.palette.clone()) });
        self.send(Request::WritePerKey { config: st.config.clone(), perkey: st.perkey.clone() });
        if self.state.is_wired() {
            for layer in 0..4 {
                self.send(Request::WriteKeymap { layer, codes: st.layers.get(layer).cloned().unwrap_or_else(|| default_layers()[layer].clone()) });
            }
            self.send(Request::WriteMacros { macros: st.macros.clone() });
        } else {
            self.toast(ToastKind::Info, self.t("无线模式仅同步了灯光与逐键数据", "Wireless sync applied lighting and per-key colours only"));
        }
        self.toast(ToastKind::Info, self.t("配置已下发到键盘", "Profile sent to the keyboard"));
    }
}

fn list_profiles(dir: &PathBuf) -> Vec<String> {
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

fn window_hwnd(cc: &eframe::CreationContext<'_>) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(h) = cc.window_handle() {
        if let RawWindowHandle::Win32(w) = h.as_raw() {
            return w.hwnd.get() as isize;
        }
    }
    0
}

fn setup_window(cc: &eframe::CreationContext<'_>) {
    let h = window_hwnd(cc);
    if h != 0 {
        platform::set_title_bar(h as *mut std::ffi::c_void, theme::is_dark());
    }
}

// ───────────────────────────── eframe App ────────────────────────────────

impl eframe::App for App {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        let ctx = &ctx;
        self.time = ctx.input(|i| i.time) as f32;
        if self.dwm_frames > 0 {
            self.dwm_frames -= 1;
            if self.hwnd != 0 {
                platform::set_title_bar(self.hwnd as *mut std::ffi::c_void, theme::is_dark());
            }
        }
        if self.theme_mode == theme::ThemeMode::System {
            if self.last_theme_poll.elapsed() >= Duration::from_millis(800) {
                if platform::system_dark_mode() != self.sys_dark {
                    self.apply_theme(ctx);
                } else {
                    self.last_theme_poll = Instant::now();
                }
            }
            ctx.request_repaint_after(Duration::from_millis(1000));
        }
        self.poll_events();

        // Debounced auto-apply of lighting drafts.
        if self.connected() && self.light.dirty {
            if self.last_debounce.elapsed() >= Duration::from_millis(280) {
                self.last_debounce = Instant::now();
                self.apply_lighting();
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
        // Debounced write of the Tap sensitivity slider.
        if self.settings_dirty && self.last_settings_edit.elapsed() >= Duration::from_millis(350) {
            self.settings_dirty = false;
            if self.connected() {
                if let Some(mut c) = self.cfg_snapshot() {
                    if let Some(s) = self.tap_draft.take() {
                        crate::model::config_set_tap(&mut c, true, s);
                        self.send(Request::WriteConfig { config: c });
                    }
                }
            }
        } else if self.settings_dirty {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        // Global key capture for keymap / macro editors.
        if self.keymap.listening || self.macros.listening || self.macros.recording {
            self.handle_key_capture(ctx);
        }

        // Sidebar.
        egui::Panel::left("nav")
            .exact_size(238.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::sidebar())
                    .inner_margin(Margin::symmetric(14, 16)),
            )
            .show(root_ui, |ui| {
                self.ui_sidebar(ui);
            });

        // Main content.
        let panel_frame = egui::Frame::new()
            .fill(theme::bg())
            .inner_margin(Margin::symmetric(26, 18));
        egui::CentralPanel::default().frame(panel_frame).show(root_ui, |ui| {
            let bg = ui.max_rect();
            let p = ui.painter();
            p.circle_filled(Pos2::new(bg.right() - 80.0, bg.top() + 40.0), 300.0, theme::glow1());
            p.circle_filled(Pos2::new(bg.left() + 120.0, bg.bottom() + 60.0), 260.0, theme::glow2());
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    let page = self.page;
                    let (title, sub) = if self.zh {
                        (page.zh(), page.sub_zh())
                    } else {
                        (page.en(), page.sub_en())
                    };
                    widgets::page_header(ui, title, sub);
                    match page {
                        Page::Dashboard => self.ui_dashboard(ui),
                        Page::Lighting => self.ui_lighting(ui),
                        Page::PerKey => self.ui_perkey(ui),
                        Page::Keymap => self.ui_keymap(ui),
                        Page::Macro => self.ui_macro(ui),
                        Page::Music => self.ui_music(ui),
                        Page::Profiles => self.ui_profiles(ui),
                        Page::Settings => self.ui_settings(ui),
                        Page::About => self.ui_about(ui),
                    }
                    ui.add_space(24.0);
                });
        });

        self.ui_toasts(ctx);
        self.ui_confirm(ctx);

        // Repaint scheduling.
        let animating = matches!(self.page, Page::Lighting | Page::PerKey | Page::Dashboard)
            || self.music.is_some()
            || self.macros.recording;
        if animating {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_music();
        self.save_settings();
    }
}

impl App {
    fn ui_sidebar(&mut self, ui: &mut Ui) {
        // Brand
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(11), theme::accent());
            p.rect_filled(
                Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + rect.height() * 0.5)),
                CornerRadius::same(11),
                Color32::from_white_alpha(18),
            );
            widgets::draw_icon(p, rect.shrink(8.0), Icon::Keyboard, Color32::WHITE);
            ui.vertical(|ui| {
                ui.add_space(1.0);
                ui.label(egui::RichText::new("F87 Studio").font(theme::bold(18.0)).color(theme::text()));
                ui.label(egui::RichText::new("AULA F87 PRO").font(theme::body(10.0)).color(theme::faint()));
            });
        });
        ui.add_space(14.0);

        // Device status card
        egui::Frame::new()
            .fill(theme::card())
            .stroke(Stroke::new(1.0, theme::border()))
            .corner_radius(CornerRadius::same(13))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    let color = if self.connected() { theme::good() } else { theme::faint() };
                    ui.painter().circle_filled(dot_rect.center(), 4.0, color);
                    if self.connected() {
                        ui.painter().circle_filled(dot_rect.center(), 7.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 40));
                        ui.painter().circle_filled(dot_rect.center(), 4.0, color);
                    }
                    ui.vertical(|ui| {
                        let (name, sub) = if self.connected() {
                            let mode = if self.state.is_wired() {
                                self.t("USB 有线", "USB cable")
                            } else {
                                self.t("2.4G 无线", "2.4G wireless")
                            };
                            ("AULA F87 PRO", mode.to_string())
                        } else {
                            ("AULA F87 PRO", self.t("未连接", "Disconnected").to_string())
                        };
                        ui.label(egui::RichText::new(name).font(theme::semibold(12.5)).color(theme::text()));
                        ui.label(egui::RichText::new(sub).font(theme::body(10.5)).color(theme::dim()));
                    });
                });
                if self.connected() {
                    if let Some(b) = self.state.info.battery {
                        ui.add_space(6.0);
                        let text = if self.state.info.charging {
                            format!("{} · {}%", self.t("充电中", "Charging"), b)
                        } else {
                            format!("{} · {}%", self.t("电量", "Battery"), b)
                        };
                        ui.label(egui::RichText::new(text).font(theme::body(11.0)).color(theme::dim()));
                    }
                }
                ui.add_space(6.0);
                let w = ui.available_width();
                if widgets::ghost_button(ui, self.t("刷新设备", "Refresh device"), true, false, w).clicked() {
                    self.refresh();
                }
            });
        ui.add_space(16.0);

        let section = |ui: &mut Ui, label: &str| {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(label).font(theme::body(10.5)).color(theme::faint()));
            ui.add_space(2.0);
        };
        section(ui, if self.zh { "控制中心" } else { "CONTROL" });
        for p in [Page::Dashboard, Page::Lighting, Page::PerKey, Page::Keymap, Page::Macro, Page::Music] {
            self.nav_item(ui, p);
        }
        section(ui, if self.zh { "系统" } else { "SYSTEM" });
        for p in [Page::Profiles, Page::Settings, Page::About] {
            self.nav_item(ui, p);
        }

        // Bottom: version
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.add_space(2.0);
            ui.label(egui::RichText::new("v1.0.0 · rust").font(theme::body(10.0)).color(theme::faint()));
            if self.music.is_some() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.0, theme::accent2());
                    ui.label(egui::RichText::new(self.t("音乐律动运行中", "Music sync running")).font(theme::body(10.5)).color(theme::accent2()));
                });
            }
        });
    }

    fn nav_item(&mut self, ui: &mut Ui, page: Page) {
        let selected = self.page == page;
        let label = if self.zh { page.zh() } else { page.en() };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
        let hover = resp.hovered();
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, CornerRadius::same(10), theme::accent_soft());
            p.rect_filled(Rect::from_min_size(Pos2::new(rect.left(), rect.top() + 8.0), Vec2::new(3.0, rect.height() - 16.0)), CornerRadius::same(2), theme::accent());
        } else if hover {
            p.rect_filled(rect, CornerRadius::same(10), theme::card());
        }
        let icon_rect = Rect::from_center_size(Pos2::new(rect.left() + 24.0, rect.center().y), Vec2::splat(18.0));
        widgets::draw_icon(p, icon_rect, page.icon(), if selected { theme::text() } else if hover { theme::text() } else { theme::dim() });
        p.text(
            Pos2::new(rect.left() + 44.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            if selected { theme::semibold(13.5) } else { theme::body(13.5) },
            if selected { theme::text() } else if hover { theme::text() } else { theme::dim() },
        );
        if hover {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            if self.page != page {
                self.page = page;
                self.page_anim = 0.0;
                self.keymap.listening = false;
                self.macros.listening = false;
                self.save_settings();
            }
        }
    }

    fn ui_toasts(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.toasts.retain(|t| now.duration_since(t.born) < Duration::from_millis(3200));
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -22.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for t in &self.toasts {
                    let age = now.duration_since(t.born).as_secs_f32();
                    let alpha = ((3.2 - age).min(age * 6.0).clamp(0.0, 1.0) * 245.0) as u8;
                    let (color, icon) = match t.kind {
                        ToastKind::Success => (theme::good(), Icon::Check),
                        ToastKind::Error => (theme::bad(), Icon::Close),
                        ToastKind::Info => (theme::accent2(), Icon::Info),
                    };
                    egui::Frame::new()
                        .fill(theme::toast_bg_rgba(alpha))
                        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha / 2)))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                widgets::draw_icon(ui.painter(), r, icon, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha));
                                ui.label(egui::RichText::new(&t.text).font(theme::body(12.5)).color(theme::toast_text_rgba(alpha)));
                            });
                        });
                    ui.add_space(4.0);
                }
            });
    }

    fn ui_confirm(&mut self, ctx: &egui::Context) {
        let Some(d) = self.confirm.as_ref() else { return };
        let mut decision: Option<bool> = None;
        let title = d.title.clone();
        let body = d.body.clone();
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(
                egui::Frame::new()
                    .fill(theme::card())
                    .stroke(Stroke::new(1.0, theme::border_hi()))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(20)),
            )
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(egui::RichText::new(body).font(theme::body(13.5)).color(theme::dim()));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::gradient_button(ui, self.t("确认", "Confirm"), true, 108.0).clicked() {
                            decision = Some(true);
                        }
                        if widgets::ghost_button(ui, self.t("取消", "Cancel"), true, false, 92.0).clicked() {
                            decision = Some(false);
                        }
                    });
                });
            });
        if let Some(ok) = decision {
            let action = self.confirm.take().map(|d| d.action);
            if ok {
                if let Some(action) = action {
                    self.run_confirm(action);
                }
            }
        }
    }

    pub fn run_confirm(&mut self, action: Confirm) {
        match action {
            Confirm::ResetDefaults => {
                let st = DeviceState {
                    connected: self.state.connected,
                    info: self.state.info.clone(),
                    config: default_config(),
                    palette: default_palette(),
                    perkey: vec![0; PERKEY_LEN],
                    layers: default_layers(),
                    macros: Vec::new(),
                    config_valid: true,
                    palette_valid: true,
                };
                self.light.dirty = false;
                self.perkey.dirty = false;
                self.keymap.dirty = [false; 4];
                self.macros.dirty = false;
                self.state = st.clone();
                self.sync_drafts();
                self.apply_state_to_device(&st);
                self.toast(ToastKind::Success, self.t("已恢复默认设置", "Defaults restored"));
            }
            Confirm::ApplyProfile(name) => {
                if let Some(st) = self.load_profile(&name) {
                    self.apply_state_to_device(&st);
                }
            }
        }
    }

    /// Capture keyboard input for the keymap/macro editors.
    fn handle_key_capture(&mut self, ctx: &egui::Context) {
        use egui::{Event, Key};
        let (events, egui_mods): (Vec<(Key, bool)>, egui::Modifiers) = ctx.input(|i| {
            let ev = i
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::Key { key, pressed, repeat, .. } if !*repeat => Some((*key, *pressed)),
                    _ => None,
                })
                .collect();
            (ev, i.modifiers)
        });
        if events.is_empty() {
            return;
        }
        if self.macros.recording {
            for (key, pressed) in events {
                if let Some(code) = egui_key_macro_code(key) {
                    let now = Instant::now();
                    let delay = self.macros.rec_last.map(|t| now.duration_since(t).as_millis() as u32).unwrap_or(0);
                    self.macros.rec_last = Some(now);
                    if let Some(m) = self.macros.macros.get_mut(self.macros.selected) {
                        m.steps.push(crate::model::MacroStep { delay_ms: delay.min(60000), kind: 1, code, pressed });
                    }
                    self.macros.dirty = true;
                }
            }
            return;
        }
        if self.keymap.listening {
            for (key, pressed) in events {
                if !pressed {
                    continue;
                }
                let Some(code) = egui_key_macro_code(key) else { continue };
                // Ignore pure modifier presses while waiting for the main key.
                if (0xE0..=0xE7).contains(&code) {
                    continue;
                }
                let mut mods = 0u8;
                if egui_mods.ctrl { mods |= 0x01; }
                if egui_mods.shift { mods |= 0x02; }
                if egui_mods.alt { mods |= 0x04; }
                if egui_mods.command || egui_mods.mac_cmd { mods |= 0x08; }
                if let Some(led) = self.keymap.selected {
                    if let Some(layer) = self.keymap.layers.get_mut(self.keymap.active) {
                        if let Some(slot) = layer.get_mut(led as usize) {
                            *slot = Action::Key { mods, k1: code, k2: 0 }.encode();
                            self.keymap.dirty[self.keymap.active] = true;
                        }
                    }
                }
                self.keymap.listening = false;
                break;
            }
            return;
        }
        if self.macros.listening {
            for (key, pressed) in events {
                if !pressed {
                    continue;
                }
                let Some(code) = egui_key_macro_code(key) else { continue };
                if (0xE0..=0xE7).contains(&code) {
                    continue;
                }
                if let Some(m) = self.macros.macros.get_mut(self.macros.selected) {
                    m.steps.push(crate::model::MacroStep { delay_ms: 20, kind: 1, code, pressed: true });
                    m.steps.push(crate::model::MacroStep { delay_ms: 20, kind: 1, code, pressed: false });
                }
                self.macros.dirty = true;
                self.macros.listening = false;
                break;
            }
        }
    }
}

/// Map egui keys to USB HID usages (and modifier key codes 0xE0..0xE7 for macros).
pub fn egui_key_macro_code(key: egui::Key) -> Option<u8> {
    use egui::Key::*;
    Some(match key {
        A => 0x04, B => 0x05, C => 0x06, D => 0x07, E => 0x08, F => 0x09, G => 0x0A, H => 0x0B,
        I => 0x0C, J => 0x0D, K => 0x0E, L => 0x0F, M => 0x10, N => 0x11, O => 0x12, P => 0x13,
        Q => 0x14, R => 0x15, S => 0x16, T => 0x17, U => 0x18, V => 0x19, W => 0x1A, X => 0x1B,
        Y => 0x1C, Z => 0x1D,
        Num1 => 0x1E, Num2 => 0x1F, Num3 => 0x20, Num4 => 0x21, Num5 => 0x22, Num6 => 0x23,
        Num7 => 0x24, Num8 => 0x25, Num9 => 0x26, Num0 => 0x27,
        Enter => 0x28, Escape => 0x29, Backspace => 0x2A, Tab => 0x2B, Space => 0x2C,
        Minus => 0x2D, Equals => 0x2E, OpenBracket => 0x2F, CloseBracket => 0x30,
        Backslash => 0x31, Semicolon => 0x33, Quote => 0x34, Backtick => 0x35,
        Comma => 0x36, Period => 0x37, Slash => 0x38,
        F1 => 0x3A, F2 => 0x3B, F3 => 0x3C, F4 => 0x3D, F5 => 0x3E, F6 => 0x3F,
        F7 => 0x40, F8 => 0x41, F9 => 0x42, F10 => 0x43, F11 => 0x44, F12 => 0x45,
        PrintScreen => 0x46, ScrollLock => 0x47, Pause => 0x48,
        Insert => 0x49, Home => 0x4A, PageUp => 0x4B, Delete => 0x4C, End => 0x4D, PageDown => 0x4E,
        ArrowRight => 0x4F, ArrowLeft => 0x50, ArrowDown => 0x51, ArrowUp => 0x52,
        Control => 0xE0, Shift => 0xE1, Alt => 0xE2, // modifiers as macro codes
        _ => return None,
    })
}
