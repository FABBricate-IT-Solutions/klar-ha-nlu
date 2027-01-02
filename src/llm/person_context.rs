//! Per-detected-person conversation context and KV-slot telemetry store.
//!
//! Each recognized household speaker gets their own isolated slot (`person:<id>`) so multi-turn
//! follow-ups follow the person across satellites without bleeding into another person's context
//! or evicting their local LLM KV prefix cache.

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_SLOTS: usize = 32;
const MAX_TURNS_PER_SLOT: usize = 10;
const MAX_ACTIONS_PER_SLOT: usize = 3;
const MAX_TURN_CHARS: usize = 600;
const MAX_HISTORY_CHARS: usize = 3200;
const SLOT_TTL_MS: u64 = 30 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonContextSlotView {
    pub slot_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker_id: Option<String>,
    pub label: String,
    pub color: String,
    pub turn_count: usize,
    pub recent_actions: Vec<String>,
    pub kv_cached_tokens: usize,
    pub kv_prompt_tokens: usize,
    pub kv_hits: u64,
    pub total_turns: u64,
    pub last_updated_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_topic: Option<String>,
}

#[derive(Debug, Clone)]
struct SlotRecord {
    slot_key: String,
    speaker_id: Option<String>,
    label: String,
    color: String,
    turns: Vec<(String, String)>,
    recent_actions: Vec<String>,
    kv_cached_tokens: usize,
    kv_prompt_tokens: usize,
    kv_hits: u64,
    total_turns: u64,
    last_updated_ms: u64,
}

#[derive(Default)]
pub struct PersonContextStore {
    slots: RwLock<HashMap<String, SlotRecord>>,
}

