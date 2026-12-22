//! Apps and files to open, drives, running programs and the quick switches.

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};
use windows::Devices::Radios::{Radio, RadioState};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCapture, eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsZoomed};

use crate::store;

/// Programs that are never ended from here: Windows falls over without them.
const KEPT: [&str; 15] = [
    "system", "registry", "smss", "csrss", "wininit", "services", "lsass", "winlogon", "svchost", "dwm", "explorer",
    "fontdrvhost", "moonpaper", "nivi", "msedgewebview2",
];

/// What is in the Start menu: names and shortcuts.
pub fn apps() -> Vec<(String, PathBuf)> {
    let menu = r"Microsoft\Windows\Start Menu\Programs";
    let mut out = Vec::new();
    for root in ["ProgramData", "APPDATA"] {
        if let Some(root) = std::env::var_os(root) {
            walk(&PathBuf::from(root).join(menu), 3, &mut 3000, &mut |path| {
                let shortcut = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
                let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if shortcut && !name.to_lowercase().contains("uninstall") {
                    out.push((name, path.to_path_buf()));
                }
            });
        }
    }
    out.sort_by_key(|(name, _)| name.to_lowercase());
    out.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
    out
}

/// Files in the usual folders whose names hold the words.
pub fn files(words: &str) -> Vec<(String, PathBuf)> {
    let words: Vec<String> = words.to_lowercase().split_whitespace().map(String::from).collect();
    let mut out = Vec::new();
    if words.is_empty() {
        return out;
    }
    let home = store::home();
    for folder in ["Desktop", "Documents", "Downloads", "Pictures", "OneDrive\\Desktop", "OneDrive\\Documents"] {
        walk(&home.join(folder), 4, &mut 6000, &mut |path| {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let low = name.to_lowercase();
            if out.len() < 12 && words.iter().all(|w| low.contains(w)) {
                out.push((name, path.to_path_buf()));
            }
        });
    }
    out
}

fn walk(folder: &Path, depth: u8, budget: &mut u32, found: &mut dyn FnMut(&Path)) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name == "node_modules" || name == "target" {
            continue;
        }
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() && depth > 0 => walk(&path, depth - 1, budget, found),
            Ok(kind) if kind.is_file() => found(&path),
            _ => {}
        }
    }
}

pub fn drives() -> Value {
    let letters = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26u8 {
        if letters & (1 << i) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i) as char);
        let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
        // Only drives in the PC or plugged into it; a network drive can hang.
        if !matches!(unsafe { GetDriveTypeW(wide.as_ptr()) }, 2 | 3) {
            continue;
        }
        let (mut free, mut total) = (0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) } != 0 && total > 0 {
            out.push(json!({ "letter": root, "free": free >> 30, "total": total >> 30 }));
        }
    }
    Value::Array(out)
}

/// Every running process: its id and program name, without ".exe".
fn running() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut one: PROCESSENTRY32W = std::mem::zeroed();
        one.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(all, &mut one);
        while more != 0 {
            let end = one.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            let name = String::from_utf16_lossy(&one.szExeFile[..end]);
            let name = name.strip_suffix(".exe").unwrap_or(&name).to_string();
            out.push((one.th32ProcessID, name));
            more = Process32NextW(all, &mut one);
        }
        CloseHandle(all);
    }
    out
}

/// Processor time used (in 100 ns steps) and memory held, by name.
fn measure() -> HashMap<String, (u64, u64)> {
    let mut out: HashMap<String, (u64, u64)> = HashMap::new();
    for (id, name) in running() {
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
            if process.is_null() {
                continue;
            }
            let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut made, mut ended, mut kernel, mut user) = (zero, zero, zero, zero);
            let number = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
            let mut memory: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let entry = out.entry(name).or_default();
            if GetProcessTimes(process, &mut made, &mut ended, &mut kernel, &mut user) != 0 {
                entry.0 += number(kernel) + number(user);
            }
            if K32GetProcessMemoryInfo(process, &mut memory, size) != 0 {
                entry.1 += memory.WorkingSetSize as u64;
            }
            CloseHandle(process);
        }
    }
    out
}

