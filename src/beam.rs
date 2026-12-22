//! Phone and PC over the home network: a small web page the phone opens by
//! scanning a code. It runs only while switched on, and only someone with the
//! code (and the PIN) gets in.

use std::io::{Read, Write};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::store;

const BIGGEST: u64 = 4 << 30;
/// Switches itself off after this long without a visit.
const IDLE: Duration = Duration::from_secs(600);

#[derive(Default)]
struct Shared {
    offered: Vec<PathBuf>,
    received: Vec<String>,
    wrong: u32,
    stop: bool,
}

pub struct Beam {
    shared: Arc<Mutex<Shared>>,
    pub url: String,
    qr: String,
    pin: String,
}

const PAGE: &str = r#"<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>Nivi Drop</title>
<style>body{font:16px system-ui;background:#f4efe8;color:#231f2b;margin:0;padding:24px;max-width:520px;margin:auto}section{background:#fff;border-radius:22px;padding:18px;margin:14px 0}input{font:inherit;width:100%;box-sizing:border-box}a{display:block;padding:10px 0;color:#231f2b;word-break:break-all}button{font:inherit;background:#2b2440;color:#fff;border:0;border-radius:14px;padding:10px 18px;margin-top:10px}</style>
<h2>Nivi Drop</h2><section id=gate hidden><b>PIN shown on the PC</b><input id=pin inputmode=numeric maxlength=4><button onclick="go()">Open</button></section>
<section><b>Send to the PC</b><br><br><input id=files type=file multiple><button onclick="send()">Send</button><p id=state></p></section>
<section><b>From the PC</b><div id=list></div></section>
<script>
const base=location.pathname.replace(/\/$/,''),$=i=>document.getElementById(i);let pin=sessionStorage.pin||'';
async function go(){pin=$('pin').value||pin;const r=await fetch(base+'/list?pin='+encodeURIComponent(pin));$('gate').hidden=r.ok;if(!r.ok)return;sessionStorage.pin=pin;const l=await r.json();$('list').replaceChildren(...l.map((n,i)=>{const a=document.createElement('a');a.textContent=n;a.href=base+'/get/'+i+'?pin='+pin;a.download=n;return a}));if(!l.length)$('list').textContent='Nothing on the shelf.'}
async function send(){for(const f of $('files').files){$('state').textContent='Sending '+f.name;const r=await fetch(base+'/up?pin='+encodeURIComponent(pin)+'&name='+encodeURIComponent(f.name),{method:'POST',body:f});if(!r.ok){$('state').textContent='Could not send '+f.name;return}}$('state').textContent='Sent.'}
go();
</script>"#;

/// The address other devices on the network can reach. Nothing is sent.
fn address() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.168.255.255:9").or_else(|_| socket.connect("10.255.255.255:9")).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then(|| ip.to_string())
}

fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if let Some(b) = text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A plain file name: no folders, nothing Windows refuses.
pub fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let clean: String = base.chars().filter(|c| !c.is_control() && !r#":*?"<>|"#.contains(*c)).take(120).collect();
    let clean = clean.trim_matches([' ', '.']).to_string();
    let stem = clean.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    if clean.is_empty() || reserved { "file".into() } else { clean }
}

