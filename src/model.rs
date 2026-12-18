//! Core domain model: device blocks, key codes, defaults and validation.
//!
//! Everything here is pure data + pure functions so it can be unit-tested
//! without a keyboard attached.

use crate::data::{KEYS, LED_COUNT, MATRIX_LEN};
use serde::{Deserialize, Serialize};

pub const CFG_LEN: usize = 128;
pub const PAL_LEN: usize = 512;
pub const PERKEY_LEN: usize = LED_COUNT * 3;
pub const MACRO_BUF_LEN: usize = 0x1000;

/// Hardware effect number used for the per-key (custom) map on the F87 Pro.
/// The OEM profile lists hardware mode 21 ("self-define") too, but F87 Pro
/// firmware goes dark with 21; mode 18 + config[9]=1 is the verified per-key
/// path.
pub const EFFECT_CUSTOM: u8 = 18;
pub const CFG_CUSTOM: usize = 9;
pub const CFG_EFFECT: usize = 10;
pub const CFG_COLOR_MODE: usize = 12;
pub const CFG_SIDE: usize = 18;
/// Tap layer enable + sensitivity: 0 = off, 1..127 = on with that threshold.
pub const CFG_TAP: usize = 22;
pub const CFG_SLEEP: usize = 24;
pub const CFG_DEBOUNCE: usize = 3;
pub const CFG_MARKER: [u8; 2] = [0x5A, 0xA5];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Connection {
    Wired,
    Wireless,
}

