//! Shared Lotse tool argument helpers.

use serde_json::Value;

pub fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key).and_then(Value::as_str).filter(|item| !item.is_empty()).ok_or_else(|| format!("{key} required"))
}

pub fn string_list(args: &Value, key: &str) -> Vec<String> {
    match args.get(key) {
        Some(Value::Array(rows)) => {
            rows.iter().filter_map(Value::as_str).map(str::trim).filter(|item| !item.is_empty()).map(str::to_string).collect()
        }
        Some(Value::String(single)) => {
            let trimmed = single.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                vec![trimmed.to_string()]
            }
        }
        _ => Vec::new(),
    }
}

pub fn arg_bool(args: &Value, key: &str) -> Option<bool> {
    args.get(key).and_then(Value::as_bool)
}

pub(crate) const MAX_TOOL_RESULT_CHARS: usize = crate::llm::MAX_MESSAGE_CHARS / 2;
const LIST_KEYS: &[&str] = &["turns", "entities", "gaps", "matchers", "policies", "phrases", "areas", "floors", "seeds"];

/// Shrinks a tool JSON payload to fit `max_chars` while keeping it 100% valid JSON
/// so both the UI tool card and `summarize_read_tool` can always parse it.
pub(crate) fn shrink_json_to_budget(raw: &str, max_chars: usize) -> String {
    if raw.chars().count() <= max_chars {
        return raw.to_string();
    }
    if let Ok(Value::Object(mut obj)) = serde_json::from_str::<Value>(raw) {
        let mut trimmed = false;
        for _ in 0..16 {
            let Some(key) = LIST_KEYS.iter().copied().find(|k| obj.get(*k).and_then(Value::as_array).is_some_and(|a| a.len() > 1)) else {
                break;
            };
            let Some(arr) = obj.get_mut(key).and_then(Value::as_array_mut) else {
                break;
            };
            let new_len = (arr.len() / 2).max(1);
            if key == "turns" {
                let drop = arr.len().saturating_sub(new_len);
                arr.drain(0..drop);
            } else {
                arr.truncate(new_len);
            }
            trimmed = true;
            obj.insert("truncated".into(), Value::Bool(true));
            obj.insert("shown".into(), Value::from(new_len as u64));
            let candidate = Value::Object(obj.clone()).to_string();
            if candidate.chars().count() <= max_chars {
                return candidate;
            }
        }
        if trimmed {
            // Last resort for oversized single items: drop list elements and keep summary metadata.
            for key in LIST_KEYS {
                if let Some(arr) = obj.get_mut(*key).and_then(Value::as_array_mut) {
                    arr.clear();
                }
            }
            obj.insert("truncated".into(), Value::Bool(true));
            obj.insert("shown".into(), Value::from(0u64));
            let candidate = Value::Object(obj).to_string();
            if candidate.chars().count() <= max_chars {
                return candidate;
            }
        }
    }
    let count = raw.chars().count();
    let keep = max_chars.saturating_sub(96);
    let truncated: String = raw.chars().take(keep).collect();
    format!("{truncated}\n…truncated chars={count}; page with offset/limit")
}

pub(crate) fn clip_tool_result(raw: String) -> String {
    shrink_json_to_budget(&raw, MAX_TOOL_RESULT_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shrink_json_keeps_valid_json_and_newest_turns() {
        let turns: Vec<Value> = (0..120)
            .map(|i| json!({"when": format!("2026-12-28T23:{:02}:00", i % 60), "text": format!("Turn {i} {}", "x".repeat(80)), "decision": "execute"}))
            .collect();
        let big = json!({
            "view": {"kind": "turns"},
            "count": 120,
            "total_matched": 120,
            "time_zone": "Europe/Berlin",
            "turns": turns,
        })
        .to_string();
        assert!(big.len() > 8000);
        let shrunk = shrink_json_to_budget(&big, 4000);
        assert!(shrunk.chars().count() <= 4000);
        let parsed: Value = serde_json::from_str(&shrunk).expect("must stay valid JSON");
        assert_eq!(parsed["total_matched"], 120);
        assert_eq!(parsed["truncated"], true);
        let kept = parsed["turns"].as_array().unwrap();
        assert!(!kept.is_empty());
        assert!(kept.last().unwrap()["text"].as_str().unwrap().starts_with("Turn 119 "));
    }
}
