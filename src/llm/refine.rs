//! Assist refine: engine builds the prompt, runs the model, applies accept.

use super::client::{chat_stream_turn, chat_turn};
use super::endpoint::LlmEndpoint;
use super::refine_accept::{accept_refined, streams_refine_prefix};
use super::refine_prompt::{refine_input, refine_prompt_for, usable_extra};
use super::types::{ChatEvent, ChatMessage, ChatRequest, LlmError, TokenUsage, MAX_TOKENS_LIMIT};
use serde::{Deserialize, Serialize};

pub const MAX_SPEECH_CHARS: usize = 8192;
pub const MAX_EXTRA_CHARS: usize = 2048;
pub const REFINE_TEMPERATURE: f32 = 0.65;
pub const REFINE_MIN_TOKENS: u32 = 192;

#[derive(Debug, Clone, Deserialize)]
pub struct RefineRequest {
    pub speech: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub personality: String,
    #[serde(default)]
    pub extra_prompt: String,
    #[serde(default)]
    pub custom_voice: String,
    #[serde(default)]
    pub conversation_id: String,
    #[serde(default)]
    pub stream: Option<bool>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RefineOutcome {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub text: String,
    pub accepted: bool,
    #[serde(skip)]
    pub usage: Option<TokenUsage>,
}

impl RefineOutcome {
    pub fn done(text: String, accepted: bool) -> Self {
        Self { kind: "done", text, accepted, usage: None }
    }

    fn with_usage(mut self, usage: Option<TokenUsage>) -> Self {
        self.usage = usage;
        self
    }
}

impl RefineRequest {
    pub fn sanitize(self) -> Result<SanitizedRefine, LlmError> {
        let speech = self.speech.trim();
        if speech.is_empty() || speech.chars().count() > MAX_SPEECH_CHARS {
            return Err(LlmError::InvalidRequest("speech"));
        }
        if speech.chars().any(|ch| ch.is_control() && ch != '\n' && ch != '\t') {
            return Err(LlmError::InvalidRequest("speech"));
        }
        if self.extra_prompt.chars().count() > MAX_EXTRA_CHARS {
            return Err(LlmError::InvalidRequest("extra_prompt"));
        }
        if self.custom_voice.chars().count() > MAX_EXTRA_CHARS {
            return Err(LlmError::InvalidRequest("custom_voice"));
        }
        let language = self.language.trim();
        if language.is_empty() || language.chars().count() > 32 || language.chars().any(char::is_control) {
            return Err(LlmError::InvalidRequest("language"));
        }
        let personality = self.personality.trim();
        if personality.chars().count() > 32 || personality.chars().any(char::is_control) {
            return Err(LlmError::InvalidRequest("personality"));
        }
        Ok(SanitizedRefine {
            speech: speech.to_string(),
            language: language.to_string(),
            personality: personality.to_string(),
            extra_prompt: self.extra_prompt,
            custom_voice: self.custom_voice,
            stream: self.stream.unwrap_or(false),
        })
    }
}

#[derive(Debug, Clone)]
pub struct SanitizedRefine {
    pub speech: String,
    pub language: String,
    pub personality: String,
    pub extra_prompt: String,
    pub custom_voice: String,
    pub stream: bool,
}

pub async fn refine(endpoint: &LlmEndpoint, request: RefineRequest) -> Result<RefineOutcome, LlmError> {
    refine_on(endpoint, request, |_| {}).await
}

pub async fn refine_on<F>(endpoint: &LlmEndpoint, request: RefineRequest, mut on_event: F) -> Result<RefineOutcome, LlmError>
where
    F: FnMut(&ChatEvent),
{
    let body = request.sanitize()?;
    let chat_req = ChatRequest {
        messages: refine_messages(&body),
        stream: Some(body.stream),
        temperature: Some(REFINE_TEMPERATURE),
        max_tokens: Some(refine_max_tokens(&body.speech)),
        tools: None,
        tool_choice: None,
        // Keep speech refinement isolated in its own KV slot so it never evicts a person's multi-turn chat KV cache!
        kv_slot: Some(format!("refine:{}", body.personality)),
    };
    let turn = if body.stream {
        let mut acc = String::new();
        let mut released = 0usize;
        chat_stream_turn(endpoint, chat_req, |delta| {
            if delta.is_empty() {
                return true;
            }
            acc.push_str(delta);
            if streams_refine_prefix(&body.speech, &acc) && released < acc.len() {
                let piece = acc[released..].to_string();
                released = acc.len();
                on_event(&ChatEvent::Delta { text: piece });
            }
            true
        })
        .await?
    } else {
        chat_turn(endpoint, chat_req).await?
    };
    let out = match accept_refined(&body.speech, &turn.text) {
        Some(text) => RefineOutcome::done(text, true),
        None => RefineOutcome::done(body.speech, false),
    };
    Ok(out.with_usage(turn.usage))
}

/// Token budget for a rewrite. Accept allows up to `max(chars * 6, 280)`;
/// ~3 chars/token covers DE/EN. Short replies keep the old 192 floor.
pub fn refine_max_tokens(speech: &str) -> u32 {
    let accept_chars = (speech.chars().count() * 6).max(280);
    let tokens = u32::try_from(accept_chars / 3).unwrap_or(MAX_TOKENS_LIMIT);
    tokens.clamp(REFINE_MIN_TOKENS, MAX_TOKENS_LIMIT)
}

fn refine_messages(body: &SanitizedRefine) -> Vec<ChatMessage> {
    let mut messages = vec![ChatMessage::new("system", refine_prompt_for(&body.language, &body.personality, &body.custom_voice))];
    if usable_extra(&body.extra_prompt, &body.language) {
        messages.push(ChatMessage::new("user", body.extra_prompt.trim()));
    }
    messages.push(ChatMessage::new("user", refine_input(&body.speech)));
    messages
}

#[cfg(test)]
mod tests {
    use super::super::types::MAX_TOKENS_LIMIT;
    use super::*;

