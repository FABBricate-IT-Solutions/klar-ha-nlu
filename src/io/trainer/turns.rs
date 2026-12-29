//! Assist journal for Lotse: last N, date/time window, query, or all (capped).

use super::reads::with_view;
use crate::io::conversations::ConversationTurn;
use crate::io::state::AppState;
use crate::llm::LlmEndpoint;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const MAX_OUT: usize = 80;
const DEFAULT_LAST: usize = 12;

pub async fn list_turns(state: &AppState, args: &Value) -> Result<Value, String> {
    let settings = state.settings.lock().await.clone();
    let local_llm = state.llm.lock().await.as_ref().is_some_and(LlmEndpoint::is_local);
    let include_raw = settings.support_bundle_raw_text || local_llm;
    let (tz, tz_name) = resolve_time_zone(&settings.time_zone);

    let all_stored = state.journal.list();
    let total_in_journal = all_stored.len();
    let mut turns = all_stored;
    if let Some(id) = args.get("conversation_id").and_then(Value::as_str).filter(|item| !item.is_empty()) {
        turns.retain(|turn| turn.conversation_id == id);
    }
    if let Some(decision) = args.get("decision").and_then(Value::as_str).filter(|item| !item.is_empty()) {
        turns.retain(|turn| turn.decision.eq_ignore_ascii_case(decision));
    }
    if let Some(query) = args.get("query").and_then(Value::as_str).filter(|item| !item.is_empty()) {
        let needle = query.to_lowercase();
        turns.retain(|turn| matches_query(turn, &needle, include_raw));
    }
    let (since, until) = window(args, &tz)?;
    if let Some(since) = since {
        turns.retain(|turn| turn.ts_ms >= since);
    }
    if let Some(until) = until {
        turns.retain(|turn| turn.ts_ms <= until);
    }

    let total_matched = turns.len();
    let mut intent_counts: BTreeMap<String, usize> = BTreeMap::new();
    for turn in &turns {
        for name in &turn.last_names {
            *intent_counts.entry(name.clone()).or_insert(0) += 1;
        }
    }

    let all = args.get("all").and_then(Value::as_bool).unwrap_or(false);
    if !all {
        let last = args.get("last").and_then(Value::as_u64).unwrap_or(DEFAULT_LAST as u64).clamp(1, MAX_OUT as u64) as usize;
        if turns.len() > last {
            turns = turns.split_off(turns.len() - last);
        }
    } else if turns.len() > MAX_OUT {
        turns = turns.split_off(turns.len() - MAX_OUT);
    }
    let rows: Vec<Value> = turns.iter().map(|turn| turn_row(turn, include_raw, &tz)).collect();
    Ok(with_view(
        "turns",
        json!({
            "window": "last 24h, max 200 stored",
            "time_zone": tz_name,
            "raw_text_included": include_raw,
            "raw_text_redacted": !include_raw,
            "total_in_journal": total_in_journal,
            "total_matched": total_matched,
            "count": rows.len(),
            "intent_counts": intent_counts,
            "turns": rows
        }),
    ))
}

fn resolve_time_zone(raw: &str) -> (TimeZone, String) {
    let trimmed = raw.trim();
    if !trimmed.is_empty() {
        if let Ok(tz) = TimeZone::get(trimmed) {
            return (tz, trimmed.to_string());
        }
    }
    (TimeZone::UTC, "UTC".to_string())
}

fn matches_query(turn: &ConversationTurn, needle: &str, include_raw: bool) -> bool {
    if turn.decision.to_lowercase().contains(needle)
        || turn.last_names.iter().any(|name| name.to_lowercase().contains(needle))
        || turn.entity_ids.iter().any(|id| id.to_lowercase().contains(needle))
        || turn.evidence_kinds.iter().any(|kind| kind.to_lowercase().contains(needle))
    {
        return true;
    }
    if !include_raw {
        return false;
    }
    turn.speech.to_lowercase().contains(needle)
        || turn.text.as_deref().unwrap_or("").to_lowercase().contains(needle)
        || turn.tokens.iter().any(|token| token.to_lowercase().contains(needle))
}

fn turn_row(turn: &ConversationTurn, include_raw: bool, tz: &TimeZone) -> Value {
    let when = format_when(turn.ts_ms, tz);
    // A-16: cloud LLMs without raw-text consent never see utterance or speech; local LAN/loopback LLMs stay on-box.
    let (text, speech, label) = if include_raw {
        let text = turn.text.clone();
        let speech = turn.speech.clone();
        let label = text.as_deref().filter(|item| !item.is_empty()).unwrap_or(speech.as_str()).to_string();
        (text, speech, label)
    } else {
        let fallback_label = if !turn.last_names.is_empty() { turn.last_names.join(", ") } else { turn.decision.clone() };
        (None, String::new(), fallback_label)
    };
    json!({
        "when": when,
        "ts_ms": turn.ts_ms,
        "label": label,
        "text": text,
        "speech": speech,
        "decision": turn.decision,
        "confidence": turn.confidence,
        "names": turn.last_names,
        "entity_ids": turn.entity_ids,
        "evidence": turn.evidence_kinds,
        "conversation_id": turn.conversation_id
    })
}

