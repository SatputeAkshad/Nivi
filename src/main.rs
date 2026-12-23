//! Nivi: an island at the top of the screen. The pages in `ui/` are what
//! is seen; this is the window they sit in and what they know about the PC.
#![windows_subsystem = "windows"]

mod beam;
mod clips;
mod coding;
mod convert;
mod dock;
mod glass;
mod media;
mod night;
mod notices;
mod pc;
mod pocket;
mod screen;
mod sound;
mod store;
mod system;
mod tray;
mod update;
mod web;

use std::borrow::Cow;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Window, WindowBuilder};
use windows_sys::w;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, WAIT_OBJECT_0};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_LOOP, SND_MEMORY, SND_NODEFAULT};
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::System::Threading::{CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject, INFINITE};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_SPACE};
use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MB_ICONASTERISK, MSG, SW_SHOWNORMAL, WM_HOTKEY};
use wry::http::{Request, Response};
use wry::{DragDropEvent, WebContext, WebView, WebViewBuilder};

use media::{Command, Media};
use sound::Sound;

const BANNER: &str = include_str!("../ui/banner.html");
const DOCK_PAGE: &str = include_str!("../ui/dock.html");
const CLOSED: (f64, f64) = (250.0, 40.0);
/// The island's window. It stays this big: resizing it under a moving island
/// cut the movement off and flashed black.
const FRAME: (f64, f64) = (940.0, 680.0);
const SHELVES: usize = 3;

enum Message {
    FromPage(String),
    /// There is a new picture of what is behind the island.
    Behind(String),
    Tick,
    Hotkey,
    /// Picked from the tray icon, or asked for by starting Nivi again.
    Tray(String),
    FromDock(String),
    /// The new version has started; this one is to end.
    Updated(u64),
    Dragging,
    Dropped(Vec<PathBuf>),
    /// The answer to something the page asked for that took a while.
    Reply(u64, Result<Value, String>),
    /// The island was hidden to photograph the screen; here is the picture.
    Shot(u64, Option<Vec<u8>>, Value),
}

/// The page and its scripts, built into the program.
fn page(path: &str) -> (&'static str, &'static str) {
    match path {
        "/app.css" => ("text/css", include_str!("../ui/app.css")),
        "/core.js" => ("text/javascript", include_str!("../ui/core.js")),
        "/home.js" => ("text/javascript", include_str!("../ui/home.js")),
        "/stash.js" => ("text/javascript", include_str!("../ui/stash.js")),
        "/time.js" => ("text/javascript", include_str!("../ui/time.js")),
        "/tools.js" => ("text/javascript", include_str!("../ui/tools.js")),
        "/extra.js" => ("text/javascript", include_str!("../ui/extra.js")),
        "/lang.js" => ("text/javascript", include_str!("../ui/lang.js")),
        "/more.js" => ("text/javascript", include_str!("../ui/more.js")),
        "/glass.js" => ("text/javascript", include_str!("../ui/glass.js")),
        "/look.js" => ("text/javascript", include_str!("../ui/look.js")),
        _ => ("text/html", include_str!("../ui/index.html")),
    }
}

pub fn encode(bytes: &[u8]) -> String {
    const SET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { SET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// Base64, as the page hands over a converted picture.
fn decode(text: &str) -> Vec<u8> {
    let (mut bits, mut held, mut out) = (0u32, 0u32, Vec::new());
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = (bits << 6) | u32::from(v);
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8);
        }
    }
    out
}

/// Keeps Windows from ever drawing a title bar on the island's window. Trimming
/// a window that could have one paints pieces of an old one beside the island,
/// and showing or focusing the window puts the styles back.
unsafe extern "system" fn no_title(window: HWND, message: u32, w: usize, l: isize, _: usize, _: usize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    match message {
        WM_STYLECHANGING if w as i32 == GWL_STYLE => (*(l as *mut STYLESTRUCT)).styleNew &= !TITLE,
        WM_NCPAINT => return 0,
        WM_NCACTIVATE => return 1,
        // The two undocumented ways a themed caption gets drawn.
        0x00AE | 0x00AF => return 0,
        _ => {}
    }
    windows_sys::Win32::UI::Shell::DefSubclassProc(window, message, w, l)
}

/// WS_CAPTION, WS_SYSMENU, WS_THICKFRAME and the two buttons.
const TITLE: u32 = 0x00C0_0000 | 0x0008_0000 | 0x0004_0000 | 0x0002_0000 | 0x0001_0000;

