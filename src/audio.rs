//! Music sync: WASAPI loopback capture of the default speaker, FFT analysis
//! and per-key rendering streamed as live HID frames.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use rustfft::num_complex::Complex;
use rustfft::FftPlanner;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};

use crate::audio_layout::AUDIO_COLUMNS;
use crate::data::LED_COUNT;
use crate::device::worker::{Request, WorkerHandle};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MusicStyle {
    Bars,
    Meter,
    Rainbow,
    Pulse,
}

impl MusicStyle {
    pub const ALL: [MusicStyle; 4] = [MusicStyle::Bars, MusicStyle::Meter, MusicStyle::Rainbow, MusicStyle::Pulse];
    pub fn zh(self) -> &'static str {
        match self {
            MusicStyle::Bars => "均衡柱 · 渐变",
            MusicStyle::Meter => "均衡柱 · 电平色",
            MusicStyle::Rainbow => "均衡柱 · 彩虹",
            MusicStyle::Pulse => "节拍脉冲",
        }
    }
    pub fn en(self) -> &'static str {
        match self {
            MusicStyle::Bars => "EQ bars · gradient",
            MusicStyle::Meter => "EQ bars · meter",
            MusicStyle::Rainbow => "EQ bars · rainbow",
            MusicStyle::Pulse => "Beat pulse",
        }
    }
}

#[derive(Clone, Debug)]
pub struct MusicConfig {
    pub style: MusicStyle,
    pub follow_bass: bool,
    pub follow_vocals: bool,
    pub follow_beat: bool,
    pub sensitivity: f32,
    pub brightness: f32,
    pub interval_ms: u64,
}

