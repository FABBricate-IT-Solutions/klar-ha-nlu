//! Trainer chat streams through the engine LLM client, then runs tools with consent.

use super::apply::{dispatch, preview_write, write_summary};
use super::consent::{ConsentDecision, PendingWrite, TrainerConsentHub};
use super::{context_stub, load_context, TrainerPageContext, TrainerQuery};
use crate::io::auth::writes_allowed;
use crate::io::llm::json_event;
use crate::io::state::AppState;
use crate::llm::{
    chat_stream_turn, history_messages, is_write_tool, openai_tools_for, parse_text_tools, resolve_reply_choices, strip_lotse_marks,
    system_prompt, tool_allowed_for_layer, ChatEvent, ChatMessage, ChatRequest, CompletionTurn, LlmEndpoint, TrainerTurn,
    MAX_MESSAGE_CHARS,
};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::Json;
use serde::Deserialize;
use std::convert::Infallible;
use std::net::SocketAddr;
use tokio::sync::mpsc::{self, UnboundedSender};
use tokio_stream::wrappers::UnboundedReceiverStream;

const MAX_ROUNDS: usize = 8;
/// Keep tool payloads under half the message cap so a round with several tools still sanitizes.
const MAX_TOOL_RESULT_CHARS: usize = MAX_MESSAGE_CHARS / 2;

#[derive(Debug, Deserialize)]
pub struct TrainerChatIn {
    pub message: String,
    pub layer: Option<String>,
    pub language: Option<String>,
    #[serde(default)]
    pub history: Vec<TrainerTurn>,
    #[serde(default)]
    pub context: Option<TrainerPageContext>,
}

#[derive(Debug, Deserialize)]
pub struct TrainerConsentIn {
    pub call_id: Option<String>,
    pub decision: ConsentDecision,
}

pub async fn trainer_chat(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<TrainerChatIn>,
) -> Result<axum::response::Response, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.message.trim().is_empty() || body.message.chars().count() > 4000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let endpoint = state.llm.lock().await.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let ctx = load_context(&state, &TrainerQuery { layer: body.layer.clone(), language: body.language.clone() }).await?;
    let settings = state.settings.lock().await.clone();
    let stub = context_stub(&ctx, &settings.languages, body.context.as_ref());
    let layer = ctx.layer.clone();
    let reply_language = ctx.language.clone();
    let mut messages = vec![ChatMessage::new("system", system_prompt(&layer, &stub, &reply_language))];
    messages.extend(history_messages(&body.history).map_err(|_| StatusCode::BAD_REQUEST)?);
    messages.push(ChatMessage::new("user", body.message));
    let session = TrainerConsentHub::session_key(&state.token, peer, &headers);
    let (tx, rx) = mpsc::unbounded_channel::<Result<axum::response::sse::Event, Infallible>>();
    tokio::spawn(async move {
        run_loop(state, endpoint, session, layer, messages, tx, reply_language).await;
    });
    Ok(Sse::new(UnboundedReceiverStream::new(rx)).keep_alive(KeepAlive::default()).into_response())
}

pub async fn trainer_consent(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<TrainerConsentIn>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let key = TrainerConsentHub::session_key(&state.token, peer, &headers);
    let call_id = body.call_id.unwrap_or_default();
    state.trainer_consent.decide(&key, &call_id, body.decision).await.map_err(|_| StatusCode::NOT_FOUND)?;
    let (yolo, allowed) = state.trainer_consent.snapshot(&key).await;
    Ok(Json(serde_json::json!({ "ok": true, "yolo": yolo, "allowed": allowed })))
}

