//! What this PC is doing: processor, memory, disk, battery, network, volume
//! and time in each app.

use serde_json::{json, Value};
use windows::Networking::Connectivity::NetworkInformation;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows_sys::w;
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, SYSTEMTIME};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::SystemInformation::{
    GetLocalTime, GetTickCount, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::store;

/// Days of screen time kept.
const DAYS: usize = 7;

pub struct Pc {
    idle: u64,
    total: u64,
    /// Seconds in front, by day and then by program.
    screen: Value,
    unsaved: u32,
}

fn number(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

pub fn today() -> String {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

impl Pc {
    pub fn load() -> Self {
        Pc { idle: 0, total: 0, screen: store::read("screen.json"), unsaved: 0 }
    }

    /// Processor use since the last call, in percent.
    pub fn cpu(&mut self) -> u64 {
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut idle, mut kernel, mut user) = (zero, zero, zero);
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            return 0;
        }
        // Kernel time includes idle time.
        let (idle, total) = (number(idle), number(kernel) + number(user));
        let (d_idle, d_total) = (idle - self.idle, total - self.total);
        self.idle = idle;
        self.total = total;
        if d_total == 0 { 0 } else { 100 * d_total.saturating_sub(d_idle) / d_total }
    }

    /// Counts `seconds` for the program in front, unless nobody is there.
    pub fn count(&mut self, seconds: u64) {
        let Some(name) = front() else { return };
        let day = today();
        let before = self.screen[&day][&name].as_u64().unwrap_or(0);
        self.screen[&day][&name] = json!(before + seconds);
        if let Some(map) = self.screen.as_object_mut() {
            while map.len() > DAYS {
                let Some(oldest) = map.keys().min().cloned() else { break };
                map.remove(&oldest);
            }
        }
        self.unsaved += 1;
        if self.unsaved >= 6 {
            self.unsaved = 0;
            store::write("screen.json", &self.screen);
        }
    }

    pub fn screen(&self) -> Value {
        self.screen.clone()
    }
}

fn front() -> Option<String> {
    unsafe {
        let mut last = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut last) == 0 || GetTickCount().wrapping_sub(last.dwTime) > 120_000 {
            return None;
        }
        let mut id = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return None;
        }
        let mut path = [0u16; 520];
        let mut length = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) != 0;
        CloseHandle(process);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&path[..length as usize]);
        std::path::Path::new(&path).file_stem().map(|n| n.to_string_lossy().into_owned())
    }
}

pub fn memory() -> u32 {
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 { 0 } else { m.dwMemoryLoad }
}

/// How full the Windows drive is, in percent, and the gigabytes free.
pub fn disk() -> (u64, u64) {
    let (mut free, mut total) = (0u64, 0u64);
    let ok = unsafe { GetDiskFreeSpaceExW(w!("C:\\"), &mut free, &mut total, std::ptr::null_mut()) };
    if ok == 0 || total == 0 { (0, 0) } else { (100 - 100 * free / total, free >> 30) }
}

/// None on a PC without a battery.
pub fn battery() -> Option<u8> {
    let mut p: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    (unsafe { GetSystemPowerStatus(&mut p) } != 0 && p.BatteryLifePercent <= 100).then_some(p.BatteryLifePercent)
}

/// Whether the charger is in.
pub fn charging() -> bool {
    let mut p: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    unsafe { GetSystemPowerStatus(&mut p) != 0 && p.ACLineStatus == 1 }
}

/// The network in use.
pub fn network() -> Option<String> {
    let profile = NetworkInformation::GetInternetConnectionProfile().ok()?;
    profile.ProfileName().ok().map(|n| n.to_string())
}

fn speaker() -> Option<IAudioEndpointVolume> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        all.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

pub fn volume() -> Option<u32> {
    unsafe { speaker()?.GetMasterVolumeLevelScalar().ok().map(|v| (v * 100.0).round() as u32) }
}

pub fn set_volume(percent: u64) {
    if let Some(speaker) = speaker() {
        unsafe {
            let _ = speaker.SetMasterVolumeLevelScalar(percent.min(100) as f32 / 100.0, std::ptr::null());
        }
    }
}
