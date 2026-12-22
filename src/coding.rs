//! Claude Code and Codex: what they are doing now (through Claude Code's
//! hooks, when the user connects them) and how much they were used (from the
//! logs they keep on this PC).

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{json, Value};
use tiny_http::{Header, Method, Response, Server};

use crate::store;

const PORT: u16 = 47613;
/// How long a question waits in the island before Claude Code is left to ask.
const WAIT: Duration = Duration::from_secs(55);
/// A request longer than this can't be read properly in the island.
const READABLE: usize = 4000;

struct Ask {
    id: u64,
    session: String,
    project: String,
    tool: String,
    detail: String,
    answer: Sender<bool>,
}

#[derive(Default)]
struct Session {
    project: String,
    state: &'static str,
    doing: String,
    said: String,
    seen: Option<Instant>,
}

#[derive(Default)]
struct Inner {
    sessions: BTreeMap<String, Session>,
    asks: Vec<Ask>,
    next: u64,
    /// Counts up when something wants the user's eye.
    alerts: u64,
    alert: &'static str,
}

#[derive(Clone, Default)]
pub struct Agents(Arc<Mutex<Inner>>);

fn token() -> String {
    let saved = store::read("hook.json")["token"].as_str().map(str::to_string);
    saved.unwrap_or_else(|| {
        let token = store::random(24);
        store::write("hook.json", &json!({ "token": token }));
        token
    })
}

fn describe(input: &Value) -> String {
    for key in ["command", "file_path", "url", "pattern", "description"] {
        if let Some(text) = input[key].as_str() {
            return text.to_string();
        }
    }
    input.to_string()
}

impl Agents {
    /// Listens for Claude Code on this PC only.
    pub fn listen() -> Self {
        let agents = Agents::default();
        let Ok(server) = Server::http(("127.0.0.1", PORT)) else { return agents };
        let theirs = agents.clone();
        let token = token();
        std::thread::spawn(move || {
            for mut request in server.incoming_requests() {
                let header = |name: &'static str| {
                    request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.to_string())
                };
                // Web pages send an Origin; Claude Code does not.
                let trusted = header("Origin").is_none() && header("X-Nivi-Token").as_deref() == Some(token.as_str());
                if !trusted || *request.method() != Method::Post {
                    let _ = request.respond(Response::empty(403));
                    continue;
                }
                let mut body = String::new();
                if request.as_reader().take(2_000_000).read_to_string(&mut body).is_err() {
                    continue;
                }
                let agents = theirs.clone();
                std::thread::spawn(move || {
                    let reply = serde_json::from_str::<Value>(&body).ok().and_then(|e| agents.event(&e));
                    let header = Header::from_bytes("Content-Type", "application/json").expect("a header");
                    let text = reply.map(|r| r.to_string()).unwrap_or_default();
                    let _ = request.respond(Response::from_string(text).with_header(header));
                });
            }
        });
        agents
    }

    /// Takes in one hook event. A permission request waits for the user, and
    /// an answer is returned only if the user gave one.
    pub fn event(&self, e: &Value) -> Option<Value> {
        let name = e["hook_event_name"].as_str()?;
        let id = e["session_id"].as_str().unwrap_or("?").to_string();
        let project = e["cwd"].as_str().and_then(|p| p.rsplit(['/', '\\']).find(|s| !s.is_empty())).unwrap_or("").to_string();
        let tool = e["tool_name"].as_str().unwrap_or("").to_string();
        let wait = {
            let mut inner = self.0.lock().unwrap();
            if name == "SessionEnd" {
                inner.sessions.remove(&id);
                inner.asks.retain(|a| a.session != id);
                return None;
            }
            // Anything else after a question means it was answered elsewhere.
            if matches!(name, "PostToolUse" | "Stop" | "UserPromptSubmit") {
                inner.asks.retain(|a| a.session != id);
            }
            let session = inner.sessions.entry(id.clone()).or_default();
            session.project = project.clone();
            session.seen = Some(Instant::now());
            let mut alert = None;
            match name {
                "UserPromptSubmit" => {
                    session.state = "working";
                    session.doing = "Thinking".into();
                }
                "PreToolUse" => {
                    session.state = "working";
                    let what: String = describe(&e["tool_input"]).chars().take(160).collect();
                    session.doing = format!("{tool}: {what}");
                }
                "PostToolUse" => session.state = "working",
                "Stop" => {
                    session.state = "done";
                    session.doing = "Finished".into();
                    session.said = e["last_assistant_message"].as_str().unwrap_or("").chars().take(600).collect();
                    alert = Some("done");
                }
                "Notification" => {
                    session.state = "waiting";
                    session.doing = e["message"].as_str().unwrap_or("Needs you").to_string();
                    alert = Some("question");
                }
                "PermissionRequest" => session.state = "waiting",
                _ => {}
            }
            let mut wait = None;
            if name == "PermissionRequest" {
                let detail = describe(&e["tool_input"]);
                let (answer, answered) = mpsc::channel();
                inner.next += 1;
                let number = inner.next;
                // Too long to read here: it is shown in Claude Code only.
                if detail.chars().count() <= READABLE && tool != "AskUserQuestion" && tool != "ExitPlanMode" {
                    inner.asks.push(Ask { id: number, session: id.clone(), project, tool, detail, answer });
                    wait = Some((number, answered));
                }
                alert = Some("question");
            }
            if let Some(alert) = alert {
                inner.alerts += 1;
                inner.alert = alert;
            }
            wait
        };
        let (number, answered) = wait?;
        let allow = answered.recv_timeout(WAIT);
        self.0.lock().unwrap().asks.retain(|a| a.id != number);
        let decision = match allow.ok()? {
            true => json!({ "behavior": "allow" }),
            false => json!({ "behavior": "deny", "message": "The user denied this in Nivi." }),
        };
        Some(json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }))
    }

    pub fn answer(&self, id: u64, allow: bool) {
        let mut inner = self.0.lock().unwrap();
        if let Some(i) = inner.asks.iter().position(|a| a.id == id) {
            let ask = inner.asks.remove(i);
            let _ = ask.answer.send(allow);
        }
    }

    pub fn view(&self) -> Value {
        let mut inner = self.0.lock().unwrap();
        inner.sessions.retain(|_, s| s.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3600)));
        json!({
            "sessions": inner.sessions.values().map(|s| json!({ "project": s.project, "state": s.state, "doing": s.doing, "said": s.said })).collect::<Vec<_>>(),
            "asks": inner.asks.iter().map(|a| json!({ "id": a.id, "project": a.project, "tool": a.tool, "detail": a.detail })).collect::<Vec<_>>(),
            "alerts": inner.alerts,
            "alert": inner.alert,
        })
    }
}

