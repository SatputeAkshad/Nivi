//! Nivi's dock: the open windows and pinned apps along the bottom of the
//! screen, and putting Windows' taskbar away while it is there.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{json, Value};
use windows_sys::w;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT, TRUE};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP, VK_LWIN};
use windows_sys::Win32::UI::Shell::{SHAppBarMessage, SHGetFileInfoW, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::store;

/// Kept while Windows' taskbar is away, so that any way out can bring it back.
const HIDDEN: &str = "taskbar-hidden.json";

#[derive(Default)]
pub struct Dock {
    pub on: bool,
    pub hide_taskbar: bool,
    pins: Vec<String>,
    icons: HashMap<String, String>,
    /// The handles last listed; the page can only act on these.
    windows: Vec<isize>,
}

struct Open {
    handle: isize,
    path: String,
    title: String,
}

impl Dock {
    pub fn load() -> Self {
        let saved = store::read("dock.json");
        Dock {
            on: saved["on"] == true,
            hide_taskbar: saved["hide"] == true,
            pins: saved["pins"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect(),
            ..Dock::default()
        }
    }

    pub fn save(&self) {
        store::write("dock.json", &json!({ "on": self.on, "hide": self.hide_taskbar, "pins": self.pins }));
    }

    /// Makes Windows' taskbar match what was asked for.
    pub fn apply(&self) {
        if self.on && self.hide_taskbar {
            hide_taskbar();
        } else {
            restore_taskbar();
        }
    }

    pub fn view(&mut self) -> Value {
        let front = unsafe { GetForegroundWindow() } as isize;
        let open = open_windows();
        self.windows = open.iter().map(|w| w.handle).collect();
        let mut order: Vec<String> = self.pins.clone();
        for window in &open {
            if !order.contains(&window.path) {
                order.push(window.path.clone());
            }
        }
        let apps: Vec<Value> = order
            .into_iter()
            .map(|path| {
                let icon = self.icons.entry(path.clone()).or_insert_with(|| icon(&path)).clone();
                let windows: Vec<&Open> = open.iter().filter(|w| w.path == path).collect();
                let name = PathBuf::from(&path).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                json!({
                    "path": path,
                    "name": name,
                    "icon": icon,
                    "pinned": self.pins.contains(&path),
                    "active": windows.iter().any(|w| w.handle == front),
                    "windows": windows.iter().map(|w| json!({ "h": w.handle, "title": w.title })).collect::<Vec<_>>(),
                })
            })
            .collect();
        Value::Array(apps)
    }

    fn listed(&self, handle: i64) -> Option<HWND> {
        self.windows.contains(&(handle as isize)).then_some(handle as isize as HWND)
    }

    /// Brings a window forward, or puts it down if it already is.
    pub fn activate(&self, handle: i64) {
        let Some(window) = self.listed(handle) else { return };
        unsafe {
            if GetForegroundWindow() == window {
                ShowWindow(window, SW_MINIMIZE);
            } else {
                if IsIconic(window) != 0 {
                    ShowWindow(window, SW_RESTORE);
                }
                SwitchToThisWindow(window, TRUE);
            }
        }
    }

    pub fn close(&self, handle: i64) {
        if let Some(window) = self.listed(handle) {
            unsafe { PostMessageW(window, WM_CLOSE, 0, 0) };
        }
    }

    pub fn pin(&mut self, path: &str) {
        if let Some(at) = self.pins.iter().position(|p| p == path) {
            self.pins.remove(at);
        } else if PathBuf::from(path).is_file() {
            self.pins.push(path.to_string());
        }
        self.save();
    }

    pub fn pinned(&self, path: &str) -> bool {
        self.pins.iter().any(|p| p == path)
    }
}

/// The Windows key, alone or with D for the desktop.
pub fn windows_key(with_d: bool) {
    unsafe {
        keybd_event(VK_LWIN as u8, 0, 0, 0);
        if with_d {
            keybd_event(b'D', 0, 0, 0);
            keybd_event(b'D', 0, KEYEVENTF_KEYUP, 0);
        }
        keybd_event(VK_LWIN as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

fn open_windows() -> Vec<Open> {
    unsafe extern "system" fn one(window: HWND, list: LPARAM) -> BOOL {
        let list = &mut *(list as *mut Vec<Open>);
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, std::ptr::addr_of_mut!(cloaked).cast(), 4);
        let owned = !GetWindow(window, GW_OWNER).is_null() && style & WS_EX_APPWINDOW == 0;
        if IsWindowVisible(window) == 0 || cloaked != 0 || style & WS_EX_TOOLWINDOW != 0 || owned {
            return TRUE;
        }
        let mut title = [0u16; 200];
        let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32).max(0) as usize;
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        if length == 0 || id == std::process::id() {
            return TRUE;
        }
        if let Some(path) = program(id) {
            list.push(Open { handle: window as isize, path, title: String::from_utf16_lossy(&title[..length]) });
        }
        TRUE
    }
    let mut list: Vec<Open> = Vec::new();
    unsafe { EnumWindows(Some(one), std::ptr::addr_of_mut!(list) as LPARAM) };
    list
}

fn program(id: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return None;
        }
        let mut path = [0u16; 520];
        let mut length = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) != 0;
        CloseHandle(process);
        ok.then(|| String::from_utf16_lossy(&path[..length as usize]))
    }
}

