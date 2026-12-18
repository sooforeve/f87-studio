//! Visual language: colors, fonts, egui style and programmatic app icon.

use std::sync::{Arc, OnceLock, RwLock};

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle, Visuals};

use crate::platform;

/// User-selectable appearance mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

impl ThemeMode {
    pub fn key(self) -> &'static str {
        match self {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
            ThemeMode::System => "system",
        }
    }
    pub fn from_key(s: &str) -> Self {
        match s {
            "light" => ThemeMode::Light,
            "system" => ThemeMode::System,
            _ => ThemeMode::Dark,
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    dark: bool,
    bg: Color32,
    bg_glow: Color32,
    card: Color32,
    card2: Color32,
    card3: Color32,
    border: Color32,
    border_hi: Color32,
    text: Color32,
    dim: Color32,
    faint: Color32,
    accent: Color32,
    accent_soft: Color32,
    accent2: Color32,
    good: Color32,
    warn: Color32,
    bad: Color32,
    pink: Color32,
    sidebar: Color32,
    canvas: Color32,
    info_bg: Color32,
    warn_bg: Color32,
    toast_bg: Color32,
    toast_text: Color32,
    accent_text: Color32,
    key_empty: Color32,
    key_border: Color32,
    glow1: Color32,
    glow2: Color32,
}

const fn rgb8(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const DARK: Palette = Palette {
    dark: true,
    bg: rgb8(8, 10, 15),
    bg_glow: rgb8(20, 16, 42),
    card: rgb8(17, 21, 31),
    card2: rgb8(24, 29, 44),
    card3: rgb8(31, 37, 56),
    border: rgb8(38, 46, 66),
    border_hi: rgb8(70, 82, 118),
    text: rgb8(233, 237, 248),
    dim: rgb8(146, 155, 180),
    faint: rgb8(94, 104, 130),
    accent: rgb8(124, 108, 255),
    accent_soft: rgb8(56, 52, 110),
    accent2: rgb8(34, 211, 238),
    good: rgb8(52, 211, 153),
    warn: rgb8(251, 191, 36),
    bad: rgb8(248, 113, 113),
    pink: rgb8(244, 114, 182),
    sidebar: rgb8(11, 13, 20),
    canvas: rgb8(10, 13, 21),
    info_bg: rgb8(18, 30, 46),
    warn_bg: rgb8(42, 32, 18),
    toast_bg: rgb8(18, 22, 33),
    toast_text: rgb8(235, 239, 250),
    accent_text: rgb8(196, 190, 255),
    key_empty: rgb8(27, 32, 47),
    key_border: rgb8(46, 54, 78),
    glow1: Color32::from_rgba_unmultiplied_const(86, 72, 220, 20),
    glow2: Color32::from_rgba_unmultiplied_const(20, 170, 200, 14),
};

const LIGHT: Palette = Palette {
    dark: false,
    bg: rgb8(244, 246, 251),
    bg_glow: rgb8(236, 234, 248),
    card: rgb8(255, 255, 255),
    card2: rgb8(243, 245, 250),
    card3: rgb8(233, 236, 245),
    border: rgb8(219, 223, 235),
    border_hi: rgb8(150, 160, 190),
    text: rgb8(28, 32, 48),
    dim: rgb8(88, 97, 120),
    faint: rgb8(128, 137, 160),
    accent: rgb8(99, 84, 235),
    accent_soft: rgb8(226, 222, 255),
    accent2: rgb8(9, 145, 178),
    good: rgb8(13, 148, 104),
    warn: rgb8(176, 116, 8),
    bad: rgb8(205, 58, 58),
    pink: rgb8(200, 58, 140),
    sidebar: rgb8(239, 241, 247),
    canvas: rgb8(250, 251, 255),
    info_bg: rgb8(226, 238, 250),
    warn_bg: rgb8(253, 243, 214),
    toast_bg: rgb8(255, 255, 255),
    toast_text: rgb8(28, 32, 48),
    accent_text: rgb8(70, 55, 200),
    key_empty: rgb8(235, 238, 246),
    key_border: rgb8(196, 202, 216),
    glow1: Color32::from_rgba_unmultiplied_const(86, 72, 220, 16),
    glow2: Color32::from_rgba_unmultiplied_const(20, 170, 200, 12),
};

fn cell() -> &'static RwLock<Palette> {
    static PAL: OnceLock<RwLock<Palette>> = OnceLock::new();
    PAL.get_or_init(|| RwLock::new(DARK))
}

fn pal() -> Palette {
    *cell().read().unwrap()
}

pub fn is_dark() -> bool {
    cell().read().unwrap().dark
}

macro_rules! color_getter {
    ($($name:ident),* $(,)?) => {
        $(pub fn $name() -> Color32 { cell().read().unwrap().$name })*
    };
}

color_getter!(
    bg, bg_glow, card, card2, card3, border, border_hi, text, dim, faint, accent, accent_soft,
    accent2, good, warn, bad, pink, sidebar, canvas, info_bg, warn_bg, toast_bg, toast_text,
    accent_text, key_empty, key_border, glow1, glow2,
);

/// Soft tinted background for status pills / icon tiles.
pub fn pill_bg(c: Color32) -> Color32 {
    lerp_color(card2(), c, if is_dark() { 0.18 } else { 0.14 })
}

pub fn toast_bg_rgba(alpha: u8) -> Color32 {
    let c = toast_bg();
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

pub fn toast_text_rgba(alpha: u8) -> Color32 {
    let c = toast_text();
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Effective brightness of a mode; `System` reads the Windows personalization setting.
pub fn effective_dark(mode: ThemeMode) -> bool {
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => platform::system_dark_mode(),
    }
}

/// Switch the active palette when needed and re-apply egui visuals.
/// Returns whether the effective theme is dark.
pub fn apply(ctx: &egui::Context, mode: ThemeMode) -> bool {
    let dark = effective_dark(mode);
    if is_dark() != dark {
        *cell().write().unwrap() = if dark { DARK } else { LIGHT };
        apply_visuals(ctx);
    }
    dark
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Configure egui style + fonts. Called once at startup.
pub fn setup(ctx: &egui::Context) {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let regular = load_font(&[
        &format!("{windir}\\Fonts\\msyh.ttc"),
        &format!("{windir}\\Fonts\\simhei.ttf"),
        &format!("{windir}\\Fonts\\segoeui.ttf"),
    ]);
    let bold_font = load_font(&[
        &format!("{windir}\\Fonts\\msyhbd.ttc"),
        &format!("{windir}\\Fonts\\seguisb.ttf"),
        &format!("{windir}\\Fonts\\segoeuib.ttf"),
    ]);

    let mut fonts = FontDefinitions::default();
    let mut prop = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(data) = regular {
        fonts
            .font_data
            .insert("cjk".to_owned(), Arc::new(FontData::from_owned(data)));
        prop.insert(0, "cjk".to_owned());
    }
    if let Some(data) = bold_font {
        fonts
            .font_data
            .insert("cjk_bold".to_owned(), Arc::new(FontData::from_owned(data)));
        fonts.families.insert(
            FontFamily::Name("bold".into()),
            vec!["cjk_bold".to_owned(), "cjk".to_owned()],
        );
    } else {
        fonts.families.insert(
            FontFamily::Name("bold".into()),
            prop.clone(),
        );
    }
    fonts.families.insert(FontFamily::Proportional, prop);
    ctx.set_fonts(fonts);

    apply_visuals(ctx);
}

/// (Re)build egui visuals from the active palette.
pub fn apply_visuals(ctx: &egui::Context) {
    let dark = is_dark();
    let mut visuals = if dark { Visuals::dark() } else { Visuals::light() };
    visuals.override_text_color = Some(text());
    visuals.panel_fill = bg();
    visuals.window_fill = card();
    visuals.faint_bg_color = card2();
    visuals.extreme_bg_color = canvas();
    visuals.window_stroke = egui::Stroke::new(1.0, border());
    visuals.selection.bg_fill = accent().linear_multiply(0.45);
    visuals.selection.stroke = egui::Stroke::new(1.0, text());
    visuals.widgets.noninteractive.bg_fill = card();
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, border());
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, text());
    visuals.widgets.inactive.bg_fill = card2();
    visuals.widgets.inactive.weak_bg_fill = card2();
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, border());
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, dim());
    visuals.widgets.hovered.bg_fill = card3();
    visuals.widgets.hovered.weak_bg_fill = card3();
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, border_hi());
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, text());
    visuals.widgets.active.bg_fill = accent_soft();
    visuals.widgets.active.weak_bg_fill = accent_soft();
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, accent());
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, text());
    visuals.widgets.open.bg_fill = card3();
    visuals.widgets.open.weak_bg_fill = card3();
    visuals.window_corner_radius = egui::CornerRadius::same(14);

    ctx.all_styles_mut(|style| {
        style.visuals = visuals.clone();
        style.spacing.item_spacing = egui::vec2(10.0, 10.0);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
        style.spacing.window_margin = egui::Margin::same(14);
        style.spacing.menu_margin = egui::Margin::same(8);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = true;
        style.spacing.interact_size = egui::vec2(40.0, 34.0);
        style.text_styles.insert(TextStyle::Body, body(14.0));
        style.text_styles.insert(TextStyle::Button, body(14.0));
        style.text_styles.insert(TextStyle::Heading, bold(26.0));
        style.text_styles.insert(TextStyle::Small, body(11.5));
        style.text_styles.insert(TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace));
    });
    ctx.set_visuals(visuals);
}

