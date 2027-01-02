//! Live Voice-LLM latency & no-thinking verification probe.
//!
//! Runs a tiny bounded ping against the configured (or draft) endpoint so operators immediately see:
//! - round-trip latency and voice readiness grade (`instant` / `fast` / `slow` / `error`),
//! - whether the model leaked `<think>` tags (stripped by the no-thinking guard),
//! - whether the model fell into the `reasoning_content` empty-content trap (Gemma/Qwen thinking bug).

use super::client::LlmClient;
use super::endpoint::LlmEndpoint;
use super::types::{ChatMessage, ChatRequest, LlmError};
use serde::Serialize;
use std::time::Instant;

const INSTANT_MS: u64 = 600;
const FAST_MS: u64 = 1500;
const PROBE_MAX_TOKENS: u32 = 24;
const PREVIEW_CHARS: usize = 80;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VoiceGrade {
    Instant,
    Fast,
    Slow,
    Error,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ProbeOutcome {
    pub ok: bool,
    pub latency_ms: u64,
    pub voice_grade: VoiceGrade,
    pub model: String,
    pub provider: String,
    pub enable_thinking: bool,
    pub leaked_think_tag: bool,
    pub empty_reasoning_trap: bool,
    pub reply_preview: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub fn grade_latency(latency_ms: u64) -> VoiceGrade {
    if latency_ms < INSTANT_MS {
        VoiceGrade::Instant
    } else if latency_ms < FAST_MS {
        VoiceGrade::Fast
    } else {
        VoiceGrade::Slow
    }
}

/// Probe the given endpoint with a tiny 1-word voice ping.
pub async fn probe_endpoint(endpoint: &LlmEndpoint) -> ProbeOutcome {
    let started = Instant::now();
    let request = ChatRequest {
        messages: vec![ChatMessage::new("system", "Voice latency check. Reply with OK."), ChatMessage::new("user", "ping")],
        stream: Some(false),
        temperature: Some(0.0),
        max_tokens: Some(PROBE_MAX_TOKENS),
        tools: None,
        tool_choice: None,
        kv_slot: Some("bench:probe".into()),
    };

    let client = match LlmClient::new(endpoint.clone()) {
        Ok(client) => client,
        Err(err) => return failed(endpoint, started, err),
    };

    match client.complete_turn(request).await {
        Ok(turn) => {
            let latency_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
            let preview: String = turn.text.trim().chars().take(PREVIEW_CHARS).collect();
            ProbeOutcome {
                ok: true,
                latency_ms,
                voice_grade: grade_latency(latency_ms),
                model: endpoint.model.clone(),
                provider: endpoint.provider.as_str().to_string(),
                enable_thinking: endpoint.enable_thinking,
                leaked_think_tag: turn.leaked_think_tag,
                empty_reasoning_trap: false,
                reply_preview: preview,
                error: None,
            }
        }
        Err(err) => failed(endpoint, started, err),
    }
}

fn failed(endpoint: &LlmEndpoint, started: Instant, err: LlmError) -> ProbeOutcome {
    let latency_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
    let empty_reasoning_trap = matches!(err, LlmError::ThinkingTrap);
    ProbeOutcome {
        ok: false,
        latency_ms,
        voice_grade: VoiceGrade::Error,
        model: endpoint.model.clone(),
        provider: endpoint.provider.as_str().to_string(),
        enable_thinking: endpoint.enable_thinking,
        leaked_think_tag: false,
        empty_reasoning_trap,
        reply_preview: String::new(),
        error: Some(err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::post;
    use axum::{Json, Router};
    use serde_json::{json, Value};
    use tokio::net::TcpListener;

    async fn mock_server(payload: Value) -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let app = Router::new().route(
                "/v1/chat/completions",
                post(move || {
                    let payload = payload.clone();
                    async move { Json(payload) }
                }),
            );
            axum::serve(listener, app).await.unwrap();
        });
        (format!("http://{addr}/v1"), handle)
    }

    #[tokio::test]
    async fn reports_instant_grade_for_clean_fast_reply() {
        let (base, handle) = mock_server(json!({"choices":[{"message":{"role":"assistant","content":"OK"}}]})).await;
        let ep = LlmEndpoint::from_parts(&base, "", "qwen3:4b").unwrap();
        let out = probe_endpoint(&ep).await;
        assert!(out.ok);
        assert_eq!(out.voice_grade, VoiceGrade::Instant);
        assert_eq!(out.reply_preview, "OK");
        assert!(!out.leaked_think_tag);
        assert!(!out.empty_reasoning_trap);
        handle.abort();
    }

    #[tokio::test]
    async fn flags_and_strips_leaked_think_tags() {
        let (base, handle) = mock_server(json!({"choices":[{"message":{"role":"assistant","content":"<think>check</think>\nOK"}}]})).await;
        let ep = LlmEndpoint::from_parts(&base, "", "qwen3:4b").unwrap();
        let out = probe_endpoint(&ep).await;
        assert!(out.ok);
        assert!(out.leaked_think_tag);
        assert_eq!(out.reply_preview, "OK");
        handle.abort();
    }

    #[tokio::test]
    async fn detects_empty_content_reasoning_trap() {
        let (base, handle) = mock_server(json!({
            "choices":[{"message":{"role":"assistant","content":"","reasoning_content":"Thinking about ping..."}}]
        }))
        .await;
        let ep = LlmEndpoint::from_parts(&base, "", "gemma-3-4b").unwrap();
        let out = probe_endpoint(&ep).await;
        assert!(!out.ok);
        assert_eq!(out.voice_grade, VoiceGrade::Error);
        assert!(out.empty_reasoning_trap);
        assert!(out.error.as_deref().unwrap_or("").contains("reasoning_content"));
        handle.abort();
    }
}
