//! Looking at the screen: a picture of it, and reading the words in a picture.

use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

/// The main screen as a JPEG, no wider than 1568 pixels.
pub fn shot() -> Option<Vec<u8>> {
    let (width, height, mut pixels) = unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let screen = GetDC(std::ptr::null_mut());
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(memory, bitmap);
        BitBlt(memory, 0, 0, w, h, screen, 0, 0, SRCCOPY);
        SelectObject(memory, old);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        // Negative: the first row is the top one.
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let got = GetDIBits(memory, bitmap, 0, h as u32, pixels.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        if got == 0 {
            return None;
        }
        (w as u32, h as u32, pixels)
    };
    for p in pixels.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
    let whole = image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(width, height, pixels)?);
    let fitted = if width > 1568 { whole.thumbnail(1568, 1568) } else { whole };
    let mut jpeg = std::io::Cursor::new(Vec::new());
    fitted.to_rgb8().write_to(&mut jpeg, image::ImageFormat::Jpeg).ok()?;
    Some(jpeg.into_inner())
}

/// The words in a picture, read by Windows on this PC.
pub fn words(width: usize, height: usize, rgba: Vec<u8>) -> Result<String, String> {
    let read = || -> windows::core::Result<String> {
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
        let limit = OcrEngine::MaxImageDimension()? as u32;
        let mut picture = image::DynamicImage::ImageRgba8(
            image::RgbaImage::from_raw(width as u32, height as u32, rgba).unwrap_or_default(),
        );
        if picture.width() > limit || picture.height() > limit {
            picture = picture.thumbnail(limit, limit);
        }
        let picture = picture.to_rgba8();
        let writer = DataWriter::new()?;
        writer.WriteBytes(picture.as_raw())?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Rgba8,
            picture.width() as i32,
            picture.height() as i32,
        )?;
        let found = engine.RecognizeAsync(&bitmap)?.get()?;
        let mut lines = Vec::new();
        for line in found.Lines()? {
            lines.push(line.Text()?.to_string());
        }
        Ok(lines.join("\n"))
    };
    match read() {
        Ok(text) if !text.trim().is_empty() => Ok(text),
        Ok(_) => Err("No words found in that picture.".into()),
        Err(_) => Err("Windows could not read it. A language with text recognition may be missing.".into()),
    }
}