/// The busiest programs over half a second.
pub fn tasks(by_memory: bool) -> Value {
    let before = measure();
    let start = std::time::Instant::now();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let after = measure();
    let span = start.elapsed().as_nanos() as f64 / 100.0;
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    let mut list: Vec<(String, f64, u64)> = after
        .into_iter()
        .map(|(name, (time, memory))| {
            let used = time.saturating_sub(before.get(&name).map_or(time, |b| b.0)) as f64;
            (name, 100.0 * used / span / cores, memory >> 20)
        })
        .collect();
    list.sort_by(|a, b| if by_memory { b.2.cmp(&a.2) } else { b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)) });
    Value::Array(
        list.into_iter()
            .take(30)
            .map(|(name, cpu, memory)| {
                let kept = KEPT.contains(&name.to_lowercase().as_str());
                json!({ "name": name, "cpu": (cpu * 10.0).round() / 10.0, "memory": memory, "kept": kept })
            })
            .collect(),
    )
}

pub fn end(name: &str) -> Result<Value, String> {
    if KEPT.contains(&name.to_lowercase().as_str()) {
        return Err("Windows needs that one.".into());
    }
    let mut ended = 0;
    for (id, running) in running() {
        if running == name {
            unsafe {
                let process = OpenProcess(PROCESS_TERMINATE, 0, id);
                if !process.is_null() {
                    ended += u32::from(TerminateProcess(process, 1) != 0);
                    CloseHandle(process);
                }
            }
        }
    }
    if ended == 0 { Err("Windows would not let it be ended.".into()) } else { Ok(json!(ended)) }
}

fn endpoint(mic: bool) -> Option<IAudioEndpointVolume> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let flow = if mic { eCapture } else { eRender };
        all.GetDefaultAudioEndpoint(flow, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

/// None when there is no such device.
pub fn muted(mic: bool) -> Option<bool> {
    unsafe { endpoint(mic)?.GetMute().ok().map(|m| m.as_bool()) }
}

pub fn mute(mic: bool, on: bool) {
    if let Some(device) = endpoint(mic) {
        unsafe {
            let _ = device.SetMute(on, std::ptr::null());
        }
    }
}

pub fn caps_lock() -> bool {
    unsafe { GetKeyState(i32::from(VK_CAPITAL)) & 1 != 0 }
}

/// What is in front: (an app, filling the screen). None when it is our own
/// window or the taskbar, so nothing should change.
pub fn front() -> Option<(bool, bool)> {
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return Some((false, false));
        }
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        if id == std::process::id() {
            return None;
        }
        let mut class = [0u16; 64];
        let length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        match String::from_utf16_lossy(&class[..length]).as_str() {
            "Progman" | "WorkerW" => Some((false, false)),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => None,
            _ if IsIconic(window) != 0 => Some((false, false)),
            _ => Some((true, IsZoomed(window) != 0)),
        }
    }
}

/// Runs a fixed PowerShell line without a window and gives back what it says.
fn powershell(script: &str) -> Option<String> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(NO_WINDOW)
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The radios and the screen's brightness, for the Quick page.
pub fn switches() -> Value {
    let mut radios = Vec::new();
    if let Ok(all) = Radio::GetRadiosAsync().and_then(|op| op.get()) {
        for radio in all {
            if let (Ok(name), Ok(state)) = (radio.Name(), radio.State()) {
                radios.push(json!({ "name": name.to_string(), "on": state == RadioState::On }));
            }
        }
    }
    let brightness = powershell("(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness).CurrentBrightness")
        .and_then(|t| t.lines().next()?.parse::<u32>().ok());
    json!({ "radios": radios, "brightness": brightness })
}

pub fn radio(name: &str, on: bool) -> Result<Value, String> {
    let refused = || "Windows would not switch it.".to_string();
    let all = Radio::GetRadiosAsync().and_then(|op| op.get()).map_err(|_| refused())?;
    for radio in all {
        if radio.Name().is_ok_and(|n| n.to_string() == name) {
            let state = if on { RadioState::On } else { RadioState::Off };
            radio.SetStateAsync(state).and_then(|op| op.get()).map_err(|_| refused())?;
            return Ok(Value::Null);
        }
    }
    Err(refused())
}

pub fn brightness(level: u64) {
    let level = level.min(100);
    powershell(&format!(
        "Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightnessMethods | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{Timeout=1;Brightness={level}}}"
    ));
}
