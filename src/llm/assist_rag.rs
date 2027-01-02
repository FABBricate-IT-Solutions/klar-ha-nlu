//! RAG protocol parse. Prefer structured `tool` events over spoken `KLAR_PARSE:`.

use std::collections::BTreeMap;

use super::types::ChatEvent;

const PARSE: &str = "klar.parse";
const ACT: &str = "klar.act";

const INSTRUCT_DE: &str = "Wenn der Satz ein Hausbefehl ist, antworte mit genau einer Zeile und sonst nichts: \
KLAR_PARSE: <klarer Befehl>. \
Sonst antworte kurz im Gespräch. \
Nenne niemals Werkzeuge, Intents oder Präfixe.";
const INSTRUCT_EN: &str = "If the sentence is a home command, reply with exactly one line and nothing else: \
KLAR_PARSE: <clear command>. \
Otherwise reply briefly in conversation. \
Never name tools, intents, or prefixes.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KlarTool {
    pub tool: String,
    pub text: Option<String>,
    pub intent: Option<String>,
    pub slots: BTreeMap<String, String>,
}

impl KlarTool {
    pub fn event(&self) -> ChatEvent {
        ChatEvent::Tool {
            tool: self.tool.clone(),
            text: self.text.clone(),
            intent: self.intent.clone(),
            slots: if self.slots.is_empty() { None } else { Some(self.slots.clone()) },
        }
    }

    pub fn spoken_line(&self) -> String {
        if self.tool == PARSE {
            format!("KLAR_PARSE: {}", self.text.as_deref().unwrap_or("").trim())
        } else {
            let mut line = format!("KLAR_ACT: {}", self.intent.as_deref().unwrap_or("").trim());
            for (key, value) in &self.slots {
                line.push(' ');
                line.push_str(key);
                line.push('=');
                line.push_str(value);
            }
            line
        }
    }
}

pub fn rag_instruct(pack: &str) -> &'static str {
    if pack == "de" || pack.starts_with("de-") {
        INSTRUCT_DE
    } else {
        INSTRUCT_EN
    }
}

pub fn retrieval_lines(retrieval: Option<&serde_json::Value>, pack: &str) -> String {
    let Some(serde_json::Value::Object(map)) = retrieval else {
        return String::new();
    };
    let mut names = Vec::new();
    if let Some(serde_json::Value::Array(entities)) = map.get("entities") {
        for item in entities.iter().take(8) {
            if let Some(name) = item.get("name").and_then(|value| value.as_str()).filter(|name| !name.is_empty()) {
                names.push(name.to_string());
            }
        }
    }
    let areas: Vec<String> = map
        .get("areas")
        .and_then(|value| value.as_array())
        .map(|rows| rows.iter().filter_map(|item| item.as_str().map(str::to_string)).take(8).collect())
        .unwrap_or_default();
    let last: Vec<String> = map
        .get("last")
        .and_then(|value| value.as_array())
        .map(|rows| rows.iter().filter_map(|item| item.as_str().map(str::to_string)).take(8).collect())
        .unwrap_or_default();
    let mut bits = Vec::new();
    if !names.is_empty() {
        bits.push(names.join(", "));
    }
    if !areas.is_empty() {
        bits.push(areas.join("/"));
    }
    if !last.is_empty() {
        bits.push(last.join(" · "));
    }
    if bits.is_empty() {
        return String::new();
    }
    let label = if pack == "de" || pack.starts_with("de-") { "Kontext" } else { "Context" };
    format!("{label}: {}", bits.join("; "))
}

pub fn rag_prompt(pack: &str, retrieval: Option<&serde_json::Value>, extra: Option<&str>) -> String {
    let instruct = rag_instruct(pack);
    let context = retrieval_lines(retrieval, pack);
    [extra.unwrap_or("").trim(), context.as_str(), instruct].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n")
}

pub fn parse_tool_reply(speech: &str) -> Option<KlarTool> {
    let text = speech.trim();
    if let Some(rest) = text.strip_prefix("KLAR_PARSE:") {
        return Some(KlarTool { tool: PARSE.into(), text: Some(rest.trim().to_string()), intent: None, slots: BTreeMap::new() });
    }
    let rest = text.strip_prefix("KLAR_ACT:")?;
    let body = rest.trim();
    let (name, rest) = body.split_once(' ').unwrap_or((body, ""));
    let mut slots = BTreeMap::new();
    for part in rest.split_whitespace() {
        if let Some((key, value)) = part.split_once('=') {
            if !key.is_empty() && !value.is_empty() {
                slots.insert(key.to_string(), value.to_string());
            }
        }
    }
    Some(KlarTool { tool: ACT.into(), text: None, intent: Some(name.trim().to_string()), slots })
}

