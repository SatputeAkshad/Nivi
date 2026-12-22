//! What Nivi remembers on this PC, in `%USERPROFILE%\Nivi`. Keys for
//! outside services are locked to this Windows account and never go back to
//! the page.

use std::path::PathBuf;

use serde_json::{json, Value};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::*;

pub fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

pub fn folder() -> PathBuf {
    let folder = home().join("Nivi");
    let _ = std::fs::create_dir_all(&folder);
    folder
}

pub fn read(name: &str) -> Value {
    std::fs::read_to_string(folder().join(name))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}))
}

pub fn write(name: &str, value: &Value) {
    let whole = folder().join(name);
    let part = folder().join(format!("{name}.part"));
    if std::fs::write(&part, value.to_string()).is_ok() {
        let _ = std::fs::rename(part, whole);
    }
}

/// Windows encrypts or decrypts for this account only.
fn protect(bytes: &[u8], lock: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    let none = std::ptr::null();
    unsafe {
        let ok = if lock {
            CryptProtectData(&input, none as _, none as _, none as _, none as _, 0, &mut out)
        } else {
            CryptUnprotectData(&input, std::ptr::null_mut(), none as _, none as _, none as _, 0, &mut out)
        };
        if ok == 0 {
            return None;
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Some(result)
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect()
}

pub const SECRETS: [&str; 6] = ["ai", "stripe", "gumroad", "plausible", "plausible_site", "calendar"];

/// Saves a key, or forgets it when empty.
pub fn set_secret(name: &str, value: &str) {
    if !SECRETS.contains(&name) {
        return;
    }
    let mut all = read("keys.json");
    if value.trim().is_empty() {
        if let Some(map) = all.as_object_mut() {
            map.remove(name);
        }
    } else if let Some(locked) = protect(value.trim().as_bytes(), true) {
        all[name] = json!(hex(&locked));
    }
    write("keys.json", &all);
}

pub fn secret(name: &str) -> Option<String> {
    let all = read("keys.json");
    String::from_utf8(protect(&unhex(all[name].as_str()?)?, false)?).ok()
}

/// Which keys are saved, without saying what they are.
pub fn saved_secrets() -> Vec<&'static str> {
    let all = read("keys.json");
    SECRETS.into_iter().filter(|n| all[*n].is_string()).collect()
}

/// Random text nobody can guess.
pub fn random(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    let status = unsafe {
        BCryptGenRandom(std::ptr::null_mut(), buffer.as_mut_ptr(), buffer.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG)
    };
    assert_eq!(status, 0, "Windows could not make random numbers");
    hex(&buffer)
}