impl Default for MusicConfig {
    fn default() -> Self {
        Self {
            style: MusicStyle::Bars,
            follow_bass: false,
            follow_vocals: false,
            follow_beat: false,
            sensitivity: 1.0,
            brightness: 1.0,
            interval_ms: 33,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MusicVisual {
    pub levels: [f32; 11],
    pub bass: f32,
    pub pulse: f32,
    pub fps: f32,
    pub running: bool,
    pub error: Option<String>,
}

pub struct MusicRuntime {
    pub stop: Arc<AtomicBool>,
    pub config: Arc<Mutex<MusicConfig>>,
    pub visual: Arc<Mutex<MusicVisual>>,
}

impl MusicRuntime {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// Start the capture/render thread. `wireless` selects the slower frame rate.
pub fn start(worker: WorkerHandle, wireless: bool) -> MusicRuntime {
    let stop = Arc::new(AtomicBool::new(false));
    let config = Arc::new(Mutex::new(MusicConfig {
        interval_ms: if wireless { 66 } else { 33 },
        ..Default::default()
    }));
    let visual = Arc::new(Mutex::new(MusicVisual { running: true, ..Default::default() }));
    let s = stop.clone();
    let c = config.clone();
    let v = visual.clone();
    let _ = thread::Builder::new().name("f87-music".into()).spawn(move || {
        run_capture(s, c, v, worker);
    });
    MusicRuntime { stop, config, visual }
}

fn run_capture(
    stop: Arc<AtomicBool>,
    config: Arc<Mutex<MusicConfig>>,
    visual: Arc<Mutex<MusicVisual>>,
    worker: WorkerHandle,
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut ring: Vec<f32> = Vec::with_capacity(32768);
    let mut writer: Option<Loopback> = None;
    let mut levels = [0f32; 11];
    let mut bass_avg = 0f32;
    let mut pulse = 0f32;
    let mut last_beat = Instant::now() - Duration::from_secs(2);
    let mut frame_times: Vec<Instant> = Vec::new();
    let mut last_render = Instant::now();
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(2048);
    let mut fft_buf: Vec<Complex<f32>> = vec![Complex::new(0.0, 0.0); 2048];

    while !stop.load(Ordering::Acquire) {
        if writer.is_none() {
            match unsafe { Loopback::open() } {
                Ok(w) => {
                    writer = Some(w);
                    visual.lock().unwrap().error = None;
                }
                Err(e) => {
                    let mut v = visual.lock().unwrap();
                    v.error = Some(format!("音频设备不可用：{e}"));
                    v.running = false;
                    drop(v);
                    thread::sleep(Duration::from_millis(800));
                    continue;
                }
            }
        }
        let Some(w) = writer.as_ref() else { continue };
        if let Err(e) = w.pump(&mut ring) {
            let mut v = visual.lock().unwrap();
            v.error = Some(format!("音频捕获中断：{e}"));
            drop(v);
            writer = None;
            thread::sleep(Duration::from_millis(600));
            continue;
        }

        let cfg = config.lock().unwrap().clone();
        let now = Instant::now();
        if now.duration_since(last_render).as_millis() < cfg.interval_ms as u128 {
            thread::sleep(Duration::from_millis(4));
            continue;
        }
        let dt = now.duration_since(last_render).as_secs_f32();
        last_render = now;
        frame_times.push(now);
        frame_times.retain(|t| now.duration_since(*t).as_secs_f32() < 2.0);
        let fps = frame_times.len() as f32 / 2.0;

        // ── analysis
        let (bands, sample_rate) = analyze(&ring, w.rate, fft.as_ref(), &mut fft_buf);
        let sens = cfg.sensitivity.clamp(0.1, 3.0);
        for i in 0..11 {
            let target = (bands[i] * sens).clamp(0.0, 1.0);
            let l = &mut levels[i];
            if target > *l {
                *l += (target - *l) * 0.55;
            } else {
                *l += (target - *l) * 0.16;
            }
        }
        let bass = (levels[0] + levels[1] + levels[2]) / 3.0;
        bass_avg = bass_avg * 0.97 + bass * 0.03;
        if bass > bass_avg * 1.35 + 0.06 && last_beat.elapsed() > Duration::from_millis(180) {
            pulse = 1.0;
            last_beat = Instant::now();
        }
        pulse *= (1.0 - dt * 3.0).clamp(0.0, 1.0);

        // ── render
        let mut rgb = vec![0u8; LED_COUNT * 3];
        render(&mut rgb, &levels, bass, pulse, &cfg, now);
        {
            let mut v = visual.lock().unwrap();
            v.levels = levels;
            v.bass = bass;
            v.pulse = pulse;
            v.fps = fps;
            v.running = true;
            v.error = None;
        }
        if !worker.in_flight.swap(true, Ordering::AcqRel) {
            if worker.tx.send(Request::LiveFrame(rgb)).is_err() {
                break;
            }
        }
        let _ = sample_rate;
    }
    if let Some(w) = writer {
        w.stop();
    }
    visual.lock().unwrap().running = false;
    unsafe {
        CoUninitialize();
    }
}

struct Loopback {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    rate: u32,
    bits: u16,
    is_float: bool,
}

impl Loopback {
    unsafe fn open() -> Result<Self, String> {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("CoCreateInstance: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("GetDefaultAudioEndpoint: {e}"))?;
        let client: IAudioClient = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate: {e}"))?;
        let fmt_ptr = client.GetMixFormat().map_err(|e| format!("GetMixFormat: {e}"))?;
        let fmt = *fmt_ptr;
        let tag = fmt.wFormatTag as u32;
        let bits = fmt.wBitsPerSample;
        let channels = fmt.nChannels as usize;
        let rate = fmt.nSamplesPerSec;
        let is_float = tag == 3 || (tag == 0xFFFE && bits == 32);
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                10_000_000,
                0,
                fmt_ptr,
                None,
            )
            .map_err(|e| format!("Initialize: {e}"))?;
        let capture: IAudioCaptureClient = client
            .GetService()
            .map_err(|e| format!("GetService: {e}"))?;
        client.Start().map_err(|e| format!("Start: {e}"))?;
        Ok(Self { client, capture, channels: channels.max(1), rate, bits, is_float })
    }

    fn stop(&self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }

    fn pump(&self, ring: &mut Vec<f32>) -> Result<(), String> {
        unsafe {
            loop {
                let next = self
                    .capture
                    .GetNextPacketSize()
                    .map_err(|e| format!("GetNextPacketSize: {e}"))?;
                if next == 0 {
                    break;
                }
                let mut ptr: *mut u8 = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                self.capture
                    .GetBuffer(&mut ptr, &mut frames, &mut flags, None, None)
                    .map_err(|e| format!("GetBuffer: {e}"))?;
                if ptr.is_null() || frames == 0 {
                    let _ = self.capture.ReleaseBuffer(frames);
                    continue;
                }
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 {
                    let n = frames as usize * self.channels;
                    match (self.is_float, self.bits) {
                        (true, _) => {
                            let s = std::slice::from_raw_parts(ptr as *const f32, n);
                            for frame in s.chunks_exact(self.channels) {
                                ring.push(frame.iter().sum::<f32>() / self.channels as f32);
                            }
                        }
                        (false, 16) => {
                            let s = std::slice::from_raw_parts(ptr as *const i16, n);
                            for frame in s.chunks_exact(self.channels) {
                                let v = frame.iter().map(|&x| x as f32 / 32768.0).sum::<f32>()
                                    / self.channels as f32;
                                ring.push(v);
                            }
                        }
                        (false, _) => {
                            let s = std::slice::from_raw_parts(ptr as *const i32, n);
                            for frame in s.chunks_exact(self.channels) {
                                let v = frame.iter().map(|&x| x as f32 / 2147483648.0).sum::<f32>()
                                    / self.channels as f32;
                                ring.push(v);
                            }
                        }
                    }
                } else {
                    for _ in 0..frames {
                        ring.push(0.0);
                    }
                }
                self.capture
                    .ReleaseBuffer(frames)
                    .map_err(|e| format!("ReleaseBuffer: {e}"))?;
            }
        }
        let max = 32768usize;
        if ring.len() > max {
            let drop = ring.len() - max;
            ring.drain(..drop);
        }
        Ok(())
    }
}

/// Returns 11 normalized band levels (40 Hz .. 14 kHz).
fn analyze(ring: &[f32], rate: u32, fft: &dyn rustfft::Fft<f32>, data: &mut Vec<Complex<f32>>) -> ([f32; 11], u32) {
    let n = 2048usize;
    let start = ring.len().saturating_sub(n);
    let take = ring.len() - start;
    for (i, slot) in data.iter_mut().enumerate() {
        let sample = if i < take {
            let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (n - 1) as f32).cos();
            ring[start + i] * w
        } else {
            0.0
        };
        *slot = Complex::new(sample, 0.0);
    }
    fft.process(data);
    let hz_per_bin = rate as f32 / n as f32;
    let mut out = [0f32; 11];
    for (b, level) in out.iter_mut().enumerate() {
        let f0 = 40.0 * (14000.0f32 / 40.0).powf(b as f32 / 11.0);
        let f1 = 40.0 * (14000.0f32 / 40.0).powf((b + 1) as f32 / 11.0);
        let i0 = ((f0 / hz_per_bin).floor() as usize).clamp(1, n / 2 - 1);
        let i1 = ((f1 / hz_per_bin).ceil() as usize).clamp(i0 + 1, n / 2 - 1);
        let mut peak = 0f32;
        for k in i0..i1 {
            let m = (data[k].re * data[k].re + data[k].im * data[k].im).sqrt() / n as f32;
            if m > peak {
                peak = m;
            }
        }
        // dBFS mapped into 0..1: floor -58 dB, ceiling -3 dB.
        let db = 20.0 * (peak + 1e-9).log10();
        *level = ((db + 58.0) / 55.0).clamp(0.0, 1.0);
    }
    (out, rate)
}

fn hsv(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = (h % 360.0 + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [
        ((r + m) * 255.0).clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).clamp(0.0, 255.0) as u8,
    ]
}

fn render(rgb: &mut [u8], levels: &[f32; 11], bass: f32, pulse: f32, cfg: &MusicConfig, now: Instant) {
    for px in rgb.chunks_exact_mut(3) {
        px[0] = 0;
        px[1] = 0;
        px[2] = 0;
    }
    let t = now.elapsed().as_secs_f32();
    let bright = cfg.brightness.clamp(0.1, 1.0);
    let any_follow = cfg.follow_bass || cfg.follow_vocals || cfg.follow_beat;
    let mut cols = [0f32; 11];
    for c in 0..11 {
        let mut v = if any_follow { 0.0 } else { levels[c] };
        if cfg.follow_bass {
            v = v.max(bass * (0.75 + 0.25 * ((c as f32) / 10.0)));
        }
        if cfg.follow_vocals {
            let mid = (levels[4] + levels[5] + levels[6] + levels[7]) / 4.0;
            v = v.max(mid * (0.55 + 0.45 * (1.0 - (c as f32 - 5.0).abs() / 6.0).clamp(0.0, 1.0)));
        }
        if cfg.follow_beat {
            v = v.max(pulse * 0.95);
        }
        cols[c] = v;
    }

    if cfg.style == MusicStyle::Pulse {
        let v = (bass * 1.15).max(pulse).clamp(0.0, 1.0) * bright;
        for led in 0..126usize {
            let hue = (t * 40.0 + led as f32 * 3.0) % 360.0;
            let px = hsv(hue, 0.85, v);
            rgb[led * 3..led * 3 + 3].copy_from_slice(&px);
        }
        return;
    }

    for (ci, column) in AUDIO_COLUMNS.iter().enumerate() {
        let frac = cols[ci.min(10)] * column.len() as f32;
        let height = frac.floor() as usize;
        let partial = frac - height as f32;
        for (li, leds) in column.iter().enumerate() {
            let intensity = if li < height {
                1.0
            } else if li == height {
                partial
            } else {
                0.0
            };
            if intensity <= 0.01 {
                continue;
            }
            let col = match cfg.style {
                MusicStyle::Bars => {
                    // bass red → treble green
                    let hue = 0.0 + 120.0 * (ci as f32 / 10.0);
                    let mut px = hsv(hue, 0.9, intensity * bright);
                    if ci >= 8 {
                        px = hsv(180.0 + (ci - 8) as f32 * 25.0, 0.85, intensity * bright);
                    }
                    px
                }
                MusicStyle::Meter => {
                    let hue = if li * 2 < column.len() / 2 {
                        130.0
                    } else if li * 2 < column.len() * 3 / 4 {
                        55.0
                    } else {
                        0.0
                    };
                    hsv(hue, 0.9, intensity * bright)
                }
                MusicStyle::Rainbow => hsv((ci as f32 * 32.0 + t * 60.0) % 360.0, 0.9, intensity * bright),
                MusicStyle::Pulse => [0, 0, 0],
            };
            for &led in *leds {
                let o = led as usize * 3;
                if o + 2 < rgb.len() {
                    rgb[o] = col[0];
                    rgb[o + 1] = col[1];
                    rgb[o + 2] = col[2];
                }
            }
        }
    }
}
