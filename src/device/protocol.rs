//! AULA F87 PRO protocol.
//!
//! Two transports are supported:
//!  * Wired  `258a:010c` — 520-byte feature report 0x06, chunked blocks.
//!    Ops: 0x82 identity, 0x84/0x04 config, 0x8A/0x0A palette,
//!    0x86/0x06 per-key, 0x83/0x03 keymap, 0x85/0x05 macros, 0x08 live.
//!  * 2.4G   `3554:fa09` — 20-byte output report 0x13, 14-byte fragments
//!    with a trailing checksum. Ops: 0x44/0x04 config, 0x09 palette,
//!    0x02 per-key, 0x0A save, 0x4A battery, 0x88 live.
//!
//! All methods are blocking and must be used from a single owner thread.

use std::io;
use std::thread;
use std::time::Duration;

use super::transport::{enumerate, HidHandle, HidInfo};
use crate::data::{KEYS, LED_COUNT, MATRIX_LEN};
use crate::model::{
    decode_macros, layer_from_bytes, layer_to_bytes, validate_config, validate_palette,
    Connection, DeviceState, Macro, CFG_LEN, EFFECT_CUSTOM, MACRO_BUF_LEN, PAL_LEN, PERKEY_LEN,
};

pub const VID_WIRED: u16 = 0x258A;
pub const PID_WIRED: u16 = 0x010C;
pub const VID_WIRELESS: u16 = 0x3554;
pub const PID_WIRELESS: u16 = 0xFA09;

const FEATURE_LEN: usize = 0x208;
const WIRELESS_LEN: usize = 20;

#[derive(Debug)]
pub enum DevError {
    Io(io::Error),
    Protocol(String),
    NotFound(String),
    Unsupported(String),
}

