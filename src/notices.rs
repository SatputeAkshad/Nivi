//! Windows' notifications, read from the store Windows keeps them in. Only
//! read, never changed, and nothing of them is saved or sent anywhere.

use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};

/// The latest notifications, newest first. None when the store can't be read.
pub fn latest() -> Option<Value> {
    let file = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join(r"Microsoft\Windows\Notifications\wpndatabase.db");
    let store = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let mut query = store
        .prepare(
            "SELECT n.Id, h.PrimaryId, CAST(n.Payload AS BLOB), n.ArrivalTime FROM Notification n \
             JOIN NotificationHandler h ON n.HandlerId = h.RecordId \
             WHERE n.Type = 'toast' ORDER BY n.Id DESC LIMIT 20",
        )
        .ok()?;
    let rows = query
        .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?, row.get::<_, Vec<u8>>(2)?, row.get::<_, i64>(3)?)))
        .ok()?;
    let list: Vec<Value> = rows
        .flatten()
        .filter_map(|(id, from, payload, arrived)| {
            let lines = words(&String::from_utf8_lossy(&payload));
            let title = lines.first()?.clone();
            // Windows counts from 1601, in tenths of microseconds.
            let at = arrived / 10_000 - 11_644_473_600_000;
            Some(json!({ "id": id, "app": app_name(&from), "title": title, "body": lines[1..].join(" · "), "at": at }))
        })
        .collect();
    Some(Value::Array(list))
}

/// The text lines of a toast.
fn words(xml: &str) -> Vec<String> {
    xml.split("<text")
        .skip(1)
        .filter_map(|part| {
            let (tag, rest) = part.split_once('>')?;
            if tag.ends_with('/') || tag.contains("\"attribution\"") {
                return None;
            }
            let text = rest.split_once("</text>")?.0.trim();
            (!text.is_empty()).then(|| {
                text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
            })
        })
        .collect()
}

/// "com.squirrel.Discord.Discord" and the like, as people would say it.
fn app_name(id: &str) -> String {
    let id = id.split('!').next().unwrap_or(id);
    let id = id.split('_').next().unwrap_or(id);
    let last = id.rsplit(['.', '\\']).find(|p| !p.eq_ignore_ascii_case("exe") && !p.eq_ignore_ascii_case("app")).unwrap_or(id);
    last.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toast_gives_its_lines() {
        let xml = r#"<toast><visual><binding><text>Hi &amp; bye</text><text id="2">there</text><text placement="attribution">x</text><text/></binding></visual></toast>"#;
        assert_eq!(words(xml), ["Hi & bye", "there"]);
        assert_eq!(app_name("com.squirrel.Discord.Discord"), "Discord");
        assert_eq!(app_name("Microsoft.WindowsStore_8wekyb3d8bbwe!App"), "WindowsStore");
    }
}

#[cfg(test)]
mod on_this_pc {
    /// Says only how many were read, never what they say.
    #[test]
    #[ignore]
    fn reads_the_store() {
        println!("notifications read: {:?}", super::latest().and_then(|v| v.as_array().map(Vec::len)));
    }
}