pub fn holds_klar_tool_prefix(speech: &str) -> bool {
    let stripped = speech.trim_start();
    let marker = "KLAR_";
    stripped.is_empty() || stripped.starts_with(marker) || marker.starts_with(stripped)
}

pub fn leaks_klar_tools(speech: &str) -> bool {
    if parse_tool_reply(speech).is_some() {
        return false;
    }
    let text = speech.to_lowercase().replace('`', "");
    text.contains("klar.parse")
        || text.contains("klar.act")
        || text.contains("klar_parse")
        || text.contains("klar_act")
        || text.contains("klar.lookup{")
        || text.contains("klar.news{")
        || text.contains("<|call:")
        || text.contains("<tool_call>")
}

/// Extract canonical OpenAI function tool names declared in `AssistRequest::tools`.
pub fn declared_tool_names(tools: Option<&[serde_json::Value]>) -> Vec<String> {
    let Some(items) = tools else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            item.get("function")
                .and_then(|f| f.get("name"))
                .and_then(|n| n.as_str())
                .or_else(|| item.get("name").and_then(|n| n.as_str()))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        })
        .collect()
}

/// Hold streaming output while the buffer could still be the start of a Gemma-4 / Qwen / textual tool call
/// (e.g. `<tool_call>...</tool_call>`, `Klar.lookup{...}`, `<|call:klar.lookup{...}|>`, `call:klar.lookup{...}`),
/// without delaying ordinary prose like `"Klar, gerne."` or `"Klar. Ich mache das."`.
pub fn holds_textual_tool_prefix(acc: &str, tool_names: &[String]) -> bool {
    if tool_names.is_empty() {
        return false;
    }
    let s = acc.trim_start();
    if s.is_empty() {
        return true;
    }
    let lower = s.to_ascii_lowercase();
    for marker in ["<tool_call>", "<tool_call\n", "<|call:", "call:", "```tool", "```json"] {
        if lower.starts_with(marker) || marker.starts_with(&lower) {
            return true;
        }
    }
    // Also hold if a `<tool_call` or `<|call:` block starts anywhere later in the buffer
    // (or trails with a partial `<tool_call` / `<|call:` prefix) so raw tool tags never reach TTS.
    if lower.contains("<tool_call") || lower.contains("<|call:") {
        return true;
    }
    if let Some(lt) = lower.rfind('<') {
        let tail = &lower[lt..];
        if "<tool_call>".starts_with(tail) || "<|call:".starts_with(tail) {
            return true;
        }
    }
    for name in tool_names {
        let nl = name.to_ascii_lowercase();
        let brace = format!("{nl}{{");
        let paren = format!("{nl}(");
        if lower.starts_with(&brace) || lower.starts_with(&paren) || brace.starts_with(&lower) || paren.starts_with(&lower) {
            return true;
        }
    }
    false
}

/// Parse Gemma-4 / Qwen `<tool_call>` / textual function calls emitted in `message.content`
/// into structured `ToolCall`s matching one of `tool_names`.
pub fn extract_textual_tool_calls(text: &str, tool_names: &[String]) -> Vec<super::types::ToolCall> {
    if tool_names.is_empty() {
        return Vec::new();
    }
    let tagged = extract_xml_tool_calls(text, tool_names);
    if !tagged.is_empty() {
        return tagged;
    }
    let mut trimmed = text.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let body = rest.split_once('\n').map(|(_, b)| b).unwrap_or(rest);
        trimmed = body.trim_end_matches("```").trim();
    }
    let mut out = Vec::new();
    let mut rest = trimmed;
    while !rest.is_empty() {
        let Some((call, after)) = take_one_textual_call(rest, tool_names, out.len() + 1) else {
            break;
        };
        out.push(call);
        rest = after.trim_start();
    }
    out
}

fn extract_xml_tool_calls(text: &str, tool_names: &[String]) -> Vec<super::types::ToolCall> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<tool_call>") {
        let after_open = &rest[start + "<tool_call>".len()..];
        let (body, next) = match after_open.find("</tool_call>") {
            Some(end) => (&after_open[..end], &after_open[end + "</tool_call>".len()..]),
            None => (after_open, ""),
        };
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(body.trim()) {
            let raw_name = val.get("name").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
            if let Some(canonical) = tool_names.iter().find(|n| n.eq_ignore_ascii_case(raw_name)) {
                let args_val = val.get("arguments").cloned().unwrap_or_else(|| serde_json::json!({}));
                let args = match args_val {
                    serde_json::Value::String(s) => s,
                    other => serde_json::to_string(&other).unwrap_or_else(|_| "{}".into()),
                };
                out.push(super::types::ToolCall::function(format!("local-call-{}", out.len() + 1), canonical, args));
            }
        }
        rest = next;
    }
    out
}

