//! RSS/Atom feed parsing, HTML article extraction and Google News URL decoding.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(super) const MAX_BODY_CHARS: usize = 12_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Story {
    pub title: String,
    pub text: String,
    pub link: String,
}

pub(super) fn take_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

pub(super) fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Unescape common named and numeric HTML/XML character references.
pub fn unescape_html(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(rel) = input[i + 1..].find(';') {
                let end = i + 1 + rel;
                let entity = &input[i + 1..end];
                if let Some(decoded) = decode_entity(entity) {
                    out.push_str(&decoded);
                    i = end + 1;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn decode_entity(entity: &str) -> Option<String> {
    if let Some(rest) = entity.strip_prefix('#') {
        let code = if let Some(hex) = rest.strip_prefix('x').or_else(|| rest.strip_prefix('X')) {
            u32::from_str_radix(hex, 16).ok()?
        } else {
            rest.parse::<u32>().ok()?
        };
        return char::from_u32(code).map(|c| c.to_string());
    }
    let named = match entity {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" | "#39" => "'",
        "nbsp" => "\u{00a0}",
        "ndash" => "\u{2013}",
        "mdash" => "\u{2014}",
        "lsquo" => "\u{2018}",
        "rsquo" => "\u{2019}",
        "ldquo" => "\u{201c}",
        "rdquo" => "\u{201d}",
        "hellip" => "\u{2026}",
        "euro" => "€",
        "auml" => "ä",
        "ouml" => "ö",
        "uuml" => "ü",
        "Auml" => "Ä",
        "Ouml" => "Ö",
        "Uuml" => "Ü",
        "szlig" => "ß",
        _ => return None,
    };
    Some(named.to_string())
}

pub fn plain_text(text: &str) -> String {
    let unescaped = unescape_html(text);
    let mut stripped = String::with_capacity(unescaped.len());
    let mut in_tag = false;
    for ch in unescaped.chars() {
        match ch {
            '<' => {
                in_tag = true;
                stripped.push(' ');
            }
            '>' if in_tag => in_tag = false,
            _ if !in_tag => stripped.push(ch),
            _ => {}
        }
    }
    collapse_ws(&stripped)
}

pub fn stories_from_xml(raw: &str, limit: usize) -> Vec<Story> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut stories = Vec::new();
    let mut seen = HashSet::new();
    for block in find_elements(trimmed, &["item", "entry"]) {
        if let Some(story) = parse_item(block) {
            if seen.insert(story.title.clone()) {
                stories.push(story);
                if stories.len() >= limit {
                    break;
                }
            }
        }
    }
    stories
}

pub fn headlines_from_xml(raw: &str, limit: usize) -> Vec<String> {
    stories_from_xml(raw, limit).into_iter().map(|s| s.title).collect()
}

fn parse_item(inner: &str) -> Option<Story> {
    let mut title = String::new();
    let mut body = String::new();
    let mut link = String::new();
    let mut source = String::new();

    for (name, attrs, content) in direct_children(inner) {
        let local = local_name(&name);
        let text = xml_inner_text(&content);
        match local {
            "title" if !text.is_empty() && title.is_empty() => title = plain_text(&text),
            "source" if !text.is_empty() => source = text,
            "link" => {
                let href = if text.starts_with("http") { text } else { attr_value(&attrs, "href").unwrap_or_default() };
                if !href.starts_with("http") {
                    continue;
                }
                let rel = attr_value(&attrs, "rel").unwrap_or_else(|| "alternate".to_string()).to_ascii_lowercase();
                let typ = attr_value(&attrs, "type").unwrap_or_default().to_ascii_lowercase();
                let preferred = rel == "alternate" && (typ.is_empty() || typ.contains("html"));
                let fallback = link.is_empty() && !matches!(rel.as_str(), "replies" | "edit" | "self" | "enclosure");
                if preferred || fallback {
                    link = href;
                }
            }
            "description" | "summary" | "content" | "encoded" if !text.is_empty() => {
                let plain = plain_text(&text);
                if plain.len() > body.len() {
                    body = plain;
                }
            }
            _ => {}
        }
    }

    title = title.trim().to_string();
    if !source.is_empty() {
        let suffix = format!(" - {source}");
        if let Some(stripped) = title.strip_suffix(&suffix) {
            title = stripped.trim().to_string();
        }
        if body.starts_with(&title) {
            body.clear();
        }
    }
    if title.is_empty() {
        return None;
    }
    Some(Story { title, text: take_chars(&body, MAX_BODY_CHARS), link })
}

fn local_name(tag: &str) -> &str {
    tag.rsplit_once(':').map_or(tag, |(_, local)| local)
}

fn find_elements<'a>(xml: &'a str, wanted: &[&str]) -> Vec<&'a str> {
    let mut out = Vec::new();
    let bytes = xml.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = xml[i..].find('<') else {
            break;
        };
        let start = i + rel;
        if xml[start..].starts_with("<!--") {
            i = xml[start + 4..].find("-->").map_or(bytes.len(), |end| start + 4 + end + 3);
            continue;
        }
        if xml[start..].starts_with("<![CDATA[") {
            i = xml[start + 9..].find("]]>").map_or(bytes.len(), |end| start + 9 + end + 3);
            continue;
        }
        let Some(gt_rel) = find_tag_end(&xml[start..]) else {
            break;
        };
        let tag_end = start + gt_rel;
        let head = xml[start + 1..tag_end].trim();
        if head.starts_with('/') || head.starts_with('?') || head.starts_with('!') || head.ends_with('/') {
            i = tag_end + 1;
            continue;
        }
        let tag_name = head.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        if wanted.contains(&local_name(tag_name)) {
            if let Some((inner_end, after_close)) = find_matching_close(xml, tag_end + 1, tag_name) {
                out.push(&xml[tag_end + 1..inner_end]);
                i = after_close;
                continue;
            }
        }
        i = tag_end + 1;
    }
    out
}