fn bare(window: HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        windows_sys::Win32::UI::Shell::SetWindowSubclass(window, Some(no_title), 1, 0);
        SetWindowLongPtrW(window, GWL_STYLE, GetWindowLongPtrW(window, GWL_STYLE) & !(TITLE as isize));
        SetWindowPos(window, std::ptr::null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}
/// Lets only the island's part of its window be seen and clicked. Everything
/// else goes to what is behind.
fn cut(window: &Window, size: (f64, f64), zoom: f64, side: &str, glass: &glass::Glass) {
    let pixel = zoom * window.scale_factor();
    let (width, whole) = ((size.0 * pixel) as i32, (FRAME.0 * pixel) as i32);
    let left = match side {
        "left" => 0,
        "right" => whole - width,
        _ => (whole - width) / 2,
    };
    let height = (size.1 * pixel).ceil() as i32;
    if let (Ok(mut seen), Ok(at)) = (glass.lock(), window.outer_position()) {
        seen.island = (at.x + left, at.y, width, height);
        (seen.start, seen.pixel) = (left, pixel);
        seen.screen_top = window.primary_monitor().map_or(at.y, |screen| screen.position().y);
    }
    unsafe {
        // Windows owns the region from here on.
        windows_sys::Win32::Graphics::Gdi::SetWindowRgn(window.hwnd() as HWND, windows_sys::Win32::Graphics::Gdi::CreateRectRgn(left, 0, left + width, height), 1);
    }
}

/// Puts the window at the top of the main screen: left, middle or right.
fn place(window: &Window, size: (f64, f64), top: f64, side: &str) {
    let Some(screen) = window.primary_monitor() else { return };
    let scale = screen.scale_factor();
    let spare = screen.size().width as f64 - size.0 * scale;
    let along = match side {
        "left" => spare.min(12.0 * scale),
        "right" => (spare - 12.0 * scale).max(0.0),
        _ => spare / 2.0,
    };
    let x = screen.position().x + along as i32;
    let y = screen.position().y + (top * scale) as i32;
    window.set_outer_position(PhysicalPosition::new(x, y));
    window.set_inner_size(LogicalSize::new(size.0, size.1));
}

fn shell(target: &str) {
    let target: Vec<u16> = target.encode_utf16().chain([0]).collect();
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), w!("open"), target.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    };
}

struct App {
    proxy: EventLoopProxy<Message>,
    hwnd: HWND,
    lamp: HWND,
    lamp_level: usize,
    media: Media,
    pc: pc::Pc,
    clips: clips::Clips,
    agents: coding::Agents,
    beam: Option<beam::Beam>,
    /// Changes whenever something is copied.
    copies: u32,
    /// Set while waiting for a snip whose words are wanted.
    reading: Option<(u64, Instant)>,
    playing: Option<Sound>,
    /// The sound being played; Windows reads it until it is stopped.
    wave: Vec<u8>,
    shelves: Vec<Vec<PathBuf>>,
    shelf: usize,
    cpu: u64,
    slow: Value,
    connected: bool,
    ticks: u64,
    hidden: bool,
    /// Keep showing over fullscreen apps, with PC load in the island.
    stay: bool,
    /// What search found last; only these can be opened by the page.
    found: Vec<PathBuf>,
    apps: Vec<(String, PathBuf)>,
    /// Whether an app is in front, and whether it fills the screen.
    front: (bool, bool),
    /// The island was put away from the tray menu.
    off: bool,
    dock: dock::Dock,
    /// The colours the dock borrows from the island.
    colours: Value,
    notices: Value,
    /// The file picked for converting.
    picked: Option<PathBuf>,
    glass: glass::Glass,
}