fn take_one_textual_call<'a>(input: &'a str, tool_names: &[String], idx: usize) -> Option<(super::types::ToolCall, &'a str)> {
    let mut s = input.trim_start();
    let wrapped = if let Some(after) = s.strip_prefix("<|call:") {
        s = after.trim_start();
        true
    } else if let Some(after) = s.strip_prefix("call:") {
        s = after.trim_start();
        false
    } else {
        false
    };
    if let Some(after) = s.strip_prefix("default_api:") {
        s = after.trim_start();
    }

    let lower = s.to_ascii_lowercase();
    let mut matched: Option<&str> = None;
    for name in tool_names {
        let nl = name.to_ascii_lowercase();
        if lower.starts_with(&nl) {
            let after_byte = s.as_bytes().get(nl.len()).copied();
            if matches!(after_byte, Some(b'{' | b'(')) {
                matched = Some(name.as_str());
                break;
            }
        }
    }
    let canonical = matched?;
    let after_name = &s[canonical.len()..];
    let (open, close) = if after_name.starts_with('{') { ('{', '}') } else { ('(', ')') };
    let (inner, mut tail) = take_balanced(after_name, open, close)?;
    if wrapped {
        tail = tail.trim_start();
        if let Some(after) = tail.strip_prefix("|>") {
            tail = after;
        }
    }
    let args_json = parse_textual_args(inner)?;
    let call = super::types::ToolCall::function(format!("text-call-{idx}"), canonical, args_json);
    Some((call, tail))
}

fn take_balanced(s: &str, open: char, close: char) -> Option<(&str, &str)> {
    let mut chars = s.char_indices();
    let (_, first) = chars.next()?;
    if first != open {
        return None;
    }
    let mut depth = 1usize;
    let mut in_quote: Option<char> = None;
    let mut in_gemma_str = false;
    let mut escaped = false;
    let bytes = s.as_bytes();
    let mut i = open.len_utf8();
    while i < bytes.len() {
        if in_gemma_str {
            if s[i..].starts_with("<|\"|>") {
                in_gemma_str = false;
                i += 5;
                continue;
            }
            let ch = s[i..].chars().next()?;
            i += ch.len_utf8();
            continue;
        }
        if let Some(q) = in_quote {
            let ch = s[i..].chars().next()?;
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                in_quote = None;
            }
            i += ch.len_utf8();
            continue;
        }
        if s[i..].starts_with("<|\"|>") {
            in_gemma_str = true;
            i += 5;
            continue;
        }
        let ch = s[i..].chars().next()?;
        if ch == '"' || ch == '\'' {
            in_quote = Some(ch);
        } else if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                return Some((&s[open.len_utf8()..i], &s[i + close.len_utf8()..]));
            }
        }
        i += ch.len_utf8();
    }
    None
}

fn parse_textual_args(inner: &str) -> Option<String> {
    let t = inner.trim();
    if t.is_empty() {
        return Some("{}".to_string());
    }
    // Try direct JSON first (after translating Gemma-4 `<|"|>` string delimiters to JSON quotes).
    let gemma_normalized = normalize_gemma_quotes(t);
    let candidate = format!("{{{gemma_normalized}}}");
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&candidate) {
        if v.is_object() {
            return serde_json::to_string(&v).ok();
        }
    }
    // Parse unquoted key: value or key=value pairs (e.g. `query:"Präsident Deutschlands"` or `query='...'`).
    let mut map = serde_json::Map::new();
    let mut rest = gemma_normalized.as_str().trim();
    while !rest.is_empty() {
        let sep = rest.find([':', '='])?;
        let key = rest[..sep].trim().trim_matches(|c| c == '"' || c == '\'');
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return None;
        }
        rest = rest[sep + 1..].trim_start();
        let (val, after) = parse_one_value(rest)?;
        map.insert(key.to_string(), val);
        rest = after.trim_start();
        if let Some(next) = rest.strip_prefix(',') {
            rest = next.trim_start();
        }
    }
    serde_json::to_string(&serde_json::Value::Object(map)).ok()
}

fn normalize_gemma_quotes(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    let mut in_gemma = false;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<|\"|>") {
            out.push('"');
            in_gemma = !in_gemma;
            rest = after;
            continue;
        }
        let ch = rest.chars().next().unwrap();
        if in_gemma && ch == '"' {
            out.push_str("\\\"");
        } else if in_gemma && ch == '\\' {
            out.push_str("\\\\");
        } else {
            out.push(ch);
        }
        rest = &rest[ch.len_utf8()..];
    }
    out
}

