//! Windows platform glue: single instance, dark title bar, autostart.

use std::ffi::c_void;

use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_SHOW,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Returns a guard handle when this is the first instance, `None` otherwise.
pub fn single_instance() -> Option<isize> {
    let name = wide("Local\\F87Studio_SingleInstance");
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if h.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let title = wide("F87 Studio — AULA F87 PRO");
            let w = FindWindowW(std::ptr::null(), title.as_ptr());
            if !w.is_null() {
                ShowWindow(w, SW_SHOW);
                SetForegroundWindow(w);
            }
            return None;
        }
        Some(h as isize)
    }
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(hwnd: *mut c_void, attr: u32, pv: *const c_void, cb: u32) -> i32;
}


pub fn set_title_bar(hwnd: *mut c_void, dark: bool) {
    unsafe {
        let on: u32 = u32::from(dark);
        DwmSetWindowAttribute(hwnd, 20, &on as *const u32 as *const c_void, 4);
        // Windows 11 rounded corners (DWMWA_WINDOW_CORNER_PREFERENCE = 33)
        let round: u32 = 2;
        DwmSetWindowAttribute(hwnd, 33, &round as *const u32 as *const c_void, 4);
    }
}

/// Windows "app mode" setting: true when apps should use the light theme.
/// Falls back to dark when the registry value is missing.
pub fn system_dark_mode() -> bool {
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let name = wide("AppsUseLightTheme");
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut key) != 0 {
            return true;
        }
        let mut ty = 0u32;
        let mut data = 0u32;
        let mut size = 4u32;
        let rc = RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            &mut data as *mut u32 as *mut u8,
            &mut size,
        );
        RegCloseKey(key);
        rc == 0 && data == 0
    }
}

// ───────────────────────────── autostart ─────────────────────────────────

fn run_key() -> Vec<u16> {
    wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
}

fn app_name() -> Vec<u16> {
    wide("F87 Studio")
}

pub fn autostart_enabled() -> bool {
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, run_key().as_ptr(), 0, KEY_READ, &mut key) != 0 {
            return false;
        }
        let mut ty = 0u32;
        let mut size = 0u32;
        let rc = RegQueryValueExW(key, app_name().as_ptr(), std::ptr::null(), &mut ty, std::ptr::null_mut(), &mut size);
        RegCloseKey(key);
        rc == 0 && size > 0
    }
}

pub fn set_autostart(enabled: bool) -> bool {
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => return false,
    };
    let cmd = format!("\"{}\"", exe.display());
    let data: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, run_key().as_ptr(), 0, KEY_SET_VALUE, &mut key) != 0 {
            return false;
        }
        let rc = if enabled {
            RegSetValueExW(
                key,
                app_name().as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(key, app_name().as_ptr())
        };
        RegCloseKey(key);
        rc == 0
    }
}