impl App {
    fn silence(&mut self) {
        unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), SND_ASYNC) };
        self.playing = None;
    }

    fn sound(&mut self, name: &str) {
        let Some(sound) = Sound::ALL.into_iter().find(|s| s.name() == name) else { return };
        let again = self.playing == Some(sound);
        // Stop first: the old sound must not be read while it is replaced.
        self.silence();
        if !again {
            self.wave = sound::wave(sound);
            unsafe {
                PlaySoundW(self.wave.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_LOOP | SND_NODEFAULT)
            };
            self.playing = Some(sound);
        }
    }

    fn save_shelves(&self) {
        store::write("shelf.json", &json!({ "shelves": self.shelves }));
        if let Some(beam) = &self.beam {
            beam.offer(self.shelves.concat());
        }
    }

    /// Runs something slow away from the window and sends the answer back.
    fn later(&self, id: u64, job: impl FnOnce() -> Result<Value, String> + Send + 'static) {
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let _ = proxy.send_event(Message::Reply(id, job()));
        });
    }

    /// Acts on what the page asks. A value to answer with at once, or None.
    fn asked(&mut self, window: &Window, view: &WebView, ask: &Value) -> Option<Result<Value, String>> {
        let text = |key: &str| ask[key].as_str().unwrap_or("").to_string();
        let number = |key: &str| ask[key].as_u64().unwrap_or(0);
        let float = |key: &str| ask[key].as_f64().unwrap_or(0.0);
        let id = number("id");
        // A shelved file, named by where it sits.
        let shelved = |shelves: &[Vec<PathBuf>], shelf: usize| shelves[shelf].get(number("index") as usize).cloned();
        match ask["cmd"].as_str()? {
            "size" => {
                let zoom = float("zoom").clamp(0.7, 1.4);
                let _ = view.zoom(zoom);
                let side = text("side");
                place(window, (FRAME.0 * zoom, FRAME.1 * zoom), 0.0, &side);
                let top = float("top").clamp(0.0, 60.0);
                cut(window, (float("w").clamp(100.0, 920.0), top + float("h").clamp(6.0, 620.0)), zoom, &side, &self.glass);
            }
            // Seeing behind needs the island left out of captures; without
            // that it would photograph itself, so it stays plain.
            "glass" => {
                let on = ask["on"].as_bool().unwrap_or(false);
                let excluded = glass::exclude(self.hwnd, on);
                if let Ok(mut seen) = self.glass.lock() {
                    seen.on = on && excluded;
                }
            }
            "focus" => {
                window.set_focus();
                let _ = view.focus();
            }
            "music" => self.media.send(match ask["action"].as_str()? {
                "previous" => Command::Previous,
                "next" => Command::Next,
                "seek" => Command::Seek(number("to")),
                _ => Command::PlayPause,
            }),
            "volume" => pc::set_volume(number("level")),
            "sound" => self.sound(&text("name")),
            "sleep" => {
                self.silence();
                if self.media.track().is_some_and(|t| t.playing) {
                    self.media.send(Command::PlayPause);
                }
            }
            "chime" => unsafe {
                MessageBeep(MB_ICONASTERISK);
            },
            "clip_copy" => self.clips.copy(number("clip"), self.hwnd),
            "clip_pin" => self.clips.pin(number("clip")),
            "clip_remove" => self.clips.remove(number("clip")),
            "clip_clear" => self.clips.clear(),
            "copy" => pocket::write(self.hwnd, &text("text")),
            // Only web addresses are ever opened from text.
            "open" => {
                let url = text("url");
                if url.starts_with("https://") || url.starts_with("http://") {
                    shell(&url);
                }
            }
            "shelf" => self.shelf = (number("shelf") as usize).min(SHELVES - 1),
            "shelf_open" => {
                if let Some(path) = shelved(&self.shelves, self.shelf) {
                    shell(&path.to_string_lossy());
                }
            }
            "shelf_remove" => {
                let i = number("index") as usize;
                if i < self.shelves[self.shelf].len() {
                    self.shelves[self.shelf].remove(i);
                    self.save_shelves();
                }
            }
            "shelf_clear" => {
                self.shelves[self.shelf].clear();
                self.save_shelves();
            }
            "shelf_drag" => {
                let files = match ask["index"].as_u64() {
                    Some(_) => shelved(&self.shelves, self.shelf).into_iter().collect(),
                    None => self.shelves[self.shelf].clone(),
                };
                if !files.is_empty() {
                    let mut png = std::io::Cursor::new(Vec::new());
                    let square = image::RgbaImage::from_pixel(32, 32, image::Rgba([43, 36, 64, 200]));
                    if image::DynamicImage::ImageRgba8(square).write_to(&mut png, image::ImageFormat::Png).is_ok() {
                        let _ = drag::start_drag(
                            window,
                            drag::DragItem::Files(files),
                            drag::Image::Raw(png.into_inner()),
                            |_, _| {},
                            Default::default(),
                        );
                    }
                }
            }
            "beam_start" => {
                return Some(match beam::Beam::start(self.shelves.concat()) {
                    Ok(beam) => {
                        self.beam = Some(beam);
                        Ok(Value::Null)
                    }
                    Err(why) => Err(why),
                })
            }
            "beam_stop" => self.beam = None,
            "lamp" => {
                self.lamp_level = (number("level") as usize).min(night::LEVELS.len() - 1);
                night::light(self.lamp, self.hwnd, self.lamp_level);
            }
            "startup" => night::start_with_windows(ask["on"] == true),
            "stay" => self.stay = ask["on"] == true,
            "save" => {
                let (name, ext) = (text("name"), text("ext"));
                if !["png", "jpg", "webp", "pdf", "ico", "json"].contains(&ext.as_str()) {
                    return Some(Err("That kind of file can't be saved.".into()));
                }
                let file = format!("{}.{ext}", name.replace('.', " "));
                let saved = beam::save_new(&store::home().join("Downloads"), &file, &mut decode(&text("data")).as_slice());
                return Some(match saved {
                    Some(file) => Ok(json!({ "file": file })),
                    None => Err("The file could not be saved.".into()),
                });
            }
            "secret" => {
                store::set_secret(&text("name"), &text("value"));
                return Some(Ok(Value::Null));
            }
            "calendar" => {
                let url = match ask["url"].as_str() {
                    Some(url) => url.to_string(),
                    None => store::secret("calendar").unwrap_or_default(),
                };
                self.later(id, move || web::calendar(&url));
            }
            "ask" => {
                let (question, system, model) = (text("question"), text("system"), text("model"));
                if ask["screen"] == true {
                    // Out of the way while the screen is photographed.
                    window.set_visible(false);
                    let proxy = self.proxy.clone();
                    let keep = json!({ "question": question, "system": system, "model": model });
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(250));
                        let _ = proxy.send_event(Message::Shot(id, screen::shot(), keep));
                    });
                } else {
                    self.later(id, move || web::ask(&question, &system, None, &model));
                }
            }
            "screen_text" => {
                self.reading = Some((id, Instant::now()));
                // Windows' own snipping tool: the user drags over the words.
                shell("ms-screenclip:");
            }
            "revenue" => {
                let (since, day) = (number("since"), pc::today());
                self.later(id, move || web::revenue(since, &day));
            }
            "analytics" => self.later(id, web::analytics),
            "usage" => self.later(id, || {
                let home = store::home();
                Ok(coding::usage(&home.join(".claude").join("projects"), &home.join(".codex").join("sessions")))
            }),
            "agent_connect" => {
                let result = coding::connect(ask["on"] == true);
                self.connected = coding::connected();
                return Some(result);
            }
            "agent_answer" => self.agents.answer(number("ask"), ask["allow"] == true),
            "search" => {
                let words = text("words").to_lowercase();
                // The Start menu is read again each time the box is emptied.
                if words.is_empty() || self.apps.is_empty() {
                    self.apps = system::apps();
                }
                let apps: Vec<_> = self
                    .apps
                    .iter()
                    .filter(|(name, _)| name.to_lowercase().contains(&words))
                    .take(if words.is_empty() { 8 } else { 6 })
                    .cloned()
                    .collect();
                let files = if words.len() > 2 { system::files(&words) } else { Vec::new() };
                self.found.clear();
                let mut listed = |list: Vec<(String, PathBuf)>| {
                    list.into_iter()
                        .map(|(name, path)| {
                            self.found.push(path);
                            json!({ "name": name, "at": self.found.len() - 1 })
                        })
                        .collect::<Vec<_>>()
                };
                return Some(Ok(json!({ "apps": listed(apps), "files": listed(files) })));
            }
            "launch" => {
                if let Some(path) = self.found.get(number("at") as usize) {
                    shell(&path.to_string_lossy());
                }
            }
            "settings" => {
                let page = text("page");
                if page.starts_with("ms-settings:") {
                    shell(&page);
                }
            }
            "screenshot" => shell("ms-screenclip:"),
            "dock_get" => return Some(Ok(json!({ "on": self.dock.on, "hide": self.dock.hide_taskbar }))),
            "dock_set" => {
                if let Some(on) = ask["on"].as_bool() {
                    self.dock.on = on;
                }
                if let Some(hide) = ask["hide"].as_bool() {
                    self.dock.hide_taskbar = hide;
                }
                self.dock.save();
                self.dock.apply();
                return Some(Ok(json!({ "on": self.dock.on, "hide": self.dock.hide_taskbar })));
            }
            "dock_colours" => self.colours = ask["colours"].clone(),
            "convert_choose" => {
                let file = match ask["index"].as_u64() {
                    Some(_) => shelved(&self.shelves, self.shelf),
                    None => rfd::FileDialog::new().set_parent(window).set_title("Choose a file to convert").pick_file(),
                };
                return Some(Ok(match file {
                    Some(file) => {
                        let found = json!({
                            "name": file.file_name().map(|n| n.to_string_lossy().into_owned()),
                            "targets": convert::targets(&file),
                        });
                        self.picked = Some(file);
                        found
                    }
                    None => Value::Null,
                }));
            }
            "convert" => {
                let Some(file) = self.picked.clone() else { return Some(Err("Choose a file first.".into())) };
                let target = text("target");
                self.later(id, move || convert::convert(&file, &target).map(|made| json!({ "file": made })));
            }
            "update_check" => self.later(id, update::check),
            "update_install" => {
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let result = update::install();
                    let done = result.is_ok();
                    let _ = proxy.send_event(if done { Message::Updated(id) } else { Message::Reply(id, result) });
                });
            }
            "drives" => return Some(Ok(system::drives())),
            "drive" => {
                let letter = text("letter");
                if letter.len() == 3 && letter.ends_with(":\\") && letter.starts_with(|c: char| c.is_ascii_uppercase()) {
                    shell(&letter);
                }
            }
            "tasks" => {
                let by_memory = ask["memory"] == true;
                self.later(id, move || Ok(system::tasks(by_memory)));
            }
            "end_task" => return Some(system::end(&text("name"))),
            "mute" => system::mute(ask["mic"] == true, ask["on"] == true),
            "switches" => self.later(id, || Ok(system::switches())),
            "radio" => {
                let (name, on) = (text("name"), ask["on"] == true);
                self.later(id, move || system::radio(&name, on));
            }
            "brightness" => {
                let level = number("level");
                std::thread::spawn(move || system::brightness(level));
            }
            _ => {}
        }
        None
    }

    /// Looks around twice a second and says what the pages should show.
    fn tick(&mut self, window: &Window) -> Value {
        self.ticks += 1;
        let copies = unsafe { GetClipboardSequenceNumber() };
        if copies != self.copies {
            self.copies = copies;
            match self.reading {
                Some((id, since)) if since.elapsed() < Duration::from_secs(60) => {
                    if let Some((w, h, rgba)) = clips::picture() {
                        self.reading = None;
                        self.later(id, move || screen::words(w, h, rgba).map(|t| json!({ "text": t })));
                    }
                }
                _ => self.clips.take(self.hwnd),
            }
        }
        if self.ticks % 4 == 1 {
            self.cpu = self.pc.cpu();
            let (disk, free) = pc::disk();
            self.slow = json!({
                "memory": pc::memory(),
                "disk": disk,
                "free": free,
                "battery": pc::battery(),
                "network": pc::network(),
                "keys": store::saved_secrets(),
                "startup": night::starts_with_windows(),
            });
        }
        if self.ticks % 6 == 2 {
            self.notices = notices::latest().unwrap_or(Value::Null);
        }
        if self.ticks % 10 == 0 {
            self.pc.count(5);
        }
        if self.beam.as_ref().is_some_and(|b| b.stopped()) {
            self.beam = None;
        }
        // Out of the way of fullscreen games, films and presentations.
        let mut state = 0;
        let full = unsafe { SHQueryUserNotificationState(&mut state) >= 0 && (2..=4).contains(&state) };
        let busy = (full && !self.stay) || self.off;
        if busy != self.hidden {
            self.hidden = busy;
            window.set_visible(!busy);
            night::light(self.lamp, self.hwnd, if busy { 0 } else { self.lamp_level });
        }
        if let Some(front) = system::front() {
            self.front = front;
        }
        let music = self.media.track().map(|t| {
            json!({ "title": t.title, "artist": t.artist, "playing": t.playing, "position": t.position, "length": t.length, "art": *t.art })
        });
        let mut state = json!({
            "music": music,
            "volume": pc::volume(),
            "muted": system::muted(false),
            "micMuted": system::muted(true),
            "caps": system::caps_lock(),
            "notices": self.notices,
            "inApp": self.front.0,
            "maximised": self.front.1,
            "charging": pc::charging(),
            "clips": self.clips.view(),
            "cpu": self.cpu,
            "screen": self.pc.screen(),
            "today": pc::today(),
            "sound": self.playing.map(Sound::name),
            "lamp": self.lamp_level,
            "full": full,
            "shelf": self.shelf,
            "files": self.shelves[self.shelf].iter().map(|p| json!({
                "name": p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                "path": p.to_string_lossy(),
                "gone": !p.exists(),
            })).collect::<Vec<_>>(),
            "beam": self.beam.as_ref().map(beam::Beam::view),
            "agents": self.agents.view(),
            "connected": self.connected,
            // For looking at a page without a mouse, e.g. NIVI_SHOW=Time/World.
            "show": std::env::var("NIVI_SHOW").ok(),
        });
        if let (Some(all), Some(slow)) = (state.as_object_mut(), self.slow.as_object()) {
            all.extend(slow.clone());
        }
        state
    }
}

