//! Photographs what is behind the island, for the glass. The island's window is
//! left out of screen captures, so that it never sees itself. The pictures stay
//! in memory and go nowhere but to the island's own page.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};

/// Page pixels photographed around the island, for the blur and the bent rim.
const PAD: f64 = 30.0;

#[derive(Default)]
pub struct Seen {
    pub on: bool,
    /// The island's part of the screen, in screen pixels: left, top, width, height.
    pub island: (i32, i32, i32, i32),
    /// Where that part starts inside its window, and screen pixels per page pixel.
    pub start: i32,
    pub pixel: f64,
    pub screen_top: i32,
    /// The latest picture, as a bitmap file.
    pub picture: Arc<Vec<u8>>,
}

pub type Glass = Arc<Mutex<Seen>>;

/// Leaves a window out of captures, or lets it back in. False if Windows won't.
pub fn exclude(window: HWND, on: bool) -> bool {
    unsafe { SetWindowDisplayAffinity(window, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) != 0 }
}

/// Watches what is behind the island and hands `ready` a line for the page each
/// time it changes.
pub fn start(glass: Glass, window: isize, ready: impl Fn(String) -> bool + Send + 'static) {
    std::thread::spawn(move || {
        let (mut number, mut seen, mut was) = (0u64, 0u64, (0, 0, 0, 0));
        let mut last = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(16));
            let Ok(now) = glass.lock().map(|g| (g.on, g.island, g.start, g.pixel, g.screen_top)) else { break };
            let (on, island, start, pixel, top) = now;
            if !on || island.2 == 0 || unsafe { IsWindowVisible(window as HWND) } == 0 {
                was = (0, 0, 0, 0);
                continue;
            }
            // Often while open, gently while it is only a capsule.
            let every = if f64::from(island.3) > 120.0 * pixel { 50 } else { 180 };
            if island == was && last.elapsed() < Duration::from_millis(every) {
                continue;
            }
            last = Instant::now();
            let pad = (PAD * pixel) as i32;
            let (x, y, w, h) = (island.0 - pad, island.1 - pad, island.2 + 2 * pad, island.3 + 2 * pad);
            let Some(picture) = (unsafe { grab(x, y, w, h, top) }) else { continue };
            let mut hasher = DefaultHasher::new();
            picture.hash(&mut hasher);
            if hasher.finish() == seen && island == was {
                continue;
            }
            (seen, was) = (hasher.finish(), island);
            number += 1;
            if let Ok(mut glass) = glass.lock() {
                glass.picture = Arc::new(picture);
            }
            let page = |v: i32| f64::from(v) / pixel;
            let line = format!("window.behind&&window.behind({number},{},{},{},{})", page(start - pad), page(-pad), page(w), page(h));
            if !ready(line) {
                break;
            }
        }
    });
}

/// Part of the screen at half size, as a bitmap file. Rows above the screen
/// repeat its top row, so the blur has something to work with there.
unsafe fn grab(x: i32, y: i32, width: i32, height: i32, screen_top: i32) -> Option<Vec<u8>> {
    let (w, h) = ((width / 2).max(1), (height / 2).max(1));
    let screen = GetDC(std::ptr::null_mut());
    let memory = CreateCompatibleDC(screen);
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = std::ptr::null_mut();
    let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
    let mut file = None;
    if !bitmap.is_null() && !bits.is_null() {
        let old = SelectObject(memory, bitmap);
        SetStretchBltMode(memory, HALFTONE);
        let above = (screen_top - y).clamp(0, height - 1);
        let split = above / 2;
        if split > 0 {
            StretchBlt(memory, 0, 0, w, split, screen, x, screen_top, width, 1, SRCCOPY);
        }
        if StretchBlt(memory, 0, split, w, h - split, screen, x, y + above, width, height - above, SRCCOPY) != 0 {
            GdiFlush();
            let pixels = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            let mut out = Vec::with_capacity(54 + pixels.len());
            out.extend_from_slice(b"BM");
            for value in [54 + pixels.len() as u32, 0, 54, 40, w as u32, (-h) as u32, 1 | (32 << 16), 0, pixels.len() as u32, 0, 0, 0, 0] {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.extend_from_slice(pixels);
            file = Some(out);
        }
        SelectObject(memory, old);
        DeleteObject(bitmap);
    }
    DeleteDC(memory);
    ReleaseDC(std::ptr::null_mut(), screen);
    file
}
