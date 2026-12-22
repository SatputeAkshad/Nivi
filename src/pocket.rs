//! The last few things copied, kept in memory only. What password managers
//! mark as private is never taken.

use windows_sys::w;
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;

/// Windows' number for plain text on the clipboard.
const TEXT: u32 = 13;
/// Anything longer is left alone.
const LONGEST: usize = 20_000;

/// The text just copied, unless it is private, empty or huge.
pub fn read(hwnd: HWND) -> Option<String> {
    unsafe {
        let private = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if IsClipboardFormatAvailable(private) != 0 || OpenClipboard(hwnd) == 0 {
            return None;
        }
        let text = (|| {
            let allowed = GetClipboardData(history);
            if !allowed.is_null() {
                let value = GlobalLock(allowed) as *const u32;
                let no = !value.is_null() && *value == 0;
                GlobalUnlock(allowed);
                if no {
                    return None;
                }
            }
            let data = GetClipboardData(TEXT);
            if data.is_null() {
                return None;
            }
            let units = GlobalSize(data) / 2;
            let start = GlobalLock(data) as *const u16;
            if start.is_null() {
                return None;
            }
            let all = std::slice::from_raw_parts(start, units);
            let end = all.iter().position(|u| *u == 0).unwrap_or(units);
            let text = (end <= LONGEST).then(|| String::from_utf16_lossy(&all[..end]));
            GlobalUnlock(data);
            text
        })();
        CloseClipboard();
        text.filter(|t| !t.trim().is_empty())
    }
}

/// True when what is copied is marked as not to be remembered.
pub fn private() -> bool {
    unsafe {
        let private = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if IsClipboardFormatAvailable(private) != 0 {
            return true;
        }
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if IsClipboardFormatAvailable(history) == 0 || OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let allowed = GetClipboardData(history);
        let value = if allowed.is_null() { std::ptr::null() } else { GlobalLock(allowed) as *const u32 };
        let no = !value.is_null() && *value == 0;
        if !value.is_null() {
            GlobalUnlock(allowed);
        }
        CloseClipboard();
        no
    }
}

/// Puts `text` back on the clipboard.
pub fn write(hwnd: HWND, text: &str) {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        let data = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
        if !data.is_null() {
            let to = GlobalLock(data) as *mut u16;
            if !to.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), to, units.len());
                GlobalUnlock(data);
                EmptyClipboard();
                // Once taken, the memory is Windows' to free.
                if SetClipboardData(TEXT, data).is_null() {
                    GlobalFree(data);
                }
            } else {
                GlobalFree(data);
            }
        }
        CloseClipboard();
    }
}
