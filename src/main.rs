//! F87 Studio — AULA F87 PRO native control center.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod audio_layout;
mod data;
mod device;
mod model;
mod pages;
mod platform;
mod theme;
mod widgets;

use std::path::PathBuf;
use std::sync::mpsc;

use app::{App, AppSettings};
use device::worker;

fn main() -> eframe::Result {
    let _instance = platform::single_instance();
    if _instance.is_none() {
        return Ok(());
    }

    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("F87Studio");
    let _ = std::fs::create_dir_all(dir.join("profiles"));

    let settings: AppSettings = std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(AppSettings {
            zh: true,
            page: "dashboard".into(),
            ..Default::default()
        });
    let cache: model::DeviceState = std::fs::read_to_string(dir.join("cache.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<model::DeviceState>(&s).ok())
        .filter(|st| {
            model::validate_config(&st.config)
                && st.perkey.len() == model::PERKEY_LEN
                && st.layers.len() == 4
        })
        .map(|mut st| {
            st.connected = false;
            st.info.connection = None;
            st.info.battery = None;
            st
        })
        .unwrap_or_default();

    let (tx_ev, rx_ev) = mpsc::channel();
    let worker = worker::spawn(cache.clone(), tx_ev.clone());

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("F87 Studio — AULA F87 PRO")
            .with_app_id("f87studio")
            .with_inner_size([1260.0, 840.0])
            .with_min_inner_size([1060.0, 720.0])
            .with_icon(std::sync::Arc::new(theme::app_icon())),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "F87 Studio",
        options,
        Box::new(move |cc| {
            theme::setup(&cc.egui_ctx);
            let app = App::new(cc, dir.clone(), settings.clone(), cache.clone(), tx_ev, rx_ev, worker);
            Ok(Box::new(app))
        }),
    )
}
