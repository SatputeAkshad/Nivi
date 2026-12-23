//! Looks for a newer Nivi among the releases on GitHub, and puts it in place.
//! A download is used only if it matches the fingerprint GitHub gives for it.

use std::io::Read;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const LATEST: &str = "https://api.github.com/repos/SatputeAkshad/Nivi/releases/latest";
const DOWNLOADS: &str = "https://github.com/SatputeAkshad/Nivi/releases/download/";

fn numbers(version: &str) -> Vec<u32> {
    version.trim_start_matches('v').split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

struct Release {
    version: String,
    url: String,
    digest: String,
}

/// None when nothing has been released yet.
fn release() -> Result<Option<Release>, String> {
    let answer = match ureq::get(LATEST).set("User-Agent", "Nivi").timeout(std::time::Duration::from_secs(20)).call() {
        Ok(answer) => answer,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(_) => return Err("GitHub could not be reached.".into()),
    };
    let body: Value = answer.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or("GitHub's answer made no sense.")?;
    let version = body["tag_name"].as_str().unwrap_or("").to_string();
    let file = body["assets"].as_array().into_iter().flatten().find(|a| a["name"] == "Nivi.exe");
    Ok(file.map(|f| Release {
        version,
        url: f["browser_download_url"].as_str().unwrap_or("").to_string(),
        digest: f["digest"].as_str().unwrap_or("").to_string(),
    }))
}

pub fn check() -> Result<Value, String> {
    let now = env!("CARGO_PKG_VERSION");
    Ok(match release()? {
        Some(r) => json!({ "now": now, "latest": r.version, "newer": numbers(&r.version) > numbers(now) }),
        None => json!({ "now": now, "latest": null, "newer": false }),
    })
}

/// Downloads the newer program, swaps it in and starts it. The caller quits.
pub fn install() -> Result<Value, String> {
    let r = release()?.ok_or("There is no release to install.")?;
    if numbers(&r.version) <= numbers(env!("CARGO_PKG_VERSION")) {
        return Err("This is already the newest.".into());
    }
    let wanted = r.digest.strip_prefix("sha256:").ok_or("The release has no fingerprint to check.")?;
    if !r.url.starts_with(DOWNLOADS) {
        return Err("The release points somewhere unexpected.".into());
    }
    let mut bytes = Vec::new();
    ureq::get(&r.url)
        .set("User-Agent", "Nivi")
        .call()
        .map_err(|_| "The download failed.")?
        .into_reader()
        .take(80 << 20)
        .read_to_end(&mut bytes)
        .map_err(|_| "The download broke off.")?;
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if !got.eq_ignore_ascii_case(wanted) {
        return Err("The download did not match its fingerprint, so it was thrown away.".into());
    }
    let exe = std::env::current_exe().map_err(|_| "Nivi could not find itself.")?;
    let old = exe.with_extension("old");
    let _ = std::fs::remove_file(&old);
    // A running program can be renamed, not overwritten.
    std::fs::rename(&exe, &old).map_err(|_| "Nivi's own folder can't be written to.")?;
    if std::fs::write(&exe, &bytes).is_err() {
        let _ = std::fs::rename(&old, &exe);
        return Err("The new version could not be saved.".into());
    }
    std::process::Command::new(&exe)
        .args(["--after", &std::process::id().to_string()])
        .spawn()
        .map_err(|_| "The new version is in place but would not start.")?;
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(numbers("v0.10.0") > numbers("0.9.3"));
        assert!(numbers("0.6.0") <= numbers("v0.6.0"));
    }
}

#[cfg(test)]
mod online {
    #[test]
    #[ignore]
    fn asks_github() {
        println!("update check: {:?}", super::check());
    }
}