    #[test]
    fn rejects_overlong_speech() {
        let req = RefineRequest {
            speech: "x".repeat(MAX_SPEECH_CHARS + 1),
            language: "de".into(),
            personality: "butler".into(),
            extra_prompt: String::new(),
            custom_voice: String::new(),
            conversation_id: String::new(),
            stream: None,
        };
        assert!(req.sanitize().is_err());
    }

    #[test]
    fn accepts_typical_body() {
        let req = RefineRequest {
            speech: "Wohnzimmer Licht ist an.".into(),
            language: "de".into(),
            personality: "butler".into(),
            extra_prompt: String::new(),
            custom_voice: String::new(),
            conversation_id: "c1".into(),
            stream: Some(false),
        };
        let body = req.sanitize().unwrap();
        assert!(!body.stream);
        assert_eq!(body.language, "de");
    }

    #[test]
    fn extra_is_user_not_system() {
        let body = RefineRequest {
            speech: "Wohnzimmer Licht ist an.".into(),
            language: "de".into(),
            personality: "jarvis".into(),
            extra_prompt: "Ein oder zwei Sätze.".into(),
            custom_voice: String::new(),
            conversation_id: String::new(),
            stream: None,
        }
        .sanitize()
        .unwrap();
        let messages = refine_messages(&body);
        assert_eq!(messages[0].role, "system");
        assert!(messages[0].content.contains("Jarvis"));
        assert!(!messages[0].content.contains("Ein oder zwei Sätze."));
        assert_eq!(messages[1].role, "user");
        assert_eq!(messages[1].content, "Ein oder zwei Sätze.");
        assert_eq!(messages[2].role, "user");
        assert_eq!(messages[2].content, "Wohnzimmer Licht ist an.");
    }

    #[test]
    fn custom_voice_enters_system() {
        let body = RefineRequest {
            speech: "Wohnzimmer Licht ist an.".into(),
            language: "de".into(),
            personality: "custom".into(),
            extra_prompt: String::new(),
            custom_voice: "Stimme: knochentrocken.".into(),
            conversation_id: String::new(),
            stream: None,
        }
        .sanitize()
        .unwrap();
        let system = &refine_messages(&body)[0].content;
        assert!(system.contains("Stimme: knochentrocken."));
        assert!(system.contains("Keine Home-Assistant-Werkzeuge"));
        assert!(!system.contains("Butler"));
    }

    #[test]
    fn token_budget_scales_with_speech() {
        assert_eq!(refine_max_tokens("Licht ist an."), REFINE_MIN_TOKENS);
        let room = "x".repeat(200);
        let home = "x".repeat(2000);
        assert!(refine_max_tokens(&room) > REFINE_MIN_TOKENS);
        assert!(refine_max_tokens(&home) > refine_max_tokens(&room));
        assert_eq!(refine_max_tokens(&"x".repeat(MAX_SPEECH_CHARS)), MAX_TOKENS_LIMIT);
    }
}