const EVENTS: [&str; 7] =
    ["UserPromptSubmit", "PreToolUse", "PostToolUse", "PermissionRequest", "Notification", "Stop", "SessionEnd"];

fn settings_file() -> PathBuf {
    store::home().join(".claude").join("settings.json")
}

fn url() -> String {
    format!("http://127.0.0.1:{PORT}/hook")
}

/// `settings` with Nivi's hooks taken out, and put back if `on`.
pub fn with_hooks(mut settings: Value, on: bool, token: &str) -> Result<Value, String> {
    let odd = "Claude Code's settings file has an unexpected shape, so it was left alone.";
    let root = settings.as_object_mut().ok_or(odd)?;
    let hooks = root.entry("hooks").or_insert_with(|| json!({})).as_object_mut().ok_or(odd)?;
    for event in EVENTS {
        let list = hooks.entry(event).or_insert_with(|| json!([])).as_array_mut().ok_or(odd)?;
        for group in list.iter_mut() {
            if let Some(inner) = group["hooks"].as_array_mut() {
                inner.retain(|h| h["url"].as_str() != Some(url().as_str()));
            }
        }
        list.retain(|g| g["hooks"].as_array().map_or(true, |h| !h.is_empty()));
        if on {
            let timeout = if event == "PermissionRequest" { 60 } else { 3 };
            list.push(json!({ "hooks": [{ "type": "http", "url": url(), "headers": { "X-Nivi-Token": token }, "timeout": timeout }] }));
        }
        if list.is_empty() {
            hooks.remove(event);
        }
    }
    if hooks.is_empty() {
        root.remove("hooks");
    }
    Ok(settings)
}

pub fn connected() -> bool {
    std::fs::read_to_string(settings_file()).is_ok_and(|t| t.contains(&url()))
}

/// Adds or removes the hooks, keeping a copy of the file as it was.
pub fn connect(on: bool) -> Result<Value, String> {
    let file = settings_file();
    let before = match std::fs::read_to_string(&file) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err("Claude Code's settings could not be read.".into()),
    };
    let settings = match &before {
        Some(text) => serde_json::from_str(text).map_err(|_| "Claude Code's settings file is not valid, so it was left alone.")?,
        None => json!({}),
    };
    let after = with_hooks(settings, on, &token())?;
    if let Some(text) = &before {
        std::fs::write(file.with_extension("json.nivi-backup"), text).map_err(|_| "A backup could not be made.")?;
    }
    std::fs::create_dir_all(file.parent().expect("a folder")).map_err(|_| "The folder could not be made.")?;
    let text = serde_json::to_string_pretty(&after).map_err(|_| "The settings could not be written.")?;
    std::fs::write(&file, text).map_err(|_| "The settings could not be written.")?;
    Ok(json!({ "connected": on }))
}

