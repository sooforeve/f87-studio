//! Single-owner device worker: serializes every HID transaction, handles
//! hot-plug probing and keeps the UI copy of the device state fresh.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use super::protocol::{Device, DevError};
use crate::model::{
    encode_macros, validate_config, validate_layer, validate_palette, validate_perkey, Connection,
    DeviceState, Macro,
};

pub enum Request {
    Refresh,
    WriteLighting { config: Vec<u8>, palette: Option<Vec<u8>> },
    WritePerKey { config: Vec<u8>, perkey: Vec<u8> },
    WriteConfig { config: Vec<u8> },
    WriteKeymap { layer: usize, codes: Vec<u32> },
    WriteMacros { macros: Vec<Macro> },
    LiveFrame(Vec<u8>),
    Shutdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub enum Event {
    State(DeviceState),
    Busy(bool),
    Toast(ToastKind, String),
}

#[derive(Clone)]
pub struct WorkerHandle {
    pub tx: Sender<Request>,
    pub in_flight: Arc<AtomicBool>,
}

pub fn spawn(cache: DeviceState, tx: Sender<Event>) -> WorkerHandle {
    let (req_tx, req_rx) = std::sync::mpsc::channel::<Request>();
    let in_flight = Arc::new(AtomicBool::new(false));
    let flag = in_flight.clone();
    let _ = thread::Builder::new()
        .name("f87-device".into())
        .spawn(move || run(cache, req_rx, tx, flag));
    WorkerHandle { tx: req_tx, in_flight }
}

fn apply_wireless_overlay(st: &mut DeviceState, cache: &DeviceState) {
    st.palette = cache.palette.clone();
    st.perkey = cache.perkey.clone();
    st.layers = cache.layers.clone();
    st.macros = cache.macros.clone();
}

fn run(
    mut cache: DeviceState,
    rx: Receiver<Request>,
    tx: Sender<Event>,
    in_flight: Arc<AtomicBool>,
) {
    let mut dev: Option<Device> = None;
    let mut last_probe = Instant::now() - Duration::from_secs(3);
    let mut last_battery = Instant::now() - Duration::from_secs(60);
    let mut last_present = Instant::now();

    loop {
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(Request::Shutdown) => break,
            Ok(Request::LiveFrame(rgb)) => {
                if let Some(d) = dev.as_mut() {
                    let _ = d.live_frame(&rgb);
                }
                in_flight.store(false, Ordering::Release);
            }
            Ok(req) => {
                let _ = tx.send(Event::Busy(true));
                match req {
                    Request::Refresh => match read_into_cache(&mut dev, &mut cache) {
                        Ok(()) => {
                            let _ = tx.send(Event::State(cache.clone()));
                            let _ = tx.send(Event::Toast(ToastKind::Success, "已读取设备状态".into()));
                        }
                        Err(e) => {
                            dev.take();
                            let _ = tx.send(Event::Toast(
                                ToastKind::Error,
                                format!("未找到或无法读取 AULA F87 PRO：{e}"),
                            ));
                        }
                    },
                    Request::WriteLighting { config, palette } => {
                        let r = with_dev(&mut dev, |d| {
                            if !validate_config(&config) {
                                return Err(DevError::Protocol("配置块校验失败，已取消写入".into()));
                            }
                            if let Some(p) = palette.as_ref() {
                                if !validate_palette(p) {
                                    return Err(DevError::Protocol("色板校验失败，已取消写入".into()));
                                }
                            }
                            d.write_config(&config)?;
                            if let Some(p) = palette.as_ref() {
                                d.write_palette(p)?;
                            }
                            d.save()
                        });
                        match r {
                            Ok(()) => {
                                cache.config = config;
                                if let Some(p) = palette {
                                    cache.palette = p;
                                }
                                verify_config(&mut dev, &mut cache);
                                let _ = tx.send(Event::State(cache.clone()));
                                let _ = tx.send(Event::Toast(ToastKind::Success, "灯光已写入键盘".into()));
                            }
                            Err(e) => write_failed(e, &mut dev, &mut cache, &tx),
                        }
                    }
                    Request::WritePerKey { config, perkey } => {
                        let r = with_dev(&mut dev, |d| {
                            if !validate_config(&config) {
                                return Err(DevError::Protocol("配置块校验失败，已取消写入".into()));
                            }
                            if !validate_perkey(&perkey) {
                                return Err(DevError::Protocol("逐键数据长度错误".into()));
                            }
                            d.write_config(&config)?;
                            d.write_perkey(&perkey)?;
                            d.save()
                        });
                        match r {
                            Ok(()) => {
                                cache.config = config;
                                cache.perkey = perkey;
                                verify_config(&mut dev, &mut cache);
                                let _ = tx.send(Event::State(cache.clone()));
                                let _ = tx.send(Event::Toast(ToastKind::Success, "逐键灯效已写入键盘".into()));
                            }
                            Err(e) => write_failed(e, &mut dev, &mut cache, &tx),
                        }
                    }
                    Request::WriteConfig { config } => {
                        let r = with_dev(&mut dev, |d| {
                            if !validate_config(&config) {
                                return Err(DevError::Protocol("配置块校验失败，已取消写入".into()));
                            }
                            d.write_config(&config)?;
                            d.save()
                        });
                        match r {
                            Ok(()) => {
                                cache.config = config;
                                verify_config(&mut dev, &mut cache);
                                let _ = tx.send(Event::State(cache.clone()));
                                let _ = tx.send(Event::Toast(ToastKind::Success, "设备设置已保存".into()));
                            }
                            Err(e) => write_failed(e, &mut dev, &mut cache, &tx),
                        }
                    }
                    Request::WriteKeymap { layer, codes } => {
                        let r = with_dev(&mut dev, |d| {
                            if !validate_layer(&codes) {
                                return Err(DevError::Protocol("按键层校验失败".into()));
                            }
                            d.write_layer(layer, &codes)
                        });
                        match r {
                            Ok(()) => {
                                if layer < cache.layers.len() {
                                    cache.layers[layer] = codes;
                                }
                                let _ = tx.send(Event::State(cache.clone()));
                                let _ = tx.send(Event::Toast(ToastKind::Success, "按键映射已写入键盘".into()));
                            }
                            Err(e) => write_failed(e, &mut dev, &mut cache, &tx),
                        }
                    }
                    Request::WriteMacros { macros } => match encode_macros(&macros) {
                        Err(e) => {
                            let _ = tx.send(Event::Toast(ToastKind::Error, format!("宏编码失败：{e}")));
                        }
                        Ok(buf) => {
                            let r = with_dev(&mut dev, |d| d.write_macros(&buf));
                            match r {
                                Ok(()) => {
                                    cache.macros = macros;
                                    let _ = tx.send(Event::State(cache.clone()));
                                    let _ = tx.send(Event::Toast(ToastKind::Success, "宏已写入键盘".into()));
                                }
                                Err(e) => write_failed(e, &mut dev, &mut cache, &tx),
                            }
                        }
                    },
                    Request::Refresh | Request::Shutdown | Request::LiveFrame(_) => {}
                }
                let _ = tx.send(Event::Busy(false));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        if dev.is_none() && last_probe.elapsed() > Duration::from_millis(1500) {
            last_probe = Instant::now();
            if let Ok(Some(mut d)) = open_device_quiet(&cache) {
                if let Ok(mut st) = d.read_state() {
                    if d.connection() == Connection::Wireless {
                        apply_wireless_overlay(&mut st, &cache);
                    }
                    cache = st;
                    dev = Some(d);
                    last_battery = Instant::now();
                    let _ = tx.send(Event::State(cache.clone()));
                    let _ = tx.send(Event::Toast(ToastKind::Success, "检测到 AULA F87 PRO".into()));
                }
            }
        }

        if let Some(d) = dev.as_mut() {
            if d.connection() == Connection::Wireless
                && last_battery.elapsed() > Duration::from_secs(25)
                && !in_flight.load(Ordering::Acquire)
            {
                last_battery = Instant::now();
                if let Some((level, charging)) = d.battery() {
                    cache.info.battery = Some(level);
                    cache.info.charging = charging;
                    let _ = tx.send(Event::State(cache.clone()));
                }
            }
        }

        if dev.is_some() && last_present.elapsed() > Duration::from_millis(900) {
            last_present = Instant::now();
            let d = dev.as_ref().unwrap();
            let present = match d.connection() {
                Connection::Wired => super::transport::enumerate().iter().any(|i| {
                    i.vid == super::protocol::VID_WIRED && i.pid == super::protocol::PID_WIRED
                }),
                Connection::Wireless => super::transport::enumerate().iter().any(|i| {
                    i.vid == super::protocol::VID_WIRELESS
                        && i.pid == super::protocol::PID_WIRELESS
                        && i.usage_page >= 0xFF00
                }),
            };
            if !present {
                dev = None;
                cache.connected = false;
                cache.info.connection = None;
                cache.info.battery = None;
                let _ = tx.send(Event::State(cache.clone()));
                let _ = tx.send(Event::Toast(ToastKind::Info, "设备已断开".into()));
                last_probe = Instant::now() - Duration::from_secs(2);
            }
        }
    }
}

fn with_dev<F>(dev: &mut Option<Device>, f: F) -> Result<(), DevError>
where
    F: FnOnce(&mut Device) -> Result<(), DevError>,
{
    let d = dev.as_mut().ok_or_else(|| DevError::NotFound("设备未连接".into()))?;
    f(d)
}

fn verify_config(dev: &mut Option<Device>, cache: &mut DeviceState) {
    let Some(d) = dev.as_mut() else { return };
    if let Ok(cfg) = d.read_config() {
        if validate_config(&cfg) {
            // Keep the written value only if the keyboard really stores it.
            if cfg[10] == cache.config.get(10).copied().unwrap_or(0) {
                cache.config = cfg;
            }
        }
    }
}

fn write_failed(e: DevError, dev: &mut Option<Device>, cache: &mut DeviceState, tx: &Sender<Event>) {
    let _ = tx.send(Event::Toast(ToastKind::Error, format!("写入失败：{e}")));
    if matches!(e, DevError::Io(_)) {
        dev.take();
        cache.connected = false;
        cache.info.connection = None;
        let _ = tx.send(Event::State(cache.clone()));
    }
}

fn read_into_cache(dev: &mut Option<Device>, cache: &mut DeviceState) -> Result<(), DevError> {
    for attempt in 0..2 {
        if dev.is_none() {
            *dev = Some(Device::open_best()?);
        }
        let d = dev.as_mut().unwrap();
        match d.read_state() {
            Ok(mut st) => {
                if d.connection() == Connection::Wireless {
                    apply_wireless_overlay(&mut st, cache);
                }
                *cache = st;
                return Ok(());
            }
            Err(e) => {
                // Stale handle (e.g. cable unplugged after switching to 2.4G):
                // drop it and re-detect, preferring whichever transport answers.
                dev.take();
                if attempt == 1 {
                    return Err(e);
                }
            }
        }
    }
    Err(DevError::NotFound("设备未连接".into()))
}

fn open_device_quiet(cache: &DeviceState) -> Result<Option<Device>, DevError> {
    let Ok(mut d) = Device::open_best() else { return Ok(None) };
    match d.read_state() {
        Ok(mut st) => {
            if d.connection() == Connection::Wireless {
                apply_wireless_overlay(&mut st, cache);
            }
            Ok(Some(d))
        }
        Err(_) => Ok(None),
    }
}