impl PersonContextStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Canonical KV/context slot key for a speaker or conversation.
    pub fn slot_key_for(speaker_id: Option<&str>, conversation_id: Option<&str>) -> String {
        if let Some(sid) = speaker_id.map(str::trim).filter(|s| !s.is_empty()) {
            return format!("person:{sid}");
        }
        if let Some(cid) = conversation_id.map(str::trim).filter(|s| !s.is_empty()) {
            let short: String = cid.chars().take(64).collect();
            return format!("conv:{short}");
        }
        "default".to_string()
    }

    /// Return this slot's recent alternating `(user, assistant)` chat history, pruning expired slots.
    pub fn history_for(&self, slot_key: &str) -> Vec<(String, String)> {
        let now = now_ms();
        let guard = self.slots.read();
        let Some(rec) = guard.get(slot_key) else {
            return Vec::new();
        };
        if now.saturating_sub(rec.last_updated_ms) > SLOT_TTL_MS {
            return Vec::new();
        }
        rec.turns.clone()
    }

    /// Optional compact note summarizing this person's latest NLU home actions for chat follow-ups.
    pub fn recent_actions_note(&self, slot_key: &str, language: &str) -> Option<String> {
        let now = now_ms();
        let guard = self.slots.read();
        let rec = guard.get(slot_key)?;
        if now.saturating_sub(rec.last_updated_ms) > SLOT_TTL_MS || rec.recent_actions.is_empty() {
            return None;
        }
        let joined = rec.recent_actions.join(" · ");
        if language.to_ascii_lowercase().starts_with("de") {
            Some(format!("Letzte Hausaktionen dieser Person: {joined}"))
        } else {
            Some(format!("Recent home actions by this person: {joined}"))
        }
    }

    /// Record a completed NLU action for a detected speaker so subsequent chat follow-ups have immediate context.
    pub fn record_nlu_action(
        &self,
        speaker_id: Option<&str>,
        speaker_name: Option<&str>,
        speaker_color: Option<&str>,
        conversation_id: Option<&str>,
        summary: &str,
    ) {
        let text = summary.trim();
        if text.is_empty() {
            return;
        }
        let key = Self::slot_key_for(speaker_id, conversation_id);
        let now = now_ms();
        let mut guard = self.slots.write();
        prune_locked(&mut guard, now);
        let rec = guard.entry(key.clone()).or_insert_with(|| new_record(&key, speaker_id, speaker_name, speaker_color, now));
        update_identity(rec, speaker_id, speaker_name, speaker_color, now);
        let clipped: String = text.chars().take(160).collect();
        if rec.recent_actions.last().map(String::as_str) != Some(clipped.as_str()) {
            rec.recent_actions.push(clipped);
            if rec.recent_actions.len() > MAX_ACTIONS_PER_SLOT {
                let drop = rec.recent_actions.len() - MAX_ACTIONS_PER_SLOT;
                rec.recent_actions.drain(0..drop);
            }
        }
    }

    /// Record a completed chat turn and optional local LLM KV cache metrics into this person's slot.
    #[allow(clippy::too_many_arguments)]
    pub fn record_chat_turn(
        &self,
        slot_key: &str,
        speaker_id: Option<&str>,
        speaker_name: Option<&str>,
        speaker_color: Option<&str>,
        user_text: &str,
        assistant_text: &str,
        kv_cached_tokens: Option<usize>,
        kv_prompt_tokens: Option<usize>,
    ) {
        let now = now_ms();
        let mut guard = self.slots.write();
        prune_locked(&mut guard, now);
        let rec = guard.entry(slot_key.to_string()).or_insert_with(|| new_record(slot_key, speaker_id, speaker_name, speaker_color, now));
        update_identity(rec, speaker_id, speaker_name, speaker_color, now);

        let u: String = user_text.trim().chars().take(MAX_TURN_CHARS).collect();
        let a: String = assistant_text.trim().chars().take(MAX_TURN_CHARS).collect();
        if !u.is_empty() || !a.is_empty() {
            rec.turns.push((u, a));
            if rec.turns.len() > MAX_TURNS_PER_SLOT {
                let drop = rec.turns.len() - MAX_TURNS_PER_SLOT;
                rec.turns.drain(0..drop);
            }
            while rec.turns.len() > 1 && rec.turns.iter().map(|(x, y)| x.len() + y.len()).sum::<usize>() > MAX_HISTORY_CHARS {
                rec.turns.remove(0);
            }
        }
        rec.total_turns += 1;
        if let Some(cached) = kv_cached_tokens {
            rec.kv_cached_tokens = cached;
            if cached > 0 {
                rec.kv_hits += 1;
            }
        }
        if let Some(prompt) = kv_prompt_tokens {
            rec.kv_prompt_tokens = prompt;
        }
    }

    pub fn clear_slot(&self, slot_key: Option<&str>) {
        let mut guard = self.slots.write();
        match slot_key {
            Some(k) => {
                guard.remove(k);
            }
            None => guard.clear(),
        }
    }

    /// Snapshot all active context slots, enriched with live native Rust KV-cache token counts.
    pub fn snapshot(&self, live_kv: &[crate::llm::LocalKvSlotInfo]) -> Vec<PersonContextSlotView> {
        let now = now_ms();
        let mut guard = self.slots.write();
        prune_locked(&mut guard, now);
        let mut out: Vec<PersonContextSlotView> = guard
            .values()
            .map(|rec| {
                let live = live_kv.iter().find(|kv| kv.slot_key == rec.slot_key);
                PersonContextSlotView {
                    slot_key: rec.slot_key.clone(),
                    speaker_id: rec.speaker_id.clone(),
                    label: rec.label.clone(),
                    color: rec.color.clone(),
                    turn_count: rec.turns.len(),
                    recent_actions: rec.recent_actions.clone(),
                    kv_cached_tokens: live.map(|l| l.cached_tokens).unwrap_or(rec.kv_cached_tokens),
                    kv_prompt_tokens: live.map(|l| l.last_prompt_tokens).filter(|&n| n > 0).unwrap_or(rec.kv_prompt_tokens),
                    kv_hits: live.map(|l| l.cache_hits).unwrap_or(rec.kv_hits),
                    total_turns: rec.total_turns.max(live.map(|l| l.turns).unwrap_or(0)),
                    last_updated_ms: rec.last_updated_ms.max(live.map(|l| l.last_used_ms).unwrap_or(0)),
                    last_topic: rec.turns.last().map(|(u, _)| u.chars().take(72).collect()),
                }
            })
            .collect();

        // Include live local-LLM KV slots that haven't logged a person_context chat turn yet (skipping bench/refine).
        for kv in live_kv {
            if kv.slot_key.starts_with("bench:") || kv.slot_key.starts_with("refine:") {
                continue;
            }
            if !out.iter().any(|v| v.slot_key == kv.slot_key) {
                let spk = kv.slot_key.strip_prefix("person:").map(str::to_string);
                out.push(PersonContextSlotView {
                    slot_key: kv.slot_key.clone(),
                    speaker_id: spk.clone(),
                    label: spk.unwrap_or_else(|| kv.slot_key.clone()),
                    color: "#f97316".into(),
                    turn_count: kv.turns as usize,
                    recent_actions: Vec::new(),
                    kv_cached_tokens: kv.cached_tokens,
                    kv_prompt_tokens: kv.last_prompt_tokens,
                    kv_hits: kv.cache_hits,
                    total_turns: kv.turns,
                    last_updated_ms: kv.last_used_ms,
                    last_topic: None,
                });
            }
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.last_updated_ms));
        out
    }
}