/// A program's icon as a picture the page can show.
fn icon(path: &str) -> String {
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    unsafe {
        let mut info: SHFILEINFOW = std::mem::zeroed();
        let size = std::mem::size_of::<SHFILEINFOW>() as u32;
        if SHGetFileInfoW(wide.as_ptr(), 0, &mut info, size, SHGFI_ICON | SHGFI_LARGEICON) == 0 || info.hIcon.is_null() {
            return String::new();
        }
        let mut parts: ICONINFO = std::mem::zeroed();
        let mut pixels = vec![0u8; 32 * 32 * 4];
        let mut lines = 0;
        if GetIconInfo(info.hIcon, &mut parts) != 0 {
            let mut header: BITMAPINFO = std::mem::zeroed();
            header.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            header.bmiHeader.biWidth = 32;
            header.bmiHeader.biHeight = -32;
            header.bmiHeader.biPlanes = 1;
            header.bmiHeader.biBitCount = 32;
            let screen = GetDC(std::ptr::null_mut());
            lines = GetDIBits(screen, parts.hbmColor, 0, 32, pixels.as_mut_ptr().cast(), &mut header, DIB_RGB_COLORS);
            ReleaseDC(std::ptr::null_mut(), screen);
            DeleteObject(parts.hbmColor);
            DeleteObject(parts.hbmMask);
        }
        DestroyIcon(info.hIcon);
        if lines == 0 {
            return String::new();
        }
        // Windows gives blue first; old icons also leave transparency empty.
        let solid = pixels.chunks_exact(4).all(|p| p[3] == 0);
        for p in pixels.chunks_exact_mut(4) {
            p.swap(0, 2);
            if solid {
                p[3] = 255;
            }
        }
        let Some(picture) = image::RgbaImage::from_raw(32, 32, pixels) else { return String::new() };
        let mut png = std::io::Cursor::new(Vec::new());
        match picture.write_to(&mut png, image::ImageFormat::Png) {
            Ok(()) => format!("data:image/png;base64,{}", crate::encode(&png.into_inner())),
            Err(_) => String::new(),
        }
    }
}

fn taskbar_state() -> u32 {
    let mut data: APPBARDATA = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 }
}

fn set_taskbar(state: u32, show: bool) {
    unsafe {
        let main = FindWindowW(w!("Shell_TrayWnd"), std::ptr::null());
        let mut data: APPBARDATA = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        data.hWnd = main;
        data.lParam = state as LPARAM;
        SHAppBarMessage(ABM_SETSTATE, &mut data);
        let how = if show { SW_SHOW } else { SW_HIDE };
        ShowWindow(main, how);
        let mut other: HWND = std::ptr::null_mut();
        loop {
            other = FindWindowExW(std::ptr::null_mut(), other, w!("Shell_SecondaryTrayWnd"), std::ptr::null());
            if other.is_null() {
                break;
            }
            ShowWindow(other, how);
        }
    }
}

/// Puts Windows' taskbar away. What it was before is written down first.
pub fn hide_taskbar() {
    // Should Nivi ever stop without saying goodbye, a second copy brings the
    // bar back. One is enough for each run.
    static WATCHED: AtomicBool = AtomicBool::new(false);
    if !WATCHED.swap(true, Ordering::Relaxed) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).args(["--watchdog", &std::process::id().to_string()]).spawn();
        }
    }
    if store::read(HIDDEN)["state"].is_null() {
        store::write(HIDDEN, &json!({ "state": taskbar_state() }));
        set_taskbar(ABS_AUTOHIDE, false);
    } else {
        // Explorer shows its bar again whenever it likes.
        unsafe {
            if IsWindowVisible(FindWindowW(w!("Shell_TrayWnd"), std::ptr::null())) != 0 {
                set_taskbar(ABS_AUTOHIDE, false);
            }
        }
    }
}

pub fn restore_taskbar() {
    if let Some(state) = store::read(HIDDEN)["state"].as_u64() {
        set_taskbar(state as u32, true);
        let _ = std::fs::remove_file(store::folder().join(HIDDEN));
    }
}

/// The second copy that only waits for the first to end.
pub fn watch(id: u32) {
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
        if !process.is_null() {
            WaitForSingleObject(process, INFINITE);
            CloseHandle(process);
        }
    }
    restore_taskbar();
}

pub fn pointer_y() -> i32 {
    let mut at = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut at) };
    at.y
}

/// The part of the main screen Windows' own taskbar leaves free.
pub fn work_area() -> Option<(i32, i32, i32, i32)> {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    (unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, std::ptr::addr_of_mut!(r).cast(), 0) } != 0)
        .then_some((r.left, r.top, r.right, r.bottom))
}

/// A click on the dock must not take the keyboard from the app in front.
pub fn never_focus(window: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize);
    }
}
