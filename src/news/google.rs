//! Google News redirect URL extraction and batchexecute decoding.

use serde_json::Value;
use url::Url;

pub const GOOGLE_BATCH: &str = "https://news.google.com/_/DotsSplashUi/data/batchexecute";

pub fn google_article_id(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return String::new();
    };
    if parsed.host_str() != Some("news.google.com") {
        return String::new();
    }
    let parts: Vec<&str> = parsed.path().split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 && matches!(parts[parts.len() - 2], "articles" | "read") {
        return parts[parts.len() - 1].to_string();
    }
    String::new()
}

pub fn google_params_url(url: &str, art_id: &str) -> String {
    let parsed = Url::parse(url).ok();
    let mut hl = "en-US".to_string();
    let mut gl = "US".to_string();
    let mut ceid = "US:en".to_string();
    if let Some(u) = parsed {
        for (k, v) in u.query_pairs() {
            match k.as_ref() {
                "hl" => hl = v.into_owned(),
                "gl" => gl = v.into_owned(),
                "ceid" => ceid = v.into_owned(),
                _ => {}
            }
        }
    }
    let base = format!("https://news.google.com/rss/articles/{art_id}");
    Url::parse_with_params(&base, &[("hl", hl.as_str()), ("gl", gl.as_str()), ("ceid", ceid.as_str())]).map(String::from).unwrap_or(base)
}

pub fn google_signature(page: &str) -> Option<(String, String)> {
    let sg = extract_quoted(page, "data-n-a-sg=\"")?;
    let ts = extract_quoted(page, "data-n-a-ts=\"")?;
    Some((sg, ts))
}

fn extract_quoted(haystack: &str, prefix: &str) -> Option<String> {
    let start = haystack.find(prefix)? + prefix.len();
    let end = haystack[start..].find('"')?;
    let val = &haystack[start..start + end];
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

pub fn google_batch_body(art_id: &str, timestamp: &str, signature: &str) -> String {
    let context = serde_json::json!([
        ["X", "X", ["X", "X"], null, null, 1, 1, "US:en", null, 1, null, null, null, null, null, 0, 1],
        "X",
        "X",
        1,
        [1, 1, 1],
        1,
        1,
        null,
        0,
        0,
        null,
        0
    ]);
    let stamp = match timestamp.parse::<i64>() {
        Ok(num) if timestamp.bytes().all(|b| b.is_ascii_digit()) => Value::from(num),
        _ => Value::from(timestamp),
    };
    let inner = serde_json::json!(["garturlreq", context, art_id, stamp, signature]);
    let inner_str = serde_json::to_string(&inner).unwrap_or_default();
    let envelope = serde_json::json!([[["Fbv4je", inner_str, null, "0"]]]);
    let body_json = serde_json::to_string(&envelope).unwrap_or_default();
    let mut encoded = String::from("f.req=");
    for b in body_json.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            encoded.push(b as char);
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    encoded
}

pub fn google_decoded_url(raw: &str) -> String {
    let needle = r#"garturlres\",\"https://"#;
    let Some(pos) = raw.find(needle) else {
        return String::new();
    };
    let url_start = pos + r#"garturlres\",\""#.len();
    let rest = &raw[url_start..];
    let end = rest.find(['\\', '"']).unwrap_or(rest.len());
    let found = &rest[..end];
    let Ok(parsed) = Url::parse(found) else {
        return String::new();
    };
    let host = parsed.host_str().unwrap_or("");
    if host == "news.google.com" || host.ends_with(".google.com") {
        return String::new();
    }
    found.to_string()
}
