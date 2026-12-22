//! The night lamp (a warm wash over the screens that clicks pass through) and
//! starting with Windows.

use std::ptr::{null, null_mut};

use windows_sys::w;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::CreateSolidBrush;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// How strong the lamp is at each step, out of 255. The first is off.
pub const LEVELS: [u8; 4] = [0, 26, 46, 68];

/// Makes the lamp's window, hidden.
pub fn lamp() -> HWND {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = w!("NiviLamp");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.hInstance = instance;
        // Amber: red 255, green 130, blue 30.
        wc.hbrBackground = CreateSolidBrush(0x001E_82FF);
        wc.lpszClassName = class;
        RegisterClassW(&wc);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("Nivi lamp"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    }
}

/// Shows the lamp at a level, or hides it; the island stays above it.
pub fn light(lamp: HWND, island: HWND, level: usize) {
    unsafe {
        if LEVELS[level] == 0 {
            ShowWindow(lamp, SW_HIDE);
            return;
        }
        SetLayeredWindowAttributes(lamp, 0, LEVELS[level], LWA_ALPHA);
        // One pixel short, so Windows does not take it for a fullscreen app.
        SetWindowPos(
            lamp,
            HWND_TOPMOST,
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN) - 1,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        SetWindowPos(island, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: *const u16 = w!("Nivi");

pub fn starts_with_windows() -> bool {
    let mut length = 0u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, null_mut(), null_mut(), &mut length) == 0 }
}

pub fn start_with_windows(on: bool) {
    unsafe {
        if !on {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        let line: Vec<u16> = format!("\"{}\"", exe.display()).encode_utf16().chain([0]).collect();
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ, line.as_ptr().cast(), (line.len() * 2) as u32);
    }
}
