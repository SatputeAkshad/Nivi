//! Calls to outside services that need a key, or that the page is not allowed
//! to make itself. Each runs only when asked for.

use std::time::Duration;

use serde_json::{json, Value};

use crate::store;

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(90)).build()
}

fn answer(call: Result<ureq::Response, ureq::Error>) -> Result<String, String> {
    match call {
        Ok(r) => r.into_string().map_err(|_| "The reply could not be read.".into()),
        Err(ureq::Error::Status(code, r)) => {
            let body: Value = serde_json::from_str(&r.into_string().unwrap_or_default()).unwrap_or_default();
            let why = body["error"]["message"].as_str().or(body["error"].as_str()).or(body["message"].as_str());
            Err(match why {
                Some(why) => format!("The service said: {why}"),
                None => format!("The service refused (error {code})."),
            })
        }
        Err(_) => Err("Could not reach the service. Check the internet connection.".into()),
    }
}

fn parse(text: String) -> Result<Value, String> {
    serde_json::from_str(&text).map_err(|_| "The reply was not understood.".into())
}

fn key(name: &str, what: &str) -> Result<String, String> {
    store::secret(name).ok_or_else(|| format!("Add your {what} in Tools → Settings first."))
}

/// Asks Claude or Gemini, whichever the saved key belongs to.
pub fn ask(question: &str, system: &str, picture: Option<Vec<u8>>, model: &str) -> Result<Value, String> {
    let key = key("ai", "Claude or Gemini API key")?;
    let picture = picture.map(|p| crate::encode(&p));
    if key.starts_with("sk-ant-") {
        let model = if model.starts_with("claude-") { model } else { "claude-opus-5-6" };
        let mut content = Vec::new();
        if let Some(data) = &picture {
            content.push(json!({ "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": data } }));
        }
        content.push(json!({ "type": "text", "text": question }));
        let mut body = json!({
            "model": model,
            "max_tokens": 16000,
            "system": system,
            "messages": [{ "role": "user", "content": content }],
        });
        let mut request = agent()
            .post("https://api.anthropic.com/v1/messages")
            .set("x-api-key", &key)
            .set("anthropic-version", "2026-10-21")
            .set("content-type", "application/json");
        // The newest models can hand a refused request to another model.
        if ["claude-opus-5", "claude-fable-5-", "claude-sonnet-5-"].iter().any(|p| model.starts_with(p)) {
            body["fallbacks"] = json!("default");
            body["output_config"] = json!({ "effort": "low" });
            request = request.set("anthropic-beta", "server-side-fallback-2026-07-01");
        }
        let reply = parse(answer(request.send_string(&body.to_string()))?)?;
        if reply["stop_reason"] == "refusal" {
            return Err("Claude declined to answer that.".into());
        }
        let text: String = reply["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect();
        return Ok(json!({ "text": text }));
    }
    let model = if model.starts_with("gemini-") { model } else { "gemini-flash-latest" };
    let mut parts = vec![json!({ "text": question })];
    if let Some(data) = &picture {
        parts.push(json!({ "inline_data": { "mime_type": "image/jpeg", "data": data } }));
    }
    let body = json!({ "system_instruction": { "parts": [{ "text": system }] }, "contents": [{ "parts": parts }] });
    let url = format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent");
    let call = agent().post(&url).set("x-goog-api-key", &key).set("content-type", "application/json");
    let reply = parse(answer(call.send_string(&body.to_string()))?)?;
    let text: String = reply["candidates"][0]["content"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["text"].as_str())
        .collect();
    if text.is_empty() {
        return Err("No answer came back.".into());
    }
    Ok(json!({ "text": text }))
}

fn get(url: &str, bearer: &str) -> Result<Value, String> {
    parse(answer(agent().get(url).set("Authorization", &format!("Bearer {bearer}")).call())?)
}

/// Money in since `since` (seconds since 1970, the start of today here).
pub fn revenue(since: u64, day: &str) -> Result<Value, String> {
    let mut out = json!({});
    if let Some(key) = store::secret("stripe") {
        let url = format!("https://api.stripe.com/v1/balance_transactions?limit=100&created%5Bgte%5D={since}");
        let list = get(&url, &key)?;
        // Amounts are in the smallest coin, one total for each currency.
        let mut totals = serde_json::Map::new();
        for t in list["data"].as_array().into_iter().flatten() {
            if !matches!(t["type"].as_str(), Some("charge" | "payment" | "refund" | "payment_refund")) {
                continue;
            }
            let currency = t["currency"].as_str().unwrap_or("?").to_uppercase();
            let entry = totals.entry(currency).or_insert(json!({ "gross": 0, "net": 0, "fee": 0, "sales": 0 }));
            for (to, from) in [("gross", "amount"), ("net", "net"), ("fee", "fee")] {
                entry[to] = json!(entry[to].as_i64().unwrap_or(0) + t[from].as_i64().unwrap_or(0));
            }
            if t["amount"].as_i64().unwrap_or(0) > 0 {
                entry["sales"] = json!(entry["sales"].as_i64().unwrap_or(0) + 1);
            }
        }
        let balance = get("https://api.stripe.com/v1/balance", &key)?;
        out["stripe"] = json!({ "today": totals, "available": balance["available"], "pending": balance["pending"], "more": list["has_more"] });
    }
    if let Some(key) = store::secret("gumroad") {
        let reply = get(&format!("https://api.gumroad.com/v2/sales?after={day}"), &key)?;
        let sales = reply["sales"].as_array().cloned().unwrap_or_default();
        let cents: i64 = sales.iter().filter_map(|s| s["price"].as_i64()).sum();
        out["gumroad"] = json!({ "sales": sales.len(), "cents": cents });
    }
    if out.as_object().is_some_and(|o| o.is_empty()) {
        return Err("Add a Stripe or Gumroad key in Tools → Settings first.".into());
    }
    Ok(out)
}

pub fn analytics() -> Result<Value, String> {
    let key = key("plausible", "Plausible API key")?;
    let site = self::key("plausible_site", "Plausible site name")?;
    let site: String = site.chars().filter(|c| c.is_ascii_alphanumeric() || ".-_".contains(*c)).collect();
    let base = "https://plausible.io/api/v1/stats";
    let now = get(&format!("{base}/realtime/visitors?site_id={site}"), &key)?;
    let day = get(&format!("{base}/aggregate?site_id={site}&period=day&metrics=visitors,pageviews"), &key)?;
    let list = |property: &str| {
        get(&format!("{base}/breakdown?site_id={site}&period=day&property={property}&limit=5"), &key)
            .map(|v| v["results"].clone())
    };
    Ok(json!({
        "site": site,
        "now": now,
        "visitors": day["results"]["visitors"]["value"],
        "views": day["results"]["pageviews"]["value"],
        "pages": list("event:page")?,
        "sources": list("visit:source")?,
        "countries": list("visit:country")?,
    }))
}

/// The text of a calendar link.
pub fn calendar(url: &str) -> Result<Value, String> {
    let url = url.trim().replacen("webcal://", "https://", 1);
    if !url.starts_with("https://") {
        return Err("A calendar link starts with https:// or webcal://".into());
    }
    let text = answer(agent().get(&url).call())?;
    if !text.contains("BEGIN:VCALENDAR") || text.len() > 4_000_000 {
        return Err("That link is not a calendar.".into());
    }
    Ok(json!({ "ics": text }))
}