async fn run_loop(
    state: AppState,
    endpoint: LlmEndpoint,
    session: String,
    layer: String,
    mut messages: Vec<ChatMessage>,
    tx: UnboundedSender<Result<axum::response::sse::Event, Infallible>>,
    reply_language: String,
) {
    let (yolo, allowed) = state.trainer_consent.snapshot(&session).await;
    let _ = tx.send(Ok(json_event(&ChatEvent::Session { yolo, allowed })));
    for _ in 0..MAX_ROUNDS {
        if tx.is_closed() {
            state.trainer_consent.deny_pending(&session).await;
            return;
        }
        let request = ChatRequest {
            messages: messages.clone(),
            stream: Some(true),
            temperature: Some(0.2),
            max_tokens: Some(2048),
            tools: Some(openai_tools_for(&layer)),
            tool_choice: None,
        };
        let turn = match chat_stream_turn(&endpoint, request, |delta| {
            tx.send(Ok(json_event(&ChatEvent::Delta { text: delta.to_string() }))).is_ok()
        })
        .await
        {
            Ok(turn) => turn,
            Err(err) => {
                if tx.is_closed() {
                    state.trainer_consent.deny_pending(&session).await;
                    return;
                }
                let _ = tx.send(Ok(json_event(&ChatEvent::Error { message: err.to_string() })));
                return;
            }
        };
        if tx.is_closed() {
            state.trainer_consent.deny_pending(&session).await;
            return;
        }
        let (prose, calls) = merge_calls(turn);
        if calls.is_empty() {
            let choices = resolve_reply_choices(&endpoint, &prose, &reply_language).await;
            if !choices.is_empty() {
                let _ = tx.send(Ok(json_event(&ChatEvent::Choices { choices })));
            }
            let clean = strip_lotse_marks(&prose);
            let _ = tx.send(Ok(json_event(&ChatEvent::Done { text: clean })));
            return;
        }
        messages.push(ChatMessage::assistant_tools(prose, calls.clone()));
        for call in calls {
            if tx.is_closed() {
                state.trainer_consent.deny_pending(&session).await;
                return;
            }
            let result = handle_call(&state, &session, &layer, &tx, &call).await;
            messages.push(ChatMessage::tool(&call.id, result));
        }
    }
    let _ = tx.send(Ok(json_event(&ChatEvent::Done { text: String::new() })));
}

fn merge_calls(turn: CompletionTurn) -> (String, Vec<crate::llm::ToolCall>) {
    let (prose, text_calls) = parse_text_tools(&turn.text);
    let mut calls = turn.tool_calls;
    if calls.is_empty() {
        calls = text_calls;
    }
    (prose, calls)
}

pub(crate) fn clip_tool_result(raw: String) -> String {
    let count = raw.chars().count();
    if count <= MAX_TOOL_RESULT_CHARS {
        return raw;
    }
    let keep = MAX_TOOL_RESULT_CHARS.saturating_sub(96);
    let truncated: String = raw.chars().take(keep).collect();
    format!("{truncated}\n…truncated chars={count}; page with offset/limit")
}

async fn handle_call(
    state: &AppState,
    session: &str,
    layer: &str,
    tx: &UnboundedSender<Result<axum::response::sse::Event, Infallible>>,
    call: &crate::llm::ToolCall,
) -> String {
    let _ = tx.send(Ok(json_event(&ChatEvent::ToolCall {
        id: call.id.clone(),
        name: call.function.name.clone(),
        arguments: call.function.arguments.clone(),
    })));
    let out = clip_tool_result(run_call(state, session, layer, tx, call).await);
    let preview: String = out.chars().take(8000).collect();
    let _ = tx.send(Ok(json_event(&ChatEvent::Tool { tool: call.function.name.clone(), text: Some(preview), intent: None, slots: None })));
    out
}