impl Connection {
    pub fn is_wired(self) -> bool {
        matches!(self, Connection::Wired)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct MacroStep {
    /// Delay in milliseconds before this step.
    pub delay_ms: u32,
    /// 1 = key, 2 = mouse button, 3 = X move, 4 = Y move, 5 = wheel.
    pub kind: u8,
    pub code: u8,
    pub pressed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct Macro {
    pub name: String,
    pub steps: Vec<MacroStep>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub name: String,
    pub connection: Option<Connection>,
    pub firmware: Option<u8>,
    pub model: Option<u8>,
    pub battery: Option<u8>,
    pub charging: bool,
    /// Palette / per-key / keymap / macros are readable from the device.
    pub wired_blocks: bool,
}

impl Default for DeviceInfo {
    fn default() -> Self {
        Self {
            name: "AULA F87 PRO".into(),
            connection: None,
            firmware: Some(0x24),
            model: Some(0x0B),
            battery: None,
            charging: false,
            wired_blocks: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceState {
    pub connected: bool,
    pub info: DeviceInfo,
    pub config: Vec<u8>,
    pub palette: Vec<u8>,
    pub perkey: Vec<u8>,
    pub layers: Vec<Vec<u32>>,
    pub macros: Vec<Macro>,
    pub config_valid: bool,
    pub palette_valid: bool,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            connected: false,
            info: DeviceInfo::default(),
            config: default_config(),
            palette: default_palette(),
            perkey: vec![0; PERKEY_LEN],
            layers: default_layers(),
            macros: Vec::new(),
            config_valid: true,
            palette_valid: true,
        }
    }
}

impl DeviceState {
    pub fn connection(&self) -> Option<Connection> {
        self.info.connection
    }
    pub fn is_wired(&self) -> bool {
        matches!(self.info.connection, Some(Connection::Wired))
    }
    pub fn effect(&self) -> u8 {
        if self.config.len() > CFG_EFFECT {
            self.config[CFG_EFFECT]
        } else {
            0
        }
    }
    pub fn is_custom(&self) -> bool {
        self.config.len() > CFG_CUSTOM && self.config[CFG_CUSTOM] == 1
    }
    pub fn debounce(&self) -> u8 {
        self.config.get(CFG_DEBOUNCE).copied().unwrap_or(0)
    }
    pub fn sleep_seconds(&self) -> u32 {
        self.config.get(CFG_SLEEP).copied().unwrap_or(0) as u32 * 30
    }
    pub fn effect_brightness(&self, hw: u8) -> u8 {
        if hw == 0 {
            return 0;
        }
        self.config.get(56 + 2 * hw as usize).copied().unwrap_or(0) & 0x07
    }
    pub fn effect_speed_color(&self, hw: u8) -> (u8, u8) {
        let b = self.config.get(57 + 2 * hw as usize).copied().unwrap_or(0);
        ((b >> 4) & 0x0F, b & 0x0F)
    }
    pub fn side_mode(&self) -> u8 {
        self.config.get(CFG_SIDE).copied().unwrap_or(0)
    }
}

// ────────────────────────────── effects ──────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct EffectDef {
    /// Hardware mode written to config[10].
    pub hw: u8,
    pub zh: &'static str,
    pub en: &'static str,
    pub speed: bool,
    pub color: bool,
    pub random: bool,
}

/// Visible effects for F87 Pro. Hardware modes 6/9/14/18 are masked out by
/// the OEM profile (`LedMask=0x22120`); 18 is repurposed for per-key colours.
pub const EFFECTS: &[EffectDef] = &[
    EffectDef { hw: 1, zh: "常亮模式", en: "Static", speed: false, color: true, random: true },
    EffectDef { hw: 2, zh: "呼吸模式", en: "Breathing", speed: true, color: true, random: true },
    EffectDef { hw: 3, zh: "梦幻彩虹", en: "Rainbow wave", speed: true, color: false, random: false },
    EffectDef { hw: 4, zh: "一触即发", en: "Flash away", speed: true, color: true, random: true },
    EffectDef { hw: 5, zh: "雨中漫步", en: "Raindrops", speed: true, color: true, random: true },
    EffectDef { hw: 7, zh: "涟漪扩散", en: "Ripples", speed: true, color: true, random: true },
    EffectDef { hw: 8, zh: "繁星点点", en: "Twinkling stars", speed: true, color: true, random: true },
    EffectDef { hw: 10, zh: "川流不息", en: "Retro snake", speed: true, color: true, random: true },
    EffectDef { hw: 11, zh: "随波逐流", en: "Neon stream", speed: true, color: true, random: true },
    EffectDef { hw: 12, zh: "如影随形", en: "Reactive", speed: true, color: true, random: true },
    EffectDef { hw: 13, zh: "正弦光波", en: "Sine wave", speed: true, color: true, random: true },
    EffectDef { hw: 15, zh: "旋转风车", en: "Rotating windmill", speed: true, color: false, random: false },
    EffectDef { hw: 16, zh: "七彩瀑布", en: "Colorful waterfall", speed: true, color: false, random: false },
    EffectDef { hw: 17, zh: "花开富贵", en: "Blossoming", speed: true, color: false, random: false },
    EffectDef { hw: EFFECT_CUSTOM, zh: "自定义逐键", en: "Custom per-key", speed: false, color: false, random: false },
];

pub fn effect_def(hw: u8) -> Option<&'static EffectDef> {
    EFFECTS.iter().find(|e| e.hw == hw)
}

pub fn effect_name(hw: u8, zh: bool) -> String {
    if hw == 0 {
        return if zh { "关闭".into() } else { "Off".into() };
    }
    effect_def(hw)
        .map(|e| if zh { e.zh } else { e.en }.to_string())
        .unwrap_or_else(|| format!("Effect {hw}"))
}

pub const SIDE_MODES: [(&str, &str); 5] = [
    ("关闭", "Off"),
    ("彩虹波浪", "Rainbow wave"),
    ("彩虹同辉", "Rainbow together"),
    ("单色常亮", "Solid"),
    ("呼吸", "Breathing"),
];

pub const SLEEP_SECONDS: [u32; 9] = [0, 60, 90, 120, 180, 240, 300, 600, 900];
pub const SLEEP_SECONDS_MAX: u32 = 1200;

// ────────────────────────────── config block ─────────────────────────────

/// Factory config block (128 bytes), assembled from the OEM profile defaults.
pub fn default_config() -> Vec<u8> {
    let mut c = vec![0u8; CFG_LEN];
    let rows: [[u8; 14]; 9] = [
        [0x00, 0x03, 0x03, 0x01, 0x00, 0x00, 0x04, 0x04, 0x07, 0x00, 0x00, 0x20, 0x03, 0x00],
        [0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x02, 0x01, 0x00, 0xFF, 0x0A, 0x00, 0x00, 0x00],
        [0x01, 0x00, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        [0x00; 14],
        [0xFF, 0xFF, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47],
        [0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x47],
        [0x04, 0x47, 0x04, 0x47, 0x04, 0x47, 0x04, 0x37, 0x04, 0x37, 0x04, 0x37, 0x04, 0x37],
        [0x07, 0x47, 0x07, 0x47, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44, 0x07, 0x44],
        [0x07, 0x44, 0x07, 0x44, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
    ];
    for (i, r) in rows.iter().enumerate() {
        c[i * 14..(i + 1) * 14].copy_from_slice(r);
    }
    c[126] = 0x5A;
    c[127] = 0xA5;
    c
}

pub fn validate_config(c: &[u8]) -> bool {
    if c.len() != CFG_LEN {
        return false;
    }
    if c[126] != 0x5A || c[127] != 0xA5 {
        return false;
    }
    if c[1] != 0x03 || c[2] != 0x03 {
        return false;
    }
    if c[3] > 4 {
        return false;
    }
    if c[6] != 0x04 || c[7] != 0x04 || c[8] != 0x07 {
        return false;
    }
    if c[CFG_EFFECT] > 21 {
        return false;
    }
    if c[56] != 0xFF || c[57] != 0xFF {
        return false;
    }
    // Effects 1..18 carry brightness 0..4 and speed 0..4 + colour slot 0..7.
    // Later rows in the OEM template use 0x07 in the brightness column and
    // are not exposed by the F87 Pro firmware.
    for i in 0..18 {
        let b = c[58 + i * 2];
        let s = c[59 + i * 2] >> 4;
        let col = c[59 + i * 2] & 0x0F;
        if b > 4 || s > 4 || col > 7 {
            return false;
        }
    }
    true
}

pub fn config_set_effect(c: &mut [u8], hw: u8) {
    if c.len() != CFG_LEN {
        return;
    }
    c[CFG_EFFECT] = hw;
    c[CFG_CUSTOM] = u8::from(hw == EFFECT_CUSTOM);
}

pub fn config_effect_brightness(c: &mut [u8], hw: u8, value: u8) {
    if hw == 0 || c.len() != CFG_LEN {
        return;
    }
    let i = 56 + 2 * hw as usize;
    c[i] = value.min(4);
}

pub fn config_effect_speed_color(c: &mut [u8], hw: u8, speed: u8, color: u8) {
    if hw == 0 || c.len() != CFG_LEN {
        return;
    }
    let i = 57 + 2 * hw as usize;
    c[i] = ((speed & 0x0F) << 4) | (color & 0x0F);
}

pub fn config_set_debounce(c: &mut [u8], stage: u8) {
    if c.len() == CFG_LEN {
        c[CFG_DEBOUNCE] = stage.min(4);
    }
}

pub fn config_set_sleep(c: &mut [u8], seconds: u32) {
    if c.len() == CFG_LEN {
        let s = (seconds / 30).min(40) as u8;
        c[CFG_SLEEP] = s;
    }
}

pub fn config_set_side(c: &mut [u8], mode: u8, color: u8, brightness: u8, speed: u8) {
    if c.len() == CFG_LEN {
        c[CFG_SIDE] = mode.min(4);
        c[CFG_SIDE + 1] = color.min(7);
        c[CFG_SIDE + 2] = brightness.min(4);
        c[CFG_SIDE + 3] = speed.min(4);
    }
}

/// Tap layer: byte 22 holds 0 for off, otherwise 1..127 as the sensitivity
/// (the same scale the OEM driver's Tap slider uses; 127 is the default).
pub fn config_tap(c: &[u8]) -> (bool, u8) {
    let v = c.get(CFG_TAP).copied().unwrap_or(0);
    (v > 0, v)
}

pub fn config_set_tap(c: &mut [u8], enabled: bool, sensitivity: u8) {
    if c.len() == CFG_LEN {
        c[CFG_TAP] = if enabled { sensitivity.clamp(1, 127) } else { 0 };
    }
}

// ────────────────────────────── palette block ────────────────────────────

pub const FACTORY_COLORS: [[u8; 3]; 7] = [
    [255, 0, 0],
    [0, 255, 0],
    [0, 0, 255],
    [255, 255, 0],
    [255, 0, 255],
    [0, 255, 255],
    [255, 255, 255],
];

pub fn default_palette() -> Vec<u8> {
    let mut p = vec![0u8; PAL_LEN];
    for row in 1..24 {
        for (slot, col) in FACTORY_COLORS.iter().enumerate() {
            let o = row * 21 + slot * 3;
            if o + 2 < PAL_LEN {
                p[o..o + 3].copy_from_slice(col);
            }
        }
    }
    p[506] = 0x5A;
    p[507] = 0xA5;
    p
}

pub fn validate_palette(p: &[u8]) -> bool {
    if p.len() != PAL_LEN {
        return false;
    }
    if p[506] != 0x5A || p[507] != 0xA5 {
        return false;
    }
    p[..21].iter().all(|&b| b == 0)
}

pub fn palette_set(p: &mut [u8], hw: u8, slot: u8, rgb: [u8; 3]) {
    let o = hw as usize * 21 + (slot as usize).min(6) * 3;
    if o + 2 < p.len() {
        p[o..o + 3].copy_from_slice(&rgb);
    }
}

pub fn palette_get(p: &[u8], hw: u8, slot: u8) -> [u8; 3] {
    let o = hw as usize * 21 + (slot as usize).min(6) * 3;
    if o + 2 < p.len() {
        [p[o], p[o + 1], p[o + 2]]
    } else {
        [0, 0, 0]
    }
}

// ────────────────────────────── per-key block ────────────────────────────

/// Per-key block: three 126-byte planes (R, G, B).
pub fn perkey_set(block: &mut [u8], led: usize, rgb: [u8; 3]) {
    if led < LED_COUNT && block.len() >= PERKEY_LEN {
        block[led] = rgb[0];
        block[LED_COUNT + led] = rgb[1];
        block[LED_COUNT * 2 + led] = rgb[2];
    }
}

pub fn perkey_get(block: &[u8], led: usize) -> [u8; 3] {
    if led < LED_COUNT && block.len() >= PERKEY_LEN {
        [block[led], block[LED_COUNT + led], block[LED_COUNT * 2 + led]]
    } else {
        [0, 0, 0]
    }
}

pub fn validate_perkey(block: &[u8]) -> bool {
    block.len() == PERKEY_LEN
}

// ────────────────────────────── key codes ────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Disabled,
    Key { mods: u8, k1: u8, k2: u8 },
    Consumer(u16),
    Macro { mode: u8, count: u8, index: u8 },
    MouseClick(u8),
    MouseWheelUp,
    MouseWheelDown,
    System(u8),
    Light { field: u8, dir: u8, target: u8 },
    Fn(u8),
    Raw(u32),
}

impl Action {
    pub fn encode(&self) -> u32 {
        let b: [u8; 4] = match self {
            Action::Disabled => [0, 0, 0, 0],
            Action::Key { mods, k1, k2 } => [0, *mods, *k2, *k1],
            Action::Consumer(u) => [2, 0, (u >> 8) as u8, *u as u8],
            Action::Macro { mode, count, index } => [3, *mode, *count, *index],
            Action::MouseClick(btn) => [1, 1, *btn, 0],
            Action::MouseWheelUp => [1, 8, 0, 0],
            Action::MouseWheelDown => [1, 9, 0, 0],
            Action::System(id) => [7, 0, 0, *id],
            Action::Light { field, dir, target } => [8, *field, *dir, *target],
            Action::Fn(n) => [0x0D, *n, 0, 0],
            Action::Raw(v) => v.to_le_bytes(),
        };
        u32::from_le_bytes(b)
    }

    pub fn decode(code: u32) -> Action {
        let b = code.to_le_bytes();
        match b[0] {
            0 => {
                if code == 0 {
                    Action::Disabled
                } else {
                    Action::Key { mods: b[1], k1: b[3], k2: b[2] }
                }
            }
            1 => match (b[1], b[2], b[3]) {
                (1, btn, 0) => Action::MouseClick(btn),
                (8, 0, 0) => Action::MouseWheelUp,
                (9, 0, 0) => Action::MouseWheelDown,
                _ => Action::Raw(code),
            },
            2 => Action::Consumer(u16::from_be_bytes([b[2], b[3]])),
            3 => Action::Macro { mode: b[1], count: b[2], index: b[3] },
            7 => Action::System(b[3]),
            8 => Action::Light { field: b[1], dir: b[2], target: b[3] },
            0x0D => Action::Fn(b[1]),
            _ => Action::Raw(code),
        }
    }
}

/// Consumer (media) usages from the USB HID usage page 0x0C.
pub const CONSUMER_KEYS: &[(u16, &str, &str)] = &[
    (0x00CD, "播放/暂停", "Play/Pause"),
    (0x00B5, "下一曲", "Next track"),
    (0x00B6, "上一曲", "Previous track"),
    (0x00B7, "停止", "Stop"),
    (0x00E2, "静音", "Mute"),
    (0x00E9, "音量 +", "Volume +"),
    (0x00EA, "音量 -", "Volume -"),
    (0x006F, "屏幕亮度 +", "Brightness +"),
    (0x0070, "屏幕亮度 -", "Brightness -"),
    (0x018A, "邮件", "Mail"),
    (0x0223, "浏览器主页", "Browser home"),
    (0x0221, "浏览器搜索", "Browser search"),
    (0x0192, "计算器", "Calculator"),
    (0x022A, "收藏夹", "Favorites"),
    (0x0183, "播放器", "Media player"),
    (0x0194, "我的电脑", "My computer"),
];

pub const MOUSE_BUTTONS: &[(u8, &str, &str)] = &[
    (1, "鼠标左键", "Left click"),
    (2, "鼠标右键", "Right click"),
    (3, "鼠标中键", "Middle click"),
    (4, "后退", "Back"),
    (5, "前进", "Forward"),
];

pub const SYSTEM_KEYS: &[(u8, &str, &str)] = &[
    (1, "锁 Win 键", "Lock Win key"),
    (2, "锁定键盘", "Lock keyboard"),
];

pub const LIGHT_KEYS: &[(u8, u8, u8, &str, &str)] = &[
    (3, 1, 0, "亮度 +", "Brightness +"),
    (3, 2, 0, "亮度 -", "Brightness -"),
    (4, 1, 0, "速度 +", "Speed +"),
    (4, 2, 0, "速度 -", "Speed -"),
];

/// Standard keyboard usages worth exposing in pickers.
pub const USAGE_KEYS: &[(u8, &str)] = &[
    (0x04, "A"), (0x05, "B"), (0x06, "C"), (0x07, "D"), (0x08, "E"), (0x09, "F"),
    (0x0A, "G"), (0x0B, "H"), (0x0C, "I"), (0x0D, "J"), (0x0E, "K"), (0x0F, "L"),
    (0x10, "M"), (0x11, "N"), (0x12, "O"), (0x13, "P"), (0x14, "Q"), (0x15, "R"),
    (0x16, "S"), (0x17, "T"), (0x18, "U"), (0x19, "V"), (0x1A, "W"), (0x1B, "X"),
    (0x1C, "Y"), (0x1D, "Z"),
    (0x1E, "1"), (0x1F, "2"), (0x20, "3"), (0x21, "4"), (0x22, "5"), (0x23, "6"),
    (0x24, "7"), (0x25, "8"), (0x26, "9"), (0x27, "0"),
    (0x28, "Enter"), (0x29, "Esc"), (0x2A, "Backspace"), (0x2B, "Tab"), (0x2C, "Space"),
    (0x2D, "-"), (0x2E, "="), (0x2F, "["), (0x30, "]"), (0x31, "\\"), (0x33, ";"),
    (0x34, "'"), (0x35, "`"), (0x36, ","), (0x37, "."), (0x38, "/"), (0x39, "CapsLock"),
    (0x3A, "F1"), (0x3B, "F2"), (0x3C, "F3"), (0x3D, "F4"), (0x3E, "F5"), (0x3F, "F6"),
    (0x40, "F7"), (0x41, "F8"), (0x42, "F9"), (0x43, "F10"), (0x44, "F11"), (0x45, "F12"),
    (0x46, "PrtSc"), (0x47, "ScrLk"), (0x48, "Pause"), (0x49, "Insert"), (0x4A, "Home"),
    (0x4B, "PgUp"), (0x4C, "Delete"), (0x4D, "End"), (0x4E, "PgDn"), (0x4F, "Right"),
    (0x50, "Left"), (0x51, "Down"), (0x52, "Up"), (0x53, "NumLock"), (0x54, "Num /"),
    (0x55, "Num *"), (0x56, "Num -"), (0x57, "Num +"), (0x58, "Num Enter"),
    (0x59, "Num 1"), (0x5A, "Num 2"), (0x5B, "Num 3"), (0x5C, "Num 4"), (0x5D, "Num 5"),
    (0x5E, "Num 6"), (0x5F, "Num 7"), (0x60, "Num 8"), (0x61, "Num 9"), (0x62, "Num 0"),
    (0x63, "Num ."), (0x64, "\\ (ISO)"), (0x65, "Menu"),
];

pub fn usage_name(u: u8) -> String {
    USAGE_KEYS
        .iter()
        .find(|(k, _)| *k == u)
        .map(|(_, n)| (*n).to_string())
        .unwrap_or_else(|| format!("Usage 0x{u:02X}"))
}

pub const MOD_BITS: [u8; 8] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80];
pub const MOD_LABELS: [&str; 8] = ["Ctrl", "Shift", "Alt", "Win", "RCtrl", "RShift", "RAlt", "RWin"];

pub fn mods_text(mods: u8, zh: bool) -> String {
    let mut parts = Vec::new();
    for i in 0..8 {
        if mods & MOD_BITS[i] != 0 {
            parts.push(MOD_LABELS[i]);
        }
    }
    if parts.is_empty() {
        if zh { "无".into() } else { "None".into() }
    } else {
        parts.join(" + ")
    }
}

/// Windows virtual key → USB HID keyboard usage.
pub fn vk_to_hid(vk: u8) -> Option<u8> {
    let u = match vk {
        0x41..=0x5A => vk - 0x41 + 0x04,
        0x31..=0x39 => vk - 0x31 + 0x1E,
        0x30 => 0x27,
        0x08 => 0x2A, 0x09 => 0x2B, 0x0D => 0x28, 0x1B => 0x29, 0x20 => 0x2C,
        0x14 => 0x39, // Caps Lock
        0x70..=0x7B => vk - 0x70 + 0x3A,
        0x2C => 0x46, 0x91 => 0x47, 0x13 => 0x48,
        0x2D => 0x49, 0x24 => 0x4A, 0x21 => 0x4B, 0x2E => 0x4C, 0x23 => 0x4D, 0x22 => 0x4E,
        0x27 => 0x4F, 0x25 => 0x50, 0x28 => 0x51, 0x26 => 0x52, 0x90 => 0x53,
        0x6F => 0x54, 0x6A => 0x55, 0x6D => 0x56, 0x6B => 0x57, 0xFD => 0x58,
        0x60..=0x69 => match vk {
            0x60 => 0x62, 0x61 => 0x59, 0x62 => 0x5A, 0x63 => 0x5B, 0x64 => 0x5C,
            0x65 => 0x5D, 0x66 => 0x5E, 0x67 => 0x5F, 0x68 => 0x60, _ => 0x61,
        },
        0x6E => 0x63, 0x5D => 0x65,
        0xBA => 0x33, 0xBB => 0x2E, 0xBC => 0x36, 0xBD => 0x2D, 0xBE => 0x37, 0xBF => 0x38,
        0xC0 => 0x35, 0xDB => 0x2F, 0xDC => 0x31, 0xDD => 0x30, 0xDE => 0x34,
        0x7C..=0x87 => vk - 0x7C + 0x68,
        _ => return None,
    };
    Some(u)
}

pub fn vk_to_consumer(vk: u8) -> Option<u16> {
    Some(match vk {
        0xAD => 0x00E2, 0xAE => 0x00EA, 0xAF => 0x00E9,
        0xB0 => 0x00B5, 0xB1 => 0x00B6, 0xB2 => 0x00B7, 0xB3 => 0x00CD,
        _ => return None,
    })
}

pub fn vk_mod_bit(vk: u8) -> Option<u8> {
    Some(match vk {
        0xA2 => 0x01, 0xA0 => 0x02, 0xA4 => 0x04, 0x5B => 0x08,
        0xA3 => 0x10, 0xA1 => 0x20, 0xA5 => 0x40, 0x5C => 0x80,
        _ => return None,
    })
}

/// Convert a KB.ini `[KEY]` entry to a hardware key code.
pub fn factory_key_code(vk: u8, mods: u8) -> u32 {
    if vk == 0xFA {
        return Action::Fn(0).encode();
    }
    if let Some(bit) = vk_mod_bit(vk) {
        return Action::Key { mods: bit | mods, k1: 0, k2: 0 }.encode();
    }
    if let Some(u) = vk_to_hid(vk) {
        return Action::Key { mods, k1: u, k2: 0 }.encode();
    }
    if let Some(u) = vk_to_consumer(vk) {
        return Action::Consumer(u).encode();
    }
    0
}

pub fn empty_layer() -> Vec<u32> {
    let mut l = vec![0u32; MATRIX_LEN];
    l[MATRIX_LEN - 1] = 0xA55A_0000;
    l
}

pub fn default_layers() -> Vec<Vec<u32>> {
    let mut base = empty_layer();
    for k in KEYS {
        base[k.led as usize] = factory_key_code(k.vk, k.mods);
    }
    let mut fn1 = empty_layer();
    for k in KEYS {
        if let Some(d) = k.fn1 {
            fn1[k.led as usize] = d.swap_bytes();
        }
    }
    vec![base, fn1, empty_layer(), empty_layer()]
}

pub fn layer_to_bytes(layer: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(MATRIX_LEN * 4);
    for i in 0..MATRIX_LEN {
        let v = layer.get(i).copied().unwrap_or(0);
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub fn layer_from_bytes(data: &[u8]) -> Option<Vec<u32>> {
    if data.len() < MATRIX_LEN * 4 {
        return None;
    }
    let mut l = Vec::with_capacity(MATRIX_LEN);
    for i in 0..MATRIX_LEN {
        l.push(u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().ok()?));
    }
    Some(l)
}

pub fn validate_layer(layer: &[u32]) -> bool {
    layer.len() == MATRIX_LEN && layer[MATRIX_LEN - 1] == 0xA55A_0000
}

// ────────────────────────────── macros ───────────────────────────────────

pub fn encode_macros(macros: &[Macro]) -> Result<Vec<u8>, String> {
    let n = macros.len();
    let mut records: Vec<Vec<u8>> = Vec::with_capacity(n);
    for m in macros {
        let units: Vec<u16> = m.name.chars().take(30).collect::<String>().encode_utf16().collect();
        let name_bytes = units.len() * 2;
        if name_bytes > 60 {
            return Err("macro name is too long".into());
        }
        let mut rec = vec![name_bytes as u8];
        for u in &units {
            rec.extend_from_slice(&u.to_le_bytes());
        }
        for s in &m.steps {
            let d = s.delay_ms.min(0xFFFFF);
            let b0 = if s.pressed { 0x80 } else { 0 } | ((s.kind & 0x07) << 4) | ((d >> 16) as u8 & 0x0F);
            rec.push(b0);
            rec.push((d >> 8) as u8);
            rec.push(d as u8);
            rec.push(s.code);
        }
        records.push(rec);
    }
    let header_len = n * 4;
    let mut cur = header_len;
    let mut out = vec![0u8; MACRO_BUF_LEN];
    for (i, r) in records.iter().enumerate() {
        if cur + r.len() > MACRO_BUF_LEN {
            return Err("macro buffer is full (4096 bytes)".into());
        }
        let off = cur as u16;
        out[i * 4..i * 4 + 2].copy_from_slice(&off.to_le_bytes());
        out[i * 4 + 2..i * 4 + 4].copy_from_slice(&(r.len() as u16).to_le_bytes());
        out[cur..cur + r.len()].copy_from_slice(r);
        cur += r.len();
    }
    Ok(out)
}

pub fn decode_macros(buf: &[u8]) -> Vec<Macro> {
    if buf.len() < 4 {
        return Vec::new();
    }
    let first_off = u16::from_le_bytes([buf[0], buf[1]]) as usize;
    let n = if first_off >= 4 && first_off % 4 == 0 { first_off / 4 } else { 0 };
    let mut out = Vec::new();
    for i in 0..n.min(64) {
        let h = i * 4;
        if h + 4 > buf.len() {
            break;
        }
        let off = u16::from_le_bytes([buf[h], buf[h + 1]]) as usize;
        let size = u16::from_le_bytes([buf[h + 2], buf[h + 3]]) as usize;
        if off + size > buf.len() || size < 1 {
            break;
        }
        let rec = &buf[off..off + size];
        let name_bytes = rec[0] as usize;
        if name_bytes % 2 != 0 || 1 + name_bytes > rec.len() {
            continue;
        }
        let units: Vec<u16> = rec[1..1 + name_bytes]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let name = String::from_utf16_lossy(&units);
        let mut steps = Vec::new();
        for c in rec[1 + name_bytes..].chunks_exact(4) {
            let d = (((c[0] & 0x0F) as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32;
            steps.push(MacroStep {
                delay_ms: d,
                kind: (c[0] >> 4) & 0x07,
                code: c[3],
                pressed: c[0] & 0x80 != 0,
            });
        }
        out.push(Macro { name, steps });
    }
    out
}

pub fn macro_summary(m: &Macro, zh: bool) -> String {
    if m.steps.is_empty() {
        return if zh { "空宏".into() } else { "Empty".into() };
    }
    let total: u32 = m.steps.iter().map(|s| s.delay_ms).sum();
    if zh {
        format!("{} 步 · {:.1}s", m.steps.len(), total as f32 / 1000.0)
    } else {
        format!("{} steps · {:.1}s", m.steps.len(), total as f32 / 1000.0)
    }
}

pub fn key_label(label: &str) -> String {
    match label {
        "SrcLock" => "ScrLk".into(),
        "CapsLock" => "Caps".into(),
        "Backspace" => "Bksp".into(),
        "Delete" => "Del".into(),
        "Insert" => "Ins".into(),
        "LCtrl" | "RCtrl" => "Ctrl".into(),
        "LShift" | "RShift" => "Shift".into(),
        "LAlt" | "RAlt" => "Alt".into(),
        "LWin" | "RWin" => "Win".into(),
        "FN" => "Fn".into(),
        "App" => "Menu".into(),
        "Space" => "".into(),
        other => other.to_string(),
    }
}

pub fn key_by_led(led: u8) -> Option<&'static crate::data::KeyDef> {
    KEYS.iter().find(|k| k.led == led)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert!(validate_config(&default_config()));
        assert!(validate_palette(&default_palette()));
        let layers = default_layers();
        assert!(validate_layer(&layers[0]));
        assert!(validate_layer(&layers[1]));
        assert_eq!(layers[0][0], Action::Key { mods: 0, k1: 0x29, k2: 0 }.encode());
        assert_eq!(layers[0][59], Action::Fn(0).encode());
        // KB.ini sanity: Esc, A, Space, arrow keys and the F1 Fn combo.
        assert_eq!(layers[0][9], Action::Key { mods: 0, k1: 0x04, k2: 0 }.encode());
        assert_eq!(layers[0][35], Action::Key { mods: 0, k1: 0x2C, k2: 0 }.encode());
        assert_eq!(layers[0][101], Action::Key { mods: 0, k1: 0x4F, k2: 0 }.encode());
        // CapsLock must default to the real Caps Lock usage, not Disabled.
        assert_eq!(layers[0][3], Action::Key { mods: 0, k1: 0x39, k2: 0 }.encode());
        assert_eq!(layers[1][12], Action::Consumer(0x0070).encode());
        assert_eq!(layers[1][0], 0x07000004u32.swap_bytes());
    }

    #[test]
    fn config_accessors() {
        let mut c = default_config();
        config_set_effect(&mut c, EFFECT_CUSTOM);
        assert_eq!(c[CFG_EFFECT], 18);
        assert_eq!(c[CFG_CUSTOM], 1);
        config_effect_brightness(&mut c, 3, 2);
        config_effect_speed_color(&mut c, 3, 4, 7);
        assert_eq!(c[56 + 6], 2);
        assert_eq!(c[57 + 6], 0x47);
        config_set_debounce(&mut c, 3);
        config_set_sleep(&mut c, 600);
        assert_eq!(c[CFG_DEBOUNCE], 3);
        assert_eq!(c[CFG_SLEEP], 20);
        config_set_side(&mut c, 4, 2, 1, 3);
        assert_eq!(&c[CFG_SIDE..CFG_SIDE + 4], &[4, 2, 1, 3]);
        config_set_tap(&mut c, true, 62);
        assert_eq!(config_tap(&c), (true, 62));
        config_set_tap(&mut c, false, 62);
        assert_eq!(config_tap(&c), (false, 0));
    }

    #[test]
    fn action_roundtrip() {
        for a in [
            Action::Disabled,
            Action::Key { mods: 0x05, k1: 0x2B, k2: 0x04 },
            Action::Consumer(0x00CD),
            Action::Macro { mode: 1, count: 3, index: 2 },
            Action::MouseClick(2),
            Action::MouseWheelUp,
            Action::System(1),
            Action::Light { field: 3, dir: 1, target: 0 },
            Action::Fn(0),
        ] {
            assert_eq!(Action::decode(a.encode()), a);
        }
    }

    #[test]
    fn macro_roundtrip() {
        let ms = vec![Macro {
            name: "测试宏".into(),
            steps: vec![
                MacroStep { delay_ms: 15, kind: 1, code: 0x04, pressed: true },
                MacroStep { delay_ms: 40, kind: 1, code: 0x04, pressed: false },
            ],
        }];
        let encoded = encode_macros(&ms).unwrap();
        assert_eq!(encoded.len(), MACRO_BUF_LEN);
        assert_eq!(decode_macros(&encoded), ms);
    }

    #[test]
    fn palette_roundtrip() {
        let mut p = default_palette();
        palette_set(&mut p, 1, 0, [1, 2, 3]);
        assert_eq!(palette_get(&p, 1, 0), [1, 2, 3]);
        assert!(validate_palette(&p));
    }

    #[test]
    fn perkey_roundtrip() {
        let mut b = vec![0u8; PERKEY_LEN];
        perkey_set(&mut b, 42, [9, 8, 7]);
        assert_eq!(perkey_get(&b, 42), [9, 8, 7]);
    }
}