/// Ctrl + Alt + Space opens the island from anywhere.
fn hotkey(proxy: EventLoopProxy<Message>) {
    std::thread::spawn(move || unsafe {
        if RegisterHotKey(std::ptr::null_mut(), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, u32::from(VK_SPACE)) == 0 {
            return;
        }
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            if message.message == WM_HOTKEY && proxy.send_event(Message::Hotkey).is_err() {
                return;
            }
        }
    });
}

/// Set by a second start of Nivi, so the running one opens.
fn knock() -> windows_sys::Win32::Foundation::HANDLE {
    unsafe { CreateEventW(std::ptr::null(), 0, 0, w!("Local\\Nivi.Open")) }
}

fn serve(request: Request<Vec<u8>>, glass: &glass::Glass) -> Response<Cow<'static, [u8]>> {
    if request.uri().path() == "/behind" {
        let picture = glass.lock().map(|seen| seen.picture.to_vec()).unwrap_or_default();
        return Response::builder()
            .header("Content-Type", "image/bmp")
            .header("Cache-Control", "no-store")
            .body(Cow::Owned(picture))
            .expect("the picture");
    }
    let (kind, body) = page(request.uri().path());
    Response::builder()
        .header("Content-Type", format!("{kind}; charset=utf-8"))
        .body(Cow::Borrowed(body.as_bytes()))
        .expect("the page")
}