async fn run_call(
    state: &AppState,
    session: &str,
    layer: &str,
    tx: &UnboundedSender<Result<axum::response::sse::Event, Infallible>>,
    call: &crate::llm::ToolCall,
) -> String {
    if !tool_allowed_for_layer(layer, &call.function.name) {
        return serde_json::json!({"error": "off-lane tool", "tool": call.function.name, "layer": layer}).to_string();
    }
    let args = serde_json::from_str(&call.function.arguments).unwrap_or(serde_json::json!({}));
    if !is_write_tool(&call.function.name) {
        return match dispatch(state, &call.function.name, &args).await {
            Ok(value) => value.to_string(),
            Err(err) => serde_json::json!({"error": err}).to_string(),
        };
    }
    let preview = match preview_write(state, &call.function.name, &args).await {
        Ok(value) => value,
        Err(err) => return serde_json::json!({"error": err}).to_string(),
    };
    if preview.get("ok") != Some(&serde_json::json!(true)) {
        return serde_json::json!({"error": "validate failed", "validate": preview}).to_string();
    }
    if !state.trainer_consent.allows(session, &call.function.name).await {
        let pending = PendingWrite {
            name: call.function.name.clone(),
            args: args.clone(),
            summary: write_summary(&call.function.name, &args),
            preview: preview.clone(),
        };
        let (call_id, rx) = state.trainer_consent.register(session, pending).await;
        let _ = tx.send(Ok(json_event(&ChatEvent::Consent {
            call_id: call_id.clone(),
            tool: call.function.name.clone(),
            summary: write_summary(&call.function.name, &args),
            validate: preview.clone(),
        })));
        let decision = state.trainer_consent.await_decision(session, &call_id, rx).await;
        match decision {
            ConsentDecision::Deny | ConsentDecision::AskAgain => return serde_json::json!({"error": "denied"}).to_string(),
            ConsentDecision::AllowOnce | ConsentDecision::Allow | ConsentDecision::Yolo => {}
        }
        let (yolo, allowed) = state.trainer_consent.snapshot(session).await;
        let _ = tx.send(Ok(json_event(&ChatEvent::Session { yolo, allowed })));
    }
    match dispatch(state, &call.function.name, &args).await {
        Ok(value) => value.to_string(),
        Err(err) => serde_json::json!({"error": err}).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::ToolCall;

    #[test]
    fn off_lane_write_is_named() {
        assert!(!tool_allowed_for_layer("match", "apply_house"));
        assert!(tool_allowed_for_layer("house", "apply_house"));
    }

    #[test]
    fn text_fallback_fills_empty_tool_calls() {
        let turn = CompletionTurn { text: "TRAINER_TOOL: list_gaps {}".into(), ..CompletionTurn::default() };
        let (prose, calls) = merge_calls(turn);
        assert!(prose.is_empty());
        assert_eq!(calls[0].function.name, "list_gaps");
        let native = merge_calls(CompletionTurn {
            text: "ok".into(),
            tool_calls: vec![ToolCall::function("c1", "get_entity", r#"{"entity_id":"light.x"}"#)],
            ..CompletionTurn::default()
        });
        assert_eq!(native.0, "ok");
        assert_eq!(native.1[0].id, "c1");
    }

    #[test]
    fn clip_tool_result_keeps_message_under_budget() {
        let huge = "x".repeat(MAX_MESSAGE_CHARS + 4_000);
        let clipped = clip_tool_result(huge);
        assert!(clipped.chars().count() <= MAX_TOOL_RESULT_CHARS);
        assert!(clipped.contains("truncated"));
        let ok = clip_tool_result("short".into());
        assert_eq!(ok, "short");
        let oversized = "y".repeat(MAX_MESSAGE_CHARS + 1);
        assert!(ChatRequest {
            messages: vec![ChatMessage::new("system", "s"), ChatMessage::new("user", "u"), ChatMessage::tool("c1", oversized),],
            stream: Some(true),
            temperature: Some(0.2),
            max_tokens: Some(128),
            tools: None,
            tool_choice: None,
        }
        .sanitize()
        .is_err());
        assert!(ChatRequest {
            messages: vec![ChatMessage::new("system", "s"), ChatMessage::new("user", "u"), ChatMessage::tool("c1", clipped),],
            stream: Some(true),
            temperature: Some(0.2),
            max_tokens: Some(128),
            tools: None,
            tool_choice: None,
        }
        .sanitize()
        .is_ok());
    }
}