fn new_record(slot_key: &str, speaker_id: Option<&str>, speaker_name: Option<&str>, speaker_color: Option<&str>, now: u64) -> SlotRecord {
    let label = speaker_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| speaker_id.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or("Gast / Browser")
        .to_string();
    let color = speaker_color.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("#06b6d4").to_string();
    SlotRecord {
        slot_key: slot_key.to_string(),
        speaker_id: speaker_id.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
        label,
        color,
        turns: Vec::new(),
        recent_actions: Vec::new(),
        kv_cached_tokens: 0,
        kv_prompt_tokens: 0,
        kv_hits: 0,
        total_turns: 0,
        last_updated_ms: now,
    }
}

fn update_identity(rec: &mut SlotRecord, speaker_id: Option<&str>, speaker_name: Option<&str>, speaker_color: Option<&str>, now: u64) {
    rec.last_updated_ms = now;
    if let Some(sid) = speaker_id.map(str::trim).filter(|s| !s.is_empty()) {
        rec.speaker_id = Some(sid.to_string());
    }
    if let Some(name) = speaker_name.map(str::trim).filter(|s| !s.is_empty()) {
        rec.label = name.to_string();
    }
    if let Some(col) = speaker_color.map(str::trim).filter(|s| !s.is_empty()) {
        rec.color = col.to_string();
    }
}

fn prune_locked(map: &mut HashMap<String, SlotRecord>, now: u64) {
    map.retain(|_, v| now.saturating_sub(v.last_updated_ms) <= SLOT_TTL_MS);
    while map.len() >= MAX_SLOTS {
        let Some(oldest) = map.iter().min_by_key(|(_, v)| v.last_updated_ms).map(|(k, _)| k.clone()) else {
            break;
        };
        map.remove(&oldest);
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolates_context_per_detected_person_and_tracks_actions() {
        let store = PersonContextStore::new();
        let lars = PersonContextStore::slot_key_for(Some("lars"), Some("sat-wohnzimmer"));
        let anna = PersonContextStore::slot_key_for(Some("anna"), Some("sat-wohnzimmer"));
        assert_ne!(lars, anna);

        store.record_chat_turn(&lars, Some("lars"), Some("Lars"), Some("#f97316"), "Wer ist Kanzler?", "Merz.", Some(180), Some(210));
        store.record_nlu_action(Some("lars"), Some("Lars"), Some("#f97316"), None, "Licht im Wohnzimmer an");
        store.record_chat_turn(&anna, Some("anna"), Some("Anna"), Some("#06b6d4"), "Wetter in Rom?", "22 Grad.", Some(95), Some(140));

        assert_eq!(store.history_for(&lars), vec![("Wer ist Kanzler?".into(), "Merz.".into())]);
        assert_eq!(store.history_for(&anna), vec![("Wetter in Rom?".into(), "22 Grad.".into())]);
        assert!(store.recent_actions_note(&lars, "de").unwrap().contains("Wohnzimmer"));
        assert!(store.recent_actions_note(&anna, "de").is_none());

        store.clear_slot(Some(&lars));
        assert!(store.history_for(&lars).is_empty());
        assert_eq!(store.history_for(&anna).len(), 1);
    }
}
