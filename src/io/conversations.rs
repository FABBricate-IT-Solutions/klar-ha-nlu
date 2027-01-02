use crate::home::paths::{append_confined, read_to_string_confined, write_atomic_confined};
use crate::io::auth::{reads_allowed, writes_allowed};
use crate::io::privacy::replay_tokens;
use crate::io::state::AppState;
use crate::llm::TurnToolTrace;
use crate::types::{
    ParseDecision, ParseOutcome, RefineBand, RejectReason, DEFAULT_JOURNAL_MAX_TURNS, DEFAULT_JOURNAL_RETENTION_HOURS,
    MAX_JOURNAL_MAX_TURNS, MAX_JOURNAL_RETENTION_HOURS,
};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get;
use axum::{Json, Router};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::{Path as FsPath, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;

const JOURNAL_FILE: &str = "conversations.jsonl";
const LIVE_CAP: usize = 64;

#[derive(Debug, Clone, Copy)]
struct JournalRetention {
    retention_hours: u32,
    max_turns: usize,
}

impl JournalRetention {
    fn new(retention_hours: u32, max_turns: u32) -> Self {
        Self {
            retention_hours: retention_hours.min(MAX_JOURNAL_RETENTION_HOURS),
            max_turns: (max_turns.min(MAX_JOURNAL_MAX_TURNS)) as usize,
        }
    }

    fn ttl_ms(self) -> Option<u64> {
        (self.retention_hours > 0).then(|| (self.retention_hours as u64) * 3_600_000)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ConversationTurn {
    pub conversation_id: String,
    pub ts_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default)]
    pub tokens: Vec<String>,
    pub decision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reject_reason: Option<String>,
    pub speech: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refine_band: Option<String>,
    pub confidence: f64,
    pub briefing: bool,
    #[serde(default)]
    pub evidence_kinds: Vec<String>,
    #[serde(default)]
    pub last_names: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entity_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm_prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_area: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_score: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parse_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub llm_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub llm_ttft_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts_ttfb_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts_synth_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kv_slot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kv_cached_tokens: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kv_prompt_tokens: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<TurnToolTrace>,
}

#[derive(Clone)]
pub struct ConversationJournal {
    dir: PathBuf,
    lock: std::sync::Arc<Mutex<Vec<ConversationTurn>>>,
    /// Serializes disk persistence independently from `lock` so readers never stall on I/O
    /// and concurrent writers can never overwrite newer state with a stale snapshot.
    io_lock: std::sync::Arc<Mutex<()>>,
    policy: std::sync::Arc<RwLock<JournalRetention>>,
    live: broadcast::Sender<ConversationTurn>,
}

impl ConversationJournal {
    pub fn open(data_dir: &FsPath) -> Self {
        Self::open_with_retention(data_dir, DEFAULT_JOURNAL_RETENTION_HOURS, DEFAULT_JOURNAL_MAX_TURNS)
    }

    pub fn open_with_retention(data_dir: &FsPath, retention_hours: u32, max_turns: u32) -> Self {
        let policy = JournalRetention::new(retention_hours, max_turns);
        let (turns, compacted) = read_turns(data_dir, policy);
        if compacted {
            if let Err(err) = rewrite_turns(data_dir, &turns) {
                tracing::warn!("conversations.jsonl Startup-Bereinigung nicht gespeichert: {err}");
            }
        }
        let (live, _) = broadcast::channel(LIVE_CAP);
        Self {
            dir: data_dir.to_path_buf(),
            lock: std::sync::Arc::new(Mutex::new(turns)),
            io_lock: std::sync::Arc::new(Mutex::new(())),
            policy: std::sync::Arc::new(RwLock::new(policy)),
            live,
        }
    }

    fn persist_latest_rewrite(&self) {
        let _io = self.io_lock.lock().unwrap_or_else(|err| err.into_inner());
        let latest = self.lock.lock().unwrap_or_else(|err| err.into_inner()).clone();
        if let Err(err) = rewrite_turns(&self.dir, &latest) {
            tracing::warn!("conversations.jsonl nicht gespeichert: {err}");
        }
    }

    fn persist_append(&self, turn: &ConversationTurn) {
        let _io = self.io_lock.lock().unwrap_or_else(|err| err.into_inner());
        if let Err(err) = append_turn(&self.dir, turn) {
            tracing::warn!("conversations.jsonl nicht angehängt: {err}");
        }
    }

    pub fn configure(&self, retention_hours: u32, max_turns: u32) -> usize {
        *self.policy.write() = JournalRetention::new(retention_hours, max_turns);
        self.prune_now()
    }

    pub fn prune_now(&self) -> usize {
        self.prune_at(now_ms())
    }

    pub fn prune_at(&self, now: u64) -> usize {
        let policy = *self.policy.read();
        let removed = {
            let mut turns = self.lock.lock().unwrap_or_else(|err| err.into_inner());
            enforce_retention(&mut turns, now, policy)
        };
        if removed > 0 {
            self.persist_latest_rewrite();
        }
        removed
    }

    pub fn delete_matching(
        &self,
        all: bool,
        older_than_hours: Option<f64>,
        from_ms: Option<u64>,
        to_ms: Option<u64>,
    ) -> Result<(usize, usize), String> {
        self.delete_matching_at(now_ms(), all, older_than_hours, from_ms, to_ms)
    }

    pub fn delete_matching_at(
        &self,
        now: u64,
        all: bool,
        older_than_hours: Option<f64>,
        from_ms: Option<u64>,
        to_ms: Option<u64>,
    ) -> Result<(usize, usize), String> {
        if !all && older_than_hours.is_none() && from_ms.is_none() && to_ms.is_none() {
            return Err("specify all=true, older_than_hours, from_ms, or to_ms".to_string());
        }
        if let Some(h) = older_than_hours {
            if !h.is_finite() || h < 0.0 {
                return Err("older_than_hours must be a non-negative finite number".to_string());
            }
        }
        if let (Some(from), Some(to)) = (from_ms, to_ms) {
            if from > to {
                return Err("from_ms must be <= to_ms".to_string());
            }
        }
        let cutoff = older_than_hours.map(|h| now.saturating_sub((h * 3_600_000.0).round() as u64));
        let (deleted, remaining) = {
            let mut turns = self.lock.lock().unwrap_or_else(|err| err.into_inner());
            let before = turns.len();
            turns.retain(|item| {
                let matches = if all {
                    true
                } else {
                    let age_ok = cutoff.is_none_or(|c| item.ts_ms < c);
                    let from_ok = from_ms.is_none_or(|f| item.ts_ms >= f);
                    let to_ok = to_ms.is_none_or(|t| item.ts_ms <= t);
                    age_ok && from_ok && to_ok
                };
                !matches
            });
            (before - turns.len(), turns.len())
        };
        if deleted > 0 {
            self.persist_latest_rewrite();
        }
        Ok((deleted, remaining))
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ConversationTurn> {
        self.live.subscribe()
    }

    fn publish(&self, turn: &ConversationTurn) {
        let _ = self.live.send(turn.clone());
    }

    pub fn append(&self, turn: ConversationTurn) {
        let policy = *self.policy.read();
        if policy.max_turns == 0 {
            return;
        }
        let needs_rewrite = {
            let mut turns = self.lock.lock().unwrap_or_else(|err| err.into_inner());
            let now = turn.ts_ms;
            let dropped_age = enforce_age(&mut turns, now, policy);
            turns.push(turn.clone());
            let overflow = turns.len() > policy.max_turns;
            if overflow {
                let drop = turns.len() - policy.max_turns;
                turns.drain(0..drop);
            }
            dropped_age > 0 || overflow
        };
        // D-11: append one line when the file still matches memory; rewrite atomically when
        // TTL or the turn cap drops older rows (kill mid-rename leaves the previous file).
        if needs_rewrite {
            self.persist_latest_rewrite();
        } else {
            self.persist_append(&turn);
        }
        self.publish(&turn);
    }

    pub fn list(&self) -> Vec<ConversationTurn> {
        self.lock.lock().unwrap_or_else(|err| err.into_inner()).clone()
    }

    pub fn by_id(&self, conversation_id: &str) -> Vec<ConversationTurn> {
        self.list().into_iter().filter(|turn| turn.conversation_id == conversation_id).collect()
    }

    pub fn note_tts_ms(&self, tts_ms: u64) {
        let policy = *self.policy.read();
        if policy.max_turns == 0 || tts_ms == 0 {
            return;
        }
        let now = now_ms();
        let published = {
            let mut turns = self.lock.lock().unwrap_or_else(|err| err.into_inner());
            if let Some(turn) = turns.iter_mut().rev().find(|t| t.tts_ms.is_none() && now.saturating_sub(t.ts_ms) <= 60_000) {
                turn.tts_ms = Some(tts_ms);
                Some(turn.clone())
            } else {
                None
            }
        };
        if let Some(published) = published {
            self.persist_latest_rewrite();
            self.publish(&published);
        }
    }

    /// Record real TTS synthesis TTFB and total synthesis compute time (separate from speaker audio playback).
    pub fn note_tts_synth(&self, ttfb_ms: u64, synth_ms: u64) {
        let policy = *self.policy.read();
        if policy.max_turns == 0 {
            return;
        }
        let now = now_ms();
        let published = {
            let mut turns = self.lock.lock().unwrap_or_else(|err| err.into_inner());
            if let Some(turn) = turns.iter_mut().rev().find(|t| now.saturating_sub(t.ts_ms) <= 60_000) {
                if turn.tts_ttfb_ms.is_none() {
                    turn.tts_ttfb_ms = Some(ttfb_ms.max(1));
                }
                turn.tts_synth_ms = Some(turn.tts_synth_ms.unwrap_or(0).saturating_add(synth_ms.max(1)));
                Some(turn.clone())
            } else {
                None
            }
        };
        if let Some(published) = published {
            self.persist_latest_rewrite();
            self.publish(&published);
        }
    }

    /// Attach a Klar-guarded tool call trace badge to the active conversation turn and broadcast live via SSE.
    pub fn note_tool_trace(&self, conversation_id: Option<&str>, trace: TurnToolTrace) {
        let policy = *self.policy.read();
        if policy.max_turns == 0 {
            return;
        }
        let clean_id = sanitize_conversation_id(conversation_id);
        let now = now_ms();
        let published = {
            let mut turns = self.lock.lock().unwrap_or_else(|err| err.into_inner());
            let target = if let Some(ref id) = clean_id {
                turns.iter_mut().rev().find(|t| t.conversation_id == *id)
            } else {
                turns.iter_mut().rev().find(|t| now.saturating_sub(t.ts_ms) <= 60_000)
            };
            if let Some(turn) = target {
                if turn.tool_calls.len() < 12 {
                    turn.tool_calls.push(trace);
                }
                Some(turn.clone())
            } else {
                None
            }
        };
        if let Some(published) = published {
            self.persist_latest_rewrite();
            self.publish(&published);
        }
    }

    pub fn note_spoken(&self, conversation_id: Option<&str>, speech: &str, source: &str) {
        self.note_spoken_with_decision(conversation_id, speech, source, None, None, None);
    }

    pub fn note_spoken_with_latency(&self, conversation_id: Option<&str>, speech: &str, source: &str, llm_ms: Option<u64>) {
        self.note_spoken_with_decision(conversation_id, speech, source, None, llm_ms, None);
    }

    pub fn note_spoken_with_decision(
        &self,
        conversation_id: Option<&str>,
        speech: &str,
        source: &str,
        decision_override: Option<&str>,
        llm_ms: Option<u64>,
        llm_ttft_ms: Option<u64>,
    ) {
        self.note_spoken_full(conversation_id, speech, source, decision_override, llm_ms, llm_ttft_ms, None, None, None);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn note_spoken_full(
        &self,
        conversation_id: Option<&str>,
        speech: &str,
        source: &str,
        decision_override: Option<&str>,
        llm_ms: Option<u64>,
        llm_ttft_ms: Option<u64>,
        kv_slot: Option<&str>,
        kv_cached_tokens: Option<usize>,
        kv_prompt_tokens: Option<usize>,
    ) {
        let policy = *self.policy.read();
        if policy.max_turns == 0 {
            return;
        }
        let Some(id) = sanitize_conversation_id(conversation_id) else {
            return;
        };
        let Some(speech) = sanitize_journal_speech(speech) else {
            return;
        };
        enum DiskOp {
            Rewrite(ConversationTurn),
            Append(ConversationTurn),
        }
        let op = {
            let mut turns = self.lock.lock().unwrap_or_else(|err| err.into_inner());
            if let Some(turn) = turns.iter_mut().rev().find(|turn| turn.conversation_id == id) {
                turn.speech = speech;
                turn.speech_source = Some(source.to_string());
                if let Some(dec) = decision_override {
                    turn.decision = dec.to_string();
                }
                if llm_ms.is_some() {
                    turn.llm_ms = llm_ms;
                }
                if llm_ttft_ms.is_some() {
                    turn.llm_ttft_ms = llm_ttft_ms;
                }
                if let Some(slot) = kv_slot {
                    turn.kv_slot = Some(slot.to_string());
                }
                if kv_cached_tokens.is_some() {
                    turn.kv_cached_tokens = kv_cached_tokens;
                }
                if kv_prompt_tokens.is_some() {
                    turn.kv_prompt_tokens = kv_prompt_tokens;
                }
                DiskOp::Rewrite(turn.clone())
            } else {
                let mut turn = llm_turn(id, speech, source, decision_override, llm_ms, llm_ttft_ms);
                turn.kv_slot = kv_slot.map(str::to_string);
                turn.kv_cached_tokens = kv_cached_tokens;
                turn.kv_prompt_tokens = kv_prompt_tokens;
                let dropped_age = enforce_age(&mut turns, turn.ts_ms, policy);
                turns.push(turn.clone());
                let overflow = turns.len() > policy.max_turns;
                if overflow {
                    let drop = turns.len() - policy.max_turns;
                    turns.drain(0..drop);
                }
                if dropped_age > 0 || overflow {
                    DiskOp::Rewrite(turn)
                } else {
                    DiskOp::Append(turn)
                }
            }
        };
        match op {
            DiskOp::Rewrite(published) => {
                self.persist_latest_rewrite();
                self.publish(&published);
            }
            DiskOp::Append(published) => {
                self.persist_append(&published);
                self.publish(&published);
            }
        }
    }
}

fn enforce_age(turns: &mut Vec<ConversationTurn>, now: u64, policy: JournalRetention) -> usize {
    let Some(ttl) = policy.ttl_ms() else {
        return 0;
    };
    let before = turns.len();
    turns.retain(|item| now.saturating_sub(item.ts_ms) <= ttl);
    before - turns.len()
}

fn enforce_retention(turns: &mut Vec<ConversationTurn>, now: u64, policy: JournalRetention) -> usize {
    let mut removed = enforce_age(turns, now, policy);
    if turns.len() > policy.max_turns {
        let drop = turns.len() - policy.max_turns;
        turns.drain(0..drop);
        removed += drop;
    }
    removed
}

/// Builds the operator's journal line for one parse.
///
/// The journal is the local diagnostic view of this box: capped at 200 turns for 24 hours,
/// served only to read-scoped callers. It keeps the heard utterance, its replay tokens, and
/// the spoken answer, because the Conversations page, **Nochmal**, **Das war falsch**, and the
/// trainer's case export are unusable without them. Raw-text consent (D-20) still gates every
/// path that leaves the box: the support-bundle download (`bundle.rs`, `privacy.rs`), the
/// metrics, and the turns handed to the LLM trainer (`trainer_turns.rs`).
pub fn turn_from_outcome(outcome: &ParseOutcome, last_names: Vec<String>, preferred_area: Option<String>) -> ConversationTurn {
    let (confirm_prompt, candidate_id) = match &outcome.decision {
        ParseDecision::Confirm { prompt, candidate_id } => (Some(prompt.clone()), Some(candidate_id.clone())),
        ParseDecision::Clarify { prompt, .. } => (Some(prompt.clone()), None),
        _ => (None, None),
    };
    let reject_reason = match &outcome.decision {
        ParseDecision::Reject { reason } => Some(reject_reason_wire(reason).into()),
        _ => None,
    };
    let mut entity_ids: Vec<String> = Vec::new();
    let mut intent_name: Option<String> = None;
    let mut domain_name: Option<String> = None;
    let mut area_name: Option<String> = None;
    if let Some(plan) = &outcome.plan {
        if let Some(first) = plan.steps.first() {
            intent_name = Some(first.intent.name.clone());
            domain_name = first
                .intent
                .slot("domain")
                .or_else(|| first.intent.slot("entity_id").and_then(|id| id.split_once('.').map(|(d, _)| d)))
                .map(str::to_string);
            area_name = first.intent.slot("area").or_else(|| first.intent.slot("area_name")).map(str::to_string);
        }
        for step in &plan.steps {
            if let Some(id) = step.intent.slot("entity_id") {
                let id = id.trim();
                if !id.is_empty() && !entity_ids.iter().any(|existing| existing == id) && entity_ids.len() < 8 {
                    entity_ids.push(id.to_string());
                }
            }
        }
    }
    let parse_us: u64 = outcome.trace.stages.iter().map(|s| s.duration_us).sum();
    let decision = if outcome.briefing && matches!(outcome.decision, ParseDecision::Chat) {
        "chat_data_external"
    } else {
        decision_name(&outcome.decision)
    };
    ConversationTurn {
        conversation_id: outcome.conversation_id.clone(),
        ts_ms: now_ms(),
        text: Some(outcome.text.clone()),
        // Tokens rebuild the utterance for the replay button; exports redact them (D-20).
        tokens: replay_tokens(&outcome.text),
        decision: decision.into(),
        reject_reason,
        speech: outcome.speech.clone(),
        speech_source: None,
        refine_band: outcome.refine_band.map(band_name),
        confidence: outcome.confidence,
        briefing: outcome.briefing,
        evidence_kinds: outcome.evidence.iter().map(|item| item.kind.clone()).take(16).collect(),
        last_names,
        entity_ids,
        intent: intent_name,
        domain: domain_name,
        area: area_name,
        confirm_prompt,
        candidate_id,
        preferred_area,
        speaker_id: None,
        speaker_name: None,
        speaker_color: None,
        speaker_score: None,
        parse_us: (parse_us > 0).then_some(parse_us),
        llm_ms: None,
        llm_ttft_ms: None,
        tts_ms: None,
        tts_ttfb_ms: None,
        tts_synth_ms: None,
        kv_slot: None,
        kv_cached_tokens: None,
        kv_prompt_tokens: None,
        tool_calls: Vec::new(),
    }
}

fn band_name(band: RefineBand) -> String {
    match band {
        RefineBand::Status => "status".into(),
        RefineBand::Command => "command".into(),
        RefineBand::Prompt => "prompt".into(),
        RefineBand::Reject => "reject".into(),
    }
}

fn decision_name(decision: &ParseDecision) -> &'static str {
    match decision {
        ParseDecision::Execute => "execute",
        ParseDecision::Clarify { .. } => "clarify",
        ParseDecision::Confirm { .. } => "confirm",
        ParseDecision::Reject { .. } => "reject",
        ParseDecision::Chat => "chat",
        ParseDecision::Error { .. } => "error",
    }
}

fn reject_reason_wire(reason: &RejectReason) -> &'static str {
    match reason {
        RejectReason::EmptyInput => "empty_input",
        RejectReason::InvalidInput => "invalid_input",
        RejectReason::NoAction => "no_action",
        RejectReason::OutOfDomain => "out_of_domain",
        RejectReason::NoTarget => "no_target",
        RejectReason::Ambiguous => "ambiguous",
        RejectReason::Unsafe => "unsafe",
        RejectReason::Unsupported => "unsupported",
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn sanitize_conversation_id(raw: Option<&str>) -> Option<String> {
    let id = raw?.trim();
    if id.is_empty() || id.chars().count() > 128 || id.chars().any(char::is_control) {
        return None;
    }
    Some(id.to_string())
}

fn sanitize_journal_speech(raw: &str) -> Option<String> {
    let speech = raw.trim();
    if speech.is_empty() || speech.starts_with("KLAR_") || speech.chars().count() > 4096 {
        return None;
    }
    Some(speech.to_string())
}

fn llm_turn(
    conversation_id: String,
    speech: String,
    source: &str,
    decision_override: Option<&str>,
    llm_ms: Option<u64>,
    llm_ttft_ms: Option<u64>,
) -> ConversationTurn {
    ConversationTurn {
        conversation_id,
        ts_ms: now_ms(),
        text: None,
        tokens: Vec::new(),
        decision: decision_override.map(str::to_string).unwrap_or_else(|| if source == "chat" { "chat".into() } else { "execute".into() }),
        reject_reason: None,
        speech,
        speech_source: Some(source.to_string()),
        refine_band: None,
        confidence: 0.0,
        briefing: false,
        evidence_kinds: Vec::new(),
        last_names: Vec::new(),
        entity_ids: Vec::new(),
        intent: None,
        domain: None,
        area: None,
        confirm_prompt: None,
        candidate_id: None,
        preferred_area: None,
        speaker_id: None,
        speaker_name: None,
        speaker_color: None,
        speaker_score: None,
        parse_us: None,
        llm_ms,
        llm_ttft_ms,
        tts_ms: None,
        tts_ttfb_ms: None,
        tts_synth_ms: None,
        kv_slot: None,
        kv_cached_tokens: None,
        kv_prompt_tokens: None,
        tool_calls: Vec::new(),
    }
}

fn read_turns(dir: &FsPath, policy: JournalRetention) -> (Vec<ConversationTurn>, bool) {
    let raw = read_to_string_confined(dir, JOURNAL_FILE).unwrap_or_default();
    let now = now_ms();
    let mut turns: Vec<ConversationTurn> = raw.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
    let removed = enforce_retention(&mut turns, now, policy);
    (turns, removed > 0)
}

fn append_turn(dir: &FsPath, turn: &ConversationTurn) -> std::io::Result<()> {
    let mut line = serde_json::to_string(turn).unwrap_or_default();
    line.push('\n');
    append_confined(dir, JOURNAL_FILE, line.as_bytes())
}

fn rewrite_turns(dir: &FsPath, turns: &[ConversationTurn]) -> std::io::Result<()> {
    let mut body = String::new();
    for turn in turns {
        body.push_str(&serde_json::to_string(turn).unwrap_or_default());
        body.push('\n');
    }
    write_atomic_confined(dir, JOURNAL_FILE, body.as_bytes())
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v2/conversations", get(list_conversations).delete(delete_conversations))
        .route("/api/v2/conversations/page", get(page_conversations))
        .route("/api/v2/conversations/live", get(crate::io::journal_live::conversations_live))
        .route("/api/v2/conversations/{id}", get(get_conversation))
        .route("/api/v2/last-turn", get(last_turn))
}

#[derive(Deserialize)]
struct PageConversationsQuery {
    limit: Option<usize>,
    before_ms: Option<u64>,
    speaker_id: Option<String>,
    decision: Option<String>,
    q: Option<String>,
}

#[derive(Serialize)]
struct ConversationsPageOut {
    items: Vec<ConversationTurn>,
    total: usize,
    has_more: bool,
    next_before_ms: Option<u64>,
}

async fn page_conversations(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<PageConversationsQuery>,
) -> Result<Json<ConversationsPageOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let spk_filter = q.speaker_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let dec_filter = q.decision.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let text_filter = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_ascii_lowercase);

    let all = state.journal.list();
    let mut matching: Vec<ConversationTurn> = all
        .into_iter()
        .rev()
        .filter(|turn| {
            if let Some(spk) = spk_filter {
                let hit = turn.speaker_id.as_deref().is_some_and(|id| id.eq_ignore_ascii_case(spk))
                    || turn.speaker_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(spk));
                if !hit {
                    return false;
                }
            }
            if let Some(dec) = dec_filter {
                if turn.decision != dec {
                    return false;
                }
            }
            if let Some(ref needle) = text_filter {
                let in_text = turn.text.as_deref().unwrap_or("").to_ascii_lowercase().contains(needle);
                let in_speech = turn.speech.to_ascii_lowercase().contains(needle);
                let in_spk = turn.speaker_name.as_deref().unwrap_or("").to_ascii_lowercase().contains(needle);
                if !in_text && !in_speech && !in_spk {
                    return false;
                }
            }
            true
        })
        .collect();
    let total = matching.len();
    if let Some(before) = q.before_ms {
        matching.retain(|t| t.ts_ms < before);
    }
    let has_more = matching.len() > limit;
    matching.truncate(limit);
    let next_before_ms = if has_more { matching.last().map(|t| t.ts_ms) } else { None };
    Ok(Json(ConversationsPageOut { items: matching, total, has_more, next_before_ms }))
}

#[derive(Deserialize)]
struct DeleteConversationsQuery {
    #[serde(default)]
    all: bool,
    older_than_hours: Option<f64>,
    from_ms: Option<u64>,
    to_ms: Option<u64>,
}

async fn delete_conversations(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<DeleteConversationsQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err((StatusCode::UNAUTHORIZED, Json(json!({ "error": "unauthorized" }))));
    }
    let (deleted, remaining) = state
        .journal
        .delete_matching(q.all, q.older_than_hours, q.from_ms, q.to_ms)
        .map_err(|err| (StatusCode::BAD_REQUEST, Json(json!({ "error": err }))))?;
    Ok(Json(json!({ "deleted": deleted, "remaining": remaining })))
}

async fn list_conversations(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<Vec<ConversationTurn>>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(state.journal.list()))
}

async fn get_conversation(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Vec<ConversationTurn>>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if id.len() > 128 {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(Json(state.journal.by_id(&id)))
}

async fn last_turn(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<Option<ConversationTurn>>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(state.journal.list().into_iter().next_back()))
}

#[cfg(test)]
#[path = "conversations_tests.rs"]
mod tests;