/// Writes into `folder` without ever writing over a file.
pub fn save_new(folder: &Path, name: &str, from: &mut dyn Read) -> Option<String> {
    std::fs::create_dir_all(folder).ok()?;
    let name = safe_name(name);
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.clone(), String::new()),
    };
    for n in 1..200 {
        let file = if n == 1 { name.clone() } else { format!("{stem} ({n}){ext}") };
        match std::fs::OpenOptions::new().write(true).create_new(true).open(folder.join(&file)) {
            Ok(mut out) => {
                return match std::io::copy(from, &mut out).and_then(|_| out.flush()) {
                    Ok(()) => Some(file),
                    Err(_) => {
                        drop(out);
                        let _ = std::fs::remove_file(folder.join(&file));
                        None
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
}

fn reply(request: Request, status: u16, kind: &str, body: Vec<u8>) {
    let header = Header::from_bytes("Content-Type", kind).expect("a header");
    let _ = request.respond(Response::from_data(body).with_status_code(status).with_header(header));
}

fn serve(mut request: Request, path: &str, pin: &str, shared: &Mutex<Shared>, inbox: &Path) {
    let url = request.url().to_string();
    let (route, query) = url.split_once('?').unwrap_or((&url, ""));
    let Some(rest) = route.strip_prefix(path) else {
        return reply(request, 404, "text/plain", b"Not here".to_vec());
    };
    let field = |name: &str| query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')).map(unescape);
    if rest.is_empty() || rest == "/" {
        return reply(request, 200, "text/html; charset=utf-8", PAGE.into());
    }
    if field("pin").as_deref() != Some(pin) {
        let mut s = shared.lock().unwrap();
        s.wrong += u32::from(field("pin").is_some_and(|p| !p.is_empty()));
        // Guessing switches it off.
        s.stop |= s.wrong >= 10;
        drop(s);
        return reply(request, 403, "text/plain", b"PIN".to_vec());
    }
    if rest == "/list" {
        let names: Vec<String> = shared
            .lock()
            .unwrap()
            .offered
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        return reply(request, 200, "application/json", json!(names).to_string().into_bytes());
    }
    if let Some(index) = rest.strip_prefix("/get/").and_then(|i| i.parse::<usize>().ok()) {
        let file = shared.lock().unwrap().offered.get(index).cloned();
        return match file.and_then(|f| std::fs::File::open(f).ok()) {
            Some(f) => {
                let header = Header::from_bytes("Content-Disposition", "attachment").expect("a header");
                let _ = request.respond(Response::from_file(f).with_header(header));
            }
            None => reply(request, 404, "text/plain", b"Gone".to_vec()),
        };
    }
    if rest == "/up" && *request.method() == Method::Post {
        let name = field("name").unwrap_or_default();
        let saved = if request.body_length().is_some_and(|l| l as u64 <= BIGGEST) {
            save_new(inbox, &name, &mut request.as_reader().take(BIGGEST))
        } else {
            None
        };
        return match saved {
            Some(name) => {
                shared.lock().unwrap().received.push(name);
                reply(request, 200, "text/plain", b"Saved".to_vec())
            }
            None => reply(request, 400, "text/plain", b"No".to_vec()),
        };
    }
    reply(request, 404, "text/plain", b"Not here".to_vec())
}

impl Beam {
    pub fn start(offered: Vec<PathBuf>) -> Result<Beam, String> {
        let ip = address().ok_or("This PC is not on a network.")?;
        let server = Server::http("0.0.0.0:0").map_err(|_| "Could not open the connection.")?;
        let port = server.server_addr().to_ip().map(|a| a.port()).ok_or("Could not open the connection.")?;
        let path = format!("/{}", store::random(12));
        let pin = format!("{:04}", u32::from_str_radix(&store::random(3), 16).unwrap_or(0) % 10_000);
        let url = format!("http://{ip}:{port}{path}");
        let qr = qrcode::QrCode::new(url.as_bytes())
            .map_err(|_| "Could not draw the code.")?
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(180, 180)
            .dark_color(qrcode::render::svg::Color("#231f2b"))
            .build();
        let shared = Arc::new(Mutex::new(Shared { offered, ..Shared::default() }));
        let theirs = shared.clone();
        let their_pin = pin.clone();
        let inbox = store::home().join("Downloads").join("Nivi");
        std::thread::spawn(move || {
            let mut last = Instant::now();
            while !theirs.lock().unwrap().stop && last.elapsed() < IDLE {
                if let Ok(Some(request)) = server.recv_timeout(Duration::from_millis(300)) {
                    last = Instant::now();
                    let (shared, path, pin, inbox) = (theirs.clone(), path.clone(), their_pin.clone(), inbox.clone());
                    std::thread::spawn(move || serve(request, &path, &pin, &shared, &inbox));
                }
            }
            theirs.lock().unwrap().stop = true;
        });
        Ok(Beam { shared, url, qr, pin })
    }

    pub fn offer(&self, files: Vec<PathBuf>) {
        self.shared.lock().unwrap().offered = files;
    }

    pub fn stopped(&self) -> bool {
        self.shared.lock().unwrap().stop
    }

    pub fn view(&self) -> Value {
        json!({ "url": self.url, "qr": self.qr, "pin": self.pin, "received": self.shared.lock().unwrap().received })
    }
}

impl Drop for Beam {
    fn drop(&mut self) {
        self.shared.lock().unwrap().stop = true;
    }
}
