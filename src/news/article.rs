//! HTML article body extraction (JSON-LD NewsArticle + `<article>`/`<main>`/`<p>` fallback).

use super::parse::{attr_value, collapse_ws, find_tag_end, plain_text, take_chars, MAX_BODY_CHARS};
use serde_json::Value;

pub const MAX_HTML_CHARS: usize = 256 * 1024;
const CHROME: &[&str] = &["newsletter", "cookie", "subscribe", "sign in", "anmelden", "datenschutz"];

pub fn article_body_from_html(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    let slice = if raw.chars().count() > MAX_HTML_CHARS { take_chars(raw, MAX_HTML_CHARS) } else { raw.to_string() };
    let structured = structured_body(&slice);
    let written = paragraph_body(&slice);
    if structured.chars().count() >= 400 && structured.chars().count() + 200 >= written.chars().count() {
        return take_chars(&structured, MAX_BODY_CHARS);
    }
    if written.chars().count() >= 400 {
        return take_chars(&written, MAX_BODY_CHARS);
    }
    let chosen = if !structured.is_empty() { structured } else { written };
    take_chars(&chosen, MAX_BODY_CHARS)
}

fn html_blocks_ci<'a>(html: &'a str, tag: &str) -> Vec<(&'a str, &'a str)> {
    let lower = html.to_ascii_lowercase();
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find(&open_pat) {
        let start = pos + rel;
        let after_name = start + open_pat.len();
        let next_b = lower.as_bytes().get(after_name).copied().unwrap_or(b'>');
        if !next_b.is_ascii_whitespace() && next_b != b'>' && next_b != b'/' {
            pos = after_name;
            continue;
        }
        let Some(gt_rel) = find_tag_end(&html[start..]) else {
            break;
        };
        let content_start = start + gt_rel + 1;
        let attrs = &html[after_name..start + gt_rel];
        let Some(close_rel) = lower[content_start..].find(&close_pat) else {
            break;
        };
        let content_end = content_start + close_rel;
        out.push((attrs, &html[content_start..content_end]));
        pos = content_end + close_pat.len();
    }
    out
}

fn structured_body(raw: &str) -> String {
    let mut best = String::new();
    for (attrs, block) in html_blocks_ci(raw, "script") {
        let kind = attr_value(attrs, "type").unwrap_or_default().to_ascii_lowercase();
        if kind != "application/ld+json" {
            continue;
        }
        let Ok(data) = serde_json::from_str::<Value>(block.trim()) else {
            continue;
        };
        let body = article_body_from_json(&data);
        if body.len() > best.len() {
            best = body;
        }
    }
    best
}

fn article_body_from_json(data: &Value) -> String {
    if let Some(items) = data.as_array() {
        for item in items {
            let found = article_body_from_json(item);
            if !found.is_empty() {
                return found;
            }
        }
        return String::new();
    }
    let Some(obj) = data.as_object() else {
        return String::new();
    };
    let is_article = match obj.get("@type") {
        Some(Value::String(s)) => matches!(s.as_str(), "NewsArticle" | "Article" | "ReportageNewsArticle"),
        Some(Value::Array(arr)) => {
            arr.iter().filter_map(Value::as_str).any(|s| matches!(s, "NewsArticle" | "Article" | "ReportageNewsArticle"))
        }
        _ => false,
    };
    if is_article {
        if let Some(text) = obj.get("articleBody").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            return collapse_ws(text);
        }
    }
    for key in ["@graph", "mainEntity"] {
        if let Some(child) = obj.get(key) {
            let found = article_body_from_json(child);
            if !found.is_empty() {
                return found;
            }
        }
    }
    String::new()
}

fn paragraph_body(raw: &str) -> String {
    let chunk = html_blocks_ci(raw, "article")
        .into_iter()
        .next()
        .or_else(|| html_blocks_ci(raw, "main").into_iter().next())
        .map_or(raw, |(_, inner)| inner);
    let mut parts = Vec::new();
    let mut total = 0usize;
    for (_, block) in html_blocks_ci(chunk, "p") {
        let text = plain_text(block);
        let len = text.chars().count();
        if len < 80 {
            continue;
        }
        let folded = text.to_lowercase();
        if CHROME.iter().any(|hint| folded.contains(hint)) && len < 300 {
            continue;
        }
        total += len;
        parts.push(text);
        if total >= MAX_BODY_CHARS {
            break;
        }
    }
    parts.join(" ")
}