/// Dollars for a million tokens: in, out, and read from cache.
fn price(model: &str) -> (f64, f64, f64) {
    for (prefix, price) in [
        ("claude-fable-5-2", (8.0, 40.0, 0.2)),
        ("claude-fable", (10.0, 50.0, 1.0)),
        ("claude-mythos", (10.0, 50.0, 1.0)),
        ("claude-opus-5-5", (4.0, 20.0, 0.2)),
        ("claude-opus-5-6", (4.0, 20.0, 0.2)),
        ("claude-opus", (5.0, 25.0, 0.5)),
        ("claude-sonnet-5", (2.0, 10.0, 0.1)),
        ("claude-sonnet", (3.0, 15.0, 0.3)),
        ("claude-haiku-5", (0.1, 0.5, 0.01)),
        ("claude-haiku", (1.0, 5.0, 0.1)),
    ] {
        if model.starts_with(prefix) {
            return price;
        }
    }
    (0.0, 0.0, 0.0)
}

fn logs(folder: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let month = SystemTime::now() - Duration::from_secs(31 * 86_400);
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && depth < 6 {
            logs(&entry.path(), depth + 1, out);
        } else if entry.path().extension().is_some_and(|e| e == "jsonl")
            && entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t > month)
        {
            out.push(entry.path());
        }
    }
}

#[derive(Default)]
struct Day {
    tokens: u64,
    messages: u64,
    dollars: f64,
}

/// The last month's use, one entry a day (days as the logs date them, in UTC).
pub fn usage(claude: &Path, codex: &Path) -> Value {
    let mut days: BTreeMap<String, Day> = BTreeMap::new();
    let mut counted = HashSet::new();
    let mut files = Vec::new();
    logs(claude, 0, &mut files);
    for file in files {
        let Ok(file) = std::fs::File::open(file) else { continue };
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if !line.contains("\"usage\"") {
                continue;
            }
            let Ok(entry) = serde_json::from_str::<Value>(&line) else { continue };
            let message = &entry["message"];
            let (Some(usage), Some(time)) = (message["usage"].as_object(), entry["timestamp"].as_str()) else { continue };
            // One reply is logged in several lines; count it once.
            if let Some(id) = message["id"].as_str() {
                if !counted.insert(id.to_string()) {
                    continue;
                }
            }
            let n = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
            let (input, output) = (n("input_tokens"), n("output_tokens"));
            let (written, read) = (n("cache_creation_input_tokens"), n("cache_read_input_tokens"));
            let (in_price, out_price, read_price) = price(message["model"].as_str().unwrap_or(""));
            let day = days.entry(time.chars().take(10).collect()).or_default();
            day.tokens += input + output + written + read;
            day.messages += 1;
            day.dollars += (input as f64 * in_price + written as f64 * in_price * 1.25 + read as f64 * read_price + output as f64 * out_price) / 1e6;
        }
    }
    let mut files = Vec::new();
    logs(codex, 0, &mut files);
    let mut codex_tokens = 0u64;
    for file in files {
        let Ok(file) = std::fs::File::open(file) else { continue };
        // Codex keeps a running total for each session: the last one counts.
        let last = BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .filter(|l| l.contains("total_token_usage"))
            .filter_map(|l| serde_json::from_str::<Value>(&l).ok())
            .filter_map(|v| v["payload"]["info"]["total_token_usage"]["total_tokens"].as_u64())
            .last();
        codex_tokens += last.unwrap_or(0);
    }
    json!({
        "days": days.iter().map(|(d, v)| json!({ "day": d, "tokens": v.tokens, "messages": v.messages, "dollars": v.dollars })).collect::<Vec<_>>(),
        "codex": codex_tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_go_in_and_come_out_leaving_the_rest() {
        let mine = json!({ "model": "x", "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "say" }] }] } });
        let with = with_hooks(mine.clone(), true, "t").unwrap();
        assert_eq!(with["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(with["hooks"]["PermissionRequest"][0]["hooks"][0]["timeout"], 60);
        // Connecting twice does not double them.
        assert_eq!(with_hooks(with.clone(), true, "t").unwrap(), with);
        assert_eq!(with_hooks(with, false, "t").unwrap(), mine);
        assert!(with_hooks(json!({ "hooks": 3 }), true, "t").is_err());
    }

    #[test]
    fn a_question_is_answered_only_by_the_user() {
        let agents = Agents::default();
        let event = json!({ "hook_event_name": "PermissionRequest", "session_id": "s", "cwd": "C:/a/proj", "tool_name": "Bash", "tool_input": { "command": "dir" } });
        let theirs = agents.clone();
        let asked = event.clone();
        let waiting = std::thread::spawn(move || theirs.event(&asked));
        let id = loop {
            if let Some(id) = agents.view()["asks"][0]["id"].as_u64() {
                break id;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        agents.answer(id, false);
        assert_eq!(waiting.join().unwrap().unwrap()["hookSpecificOutput"]["decision"]["behavior"], "deny");
        // A request too long to read is never offered for approval.
        let long = json!({ "hook_event_name": "PermissionRequest", "session_id": "s", "tool_name": "Bash", "tool_input": { "command": "x".repeat(READABLE + 1) } });
        assert!(agents.event(&long).is_none());
    }
}