fn load_font(paths: &[&String]) -> Option<Vec<u8>> {
    for p in paths {
        if let Ok(bytes) = std::fs::read(p) {
            if bytes.len() > 4096 {
                return Some(bytes);
            }
        }
    }
    None
}

/// Project icon (`appico.ico`, 32-bit BMP entries drawn for F87 Studio) decoded to RGBA.
/// Falls back to a generated tile only if the embedded file is unusable.
pub fn app_icon() -> egui::IconData {
    if let Some(icon) = decode_ico(include_bytes!("../assets/appico.ico")) {
        return icon;
    }
    generated_icon()
}

fn decode_ico(bytes: &[u8]) -> Option<egui::IconData> {
    if bytes.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let mut best: Option<(u32, usize, usize, usize)> = None; // (w, offset, size, bpp)
    for i in 0..count {
        let e = 6 + i * 16;
        if e + 16 > bytes.len() {
            break;
        }
        let w = if bytes[e] == 0 { 256 } else { bytes[e] as usize };
        let h = if bytes[e + 1] == 0 { 256 } else { bytes[e + 1] as usize };
        let bpp = u16::from_le_bytes([bytes[e + 6], bytes[e + 7]]) as usize;
        let size = u32::from_le_bytes(bytes[e + 8..e + 12].try_into().ok()?) as usize;
        let off = u32::from_le_bytes(bytes[e + 12..e + 16].try_into().ok()?) as usize;
        if w != h || off + size > bytes.len() || bpp != 32 || w > 256 {
            continue;
        }
        if best.map(|(bw, ..)| w as u32 > bw).unwrap_or(true) {
            best = Some((w as u32, off, size, bpp));
        }
    }
    let (w, off, _size, _bpp) = best?;
    let d = &bytes[off..];
    let bi_size = u32::from_le_bytes(d[0..4].try_into().ok()?) as usize;
    if bi_size < 40 || d.len() < bi_size + (w as usize) * (w as usize) * 4 {
        return None;
    }
    let width = u32::from_le_bytes(d[4..8].try_into().ok()?) as usize;
    let height = (u32::from_le_bytes(d[8..12].try_into().ok()?) as usize) / 2;
    if width != w as usize || height != w as usize {
        return None;
    }
    let pixels = &d[bi_size..bi_size + width * height * 4];
    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        let src_row = height - 1 - y; // bottom-up BMP
        let src = &pixels[src_row * width * 4..(src_row + 1) * width * 4];
        let dst = &mut rgba[y * width * 4..(y + 1) * width * 4];
        for x in 0..width {
            dst[x * 4] = src[x * 4 + 2]; // B,G,R,A -> R,G,B,A
            dst[x * 4 + 1] = src[x * 4 + 1];
            dst[x * 4 + 2] = src[x * 4];
            dst[x * 4 + 3] = src[x * 4 + 3];
        }
    }
    Some(egui::IconData { rgba, width: width as u32, height: height as u32 })
}

fn generated_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32;
            let fy = y as f32;
            let dx = (fx - 31.5).abs() - 23.0;
            let dy = (fy - 31.5).abs() - 23.0;
            let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - 8.0;
            let alpha = (1.0 - (dist / 1.6)).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let t = (fx + fy) / 126.0;
            let i = ((y * size + x) * 4) as usize;
            rgba[i] = (16.0 + t * (124.0 - 16.0)) as u8;
            rgba[i + 1] = (19.0 + t * (108.0 - 19.0)) as u8;
            rgba[i + 2] = (34.0 + t * (255.0 - 34.0)) as u8;
            rgba[i + 3] = (alpha * 255.0) as u8;
        }
    }
    egui::IconData { rgba, width: size, height: size }
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}