fn window(args: &Value, tz: &TimeZone) -> Result<(Option<u64>, Option<u64>), String> {
    if let Some(since) = args.get("since").and_then(Value::as_str).filter(|item| !item.is_empty()) {
        let start = parse_when(since, false, tz)?;
        let end = match args.get("until").and_then(Value::as_str).filter(|item| !item.is_empty()) {
            Some(until) => Some(parse_when(until, true, tz)?),
            None => None,
        };
        return Ok((Some(start), end));
    }
    let date = args.get("date").and_then(Value::as_str).filter(|item| !item.is_empty());
    let time = args.get("time").and_then(Value::as_str).filter(|item| !item.is_empty());
    match (date, time) {
        (Some(date), Some(clock)) => time_window(date, clock, tz),
        (Some(date), None) => {
            let start = parse_when(date, false, tz)?;
            Ok((Some(start), Some(start.saturating_add(24 * 60 * 60 * 1000 - 1))))
        }
        (None, Some(clock)) => {
            let today = format_day(now_ms(), tz);
            time_window(&today, clock, tz)
        }
        (None, None) => Ok((None, None)),
    }
}

fn time_window(date: &str, clock: &str, tz: &TimeZone) -> Result<(Option<u64>, Option<u64>), String> {
    let has_seconds = clock.trim().split(':').count() >= 3;
    let start = parse_when(&format!("{date}T{clock}"), false, tz)?;
    if has_seconds {
        // Exact second queries like "21:11:57" search +/- 2 minutes around the target timestamp.
        let pad = 2 * 60 * 1000;
        Ok((Some(start.saturating_sub(pad)), Some(start.saturating_add(pad))))
    } else {
        Ok((Some(start), Some(start.saturating_add(60 * 60 * 1000))))
    }
}

fn parse_when(raw: &str, end_of_unit: bool, tz: &TimeZone) -> Result<u64, String> {
    let raw = raw.trim().replace(' ', "T");
    let (date, clock) = raw.split_once('T').unwrap_or((raw.as_str(), "00:00"));
    let parts: Vec<i32> = date.split('-').filter_map(|part| part.parse().ok()).collect();
    if parts.len() != 3 {
        return Err("use YYYY-MM-DD or YYYY-MM-DDTHH:MM[:SS]".into());
    }
    let clock_clean = clock.trim_end_matches('Z').split(['+', '-']).next().unwrap_or(clock);
    let hms: Vec<i8> = clock_clean.split(':').filter_map(|part| part.parse().ok()).collect();
    let hour = *hms.first().unwrap_or(&0);
    let minute = *hms.get(1).unwrap_or(&0);
    let has_seconds = hms.len() >= 3;
    let second = if has_seconds {
        hms[2]
    } else if end_of_unit {
        59
    } else {
        0
    };
    let subsec_ns = if end_of_unit { 999_000_000 } else { 0 };
    let dt = DateTime::new(
        i16::try_from(parts[0]).map_err(|_| "invalid date".to_string())?,
        i8::try_from(parts[1]).map_err(|_| "invalid date".to_string())?,
        i8::try_from(parts[2]).map_err(|_| "invalid date".to_string())?,
        hour,
        minute,
        second,
        subsec_ns,
    )
    .map_err(|_| "invalid date".to_string())?;
    let zoned = tz.to_ambiguous_zoned_datetime(dt).compatible().map_err(|_| "invalid date".to_string())?;
    u64::try_from(zoned.timestamp().as_millisecond()).map_err(|_| "invalid date".to_string())
}

fn format_when(ts_ms: u64, tz: &TimeZone) -> String {
    let Ok(ms) = i64::try_from(ts_ms) else {
        return String::new();
    };
    let Ok(ts) = Timestamp::from_millisecond(ms) else {
        return String::new();
    };
    let dt = ts.to_zoned_datetime(tz.clone()).datetime();
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", dt.year(), dt.month(), dt.day(), dt.hour(), dt.minute(), dt.second())
}