/// What a click in the dock asks for. A page to open, if any.
fn dock_asked(app: &mut App, window: &Window, ask: &Value) -> Option<String> {
    let handle = ask["h"].as_i64().unwrap_or(0);
    let path = ask["path"].as_str().unwrap_or("");
    match ask["cmd"].as_str()? {
        "dock_activate" => app.dock.activate(handle),
        "dock_close" => app.dock.close(handle),
        "dock_pin" => app.dock.pin(path),
        // Only programs the dock itself listed or has pinned.
        "dock_launch" => {
            let listed = app.dock.view().as_array().is_some_and(|a| a.iter().any(|x| x["path"] == path));
            if listed || app.dock.pinned(path) {
                shell(path);
            }
        }
        "dock_start" => dock::windows_key(false),
        "dock_desktop" => dock::windows_key(true),
        "dock_page" => return ask["page"].as_str().map(String::from),
        "dock_size" => {
            let width = ask["w"].as_f64().unwrap_or(400.0).clamp(100.0, 1800.0);
            let screen = window.primary_monitor()?;
            let scale = screen.scale_factor();
            let bottom = dock::work_area().map_or(screen.size().height as i32, |a| a.3);
            window.set_inner_size(LogicalSize::new(width, 68.0));
            window.set_outer_position(PhysicalPosition::new(
                screen.position().x + ((screen.size().width as f64 - width * scale) / 2.0) as i32,
                bottom - (68.0 * scale) as i32,
            ));
        }
        _ => {}
    }
    None
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let number = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(0);
    match args.get(1).map(String::as_str) {
        Some("--watchdog") => {
            dock::watch(number);
            return Ok(());
        }
        // Started by an update: wait for the old one to be gone.
        Some("--after") => dock::watch(number),
        _ => {}
    }
    unsafe {
        CreateMutexW(std::ptr::null(), 1, w!("Local\\Nivi.App"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            SetEvent(knock());
            return Ok(());
        }
    }
    let events = EventLoopBuilder::<Message>::with_user_event().build();
    let island = |title: &str, size: (f64, f64)| {
        WindowBuilder::new()
            .with_title(title)
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top(true)
            .with_skip_taskbar(true)
            .with_undecorated_shadow(false)
            .with_focused(false)
            .with_inner_size(LogicalSize::new(size.0, size.1))
    };
    let window = island("Nivi", CLOSED).build(&events)?;
    bare(window.hwnd() as HWND);
    place(&window, CLOSED, 6.0, "center");
    // The message banner: a second window that clicks pass through.
    let banner = island("Nivi banner", (600.0, 56.0)).with_visible(false).build(&events)?;
    banner.set_ignore_cursor_events(true)?;

    let mut context = WebContext::new(Some(store::folder().join("web")));
    let (from_page, from_drag) = (events.create_proxy(), events.create_proxy());
    let seen = glass::Glass::default();
    let behind = seen.clone();
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_transparent(true)
        .with_custom_protocol("app".into(), move |_, request| serve(request, &behind))
        .with_url("app://localhost/")
        // The island never leaves its own page.
        .with_navigation_handler(|url| url.starts_with("http://app.localhost") || url.starts_with("app://"))
        .with_ipc_handler(move |request: Request<String>| {
            let _ = from_page.send_event(Message::FromPage(request.into_body()));
        })
        .with_drag_drop_handler(move |event| {
            let _ = match event {
                DragDropEvent::Enter { paths, .. } if !paths.is_empty() => from_drag.send_event(Message::Dragging),
                DragDropEvent::Drop { paths, .. } if !paths.is_empty() => from_drag.send_event(Message::Dropped(paths)),
                _ => Ok(()),
            };
            true
        })
        .build(&window)?;
    let sign = WebViewBuilder::new().with_transparent(true).with_html(BANNER).build(&banner)?;

    let bar = island("Nivi dock", (400.0, 68.0)).with_visible(false).build(&events)?;
    dock::never_focus(bar.hwnd() as HWND);
    let from_dock = events.create_proxy();
    let shelf_view = WebViewBuilder::new()
        .with_transparent(true)
        .with_html(DOCK_PAGE)
        .with_ipc_handler(move |request: Request<String>| {
            let _ = from_dock.send_event(Message::FromDock(request.into_body()));
        })
        .build(&bar)?;
    let ticker = events.create_proxy();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(500));
        if ticker.send_event(Message::Tick).is_err() {
            break;
        }
    });
    hotkey(events.create_proxy());
    let (door, again) = (knock() as usize, events.create_proxy());
    std::thread::spawn(move || loop {
        let waited = unsafe { WaitForSingleObject(door as _, INFINITE) };
        if waited != WAIT_OBJECT_0 || again.send_event(Message::Tray("open".into())).is_err() {
            break;
        }
    });
    let picks = events.create_proxy();
    let tray = tray::start(night::starts_with_windows(), move |id| {
        let _ = picks.send_event(Message::Tray(id));
    });

    let saved = store::read("shelf.json");
    let mut shelves: Vec<Vec<PathBuf>> = saved["shelves"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| s.as_array().into_iter().flatten().filter_map(Value::as_str).map(PathBuf::from).collect())
        .collect();
    shelves.resize(SHELVES, Vec::new());

    let mut app = App {
        proxy: events.create_proxy(),
        hwnd: window.hwnd() as HWND,
        lamp: night::lamp(),
        lamp_level: 0,
        media: Media::start(),
        pc: pc::Pc::load(),
        clips: clips::Clips::load(),
        agents: coding::Agents::listen(),
        beam: None,
        copies: 0,
        reading: None,
        playing: None,
        wave: Vec::new(),
        shelves,
        shelf: 0,
        cpu: 0,
        slow: json!({}),
        connected: coding::connected(),
        ticks: 0,
        hidden: false,
        stay: false,
        found: Vec::new(),
        apps: Vec::new(),
        front: (false, false),
        off: false,
        dock: dock::Dock::load(),
        colours: json!({}),
        notices: Value::Null,
        picked: None,
        glass: seen,
    };
    let pictures = events.create_proxy();
    glass::start(app.glass.clone(), app.hwnd as isize, move |line| pictures.send_event(Message::Behind(line)).is_ok());

    app.dock.apply();
    let mut dock_shown = false;

    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let tell = |script: String| {
            let _ = view.evaluate_script(&script);
        };
        let reply = |id: u64, result: Result<Value, String>| {
            let body = match result {
                Ok(value) => json!({ "ok": true, "value": value }),
                Err(why) => json!({ "ok": false, "error": why }),
            };
            tell(format!("window.reply&&window.reply({id},{body})"));
        };
        match event {
            Event::UserEvent(Message::FromPage(text)) => {
                let Ok(ask) = serde_json::from_str::<Value>(&text) else { return };
                match ask["cmd"].as_str() {
                    Some("quit") => {
                        app.silence();
                        *flow = ControlFlow::Exit;
                    }
                    Some("banner") => {
                        let show = ask["text"].as_str().is_some_and(|t| !t.trim().is_empty());
                        if show {
                            if let Some(screen) = banner.primary_monitor() {
                                let width = screen.size().width as f64 / screen.scale_factor();
                                place(&banner, (width, 56.0), 52.0, "center");
                            }
                            let _ = sign.evaluate_script(&format!("show({ask})"));
                        }
                        banner.set_visible(show);
                    }
                    _ => {
                        if let Some(result) = app.asked(&window, &view, &ask) {
                            reply(ask["id"].as_u64().unwrap_or(0), result);
                        }
                    }
                }
            }
            Event::UserEvent(Message::Behind(line)) => tell(line),
            Event::UserEvent(Message::Tick) => {
                tell(format!("window.update&&window.update({})", app.tick(&window)));
                // The dock steps aside for games and films.
                let mut state = 0;
                let full = unsafe { SHQueryUserNotificationState(&mut state) >= 0 && (2..=4).contains(&state) };
                // It also ducks under a maximised app until the pointer
                // reaches the bottom edge.
                let under = app.front.1 && std::env::var_os("NIVI_DOCK").is_none() && !window.primary_monitor().is_some_and(|screen| {
                    let edge = dock::work_area().map_or(screen.size().height as i32, |a| a.3);
                    let reach = if dock_shown { (80.0 * screen.scale_factor()) as i32 } else { 4 };
                    dock::pointer_y() >= edge - reach
                });
                let show = app.dock.on && !full && !under;
                if show != dock_shown {
                    dock_shown = show;
                    bar.set_visible(show);
                }
                if app.dock.on {
                    app.dock.apply();
                }
                if show {
                    let what = json!({ "apps": app.dock.view(), "battery": pc::battery(), "colours": app.colours });
                    let _ = shelf_view.evaluate_script(&format!("window.dock&&window.dock({what})"));
                }
            }
            Event::UserEvent(Message::FromDock(text)) => {
                let Ok(ask) = serde_json::from_str::<Value>(&text) else { return };
                if let Some(page) = dock_asked(&mut app, &bar, &ask) {
                    app.off = false;
                    window.set_visible(true);
                    window.set_focus();
                    let _ = view.focus();
                    tell(format!("window.show&&window.show({})", json!(page)));
                }
            }
            Event::UserEvent(Message::Updated(id)) => {
                reply(id, Ok(Value::Null));
                app.silence();
                *flow = ControlFlow::Exit;
            }
            Event::UserEvent(Message::Hotkey) => {
                window.set_visible(true);
                window.set_focus();
                let _ = view.focus();
                tell("window.hotkey&&window.hotkey()".into());
            }
            Event::UserEvent(Message::Tray(id)) => match id.as_str() {
                "quit" => {
                    app.silence();
                    *flow = ControlFlow::Exit;
                }
                "startup" => {
                    night::start_with_windows(!night::starts_with_windows());
                    if let Some(tray) = &tray {
                        tray.startup.set_checked(night::starts_with_windows());
                    }
                }
                "hide" => app.off = tray.as_ref().is_some_and(|t| t.hide.is_checked()),
                page => {
                    app.off = false;
                    app.hidden = false;
                    if let Some(tray) = &tray {
                        tray.hide.set_checked(false);
                    }
                    window.set_visible(true);
                    window.set_focus();
                    let _ = view.focus();
                    let page = if page == "open" { "Home/Today" } else { page };
                    tell(format!("window.show&&window.show({})", json!(page)));
                }
            },
            Event::UserEvent(Message::Dragging) => tell("window.dragging&&window.dragging()".into()),
            Event::UserEvent(Message::Dropped(paths)) => {
                let shelf = &mut app.shelves[app.shelf];
                for path in paths {
                    if !shelf.contains(&path) && shelf.len() < 60 {
                        shelf.push(path);
                    }
                }
                app.save_shelves();
                tell("window.dropped&&window.dropped()".into());
            }
            Event::UserEvent(Message::Reply(id, result)) => reply(id, result),
            Event::UserEvent(Message::Shot(id, picture, keep)) => {
                window.set_visible(true);
                match picture {
                    Some(picture) => app.later(id, move || {
                        let text = |key: &str| keep[key].as_str().unwrap_or("").to_string();
                        web::ask(&text("question"), &text("system"), Some(picture), &text("model"))
                    }),
                    None => reply(id, Err("The screen could not be photographed.".into())),
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            Event::LoopDestroyed => dock::restore_taskbar(),
            _ => {}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_goes_there_and_back() {
        for n in 0..10usize {
            let bytes: Vec<u8> = (0..n as u8).map(|i| i.wrapping_mul(71)).collect();
            assert_eq!(decode(&encode(&bytes)), bytes);
        }
        assert_eq!(encode(b"Moon"), "TW9vbg==");
    }

    #[test]
    fn file_names_stay_plain() {
        assert_eq!(beam::safe_name("..\\..\\a/b/evil?.txt"), "evil.txt");
        assert_eq!(beam::safe_name("CON.txt"), "file");
        assert_eq!(beam::safe_name("..."), "file");
        assert_ne!(store::random(8), store::random(8));
    }
}