impl std::fmt::Display for DevError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DevError::Io(e) => write!(f, "{e}"),
            DevError::Protocol(s) => write!(f, "{s}"),
            DevError::NotFound(s) => write!(f, "{s}"),
            DevError::Unsupported(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for DevError {}

impl From<io::Error> for DevError {
    fn from(e: io::Error) -> Self {
        DevError::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, DevError>;

fn ms(n: u64) {
    thread::sleep(Duration::from_millis(n));
}

/// Build a 520-byte wired feature report.
pub fn wired_packet(op: u8, sub: u8, chunks: u8, index: u8, data: &[u8]) -> [u8; FEATURE_LEN] {
    let mut buf = [0u8; FEATURE_LEN];
    buf[0] = 0x06;
    buf[1] = op;
    buf[2] = sub;
    buf[3] = 0;
    buf[4] = chunks;
    buf[5] = index;
    let n = data.len().min(512);
    buf[6] = (n & 0xFF) as u8;
    buf[7] = (n >> 8) as u8;
    buf[8..8 + n].copy_from_slice(&data[..n]);
    buf
}

// ─────────────────────────────── wired ───────────────────────────────────

pub struct Wired {
    h: HidHandle,
    pub info: HidInfo,
    pub model: Option<u8>,
}

impl Wired {
    pub fn open() -> Result<Self> {
        let mut candidates: Vec<HidInfo> = enumerate()
            .into_iter()
            .filter(|d| {
                d.vid == VID_WIRED
                    && d.pid == PID_WIRED
                    && d.usage_page == 0xFF00
                    && d.feature_len as usize >= FEATURE_LEN
            })
            .collect();
        // prefer report-id-6 capable collections (520-byte feature reports only)
        candidates.sort_by_key(|d| d.feature_len);
        for info in candidates {
            let Ok(h) = HidHandle::open(&info.path) else { continue };
            let mut w = Wired { h, info, model: None };
            if w.query_model().is_ok() || w.read_config().is_ok() {
                return Ok(w);
            }
        }
        Err(DevError::NotFound("no wired AULA F87 PRO collection".into()))
    }

    fn feature_io(&self, op: u8, sub: u8, chunks: u8, index: u8, data: &[u8]) -> Result<[u8; FEATURE_LEN]> {
        Ok(wired_packet(op, sub, chunks, index, data))
    }

    fn write_block(&self, op: u8, sub: u8, data: &[u8]) -> Result<()> {
        let chunks = data.len().div_ceil(512).max(1) as u8;
        for i in 0..chunks {
            let start = i as usize * 512;
            let end = (start + 512).min(data.len());
            let pkt = self.feature_io(op, sub, chunks, i, &data[start..end])?;
            let mut done = false;
            let mut last = None;
            for attempt in 0..4 {
                match self.h.set_feature(&pkt) {
                    Ok(()) => {
                        done = true;
                        break;
                    }
                    Err(e) => {
                        last = Some(e);
                        ms(70 + attempt * 30);
                    }
                }
            }
            if !done {
                return Err(DevError::Io(last.unwrap_or_else(|| io::Error::other("set_feature"))));
            }
            ms(5);
        }
        ms(350);
        Ok(())
    }

    fn read_block(&self, read_op: u8, sub: u8, len: usize) -> Result<Vec<u8>> {
        let chunks = len.div_ceil(512).max(1) as u8;
        let mut out = Vec::with_capacity(len);
        let mut buf = [0u8; FEATURE_LEN];
        for i in 0..chunks {
            let want = (len - i as usize * 512).min(512);
            let pkt = self.feature_io(read_op, sub, chunks, i, &vec![0u8; want])?;
            let mut ok = false;
            for _ in 0..6 {
                self.h.set_feature(&pkt)?;
                ms(20);
                buf.fill(0);
                buf[0] = 0x06; // GetFeature needs the report ID in byte 0
                self.h.get_feature(&mut buf)?;
                if buf[0] == 0x06 && buf[1] == read_op {
                    out.extend_from_slice(&buf[8..8 + want]);
                    ok = true;
                    break;
                }
                ms(30);
            }
            if !ok {
                return Err(DevError::Protocol(format!(
                    "wired read failed: op=0x{read_op:02X} chunk {i}/{chunks}"
                )));
            }
        }
        Ok(out)
    }

    pub fn query_model(&mut self) -> Result<u8> {
        let data = self.read_block(0x82, 1, 6)?;
        let model = *data.get(5).unwrap_or(&0);
        self.model = Some(model);
        Ok(model)
    }

    pub fn read_config(&self) -> Result<Vec<u8>> {
        let cfg = self.read_block(0x84, 0, CFG_LEN)?;
        if !validate_config(&cfg) {
            return Err(DevError::Protocol("config block failed validation".into()));
        }
        Ok(cfg)
    }

    pub fn write_config(&self, cfg: &[u8]) -> Result<()> {
        if !validate_config(cfg) {
            return Err(DevError::Protocol("refusing to write invalid config".into()));
        }
        ms(60);
        self.write_block(0x04, 0, cfg)
    }

    pub fn read_palette(&self) -> Result<Vec<u8>> {
        let p = self.read_block(0x8A, 0, PAL_LEN)?;
        if !validate_palette(&p) {
            return Err(DevError::Protocol("palette block failed validation".into()));
        }
        Ok(p)
    }

    pub fn write_palette(&self, pal: &[u8]) -> Result<()> {
        if !validate_palette(pal) {
            return Err(DevError::Protocol("refusing to write invalid palette".into()));
        }
        ms(60);
        self.write_block(0x0A, 0, pal)
    }

    pub fn read_perkey(&self) -> Result<Vec<u8>> {
        let block = self.read_block(0x86, 0, 0x180)?;
        Ok(block[..PERKEY_LEN.min(block.len())].to_vec())
    }

    pub fn write_perkey(&self, perkey: &[u8]) -> Result<()> {
        if perkey.len() != PERKEY_LEN {
            return Err(DevError::Protocol("per-key block has wrong length".into()));
        }
        ms(60);
        self.write_block(0x06, 0, perkey)
    }

    pub fn read_layer(&self, layer: usize) -> Result<Vec<u32>> {
        let data = self.read_block(0x83, layer as u8, MATRIX_LEN * 4)?;
        let codes = layer_from_bytes(&data)
            .ok_or_else(|| DevError::Protocol("keymap layer is short".into()))?;
        Ok(codes)
    }

    pub fn write_layer(&self, layer: usize, codes: &[u32]) -> Result<()> {
        if layer > 3 || codes.len() != MATRIX_LEN {
            return Err(DevError::Protocol("bad keymap layer".into()));
        }
        // Preserve the Fn slot: it is the recovery path (Fn+Esc resets).
        if layer == 0 && codes.get(59).copied() != Some(crate::model::Action::Fn(0).encode()) {
            return Err(DevError::Protocol("refusing to remap the Fn key".into()));
        }
        ms(50);
        self.write_block(0x03, layer as u8, &layer_to_bytes(codes))
    }

    pub fn read_macros(&self) -> Result<Vec<Macro>> {
        let buf = self.read_block(0x85, 0, MACRO_BUF_LEN)?;
        Ok(decode_macros(&buf))
    }

    pub fn write_macros(&self, buf: &[u8]) -> Result<()> {
        if buf.len() != MACRO_BUF_LEN {
            return Err(DevError::Protocol("macro buffer must be 4096 bytes".into()));
        }
        ms(60);
        self.write_block(0x05, 0, buf)
    }

    pub fn live_frame(&self, rgb: &[u8]) -> Result<()> {
        if rgb.len() < LED_COUNT * 3 {
            return Err(DevError::Protocol("live frame too short".into()));
        }
        let mut buf = [0u8; FEATURE_LEN];
        buf[0] = 0x06;
        buf[1] = 0x08;
        buf[2] = 0x00;
        buf[3] = 0x00;
        buf[4] = 0x01;
        buf[5] = 0x00;
        buf[6] = 0x7A;
        buf[7] = 0x01;
        buf[8..8 + LED_COUNT * 3].copy_from_slice(&rgb[..LED_COUNT * 3]);
        self.h.set_feature(&buf)?;
        Ok(())
    }

    pub fn read_all(&mut self) -> Result<DeviceState> {
        let model = match self.query_model() {
            Ok(m) => Some(m),
            Err(_) => None,
        };
        let config = self.read_config()?;
        let palette = self.read_palette().unwrap_or_else(|_| crate::model::default_palette());
        let perkey = self.read_perkey().unwrap_or_else(|_| vec![0u8; PERKEY_LEN]);
        let mut layers = Vec::with_capacity(4);
        for i in 0..4 {
            match self.read_layer(i) {
                Ok(l) => layers.push(l),
                Err(_) => layers.push(crate::model::default_layers().remove(i.min(3))),
            }
        }
        let macros = self.read_macros().unwrap_or_default();
        Ok(DeviceState {
            connected: true,
            info: crate::model::DeviceInfo {
                name: "AULA F87 PRO".into(),
                connection: Some(Connection::Wired),
                firmware: Some(crate::data::FW_VERSION),
                model,
                battery: None,
                charging: true,
                wired_blocks: true,
            },
            config,
            palette,
            perkey,
            layers,
            macros,
            config_valid: true,
            palette_valid: true,
        })
    }
}

// ─────────────────────────────── wireless ────────────────────────────────

pub struct Wireless {
    h: HidHandle,
    pub info: HidInfo,
}

fn wframe(cmd: u8, sub: u8, seq: u8, data: &[u8]) -> [u8; WIRELESS_LEN] {
    let mut b = [0u8; WIRELESS_LEN];
    b[0] = 0x13;
    b[1] = cmd;
    b[2] = sub;
    b[3] = seq;
    let n = data.len().min(14);
    b[4] = n as u8;
    b[5..5 + n].copy_from_slice(&data[..n]);
    b[19] = checksum(&b[..19]);
    b
}

fn frame_raw(cmd: u8, sub: u8, seq: u8, payload4: &[u8]) -> [u8; WIRELESS_LEN] {
    let mut b = [0u8; WIRELESS_LEN];
    b[0] = 0x13;
    b[1] = cmd;
    b[2] = sub;
    b[3] = seq;
    let n = payload4.len().min(15);
    b[4..4 + n].copy_from_slice(&payload4[..n]);
    b[19] = checksum(&b[..19]);
    b
}

fn checksum(b: &[u8]) -> u8 {
    b.iter().fold(0u8, |a, &x| a.wrapping_add(x))
}

impl Wireless {
    pub fn open() -> Result<Self> {
        let candidates: Vec<HidInfo> = enumerate()
            .into_iter()
            .filter(|d| {
                d.vid == VID_WIRELESS
                    && d.pid == PID_WIRELESS
                    && d.usage_page >= 0xFF00
                    && d.output_len as usize >= WIRELESS_LEN
                    && d.input_len as usize >= WIRELESS_LEN
            })
            .collect();
        for info in candidates {
            if let Ok(h) = HidHandle::open(&info.path) {
                return Ok(Self { h, info });
            }
        }
        Err(DevError::NotFound("no 2.4G AULA receiver".into()))
    }

    fn send(&self, frame: &[u8; WIRELESS_LEN]) -> Result<()> {
        self.h.write_output(frame)?;
        Ok(())
    }

    fn drain(&self, timeout_ms: u32) -> Option<[u8; WIRELESS_LEN]> {
        let mut buf = [0u8; 64];
        match self.h.read_input(&mut buf, timeout_ms) {
            Ok(Some(n)) if n >= WIRELESS_LEN => {
                let mut f = [0u8; WIRELESS_LEN];
                f.copy_from_slice(&buf[..WIRELESS_LEN]);
                Some(f)
            }
            _ => None,
        }
    }

    fn write_block(&self, cmd: u8, sub: u8, data: &[u8]) -> Result<()> {
        let chunks: Vec<&[u8]> = data.chunks(14).collect();
        for (i, chunk) in chunks.iter().enumerate() {
            let f = wframe(cmd, sub, i as u8, chunk);
            self.send(&f)?;
            let _ = self.drain(24);
            ms(2);
        }
        Ok(())
    }

    pub fn read_config(&self) -> Result<Vec<u8>> {
        // The dongle bursts the 10 fragments back-to-back (~4 ms apart). The HID
        // driver only keeps a report pending while a read is outstanding, so
        // sleep between send and read (or between reads) loses fragments: stay
        // in a tight read loop and retry the whole request on a short reply.
        let mut last_got = 0usize;
        for attempt in 0..3 {
            while self.drain(0).is_some() {}
            let req = wframe(0x44, 0x01, 0, &[]);
            self.send(&req)?;
            let mut parts: [Option<Vec<u8>>; 10] = Default::default();
            let start = std::time::Instant::now();
            let mut got = 0;
            while start.elapsed().as_millis() < 700 && got < 10 {
                if let Some(f) = self.drain(120) {
                    if f[0] == 0x13 && f[1] == 0x44 && f[2] == 0x0A && f[3] < 10 {
                        let n = (f[4] as usize).min(14);
                        let seq = f[3] as usize;
                        if parts[seq].is_none() {
                            parts[seq] = Some(f[5..5 + n].to_vec());
                            got += 1;
                        }
                    }
                }
            }
            last_got = got;
            if got == 10 {
                let mut cfg = Vec::with_capacity(CFG_LEN);
                for p in parts.iter() {
                    cfg.extend_from_slice(p.as_ref().unwrap());
                }
                cfg.truncate(CFG_LEN);
                if !validate_config(&cfg) {
                    return Err(DevError::Protocol("wireless config block failed validation".into()));
                }
                return Ok(cfg);
            }
            if attempt < 2 {
                ms(120);
            }
        }
        Err(DevError::Protocol(format!(
            "2.4G 配置回复不完整 ({last_got}/10)，请切到 2.4G 模式并按任意键唤醒键盘"
        )))
    }

    pub fn write_config(&self, cfg: &[u8]) -> Result<()> {
        if !validate_config(cfg) {
            return Err(DevError::Protocol("refusing to write invalid config".into()));
        }
        ms(60);
        self.write_block(0x04, 0x0A, cfg)
    }

    pub fn write_palette(&self, pal: &[u8]) -> Result<()> {
        if !validate_palette(pal) {
            return Err(DevError::Protocol("refusing to write invalid palette".into()));
        }
        ms(60);
        self.write_block(0x09, 0x25, pal)
    }

    pub fn write_perkey(&self, perkey: &[u8]) -> Result<()> {
        if perkey.len() != PERKEY_LEN {
            return Err(DevError::Protocol("per-key block has wrong length".into()));
        }
        self.write_block(0x02, 0x1C, perkey)?;
        let trailer = wframe(0x02, 0x1C, 27, &[0, 0, 0x5A, 0xA5, 0, 0]);
        self.send(&trailer)?;
        Ok(())
    }

    pub fn save(&self) -> Result<()> {
        let f = frame_raw(0x0A, 0x01, 0, &[0x04, 0x07]);
        self.send(&f)?;
        ms(80);
        Ok(())
    }

    pub fn battery(&self) -> Result<(u8, bool)> {
        let req = frame_raw(0x4A, 0x00, 0, &[]);
        self.send(&req)?;
        let start = std::time::Instant::now();
        while start.elapsed().as_millis() < 900 {
            if let Some(f) = self.drain(150) {
                if f[0] == 0x13 && f[1] == 0x4A && f[2] == 0x01 && f[4] >= 2 {
                    let level = f[5].min(100);
                    let state = f[6];
                    return Ok((level, state & 0x10 != 0));
                }
            }
        }
        Err(DevError::Protocol("no battery reply".into()))
    }

    pub fn live_frame(&self, rgb: &[u8]) -> Result<()> {
        if rgb.len() < LED_COUNT * 3 {
            return Err(DevError::Protocol("live frame too short".into()));
        }
        // Build (R,G,B,count,leds...) groups, then split into <=196-byte frames.
        let mut stream: Vec<(u8, u8, u8, Vec<u8>)> = Vec::new();
        for led in 0..126usize {
            let r = rgb[led * 3];
            let g = rgb[led * 3 + 1];
            let b = rgb[led * 3 + 2];
            if r == 0 && g == 0 && b == 0 {
                continue;
            }
            if let Some(last) = stream.last_mut() {
                if last.0 == r && last.1 == g && last.2 == b && last.3.len() < 255 {
                    last.3.push(led as u8);
                    continue;
                }
            }
            stream.push((r, g, b, vec![led as u8]));
        }
        if stream.is_empty() {
            let mut b = [0u8; WIRELESS_LEN];
            b[0] = 0x13;
            b[1] = 0x88;
            b[2] = 0x01;
            b[3] = 0x00;
            b[4] = 0x23;
            b[19] = checksum(&b[..19]);
            let _ = self.send(&b);
            return Ok(());
        }
        // Pack whole colour groups into frames of at most 196 bytes so a
        // group is never split across fragments.
        let mut groups: Vec<Vec<u8>> = Vec::with_capacity(stream.len());
        for (r, g, b, leds) in stream {
            let mut v = Vec::with_capacity(4 + leds.len());
            v.extend([r, g, b, leds.len() as u8]);
            v.extend(leds);
            groups.push(v);
        }
        let mut frames: Vec<Vec<u8>> = Vec::new();
        let mut cur: Vec<u8> = Vec::new();
        for g in groups {
            if cur.len() + g.len() > 196 && !cur.is_empty() {
                frames.push(std::mem::take(&mut cur));
            }
            cur.extend(g);
        }
        if !cur.is_empty() {
            frames.push(cur);
        }
        for data in frames {
            let frags: Vec<&[u8]> = data.chunks(14).collect();
            for (i, fr) in frags.iter().enumerate() {
                let mut b = [0u8; WIRELESS_LEN];
                b[0] = 0x13;
                b[1] = 0x88;
                b[2] = frags.len() as u8;
                b[3] = i as u8;
                b[4] = (0x10 | fr.len()) as u8;
                b[5..5 + fr.len()].copy_from_slice(fr);
                b[19] = checksum(&b[..19]);
                self.send(&b)?;
                ms(10);
            }
        }
        Ok(())
    }
}

// ─────────────────────────────── facade ──────────────────────────────────

pub enum Device {
    Wired(Wired),
    Wireless(Wireless),
}

impl Device {
    pub fn open_best() -> Result<Self> {
        if let Ok(w) = Wired::open() {
            return Ok(Device::Wired(w));
        }
        if let Ok(w) = Wireless::open() {
            return Ok(Device::Wireless(w));
        }
        Err(DevError::NotFound("未找到 AULA F87 PRO（请检查线缆/接收器，或按任意键唤醒键盘）".into()))
    }

    pub fn connection(&self) -> Connection {
        match self {
            Device::Wired(_) => Connection::Wired,
            Device::Wireless(_) => Connection::Wireless,
        }
    }

    pub fn read_state(&mut self) -> Result<DeviceState> {
        match self {
            Device::Wired(w) => w.read_all(),
            Device::Wireless(w) => {
                let config = w.read_config()?;
                let (battery, charging) = match w.battery() {
                    Ok(v) => (Some(v.0), v.1),
                    Err(_) => (None, false),
                };
                Ok(DeviceState {
                    connected: true,
                    info: crate::model::DeviceInfo {
                        name: "AULA F87 PRO".into(),
                        connection: Some(Connection::Wireless),
                        firmware: Some(crate::data::FW_VERSION),
                        model: None,
                        battery,
                        charging,
                        wired_blocks: false,
                    },
                    config,
                    palette: crate::model::default_palette(),
                    perkey: vec![0u8; PERKEY_LEN],
                    layers: crate::model::default_layers(),
                    macros: Vec::new(),
                    config_valid: true,
                    palette_valid: true,
                })
            }
        }
    }

    pub fn write_config(&mut self, cfg: &[u8]) -> Result<()> {
        match self {
            Device::Wired(w) => w.write_config(cfg),
            Device::Wireless(w) => w.write_config(cfg),
        }
    }

    pub fn read_config(&mut self) -> Result<Vec<u8>> {
        match self {
            Device::Wired(w) => w.read_config(),
            Device::Wireless(w) => w.read_config(),
        }
    }

    pub fn write_palette(&mut self, pal: &[u8]) -> Result<()> {
        match self {
            Device::Wired(w) => w.write_palette(pal),
            Device::Wireless(w) => w.write_palette(pal),
        }
    }

    pub fn write_perkey(&mut self, perkey: &[u8]) -> Result<()> {
        match self {
            Device::Wired(w) => w.write_perkey(perkey),
            Device::Wireless(w) => w.write_perkey(perkey),
        }
    }

    pub fn write_layer(&mut self, layer: usize, codes: &[u32]) -> Result<()> {
        match self {
            Device::Wired(w) => w.write_layer(layer, codes),
            Device::Wireless(_) => Err(DevError::Unsupported(
                "2.4G 模式下改键写入未经验证，请改用 USB 数据线".into(),
            )),
        }
    }

    pub fn write_macros(&mut self, buf: &[u8]) -> Result<()> {
        match self {
            Device::Wired(w) => w.write_macros(buf),
            Device::Wireless(_) => Err(DevError::Unsupported(
                "2.4G 模式下宏写入未经验证，请改用 USB 数据线".into(),
            )),
        }
    }

    pub fn save(&mut self) -> Result<()> {
        match self {
            Device::Wired(_) => Ok(()),
            Device::Wireless(w) => w.save(),
        }
    }

    pub fn live_frame(&mut self, rgb: &[u8]) -> Result<()> {
        match self {
            Device::Wired(w) => w.live_frame(rgb),
            Device::Wireless(w) => w.live_frame(rgb),
        }
    }

    pub fn battery(&mut self) -> Option<(u8, bool)> {
        match self {
            Device::Wired(_) => None,
            Device::Wireless(w) => w.battery().ok(),
        }
    }
}

/// Helper used by the UI to locate keyboard-related PnP info for diagnostics.
pub fn diagnostic_lines() -> Vec<String> {
    enumerate()
        .into_iter()
        .filter(|d| (d.vid == VID_WIRED && d.pid == PID_WIRED) || (d.vid == VID_WIRELESS && d.pid == PID_WIRELESS))
        .map(|d| {
            format!(
                "{:04X}:{:04X} page=0x{:04X} usage=0x{:04X} in={} out={} feat={}",
                d.vid, d.pid, d.usage_page, d.usage, d.input_len, d.output_len, d.feature_len
            )
        })
        .collect()
}

/// The unlit keys in the per-key layout that are not on the 87-key board.
pub fn key_slots() -> Vec<u8> {
    KEYS.iter().map(|k| k.led).collect()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wired_header_encoding() {
        let p = wired_packet(0x82, 1, 1, 0, &[0; 6]);
        assert_eq!(p.len(), 520);
        assert_eq!(&p[..8], &[0x06, 0x82, 0x01, 0x00, 0x01, 0x00, 0x06, 0x00]);
        let p = wired_packet(0x04, 0, 1, 0, &vec![0xAB; 128]);
        assert_eq!(&p[..8], &[0x06, 0x04, 0x00, 0x00, 0x01, 0x00, 0x80, 0x00]);
        assert_eq!(p[8], 0xAB);
    }

    #[test]
    fn wireless_read_and_save_frames() {
        // 13 44 01 00 … checksum 0x58
        let f = wframe(0x44, 0x01, 0, &[]);
        assert_eq!(f[..5], [0x13, 0x44, 0x01, 0x00, 0x00]);
        assert_eq!(f[19], 0x58);
        // 13 0A 01 00 04 07 … checksum
        let s = frame_raw(0x0A, 0x01, 0, &[0x04, 0x07]);
        assert_eq!(s[..6], [0x13, 0x0A, 0x01, 0x00, 0x04, 0x07]);
        assert_eq!(s[19], s[..19].iter().fold(0u8, |a, &x| a.wrapping_add(x)));
        // battery request checksum 0x5D
        let b = frame_raw(0x4A, 0x00, 0, &[]);
        assert_eq!(b[19], 0x5D);
    }

    #[test]
    #[ignore]
    fn live_wireless_diag() {
        match Wireless::open() {
            Ok(w) => {
                eprintln!("opened page={:04X}", w.info.usage_page);
                match w.read_config() {
                    Ok(c) => eprintln!("config ok len={} head={:02X?}", c.len(), &c[..16]),
                    Err(e) => eprintln!("config err: {e}"),
                }
                match w.battery() {
                    Ok(b) => eprintln!("battery {:?}", b),
                    Err(e) => eprintln!("battery err: {e}"),
                }
            }
            Err(e) => eprintln!("open err: {e}"),
        }
    }

    #[test]
    fn wireless_config_chunks() {
        let cfg = crate::model::default_config();
        let chunks: Vec<&[u8]> = cfg.chunks(14).collect();
        assert_eq!(chunks.len(), 10);
        assert_eq!(chunks[9], &[0x5A, 0xA5]);
        let f = wframe(0x04, 0x0A, 9, chunks[9]);
        assert_eq!(f[4], 2);
        assert_eq!(&f[5..7], &[0x5A, 0xA5]);
    }
}