fn format_day(ts_ms: u64, tz: &TimeZone) -> String {
    format_when(ts_ms, tz).chars().take(10).collect()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;
    use crate::home::{default_home, LoadedHome};
    use crate::io::conversations::turn_from_outcome;
    use crate::io::state::AppState;
    use crate::types::{ParseDecision, ParseOutcome, RejectReason, Settings};

    fn state() -> (TestDir, AppState) {
        let scratch = TestDir::new("lotse-turns");
        let dir = scratch.path().to_path_buf();
        let state = AppState::new(
            LoadedHome {
                graph: default_home(),
                settings: Settings::pinned("de"),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            None,
        );
        (scratch, state)
    }

    fn outcome(text: &str, speech: &str, decision: ParseDecision) -> ParseOutcome {
        ParseOutcome {
            schema_version: "2.0".into(),
            text: text.into(),
            conversation_id: "c1".into(),
            decision,
            speech: speech.into(),
            confidence: 0.9,
            margin: 1.0,
            selected_candidate_id: None,
            candidates: Vec::new(),
            plan: None,
            evidence: Vec::new(),
            trace: Default::default(),
            briefing: false,
            news_topic: None,
            retrieval: None,
            policy_trace: None,
            clock_answer: false,
            delegate_default: false,
            quiet_ack_eligible: false,
            refine_band: None,
            teach: None,
        }
    }

    #[test]
    fn date_roundtrip() {
        let utc = TimeZone::UTC;
        let ms = parse_when("2026-09-06T04:20", false, &utc).unwrap();
        assert_eq!(format_when(ms, &utc), "2026-09-06T04:20:00");
        assert!(parse_when("nope", false, &utc).is_err());

        // Europe/Berlin winter time (UTC+1): 21:11:57 local == 20:11:57 UTC.
        let berlin = TimeZone::get("Europe/Berlin").unwrap();
        let ms_berlin = parse_when("2026-12-28T21:11:57", false, &berlin).unwrap();
        let ms_utc = parse_when("2026-12-28T20:11:57", false, &utc).unwrap();
        assert_eq!(ms_berlin, ms_utc);
        assert_eq!(format_when(ms_berlin, &berlin), "2026-12-28T21:11:57");
    }

    #[tokio::test]
    async fn filters_last_and_query() {
        let (_scratch, state) = state();
        {
            let mut settings = state.settings.lock().await;
            settings.support_bundle_raw_text = true;
        }
        state.journal.append(turn_from_outcome(&outcome("licht an", "Geht.", ParseDecision::Execute), vec!["HassTurnOn".into()], None));
        state.journal.append(turn_from_outcome(
            &outcome("kalender", "Nichts.", ParseDecision::Reject { reason: RejectReason::NoAction }),
            Vec::new(),
            None,
        ));
        let last = list_turns(&state, &json!({"last":1})).await.unwrap();
        assert_eq!(last["count"], 1);
        assert_eq!(last["total_matched"], 2);
        assert_eq!(last["turns"][0]["text"], "kalender");
        let hit = list_turns(&state, &json!({"query":"licht","all":true})).await.unwrap();
        assert_eq!(hit["count"], 1);
        assert_eq!(hit["turns"][0]["decision"], "execute");
        assert_eq!(hit["intent_counts"]["HassTurnOn"], 1);
    }

    #[tokio::test]
    async fn list_turns_hides_utterances_without_raw_text() {
        let (_scratch, state) = state();
        state.journal.append(turn_from_outcome(&outcome("licht an", "Geht.", ParseDecision::Execute), vec!["HassTurnOn".into()], None));
        let listed = list_turns(&state, &json!({"last":1})).await.unwrap();
        assert_eq!(listed["count"], 1);
        assert_eq!(listed["raw_text_redacted"], true);
        assert!(listed["turns"][0]["text"].is_null());
        assert_eq!(listed["turns"][0]["speech"], "");
        assert_eq!(listed["turns"][0]["label"], "HassTurnOn");
        assert_eq!(listed["turns"][0]["decision"], "execute");
        let by_text = list_turns(&state, &json!({"query":"licht","all":true})).await.unwrap();
        assert_eq!(by_text["count"], 0);
    }

    #[tokio::test]
    async fn list_turns_includes_raw_text_for_local_llm_but_redacts_for_cloud() {
        let (_scratch, state) = state();
        state.journal.append(turn_from_outcome(
            &outcome("heizung auf 25", "Heizung auf 25 Grad.", ParseDecision::Execute),
            vec!["HassClimateSetTemperature".into()],
            None,
        ));

        // Local LAN LLM automatically sees raw text on-box.
        *state.llm.lock().await = Some(LlmEndpoint::from_parts("http://192.168.178.15:8000/v1", "", "gemma-4").unwrap());
        let local = list_turns(&state, &json!({"last":1})).await.unwrap();
        assert_eq!(local["raw_text_included"], true);
        assert_eq!(local["raw_text_redacted"], false);
        assert_eq!(local["turns"][0]["text"], "heizung auf 25");

        // Cloud LLM keeps utterances redacted unless support_bundle_raw_text is enabled.
        *state.llm.lock().await = Some(LlmEndpoint::from_parts("https://api.openai.com/v1", "sk-test", "gpt-4o").unwrap());
        let cloud = list_turns(&state, &json!({"last":1})).await.unwrap();
        assert_eq!(cloud["raw_text_included"], false);
        assert_eq!(cloud["raw_text_redacted"], true);
        assert!(cloud["turns"][0]["text"].is_null());
    }
}
