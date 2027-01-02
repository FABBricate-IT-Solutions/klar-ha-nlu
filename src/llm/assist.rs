//! Assist product LLM: engine owns prompts, RAG protocol, and yarn canned replies.

use super::assist_prompt::{system_for, with_personality, AssistKind};
use super::assist_rag::{
    declared_tool_names, extract_textual_tool_calls, holds_klar_tool_prefix, holds_textual_tool_prefix, parse_tool_reply, KlarTool,
};
use super::assist_yarn::{yarn_asks_permission, yarn_canned, yarn_nudge};
use super::client::chat;
use super::endpoint::LlmEndpoint;
use super::refine_prompt::{assist_voice_prompt_for, language_lock, usable_extra};
use super::types::{ChatEvent, ChatMessage, ChatRequest, CompletionTurn, LlmError, TokenUsage, ToolCall};
use serde::Deserialize;

pub const ASSIST_TEMPERATURE: f32 = 0.65;
pub const ASSIST_MAX_TOKENS: u32 = 2048;
pub const MAX_TEXT_CHARS: usize = 4096;
pub const MAX_EXTRA_CHARS: usize = 2048;
pub const MAX_SYSTEM_PROMPT_CHARS: usize = 8000;
pub const MAX_FACTS: usize = 16;
pub const MAX_HISTORY: usize = 10;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AssistRequest {
    pub text: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub personality: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub allow_tools: bool,
    #[serde(default)]
    pub nlu_rag: bool,
    #[serde(default)]
    pub retrieval: Option<serde_json::Value>,
    #[serde(default)]
    pub facts: Option<AssistFacts>,
    #[serde(default)]
    pub history: Vec<(String, String)>,
    #[serde(default)]
    pub extra_system: Option<String>,
    #[serde(default)]
    pub extra_prompt: Option<String>,
    #[serde(default)]
    pub custom_voice: Option<String>,
    /// Replaces voice, rules and language lock. The task text (tools, facts, history) stays.
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub conversation_id: String,
    #[serde(default)]
    pub speaker_id: Option<String>,
    #[serde(default)]
    pub kv_slot: Option<String>,
    #[serde(default)]
    pub stream: Option<bool>,
    #[serde(default)]
    pub tools: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub tool_messages: Vec<ChatMessage>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum AssistFacts {
    Text(String),
    Lines(Vec<String>),
}

impl AssistFacts {
    fn lines(&self) -> Vec<String> {
        match self {
            Self::Text(text) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    Vec::new()
                } else {
                    vec![trimmed.to_string()]
                }
            }
            Self::Lines(lines) => {
                lines.iter().map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).take(MAX_FACTS).collect()
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct AssistOutcome {
    pub text: String,
    pub tool: Option<KlarTool>,
    pub tool_calls: Vec<ToolCall>,
    pub events: Vec<ChatEvent>,
    pub usage: Option<TokenUsage>,
    pub kv_slot: Option<String>,
    pub kv_cached_tokens: Option<usize>,
    pub kv_prompt_tokens: Option<usize>,
}

struct SanitizedAssist {
    text: String,
    language: String,
    personality: String,
    kind: AssistKind,
    allow_tools: bool,
    nlu_rag: bool,
    retrieval: Option<serde_json::Value>,
    facts: Vec<String>,
    history: Vec<(String, String)>,
    extra_system: String,
    extra_prompt: String,
    custom_voice: String,
    system_prompt: String,
    kv_slot: Option<String>,
    stream: bool,
    tools: Option<Vec<serde_json::Value>>,
    tool_messages: Vec<ChatMessage>,
}

impl AssistRequest {
    fn sanitize(self) -> Result<SanitizedAssist, LlmError> {
        let text = self.text.trim();
        if text.is_empty() || text.chars().count() > MAX_TEXT_CHARS {
            return Err(LlmError::InvalidRequest("text"));
        }
        if text.chars().any(|ch| ch.is_control() && ch != '\n' && ch != '\t') {
            return Err(LlmError::InvalidRequest("text"));
        }
        let language = self.language.trim();
        if language.is_empty() || language.chars().count() > 32 || language.chars().any(char::is_control) {
            return Err(LlmError::InvalidRequest("language"));
        }
        let personality = self.personality.trim();
        if personality.chars().count() > 32 || personality.chars().any(char::is_control) {
            return Err(LlmError::InvalidRequest("personality"));
        }
        let kind = AssistKind::parse(&self.kind).map_err(LlmError::InvalidRequest)?;
        let extra_system = self.extra_system.unwrap_or_default();
        if extra_system.chars().count() > MAX_EXTRA_CHARS {
            return Err(LlmError::InvalidRequest("extra_system"));
        }
        let extra_prompt = self.extra_prompt.unwrap_or_default();
        if extra_prompt.chars().count() > MAX_EXTRA_CHARS {
            return Err(LlmError::InvalidRequest("extra_prompt"));
        }
        let custom_voice = self.custom_voice.unwrap_or_default();
        if custom_voice.chars().count() > MAX_EXTRA_CHARS {
            return Err(LlmError::InvalidRequest("custom_voice"));
        }
        let system_prompt = self.system_prompt.unwrap_or_default();
        if system_prompt.chars().count() > MAX_SYSTEM_PROMPT_CHARS {
            return Err(LlmError::InvalidRequest("system_prompt"));
        }
        let mut facts = self.facts.map(|facts| facts.lines()).unwrap_or_default();
        facts.truncate(MAX_FACTS);
        let mut history = self.history;
        if history.len() > MAX_HISTORY {
            let drop = history.len() - MAX_HISTORY;
            history.drain(0..drop);
        }
        let kv_slot = self
            .kv_slot
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 96 && !s.chars().any(char::is_control))
            .map(str::to_string);
        Ok(SanitizedAssist {
            text: text.to_string(),
            language: language.to_string(),
            personality: personality.to_string(),
            kind,
            allow_tools: self.allow_tools,
            nlu_rag: self.nlu_rag,
            retrieval: self.retrieval,
            facts,
            history,
            extra_system,
            extra_prompt,
            custom_voice,
            system_prompt,
            kv_slot,
            stream: self.stream.unwrap_or(true),
            tools: kept_tools(self.nlu_rag, self.allow_tools, self.tools),
            tool_messages: if self.allow_tools { self.tool_messages } else { Vec::new() },
        })
    }
}

impl SanitizedAssist {
    fn resolved_kind(&self) -> AssistKind {
        self.kind.resolve(&self.text, self.nlu_rag)
    }

    fn system_prompt(&self) -> String {
        let kind = self.resolved_kind();
        let extra = if self.extra_system.trim().is_empty() { None } else { Some(self.extra_system.as_str()) };
        // Keep the system prompt static per person across follow-up turns! History is emitted as
        // real alternating user/assistant messages in `chat_messages()` so prefix KV caches hit >90%.
        let mut base = system_for(&self.language, kind, &self.text, extra, self.allow_tools, self.retrieval.as_ref(), &self.facts);
        let own = self.system_prompt.trim();
        let voice = if own.is_empty() {
            assist_voice_prompt_for(&self.language, &self.personality, &self.custom_voice)
        } else {
            // The operator decides the language too, so the task text drops its lock.
            base = base.replace(&language_lock(&self.language), "").trim().to_string();
            own.to_string()
        };
        let mut prompt = with_personality(&base, &voice);
        if self.uses_ha_tools() {
            prompt = format!(
                "{prompt}\n\nKlar already parsed device commands. Tools are for live context and leftovers. Use tool names exactly as provided."
            );
        }
        prompt
    }

    fn uses_ha_tools(&self) -> bool {
        self.allow_tools && self.tools.as_ref().is_some_and(|tools| !tools.is_empty())
    }

    fn user_text(&self) -> String {
        if self.resolved_kind() == AssistKind::Calendar {
            super::assist_prompt::calendar_readback(&self.language, &self.facts.join("\n"))
        } else {
            self.text.clone()
        }
    }
}

pub async fn assist(endpoint: &LlmEndpoint, request: AssistRequest) -> Result<AssistOutcome, LlmError> {
    assist_on(endpoint, request, |_| {}).await
}

pub async fn assist_on<F>(endpoint: &LlmEndpoint, request: AssistRequest, mut on_event: F) -> Result<AssistOutcome, LlmError>
where
    F: FnMut(&ChatEvent),
{
    let body = request.sanitize()?;
    let kind = body.resolved_kind();
    let system = body.system_prompt();
    let asked = body.user_text();
    let stream = body.stream;
    if stream {
        return complete_stream(endpoint, &body, &system, &asked, &mut on_event).await;
    }
    let mut turn = complete_turn(endpoint, &body, &system, &asked).await?;
    if kind == AssistKind::Yarn && yarn_asks_permission(&turn.text) {
        let nudged = yarn_nudge(&body.language, &system);
        turn.text = complete(endpoint, chat_body(&body, &nudged, &asked, false)).await.unwrap_or(turn.text);
        if yarn_asks_permission(&turn.text) {
            turn.text = yarn_canned(&body.language, &body.text);
            turn.tool_calls.clear();
        }
    }
    if kind == AssistKind::Rag || body.nlu_rag {
        if let Some(tool) = parse_tool_reply(&turn.text) {
            return Ok(emit_outcome(
                AssistOutcome {
                    text: tool.spoken_line(),
                    tool: Some(tool.clone()),
                    tool_calls: Vec::new(),
                    events: vec![tool.event(), ChatEvent::Done { text: String::new() }],
                    usage: turn.usage.clone(),
                    kv_slot: turn.kv_slot.clone(),
                    kv_cached_tokens: turn.kv_cached_tokens,
                    kv_prompt_tokens: turn.kv_prompt_tokens,
                },
                &mut on_event,
            ));
        }
        if holds_klar_tool_prefix(turn.text.trim_start()) && parse_tool_reply(&turn.text).is_none() {
            turn.text = String::new();
        }
    }
    if turn.tool_calls.is_empty() && body.uses_ha_tools() {
        let names = declared_tool_names(body.tools.as_deref());
        let recovered = extract_textual_tool_calls(&turn.text, &names);
        if !recovered.is_empty() {
            turn.tool_calls = recovered;
            turn.text.clear();
        }
    }
    if turn.tool_calls.is_empty() {
        let stripped = strip_speaker_role_prefix(&turn.text);
        if stripped.len() != turn.text.len() {
            turn.text = stripped.to_string();
        }
    }
    Ok(emit_outcome(outcome_from_turn(turn, false), &mut on_event))
}

fn emit_outcome<F: FnMut(&ChatEvent)>(out: AssistOutcome, on_event: &mut F) -> AssistOutcome {
    for event in &out.events {
        on_event(event);
    }
    out
}

fn chat_messages(body: &SanitizedAssist, system: &str, user: &str) -> Vec<ChatMessage> {
    let mut messages = Vec::with_capacity(2 + body.history.len() * 2 + body.tool_messages.len());
    messages.push(ChatMessage::new("system", system));
    if usable_extra(&body.extra_prompt, &body.language) {
        messages.push(ChatMessage::new("user", body.extra_prompt.trim()));
    }
    if body.resolved_kind() != AssistKind::Yarn {
        // Emit prior turns as real alternating user/assistant messages so the KV prefix stays
        // 100% stable across follow-up turns for this person!
        for (past_user, past_assistant) in &body.history {
            let u = past_user.trim();
            let a = past_assistant.trim();
            if !u.is_empty() {
                messages.push(ChatMessage::new("user", u));
            }
            if !a.is_empty() {
                messages.push(ChatMessage::new("assistant", a));
            }
        }
    }
    messages.push(ChatMessage::new("user", user));
    messages.extend(body.tool_messages.iter().cloned());
    messages
}

fn chat_body(body: &SanitizedAssist, system: &str, user: &str, stream: bool) -> ChatRequest {
    ChatRequest {
        messages: chat_messages(body, system, user),
        stream: Some(stream),
        temperature: Some(ASSIST_TEMPERATURE),
        max_tokens: Some(ASSIST_MAX_TOKENS),
        tools: if body.uses_ha_tools() { body.tools.clone() } else { None },
        tool_choice: None,
        kv_slot: body.kv_slot.clone(),
    }
}

fn outcome_from_turn(turn: CompletionTurn, streamed: bool) -> AssistOutcome {
    let mut events = Vec::new();
    if !streamed && !turn.text.is_empty() {
        events.push(ChatEvent::Delta { text: turn.text.clone() });
    }
    for call in &turn.tool_calls {
        events.push(ChatEvent::ToolCall {
            id: call.id.clone(),
            name: call.function.name.clone(),
            arguments: call.function.arguments.clone(),
        });
    }
    events.push(ChatEvent::Done { text: turn.text.clone() });
    AssistOutcome {
        text: turn.text,
        tool: None,
        tool_calls: turn.tool_calls,
        events,
        usage: turn.usage,
        kv_slot: turn.kv_slot,
        kv_cached_tokens: turn.kv_cached_tokens,
        kv_prompt_tokens: turn.kv_prompt_tokens,
    }
}

async fn complete(endpoint: &LlmEndpoint, request: ChatRequest) -> Result<String, LlmError> {
    chat(endpoint, request).await
}

async fn complete_turn(endpoint: &LlmEndpoint, body: &SanitizedAssist, system: &str, user: &str) -> Result<CompletionTurn, LlmError> {
    super::client::chat_turn(endpoint, chat_body(body, system, user, false)).await
}

async fn complete_stream<F>(
    endpoint: &LlmEndpoint,
    body: &SanitizedAssist,
    system: &str,
    user: &str,
    on_event: &mut F,
) -> Result<AssistOutcome, LlmError>
where
    F: FnMut(&ChatEvent),
{
    let kind = body.resolved_kind();
    let rag = kind == AssistKind::Rag || body.nlu_rag;
    let yarn = kind == AssistKind::Yarn;
    let tool_names = if body.uses_ha_tools() { declared_tool_names(body.tools.as_deref()) } else { Vec::new() };
    let mut events = Vec::new();
    let mut acc = String::new();
    let mut released = 0usize;
    let mut turn = super::client::chat_stream_turn(endpoint, chat_body(body, system, user, true), |delta| {
        if delta.is_empty() {
            return true;
        }
        acc.push_str(delta);
        if let Some(piece) = flush_assist_delta(rag, yarn, &tool_names, &acc, &mut released) {
            let event = ChatEvent::Delta { text: piece };
            on_event(&event);
            events.push(event);
        }
        true
    })
    .await?;
    if yarn && yarn_asks_permission(&turn.text) {
        let nudged = yarn_nudge(&body.language, system);
        turn.text = complete(endpoint, chat_body(body, &nudged, user, false)).await.unwrap_or(turn.text);
        if yarn_asks_permission(&turn.text) {
            turn.text = yarn_canned(&body.language, &body.text);
            turn.tool_calls.clear();
        }
        if released == 0 && !turn.text.is_empty() {
            let event = ChatEvent::Delta { text: turn.text.clone() };
            on_event(&event);
            events.push(event);
        }
    }
    if rag {
        if let Some(tool) = parse_tool_reply(&turn.text) {
            return Ok(emit_streamed_tool(tool, on_event, events, turn.usage, turn.kv_slot, turn.kv_cached_tokens, turn.kv_prompt_tokens));
        }
        if holds_klar_tool_prefix(turn.text.trim_start()) && parse_tool_reply(&turn.text).is_none() {
            turn.text = String::new();
        }
    }
    if turn.tool_calls.is_empty() && !tool_names.is_empty() {
        let recovered = extract_textual_tool_calls(&turn.text, &tool_names);
        if !recovered.is_empty() {
            turn.tool_calls = recovered;
            turn.text.clear();
        }
    }
    if turn.tool_calls.is_empty() && !turn.text.is_empty() {
        let cleaned = strip_speaker_role_prefix(&turn.text);
        if cleaned.len() != turn.text.len() {
            let trimmed_bytes = turn.text.len() - cleaned.len();
            turn.text = cleaned.to_string();
            released = released.saturating_sub(trimmed_bytes);
        }
    }
    if released < turn.text.len() && !turn.text.is_empty() {
        let piece = turn.text[released..].to_string();
        let event = ChatEvent::Delta { text: piece };
        on_event(&event);
        events.push(event);
    }
    for call in &turn.tool_calls {
        let event =
            ChatEvent::ToolCall { id: call.id.clone(), name: call.function.name.clone(), arguments: call.function.arguments.clone() };
        on_event(&event);
        events.push(event);
    }
    let done = ChatEvent::Done { text: turn.text.clone() };
    on_event(&done);
    events.push(done);
    Ok(AssistOutcome {
        text: turn.text,
        tool: None,
        tool_calls: turn.tool_calls,
        events,
        usage: turn.usage,
        kv_slot: turn.kv_slot,
        kv_cached_tokens: turn.kv_cached_tokens,
        kv_prompt_tokens: turn.kv_prompt_tokens,
    })
}

const ROLE_PREFIXES: &[&str] = &["jarvis:", "butler:", "klar:", "assistent:", "assistant:", "gollum:", "pirat:"];

/// Hold back the very first few bytes while they could be a leaked role prefix like `"Jarvis: "`.
fn holds_speaker_role_prefix(acc: &str) -> bool {
    let s = acc.trim_start();
    if s.is_empty() {
        return true;
    }
    let lower = s.to_ascii_lowercase();
    ROLE_PREFIXES.iter().any(|p| p.starts_with(&lower))
}

/// Strip a leaked leading role prefix (`"Jarvis: Warum..."` -> `"Warum..."`) so TTS never reads it aloud.
pub(crate) fn strip_speaker_role_prefix(text: &str) -> &str {
    let s = text.trim_start();
    let lower = s.to_ascii_lowercase();
    for p in ROLE_PREFIXES {
        if lower.starts_with(p) {
            return s[p.len()..].trim_start();
        }
    }
    text
}

fn flush_assist_delta(rag: bool, yarn: bool, tool_names: &[String], acc: &str, released: &mut usize) -> Option<String> {
    if rag && (parse_tool_reply(acc).is_some() || holds_klar_tool_prefix(acc)) {
        return None;
    }
    if !tool_names.is_empty() && holds_textual_tool_prefix(acc, tool_names) {
        return None;
    }
    if *released == 0 && holds_speaker_role_prefix(acc) {
        return None;
    }
    if yarn && yarn_asks_permission(acc) {
        return None;
    }
    if *released == 0 {
        let cleaned = strip_speaker_role_prefix(acc);
        if cleaned.len() != acc.len() {
            let skip = acc.len() - cleaned.len();
            *released = skip;
        }
    }
    if *released >= acc.len() {
        return None;
    }
    let piece = acc[*released..].to_string();
    *released = acc.len();
    if piece.is_empty() {
        None
    } else {
        Some(piece)
    }
}

fn emit_streamed_tool<F: FnMut(&ChatEvent)>(
    tool: KlarTool,
    on_event: &mut F,
    mut events: Vec<ChatEvent>,
    usage: Option<TokenUsage>,
    kv_slot: Option<String>,
    kv_cached_tokens: Option<usize>,
    kv_prompt_tokens: Option<usize>,
) -> AssistOutcome {
    let event = tool.event();
    on_event(&event);
    events.push(event);
    let done = ChatEvent::Done { text: String::new() };
    on_event(&done);
    events.push(done);
    AssistOutcome {
        text: tool.spoken_line(),
        tool: Some(tool),
        tool_calls: Vec::new(),
        events,
        usage,
        kv_slot,
        kv_cached_tokens,
        kv_prompt_tokens,
    }
}

fn kept_tools(nlu_rag: bool, allow_tools: bool, tools: Option<Vec<serde_json::Value>>) -> Option<Vec<serde_json::Value>> {
    if !allow_tools {
        return None;
    }
    let tools = tools?;
    if !nlu_rag {
        return Some(tools);
    }
    let kept: Vec<_> = tools.into_iter().filter(is_klar_chat_tool).collect();
    if kept.is_empty() {
        None
    } else {
        Some(kept)
    }
}

fn is_klar_chat_tool(tool: &serde_json::Value) -> bool {
    tool.pointer("/function/name").and_then(|name| name.as_str()).is_some_and(|name| name.starts_with("klar."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_and_resolves_yarn() {
        let req = AssistRequest {
            text: "erzähl einen Witz".into(),
            language: "de".into(),
            personality: "butler".into(),
            kind: "auto".into(),
            stream: Some(true),
            ..AssistRequest::default()
        };
        let body = req.sanitize().unwrap();
        assert_eq!(body.resolved_kind(), AssistKind::Yarn);
        let system = body.system_prompt();
        assert!(system.contains("Witz"));
        assert!(system.contains("Stimme:") || system.contains("Voice:"));
        assert!(!system.contains("KLAR_PARSE:"));
        assert!(!system.contains("Ein oder zwei Sätze."));
        let with_extra = AssistRequest { extra_prompt: Some("Ein oder zwei Sätze.".into()), ..req_yarn() }.sanitize().unwrap();
        assert!(!with_extra.system_prompt().contains("Ein oder zwei Sätze."));
        let messages = chat_messages(&with_extra, &with_extra.system_prompt(), "hi");
        assert_eq!(messages[1].role, "user");
        assert_eq!(messages[1].content, "Ein oder zwei Sätze.");
    }

    #[test]
    fn history_uses_real_alternating_turns_so_system_prompt_stays_kv_cacheable() {
        let req1 = AssistRequest {
            text: "Wer ist Kanzler?".into(),
            language: "de".into(),
            personality: "default".into(),
            kind: "chat".into(),
            kv_slot: Some("person:lars".into()),
            ..AssistRequest::default()
        }
        .sanitize()
        .unwrap();
        let req2 = AssistRequest {
            text: "Wie alt ist er?".into(),
            language: "de".into(),
            personality: "default".into(),
            kind: "chat".into(),
            kv_slot: Some("person:lars".into()),
            history: vec![("Wer ist Kanzler?".into(), "Friedrich Merz.".into())],
            ..AssistRequest::default()
        }
        .sanitize()
        .unwrap();
        assert_eq!(req1.system_prompt(), req2.system_prompt(), "system prompt must remain identical across follow-ups for KV cache hit");
        let msgs2 = chat_messages(&req2, &req2.system_prompt(), &req2.user_text());
        assert_eq!(msgs2.len(), 4);
        assert_eq!(msgs2[0].role, "system");
        assert_eq!(msgs2[1].role, "user");
        assert_eq!(msgs2[1].content, "Wer ist Kanzler?");
        assert_eq!(msgs2[2].role, "assistant");
        assert_eq!(msgs2[2].content, "Friedrich Merz.");
        assert_eq!(msgs2[3].role, "user");
        assert_eq!(msgs2[3].content, "Wie alt ist er?");
    }

    fn req_yarn() -> AssistRequest {
        AssistRequest {
            text: "erzähl einen Witz".into(),
            language: "de".into(),
            personality: "butler".into(),
            kind: "auto".into(),
            stream: Some(true),
            ..AssistRequest::default()
        }
    }

    #[test]
    fn own_system_prompt_replaces_the_voice_but_not_the_task() {
        let own = AssistRequest { system_prompt: Some("Du bist Opa Heinz.".into()), kind: "chat".into(), ..req_yarn() };
        let system = own.sanitize().unwrap().system_prompt();
        assert!(system.starts_with("Du bist Opa Heinz."), "{system}");
        assert!(!system.contains("Stimme:"), "{system}");
        assert!(!system.contains("nur auf Deutsch"), "{system}");
        assert!(system.contains("Steuere keine Geräte"), "{system}");
        let blank = AssistRequest { system_prompt: Some("  ".into()), ..req_yarn() }.sanitize().unwrap().system_prompt();
        assert_eq!(blank, req_yarn().sanitize().unwrap().system_prompt());
        let long = AssistRequest { system_prompt: Some("x".repeat(MAX_SYSTEM_PROMPT_CHARS + 1)), ..req_yarn() };
        assert!(long.sanitize().is_err());
    }

    #[test]
    fn rejects_unknown_kind() {
        let req = AssistRequest {
            text: "hi".into(),
            language: "en".into(),
            personality: "default".into(),
            kind: "nope".into(),
            ..AssistRequest::default()
        };
        assert!(req.sanitize().is_err());
    }

    #[test]
    fn nlu_rag_drops_ha_tools() {
        let req = AssistRequest {
            text: "licht an".into(),
            language: "de".into(),
            personality: "default".into(),
            kind: "rag".into(),
            allow_tools: true,
            nlu_rag: true,
            stream: Some(false),
            tools: Some(vec![serde_json::json!({"type":"function","function":{"name":"intent__HassTurnOn"}})]),
            ..AssistRequest::default()
        };
        let body = req.sanitize().unwrap();
        assert!(body.tools.is_none());
        assert!(!body.uses_ha_tools());
        assert!(!body.system_prompt().contains("intent__HassTurnOn"));
        assert!(!body.system_prompt().contains("HassTurnOn"));
    }

    #[test]
    fn nlu_rag_keeps_klar_chat_tools() {
        let req = AssistRequest {
            text: "wie gross ist amerika".into(),
            language: "de".into(),
            personality: "default".into(),
            kind: "auto".into(),
            allow_tools: true,
            nlu_rag: true,
            stream: Some(false),
            tools: Some(vec![
                serde_json::json!({"type":"function","function":{"name":"intent__HassTurnOn"}}),
                serde_json::json!({"type":"function","function":{"name":"klar.lookup"}}),
            ]),
            ..AssistRequest::default()
        };
        let body = req.sanitize().unwrap();
        let tools = body.tools.as_ref().expect("klar chat tools stay available with nlu_rag");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0]["function"]["name"], "klar.lookup");
        assert!(body.uses_ha_tools());
        let prompt = body.system_prompt();
        assert!(!prompt.contains("Ist die Vorlage eine Frage"), "{prompt}");
        assert!(!prompt.contains("Keine Home-Assistant-Werkzeuge"), "{prompt}");
        assert!(!prompt.contains('→'), "{prompt}");
    }
}