fn direct_children(xml: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let bytes = xml.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = xml[i..].find('<') else {
            break;
        };
        let start = i + rel;
        if xml[start..].starts_with("<!--") {
            i = xml[start + 4..].find("-->").map_or(bytes.len(), |end| start + 4 + end + 3);
            continue;
        }
        if xml[start..].starts_with("<![CDATA[") {
            i = xml[start + 9..].find("]]>").map_or(bytes.len(), |end| start + 9 + end + 3);
            continue;
        }
        let Some(gt_rel) = find_tag_end(&xml[start..]) else {
            break;
        };
        let tag_end = start + gt_rel;
        let raw_head = xml[start + 1..tag_end].trim();
        if raw_head.starts_with('/') || raw_head.starts_with('?') || raw_head.starts_with('!') {
            i = tag_end + 1;
            continue;
        }
        let self_closing = raw_head.ends_with('/');
        let head = raw_head.trim_end_matches('/').trim();
        let (tag_name, attrs) = match head.find(char::is_whitespace) {
            Some(pos) => (&head[..pos], head[pos..].trim()),
            None => (head, ""),
        };
        if self_closing {
            out.push((tag_name.to_string(), attrs.to_string(), String::new()));
            i = tag_end + 1;
            continue;
        }
        if let Some((inner_end, after_close)) = find_matching_close(xml, tag_end + 1, tag_name) {
            out.push((tag_name.to_string(), attrs.to_string(), xml[tag_end + 1..inner_end].to_string()));
            i = after_close;
        } else {
            i = tag_end + 1;
        }
    }
    out
}

pub(super) fn find_tag_end(slice: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, b) in slice.bytes().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(idx),
            _ => {}
        }
    }
    None
}

fn find_matching_close(xml: &str, mut i: usize, target: &str) -> Option<(usize, usize)> {
    let mut depth = 1usize;
    let bytes = xml.as_bytes();
    while i < bytes.len() {
        let rel = xml[i..].find('<')?;
        let start = i + rel;
        if xml[start..].starts_with("<!--") {
            i = xml[start + 4..].find("-->").map(|end| start + 4 + end + 3)?;
            continue;
        }
        if xml[start..].starts_with("<![CDATA[") {
            i = xml[start + 9..].find("]]>").map(|end| start + 9 + end + 3)?;
            continue;
        }
        let gt_rel = find_tag_end(&xml[start..])?;
        let tag_end = start + gt_rel;
        let head = xml[start + 1..tag_end].trim();
        if let Some(closing) = head.strip_prefix('/') {
            let name = closing.split_whitespace().next().unwrap_or("");
            if name == target {
                depth -= 1;
                if depth == 0 {
                    return Some((start, tag_end + 1));
                }
            }
        } else if !head.starts_with('?') && !head.starts_with('!') && !head.ends_with('/') {
            let name = head.split(char::is_whitespace).next().unwrap_or("");
            if name == target {
                depth += 1;
            }
        }
        i = tag_end + 1;
    }
    None
}

fn xml_inner_text(content: &str) -> String {
    let mut parts = Vec::new();
    let mut i = 0usize;
    let bytes = content.as_bytes();
    while i < bytes.len() {
        if content[i..].starts_with("<![CDATA[") {
            if let Some(end_rel) = content[i + 9..].find("]]>") {
                let piece = content[i + 9..i + 9 + end_rel].trim();
                if !piece.is_empty() {
                    parts.push(piece.to_string());
                }
                i = i + 9 + end_rel + 3;
                continue;
            }
        }
        if bytes[i] == b'<' {
            if content[i..].starts_with("<!--") {
                i = content[i + 4..].find("-->").map_or(bytes.len(), |end| i + 4 + end + 3);
            } else {
                i = find_tag_end(&content[i..]).map_or(bytes.len(), |end| i + end + 1);
            }
            continue;
        }
        let next = content[i..].find('<').map_or(bytes.len(), |rel| i + rel);
        let piece = unescape_html(&content[i..next]);
        let trimmed = piece.trim();
        if !trimmed.is_empty() {
            parts.push(trimmed.to_string());
        }
        i = next;
    }
    collapse_ws(&parts.join(" "))
}

pub(super) fn attr_value(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let mut offset = 0usize;
    while let Some(pos) = lower[offset..].find(name) {
        let abs = offset + pos;
        let before_ok = abs == 0 || attrs.as_bytes()[abs - 1].is_ascii_whitespace();
        let after = abs + name.len();
        if before_ok {
            let rest = attrs[after..].trim_start();
            if let Some(val_start) = rest.strip_prefix('=') {
                let val_start = val_start.trim_start();
                if let Some(quote) = val_start.bytes().next().filter(|&b| b == b'"' || b == b'\'') {
                    if let Some(end) = val_start[1..].find(quote as char) {
                        return Some(unescape_html(&val_start[1..1 + end]));
                    }
                }
            }
        }
        offset = after;
    }
    None
}
