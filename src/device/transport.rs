//! Win32 HID transport: device enumeration + feature/output/input reports.
//! No third-party HID library and no native build step.

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::io;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid,
    HidD_GetPreparsedData, HidD_SetFeature, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

#[derive(Clone, Debug)]
pub struct HidInfo {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub version: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub input_len: u16,
    pub output_len: u16,
    pub feature_len: u16,
}

struct HandleGuard(HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

struct EventGuard(HANDLE);
impl Drop for EventGuard {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub struct HidHandle {
    handle: HandleGuard,
    pub info: HidInfo,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn enumerate() -> Vec<HidInfo> {
    unsafe {
        let mut guid: GUID = zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(
            &guid,
            null(),
            null_mut(),
            (DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) as u32,
        );
        if set == -1isize {
            return Vec::new();
        }
        let mut result = Vec::new();
        let mut index = 0u32;
        loop {
            let mut iface: SP_DEVICE_INTERFACE_DATA = zeroed();
            iface.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, null(), &guid, index, &mut iface) == 0 {
                break;
            }
            index += 1;
            let mut required = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &iface, null_mut(), 0, &mut required, null_mut());
            if required == 0 {
                continue;
            }
            let mut buf = vec![0u8; required as usize];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                set,
                &iface,
                detail,
                required,
                &mut required,
                null_mut(),
            ) == 0
            {
                continue;
            }
            let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 {
                len += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));

            if let Some(info) = probe_path(&path) {
                result.push(info);
            }
        }
        SetupDiDestroyDeviceInfoList(set);
        result
    }
}

fn probe_path(path: &str) -> Option<HidInfo> {
    let w = wide(path);
    unsafe {
        let h = CreateFileW(
            w.as_ptr(),
            (GENERIC_READ | GENERIC_WRITE) as u32,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let guard = HandleGuard(h);
        let mut attr: HIDD_ATTRIBUTES = zeroed();
        attr.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
        if !HidD_GetAttributes(guard.0, &mut attr) {
            return None;
        }
        let mut prep: isize = 0;
        if !HidD_GetPreparsedData(guard.0, &mut prep) || prep == 0 {
            return None;
        }
        let mut caps: HIDP_CAPS = zeroed();
        let st = HidP_GetCaps(prep, &mut caps);
        HidD_FreePreparsedData(prep);
        if st < 0 {
            return None;
        }
        Some(HidInfo {
            path: path.to_string(),
            vid: attr.VendorID,
            pid: attr.ProductID,
            version: attr.VersionNumber,
            usage_page: caps.UsagePage,
            usage: caps.Usage,
            input_len: caps.InputReportByteLength,
            output_len: caps.OutputReportByteLength,
            feature_len: caps.FeatureReportByteLength,
        })
    }
}

impl HidHandle {
    pub fn open(path: &str) -> io::Result<Self> {
        let w = wide(path);
        unsafe {
            let h = CreateFileW(
                w.as_ptr(),
                (GENERIC_READ | GENERIC_WRITE) as u32,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            );
            if h == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            let guard = HandleGuard(h);
            let mut attr: HIDD_ATTRIBUTES = zeroed();
            attr.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
            if !HidD_GetAttributes(guard.0, &mut attr) {
                return Err(io::Error::new(io::ErrorKind::Other, "HidD_GetAttributes failed"));
            }
            let mut prep: isize = 0;
            if !HidD_GetPreparsedData(guard.0, &mut prep) || prep == 0 {
                return Err(io::Error::new(io::ErrorKind::Other, "HidD_GetPreparsedData failed"));
            }
            let mut caps: HIDP_CAPS = zeroed();
            let st = HidP_GetCaps(prep, &mut caps);
            HidD_FreePreparsedData(prep);
            if st < 0 {
                return Err(io::Error::new(io::ErrorKind::Other, "HidP_GetCaps failed"));
            }
            Ok(Self {
                handle: guard,
                info: HidInfo {
                    path: path.to_string(),
                    vid: attr.VendorID,
                    pid: attr.ProductID,
                    version: attr.VersionNumber,
                    usage_page: caps.UsagePage,
                    usage: caps.Usage,
                    input_len: caps.InputReportByteLength,
                    output_len: caps.OutputReportByteLength,
                    feature_len: caps.FeatureReportByteLength,
                },
            })
        }
    }

    pub fn set_feature(&self, buf: &[u8]) -> io::Result<()> {
        let ok = unsafe {
            HidD_SetFeature(self.handle.0, buf.as_ptr() as *const c_void, buf.len() as u32)
        };
        if ok {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn get_feature(&self, buf: &mut [u8]) -> io::Result<()> {
        let ok = unsafe {
            HidD_GetFeature(self.handle.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32)
        };
        if ok {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    fn event() -> io::Result<EventGuard> {
        let ev = unsafe { CreateEventW(null(), 1, 0, null()) };
        if ev.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(EventGuard(ev))
        }
    }

    pub fn write_output(&self, buf: &[u8]) -> io::Result<()> {
        let ev = Self::event()?;
        let mut ov: OVERLAPPED = unsafe { zeroed() };
        ov.hEvent = ev.0;
        let mut n = 0u32;
        let ok = unsafe {
            WriteFile(
                self.handle.0,
                buf.as_ptr(),
                buf.len() as u32,
                &mut n,
                &mut ov,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        let err = unsafe { GetLastError() };
        if err != ERROR_IO_PENDING {
            return Err(io::Error::from_raw_os_error(err as i32));
        }
        let w = unsafe { WaitForSingleObject(ev.0, 800) };
        if w != WAIT_OBJECT_0 {
            unsafe {
                CancelIoEx(self.handle.0, &ov);
                let mut dummy = 0u32;
                GetOverlappedResult(self.handle.0, &ov, &mut dummy, 1);
            }
            return Err(io::Error::new(io::ErrorKind::TimedOut, "HID write timed out"));
        }
        let ok = unsafe { GetOverlappedResult(self.handle.0, &ov, &mut n, 0) };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// Returns `Ok(None)` when no input report arrived before `timeout_ms`.
    pub fn read_input(&self, buf: &mut [u8], timeout_ms: u32) -> io::Result<Option<usize>> {
        let ev = Self::event()?;
        let mut ov: OVERLAPPED = unsafe { zeroed() };
        ov.hEvent = ev.0;
        let mut n = 0u32;
        let ok = unsafe {
            ReadFile(
                self.handle.0,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut n,
                &mut ov,
            )
        };
        if ok != 0 {
            return Ok(Some(n as usize));
        }
        let err = unsafe { GetLastError() };
        if err != ERROR_IO_PENDING {
            return Err(io::Error::from_raw_os_error(err as i32));
        }
        let w = unsafe { WaitForSingleObject(ev.0, timeout_ms) };
        if w == WAIT_TIMEOUT {
            unsafe {
                CancelIoEx(self.handle.0, &ov);
                let mut dummy = 0u32;
                GetOverlappedResult(self.handle.0, &ov, &mut dummy, 1);
            }
            return Ok(None);
        }
        if w != WAIT_OBJECT_0 {
            return Err(io::Error::new(io::ErrorKind::Other, "HID read wait failed"));
        }
        let ok = unsafe { GetOverlappedResult(self.handle.0, &ov, &mut n, 0) };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(Some(n as usize))
        }
    }
}
