//! Clipboard history: text and pictures. Only pinned text is kept after
//! quitting, and what password managers mark as private is never taken.

use std::borrow::Cow;

use arboard::{Clipboard, ImageData};
use serde_json::{json, Value};

use crate::{pocket, store};

const ROOM: usize = 40;
/// Pictures are big; only the latest few are kept.
const PICTURES: usize = 6;

enum Content {
    Text(String),
    Picture { width: usize, height: usize, rgba: Vec<u8>, thumb: String },
}

struct Clip {
    id: u64,
    pinned: bool,
    content: Content,
}

#[derive(Default)]
pub struct Clips {
    list: Vec<Clip>,
    next: u64,
}

fn thumbnail(width: usize, height: usize, rgba: &[u8]) -> Option<String> {
    let whole = image::RgbaImage::from_raw(width as u32, height as u32, rgba.to_vec())?;
    let small = image::DynamicImage::ImageRgba8(whole).thumbnail(160, 90);
    let mut png = std::io::Cursor::new(Vec::new());
    small.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", crate::encode(png.get_ref())))
}

/// The picture on the clipboard, if there is one that may be taken.
pub fn picture() -> Option<(usize, usize, Vec<u8>)> {
    if pocket::private() {
        return None;
    }
    let image = Clipboard::new().ok()?.get_image().ok()?;
    Some((image.width, image.height, image.bytes.into_owned()))
}

impl Clips {
    /// Starts with what was pinned last time.
    pub fn load() -> Self {
        let mut clips = Clips::default();
        for text in store::read("pinned.json")["text"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            clips.next += 1;
            clips.list.push(Clip { id: clips.next, pinned: true, content: Content::Text(text.into()) });
        }
        clips
    }

    fn save(&self) {
        let pinned: Vec<&String> = self
            .list
            .iter()
            .filter(|c| c.pinned)
            .filter_map(|c| match &c.content {
                Content::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        store::write("pinned.json", &json!({ "text": pinned }));
    }

    fn add(&mut self, content: Content) {
        self.next += 1;
        self.list.insert(0, Clip { id: self.next, pinned: false, content });
        let (mut loose, mut pictures) = (0, 0);
        self.list.retain(|c| {
            if c.pinned {
                return true;
            }
            loose += 1;
            if matches!(c.content, Content::Picture { .. }) {
                pictures += 1;
                return pictures <= PICTURES && loose <= ROOM;
            }
            loose <= ROOM
        });
    }

    /// Takes whatever was just copied.
    pub fn take(&mut self, hwnd: windows_sys::Win32::Foundation::HWND) {
        if let Some(text) = pocket::read(hwnd) {
            // Copying from the list keeps its order.
            if !self.list.iter().any(|c| matches!(&c.content, Content::Text(t) if *t == text)) {
                self.add(Content::Text(text));
            }
        } else if let Some((width, height, rgba)) = picture() {
            if !self.list.iter().any(|c| matches!(&c.content, Content::Picture { rgba: r, .. } if *r == rgba)) {
                if let Some(thumb) = thumbnail(width, height, &rgba) {
                    self.add(Content::Picture { width, height, rgba, thumb });
                }
            }
        }
    }

    pub fn copy(&self, id: u64, hwnd: windows_sys::Win32::Foundation::HWND) {
        match self.list.iter().find(|c| c.id == id).map(|c| &c.content) {
            Some(Content::Text(text)) => pocket::write(hwnd, text),
            Some(Content::Picture { width, height, rgba, .. }) => {
                if let Ok(mut board) = Clipboard::new() {
                    let _ = board.set_image(ImageData { width: *width, height: *height, bytes: Cow::Borrowed(rgba) });
                }
            }
            None => {}
        }
    }

    pub fn pin(&mut self, id: u64) {
        if let Some(clip) = self.list.iter_mut().find(|c| c.id == id) {
            clip.pinned = !clip.pinned;
            self.save();
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.list.retain(|c| c.id != id);
        self.save();
    }

    pub fn clear(&mut self) {
        self.list.retain(|c| c.pinned);
    }

    /// Pinned first, then newest first.
    pub fn view(&self) -> Value {
        let mut all: Vec<&Clip> = self.list.iter().collect();
        all.sort_by_key(|c| !c.pinned);
        all.iter()
            .map(|c| match &c.content {
                Content::Text(t) => json!({ "id": c.id, "pinned": c.pinned, "text": t.chars().take(400).collect::<String>() }),
                Content::Picture { width, height, thumb, .. } => {
                    json!({ "id": c.id, "pinned": c.pinned, "image": thumb, "text": format!("Picture {width} × {height}") })
                }
            })
            .collect()
    }
}