fn parse_one_value(s: &str) -> Option<(serde_json::Value, &str)> {
    let s = s.trim_start();
    if let Some(first) = s.chars().next() {
        if first == '"' || first == '\'' {
            let mut val = String::new();
            let mut escaped = false;
            let mut i = 1usize;
            while i < s.len() {
                let ch = s[i..].chars().next()?;
                i += ch.len_utf8();
                if escaped {
                    val.push(match ch {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == first {
                    return Some((serde_json::Value::String(val), &s[i..]));
                } else {
                    val.push(ch);
                }
            }
            return None;
        }
    }
    let end = s.find(',').unwrap_or(s.len());
    let tok = s[..end].trim();
    let v = match tok {
        "true" => serde_json::Value::Bool(true),
        "false" => serde_json::Value::Bool(false),
        "null" => serde_json::Value::Null,
        other => {
            if let Ok(n) = other.parse::<i64>() {
                serde_json::Value::Number(n.into())
            } else if let Ok(f) = other.parse::<f64>() {
                serde_json::Number::from_f64(f).map(serde_json::Value::Number).unwrap_or_else(|| serde_json::Value::String(other.into()))
            } else {
                serde_json::Value::String(other.to_string())
            }
        }
    };
    Some((v, &s[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_protocol_and_holds_prefix() {
        let parse = parse_tool_reply("KLAR_PARSE: mach die kugel an").unwrap();
        assert_eq!(parse.tool, "klar.parse");
        assert_eq!(parse.text.as_deref(), Some("mach die kugel an"));
        let event = serde_json::to_value(parse.event()).unwrap();
        assert_eq!(event["type"], "tool");
        assert_eq!(event["tool"], "klar.parse");
        assert_eq!(event["text"], "mach die kugel an");
        let act = parse_tool_reply("KLAR_ACT: HassTurnOn entity_id=light.kugel").unwrap();
        assert_eq!(act.intent.as_deref(), Some("HassTurnOn"));
        assert_eq!(act.slots.get("entity_id").map(String::as_str), Some("light.kugel"));
        assert!(holds_klar_tool_prefix(""));
        assert!(holds_klar_tool_prefix("KL"));
        assert!(holds_klar_tool_prefix("KLAR_PARSE: Licht"));
        assert!(!holds_klar_tool_prefix("Natürlich"));
        assert!(!holds_klar_tool_prefix("Klar, gerne."));
        assert!(leaks_klar_tools("Please use `klar.parse`"));
        assert!(!leaks_klar_tools("KLAR_PARSE: licht an"));
        assert!(leaks_klar_tools("Klar.lookup{query:<|\"|>Präsident Deutschlands<|\"|>}"));

        // Gemma-4 textual tool call recovery (issue: raw Klar.lookup{...} spoken on Turn 1).
        let tools = vec!["klar.lookup".to_string(), "klar.news".to_string()];
        assert!(holds_textual_tool_prefix("Klar.lookup{query:", &tools));
        assert!(holds_textual_tool_prefix("<|call:klar", &tools));
        assert!(!holds_textual_tool_prefix("Klar, gerne!", &tools));
        assert!(!holds_textual_tool_prefix("Klar. Ich mache das Licht an.", &tools));

        let calls = extract_textual_tool_calls("Klar.lookup{query:<|\"|>Präsident Deutschlands<|\"|>}", &tools);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].function.name, "klar.lookup");
        let parsed: serde_json::Value = serde_json::from_str(&calls[0].function.arguments).unwrap();
        assert_eq!(parsed["query"], "Präsident Deutschlands");

        let wrapped = extract_textual_tool_calls("<|call:default_api:klar.lookup{query:<|\"|>Kanzler Österreich<|\"|>}|>", &tools);
        assert_eq!(wrapped.len(), 1);
        assert_eq!(wrapped[0].function.name, "klar.lookup");
        let parsed_w: serde_json::Value = serde_json::from_str(&wrapped[0].function.arguments).unwrap();
        assert_eq!(parsed_w["query"], "Kanzler Österreich");
        let prompt = rag_prompt("de", Some(&json!({"entities":[{"name":"Kugel"}]})), None);
        assert!(prompt.contains("KLAR_PARSE:"));
        assert!(!prompt.contains("klar.parse"));
        assert!(prompt.contains("Kugel"));
        let lines =
            retrieval_lines(Some(&json!({"entities": (0..12).map(|i| json!({"name": format!("n{i}")})).collect::<Vec<_>>()})), "en");
        assert!(lines.contains("n0"));
        assert!(!lines.contains("n8"));
    }
}
