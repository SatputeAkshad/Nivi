//! What Windows says is playing (Spotify, a browser tab, any media app),
//! read and controlled on a background thread so the island never stalls.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;

#[derive(Clone, Default)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Seconds in, and the whole length. Zero when the player does not say.
    pub position: f64,
    pub length: f64,
    /// The cover as a data URL.
    pub art: Arc<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Command {
    Previous,
    PlayPause,
    Next,
    Seek(u64),
}

pub struct Media {
    track: Arc<Mutex<Option<Track>>>,
    commands: Sender<Command>,
}

impl Media {
    pub fn start() -> Self {
        let track = Arc::new(Mutex::new(None));
        let (commands, inbox) = mpsc::channel();
        let shared = track.clone();
        std::thread::spawn(move || {
            let Ok(manager) = Manager::RequestAsync().and_then(|op| op.get()) else {
                return;
            };
            // The cover is only read again when the song changes, or if it was
            // not ready the first few times.
            let mut cover = (String::new(), Arc::new(String::new()), 0);
            loop {
                // Wake at once for a button press, otherwise look twice a second.
                match inbox.recv_timeout(Duration::from_millis(500)) {
                    Ok(command) => {
                        let _ = send(&manager, command);
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                let current = read(&manager, &mut cover).ok().filter(|t| !t.title.is_empty());
                if let Ok(mut slot) = shared.lock() {
                    *slot = current;
                }
            }
        });
        Media { track, commands }
    }

    pub fn track(&self) -> Option<Track> {
        self.track.lock().ok().and_then(|t| t.clone())
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}

fn read(manager: &Manager, cover: &mut (String, Arc<String>, u8)) -> windows::core::Result<Track> {
    let session = manager.GetCurrentSession()?;
    let info = session.TryGetMediaPropertiesAsync()?.get()?;
    let title = info.Title()?.to_string();
    let artist = info.Artist()?.to_string();
    let playing = session.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;

    let key = format!("{title}\n{artist}");
    if cover.0 != key {
        *cover = (key, Arc::new(String::new()), 0);
    }
    if cover.1.is_empty() && cover.2 < 6 {
        cover.2 += 1;
        let art = (|| -> windows::core::Result<String> {
            let stream = info.Thumbnail()?.OpenReadAsync()?.get()?;
            let size = stream.Size()? as u32;
            if size == 0 || size > 4_000_000 {
                return Ok(String::new());
            }
            let reader = DataReader::CreateDataReader(&stream)?;
            reader.LoadAsync(size)?.get()?;
            let mut bytes = vec![0u8; size as usize];
            reader.ReadBytes(&mut bytes)?;
            let kind = if bytes.starts_with(&[0x89, b'P']) { "png" } else { "jpeg" };
            Ok(format!("data:image/{kind};base64,{}", crate::encode(&bytes)))
        })();
        cover.1 = Arc::new(art.unwrap_or_default());
    }

    let (mut position, mut length) = (0.0, 0.0);
    if let Ok(line) = session.GetTimelineProperties() {
        length = line.EndTime().map(|t| t.Duration as f64 / 1e7).unwrap_or(0.0);
        position = line.Position().map(|t| t.Duration as f64 / 1e7).unwrap_or(0.0);
        // Players report now and then; count on from the last report.
        if let (true, Ok(updated)) = (playing, line.LastUpdatedTime()) {
            // Windows counts from 1601 in ten-millionths of a second.
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() + 11_644_473_600.0;
            let since = now - updated.UniversalTime as f64 / 1e7;
            if (0.0..3600.0).contains(&since) {
                position += since;
            }
        }
        if length > 0.0 {
            position = position.min(length);
        }
    }
    Ok(Track { title, artist, playing, position, length, art: cover.1.clone() })
}

fn send(manager: &Manager, command: Command) -> windows::core::Result<()> {
    let session = manager.GetCurrentSession()?;
    match command {
        Command::Previous => session.TrySkipPreviousAsync()?.get()?,
        Command::PlayPause => session.TryTogglePlayPauseAsync()?.get()?,
        Command::Next => session.TrySkipNextAsync()?.get()?,
        Command::Seek(seconds) => session.TryChangePlaybackPositionAsync(seconds as i64 * 10_000_000)?.get()?,
    };
    Ok(())
}
