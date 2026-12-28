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
    let user_prompt = messages.iter().rev().find(|m| m.role == "user").map(|m| m.content.clone()).unwrap_or_default();
    let prev_assistant = messages.iter().rev().find(|m| m.role == "assistant").map(|m| m.content.clone()).unwrap_or_default();
    let prior_user_prompts: Vec<String> = messages.iter().filter(|m| m.role == "user").map(|m| m.content.clone()).collect();
    let (yolo, allowed) = state.trainer_consent.snapshot(&session).await;
    let _ = tx.send(Ok(json_event(&ChatEvent::Session { yolo, allowed })));
    let mut used_tools = false;
    let mut nudged = false;
    let mut pre_nudge_clean = String::new();
    let mut outcome = ToolOutcome::default();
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
        let mut filter = LotseStreamFilter::default();
        let turn = match chat_stream_turn(&endpoint, request, |delta| {
            let visible = filter.push(delta);
            if visible.is_empty() {
                true
            } else {
                tx.send(Ok(json_event(&ChatEvent::Delta { text: visible }))).is_ok()
            }
        })
        .await
        {
            Ok(turn) => {
                let tail = filter.finish();
                if !tail.is_empty() {
                    let _ = tx.send(Ok(json_event(&ChatEvent::Delta { text: tail })));
                }
                turn
            }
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
            if !used_tools && !nudged && should_nudge_action(&user_prompt, &prose, &prev_assistant, &prior_user_prompts) {
                nudged = true;
                pre_nudge_clean = sanitize_lotse_prose(&strip_lotse_marks(&prose));
                messages.push(ChatMessage::new("assistant", prose));
                messages.push(ChatMessage::new(
                    "user",
                    "Do not guess from chat history or just announce a tool — invoke the right tool right now (e.g. search_house, get_entity, list_gaps, list_turns, count_house, get_health, try_sentence, list_areas, list_matchers, list_seeds, apply_phrases, apply_lexicon, apply_house, apply_match, apply_ui). After the tool finishes, write one short accurate answer based on the live tool result without repeating your earlier message.",
                ));
                continue;
            }
            let choices = resolve_reply_choices(&endpoint, &prose, &reply_language).await;
            if !choices.is_empty() {
                let _ = tx.send(Ok(json_event(&ChatEvent::Choices { choices })));
            }
            let mut clean = sanitize_lotse_prose(&strip_lotse_marks(&prose));
            if clean.is_empty() && !used_tools {
                if let Some(entity_id) = extract_entity_id(&user_prompt) {
                    let call = crate::llm::ToolCall::function(
                        "auto_get_entity",
                        "get_entity",
                        serde_json::json!({ "entity_id": entity_id }).to_string(),
                    );
                    let result = handle_call(&state, &session, &layer, &tx, &call).await;
                    outcome.record("get_entity", None, &result);
                    used_tools = true;
                } else if is_short_confirm(&user_prompt) && mentions_unmapped_gaps(&prev_assistant) {
                    let call = crate::llm::ToolCall::function("auto_list_gaps", "list_gaps", "{}".to_string());
                    let result = handle_call(&state, &session, &layer, &tx, &call).await;
                    outcome.record("list_gaps", None, &result);
                    used_tools = true;
                }
            }
            if clean.is_empty() && used_tools {
                clean = fallback_after_tools(&outcome, &reply_language);
            }
            if clean.is_empty() && !pre_nudge_clean.is_empty() {
                clean = pre_nudge_clean.clone();
            }
            if clean.is_empty() {
                clean = if reply_language.to_lowercase().starts_with("de") {
                    "Ich konnte dazu gerade keine Antwort erzeugen — frag mich gern kurz konkreter oder nenne Raum bzw. Gerät.".into()
                } else {
                    "I could not produce a reply for that turn — please try rephrasing or naming the room or device.".into()
                };
            }
            let _ = tx.send(Ok(json_event(&ChatEvent::Done { text: clean })));
            return;
        }
        used_tools = true;
        messages.push(ChatMessage::assistant_tools(prose, calls.clone()));
        for call in calls {
            if tx.is_closed() {
                state.trainer_consent.deny_pending(&session).await;
                return;
            }
            let result = handle_call(&state, &session, &layer, &tx, &call).await;
            let parsed_args = serde_json::from_str(&call.function.arguments).unwrap_or(serde_json::json!({}));
            let summary = is_write_tool(&call.function.name).then(|| write_summary(&call.function.name, &parsed_args));
            outcome.record(&call.function.name, summary, &result);
            messages.push(ChatMessage::tool(&call.id, result));
        }
    }
    let clean = if used_tools { fallback_after_tools(&outcome, &reply_language) } else { String::new() };
    let _ = tx.send(Ok(json_event(&ChatEvent::Done { text: clean })));
}

#[derive(Default)]
struct ToolOutcome {
    any_denied: bool,
    any_written: bool,
    any_error: bool,
    written_summaries: Vec<String>,
    last_read: Option<(String, String)>,
}

impl ToolOutcome {
    fn record(&mut self, name: &str, summary: Option<String>, result: &str) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(result) {
            if val.get("error").and_then(|v| v.as_str()) == Some("denied") {
                self.any_denied = true;
                return;
            }
            if val.get("error").is_some() || val.get("ok") == Some(&serde_json::Value::Bool(false)) {
                self.any_error = true;
                return;
            }
        }
        if is_write_tool(name) {
            self.any_written = true;
            if let Some(s) = summary.filter(|s| !s.trim().is_empty()) {
                self.written_summaries.push(s);
            }
        } else {
            self.last_read = Some((name.to_string(), result.to_string()));
        }
    }
}

fn summarize_read_tool(name: &str, result: &str, de: bool) -> String {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(result) else {
        return String::new();
    };
    match name {
        "search_house" => {
            let entities = val.get("entities").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if entities.is_empty() {
                return if de {
                    "Ich habe dazu keine passenden Geräte im Live-Graph gefunden.".into()
                } else {
                    "No matching devices were found in the live home graph.".into()
                };
            }
            let total = val.get("total_entities").and_then(|v| v.as_u64()).unwrap_or(entities.len() as u64);
            let items: Vec<String> = entities
                .iter()
                .take(8)
                .map(|e| {
                    let id = e.get("entity_id").and_then(|v| v.as_str()).unwrap_or("?");
                    let label = e.get("name").and_then(|v| v.as_str()).unwrap_or(id);
                    let exp = e.get("exposed").and_then(|v| v.as_bool()).unwrap_or(false);
                    if exp {
                        format!("**{label}** (`{id}`)")
                    } else {
                        let tag = if de { "nicht für Assist freigegeben" } else { "not exposed to Assist" };
                        format!("**{label}** (`{id}`, {tag})")
                    }
                })
                .collect();
            let list = items.join(", ");
            if de {
                if total as usize > items.len() {
                    format!("Gefundene Geräte ({total} insgesamt, erste {}): {list}.", items.len())
                } else {
                    format!("Gefundene Geräte ({total}): {list}.")
                }
            } else if total as usize > items.len() {
                format!("Matching devices ({total} total, first {}): {list}.", items.len())
            } else {
                format!("Matching devices ({total}): {list}.")
            }
        }
        "get_entity" => {
            let id = val.get("entity_id").and_then(|v| v.as_str()).unwrap_or("?");
            let label = val.get("name").and_then(|v| v.as_str()).unwrap_or(id);
            let area = val.get("area").and_then(|v| v.as_str()).unwrap_or(if de { "kein Raum" } else { "no room" });
            let exp = val.get("exposed").and_then(|v| v.as_bool()).unwrap_or(false);
            let state_text = format_entity_state_summary(&val, de);
            if de {
                format!("**{label}** (`{id}`): Raum `{area}`, Assist-sichtbar: {}.{}", if exp { "ja" } else { "nein" }, state_text)
            } else {
                format!("**{label}** (`{id}`): room `{area}`, Assist-exposed: {}.{}", if exp { "yes" } else { "no" }, state_text)
            }
        }
        "list_gaps" => {
            let gaps = val.get("gaps").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let total = val.get("total").and_then(|v| v.as_u64()).unwrap_or(gaps.len() as u64);
            if gaps.is_empty() {
                return if de {
                    "Es gibt aktuell keine offenen Zuordnungen.".into()
                } else {
                    "There are currently no open mapping gaps.".into()
                };
            }
            let items: Vec<String> = gaps
                .iter()
                .take(10)
                .map(|g| {
                    let id = g.get("entity_id").and_then(|v| v.as_str()).unwrap_or("?");
                    let label = g.get("name").and_then(|v| v.as_str()).unwrap_or(id);
                    let reason = g.get("reason").and_then(|v| v.as_str()).unwrap_or("");
                    let reason_txt = match (reason, de) {
                        ("missing_area", true) => "ohne Raum",
                        ("weak_name", true) => "schwacher Name",
                        ("missing_area", false) => "missing room",
                        ("weak_name", false) => "weak name",
                        _ => reason,
                    };
                    format!("**{label}** (`{id}`, {reason_txt})")
                })
                .collect();
            if de {
                format!("Offene Zuordnungen ({total}): {}.", items.join(", "))
            } else {
                format!("Open mapping gaps ({total}): {}.", items.join(", "))
            }
        }
        "list_turns" => {
            let total = val.get("total_matched").or_else(|| val.get("count")).and_then(|v| v.as_u64()).unwrap_or(0);
            let tz = val.get("time_zone").and_then(|v| v.as_str()).unwrap_or("UTC");
            if total == 0 {
                return if de {
                    format!("Für diesen Zeitraum bzw. Filter wurden im Gesprächsjournal keine Einträge gefunden (Zeitzone `{tz}`).")
                } else {
                    format!("No matching turns were found in the Assist journal for that filter (time zone `{tz}`).")
                };
            }
            let redacted = val.get("raw_text_redacted").and_then(|v| v.as_bool()).unwrap_or(false);
            let turns = val.get("turns").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let preview: Vec<String> = turns
                .iter()
                .rev()
                .take(5)
                .map(|t| {
                    let when = t.get("when").and_then(|v| v.as_str()).unwrap_or("");
                    let dec = t.get("decision").and_then(|v| v.as_str()).unwrap_or("");
                    let text = t.get("text").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
                    let label = text.or_else(|| t.get("label").and_then(|v| v.as_str())).unwrap_or(dec);
                    format!("`{when}` {label} ({dec})")
                })
                .collect();
            if de {
                let note = if redacted { " Hinweis: Rohtext ist für Cloud-LLMs ausgeblendet." } else { "" };
                format!("Gefundene Journal-Einträge ({total}, Zeitzone `{tz}`): {}.{}", preview.join(" · "), note)
            } else {
                let note = if redacted { " Note: raw utterances are redacted for cloud LLMs." } else { "" };
                format!("Matching journal turns ({total}, time zone `{tz}`): {}.{}", preview.join(" · "), note)
            }
        }
        "count_house" => {
            let entities = val.get("entities").and_then(|v| v.as_u64()).unwrap_or(0);
            let exposed = val.get("assist_exposed").and_then(|v| v.as_u64()).unwrap_or(0);
            let areas = val.get("areas").and_then(|v| v.as_u64()).unwrap_or(0);
            let floors = val.get("floors").and_then(|v| v.as_u64()).unwrap_or(0);
            let leftover = val.get("leftover").and_then(|v| v.as_u64()).unwrap_or(0);
            if de {
                format!("Haus-Übersicht: **{entities}** Entitäten insgesamt, davon **{exposed}** für Assist sichtbar, **{areas}** Räume, **{floors}** Etagen und **{leftover}** offene Zuordnungen.")
            } else {
                format!("House overview: **{entities}** total entities (**{exposed}** Assist-exposed), **{areas}** rooms, **{floors}** floors, and **{leftover}** open gaps.")
            }
        }
        "explain_klar" => {
            let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("Klar");
            let steps: Vec<String> = val
                .get("steps")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|s| {
                            let label = s.get("label").and_then(|v| v.as_str())?;
                            let hint = s.get("hint").and_then(|v| v.as_str()).unwrap_or("");
                            Some(format!("- **{label}**: {hint}"))
                        })
                        .collect()
                })
                .unwrap_or_default();
            if steps.is_empty() {
                title.to_string()
            } else {
                format!("**{title}**\n{}", steps.join("\n"))
            }
        }
        "try_sentence" => {
            let text = val.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let speech = val.get("speech").and_then(|v| v.as_str()).unwrap_or("");
            let band = val.get("policy_trace").and_then(|p| p.get("band")).and_then(|v| v.as_str()).unwrap_or("?");
            if de {
                format!("Test für „{text}“ → Band **`{band}`**: {speech}")
            } else {
                format!("Test for \"{text}\" → band **`{band}`**: {speech}")
            }
        }
        "list_engine" => {
            let model = val.get("llm_model").and_then(|v| v.as_str()).filter(|s| !s.is_empty());
            let provider = val.get("llm_provider").and_then(|v| v.as_str()).unwrap_or("");
            let local = val.get("llm_local").and_then(|v| v.as_bool()).unwrap_or(false);
            let personality = val.get("personality").and_then(|v| v.as_str()).unwrap_or("neutral");
            let langs: Vec<&str> =
                val.get("languages").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
            let lang_str = if langs.is_empty() { "-".to_string() } else { langs.join(", ") };
            match (model, de) {
                (Some(m), true) => format!(
                    "Aktives LLM-Modell: **`{m}`** ({provider}, {}). Sprachen: `{lang_str}`, Stil/Persönlichkeit: `{personality}`.",
                    if local { "lokal" } else { "Cloud" }
                ),
                (Some(m), false) => format!(
                    "Active LLM model: **`{m}`** ({provider}, {}). Languages: `{lang_str}`, personality: `{personality}`.",
                    if local { "local" } else { "cloud" }
                ),
                (None, true) => format!("Kein LLM-Endpunkt konfiguriert. Sprachen: `{lang_str}`, Stil: `{personality}`."),
                (None, false) => format!("No LLM endpoint configured. Languages: `{lang_str}`, personality: `{personality}`."),
            }
        }
        _ => {
            if de {
                "Die aktuellen Live-Daten siehst du oben in der Übersicht.".into()
            } else {
                "See the live results above.".into()
            }
        }
    }
}

fn format_entity_state_summary(val: &serde_json::Value, de: bool) -> String {
    let Some(state) = val.get("state").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
        return if de {
            " Live-Zustand ist im aktuellen Home-Assistant-Snapshot noch nicht vorhanden.".into()
        } else {
            " Live state is not present in the current Home Assistant snapshot yet.".into()
        };
    };
    let mut extras = Vec::new();
    if let Some(attrs) = val.get("attributes").and_then(|v| v.as_object()) {
        if let Some(cur) = attrs.get("current_temperature") {
            extras.push(if de { format!("aktuell {cur} °C") } else { format!("current {cur} °C") });
        }
        if let Some(target) = attrs.get("temperature") {
            extras.push(if de { format!("Ziel {target} °C") } else { format!("target {target} °C") });
        }
        if let Some(unit) = attrs.get("unit_of_measurement").and_then(|v| v.as_str()) {
            if extras.is_empty() {
                extras.push(unit.to_string());
            }
        }
        if let Some(bri) = attrs.get("brightness").and_then(|v| v.as_f64()) {
            let pct = ((bri / 255.0) * 100.0).round() as i64;
            extras.push(if de { format!("Helligkeit {pct}%") } else { format!("brightness {pct}%") });
        }
    }
    let detail = if extras.is_empty() { String::new() } else { format!(" ({})", extras.join(", ")) };
    if de {
        format!(" Aktueller Zustand: **`{state}`**{detail}.")
    } else {
        format!(" Current state: **`{state}`**{detail}.")
    }
}

fn sanitize_lotse_prose(raw: &str) -> String {
    raw.replace("$\\rightarrow$", "→")
        .replace("$\\to$", "→")
        .replace("\\rightarrow", "→")
        .replace("<|\"|>", "")
        .replace("<|call|>", "")
        .replace("<|turn|>", "")
        .trim()
        .to_string()
}

fn fallback_after_tools(outcome: &ToolOutcome, reply_language: &str) -> String {
    let de = reply_language.to_lowercase().starts_with("de");
    if outcome.any_denied {
        return if de {
            "Alles klar — ich habe nichts geändert. Sag mir einfach Bescheid, wenn ich etwas anderes vorschlagen soll.".into()
        } else {
            "Understood — nothing was changed. Let me know if you want a different proposal.".into()
        };
    }
    if outcome.any_written {
        if !outcome.written_summaries.is_empty() {
            let detail = outcome.written_summaries.join(" · ");
            return if de { format!("Erledigt — gespeichert: `{detail}`.") } else { format!("Done — saved: `{detail}`.") };
        }
        return if de { "Erledigt — die Änderung ist gespeichert.".into() } else { "Done — the change has been saved.".into() };
    }
    if outcome.any_error {
        return if de {
            "Die Aktion konnte nicht ausgeführt werden — schau dir den Hinweis oben an und sag mir gern, wie wir es anpassen sollen.".into()
        } else {
            "That action could not be completed — check the error details above and let me know how you would like to adjust it.".into()
        };
    }
    if let Some((name, result)) = &outcome.last_read {
        return summarize_read_tool(name, result, de);
    }
    String::new()
}

/// Filters protocol lines (`LOTSE_CHOICES:`, `LOTSE_VIEW:`, `TRAINER_TOOL:`) out of live deltas
/// so raw marker syntax never flashes in the chat UI while streaming.
#[derive(Default)]
struct LotseStreamFilter {
    line_buf: String,
    at_line_start: bool,
    suppress_line: bool,
    initialized: bool,
}

const MARKER_PREFIXES: &[&str] = &["LOTSE_CHOICES:", "LOTSE_VIEW:", "TRAINER_TOOL:"];

fn starts_with_python_tool_call(trimmed: &str) -> bool {
    let clean = trimmed.trim_start_matches('`').trim_start();
    let Some(open) = clean.find('(') else {
        return false;
    };
    crate::llm::known_tool(clean[..open].trim())
}

fn could_be_python_tool_prefix(trimmed: &str) -> bool {
    let clean = trimmed.trim_start_matches('`').trim_start();
    if clean.is_empty() || clean.len() > 24 || clean.contains(' ') {
        return false;
    }
    crate::llm::READ_TOOLS.iter().chain(crate::llm::WRITE_TOOLS.iter()).any(|name| name.starts_with(clean))
}

impl LotseStreamFilter {
    fn push(&mut self, chunk: &str) -> String {
        if !self.initialized {
            self.at_line_start = true;
            self.initialized = true;
        }
        let mut out = String::new();
        for ch in chunk.chars() {
            if self.suppress_line {
                if ch == '\n' {
                    self.suppress_line = false;
                    self.at_line_start = true;
                }
                continue;
            }
            if !self.at_line_start {
                out.push(ch);
                if ch == '\n' {
                    self.at_line_start = true;
                }
                continue;
            }
            self.line_buf.push(ch);
            let trimmed = self.line_buf.trim_start();
            if MARKER_PREFIXES.iter().any(|p| trimmed.starts_with(p)) || starts_with_python_tool_call(trimmed) {
                self.line_buf.clear();
                if ch == '\n' {
                    self.at_line_start = true;
                } else {
                    self.suppress_line = true;
                    self.at_line_start = false;
                }
                continue;
            }
            let could_be_marker =
                trimmed.is_empty() || MARKER_PREFIXES.iter().any(|p| p.starts_with(trimmed)) || could_be_python_tool_prefix(trimmed);
            if !could_be_marker || ch == '\n' {
                out.push_str(&self.line_buf);
                self.line_buf.clear();
                self.at_line_start = ch == '\n';
            }
        }
        out
    }

    fn finish(&mut self) -> String {
        if self.suppress_line {
            self.line_buf.clear();
            return String::new();
        }
        let trimmed = self.line_buf.trim_start();
        if MARKER_PREFIXES.iter().any(|p| trimmed.starts_with(p)) || starts_with_python_tool_call(trimmed) {
            self.line_buf.clear();
            return String::new();
        }
        std::mem::take(&mut self.line_buf)
    }
}

fn extract_entity_id(text: &str) -> Option<String> {
    const DOMAINS: &[&str] = &[
        "light.",
        "switch.",
        "climate.",
        "cover.",
        "sensor.",
        "binary_sensor.",
        "media_player.",
        "lock.",
        "fan.",
        "vacuum.",
        "scene.",
        "script.",
        "automation.",
        "input_boolean.",
        "todo.",
        "calendar.",
        "weather.",
    ];
    for raw in text.split(|c: char| c.is_whitespace() || matches!(c, '?' | '!' | ',' | ';' | '"' | '\'' | '(' | ')' | '`')) {
        let token = raw.trim_matches('.');
        let low = token.to_lowercase();
        if DOMAINS.iter().any(|p| low.starts_with(p) && low.len() > p.len()) {
            return Some(low);
        }
    }
    None
}

fn looks_like_entity_id(text: &str) -> bool {
    extract_entity_id(text).is_some()
}

fn is_short_confirm(text: &str) -> bool {
    let clean = text.trim().trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    matches!(clean.as_str(), "ja" | "ok" | "okay" | "mach das" | "gerne" | "bitte" | "yes" | "do it" | "sure" | "go")
}

fn mentions_unmapped_gaps(text: &str) -> bool {
    let low = text.to_lowercase();
    low.contains("zuordnung") || low.contains("unzugeordnet") || low.contains("offen") || low.contains("unmapped") || low.contains("gaps")
}

fn is_meta_tool_listing_question(user_prompt: &str, prior_user_prompts: &[String]) -> bool {
    let check = |s: &str| {
        let low = s.to_lowercase();
        [
            "welche tools",
            "deine tools",
            "alle tools",
            "tool-liste",
            "what tools",
            "which tools",
            "list your tools",
            "welche funktionen",
            "was kannst du",
            "zähle sie auf",
            "zaehle sie auf",
            "liste sie auf",
        ]
        .iter()
        .any(|kw| low.contains(kw))
    };
    if check(user_prompt) {
        return true;
    }
    let u_low = user_prompt.to_lowercase();
    if u_low.contains("nochmal") || u_low.contains("verschwunden") || u_low.contains("again") {
        return prior_user_prompts.iter().rev().take(4).any(|p| check(p));
    }
    false
}

fn should_nudge_action(user_prompt: &str, prose: &str, prev_assistant: &str, prior_user_prompts: &[String]) -> bool {
    // Never nudge when the operator is simply asking which tools Lotse has (avoids wiping streamed tool lists).
    if is_meta_tool_listing_question(user_prompt, prior_user_prompts) {
        return false;
    }
    let p_low = prose.to_lowercase();
    let u_low = user_prompt.to_lowercase();

    // If the operator confirmed a previous announcement ("ja", "ok", "mach das") and the model still produced no tool call, nudge!
    if is_short_confirm(user_prompt) && !prev_assistant.trim().is_empty() {
        let prev_low = prev_assistant.to_lowercase();
        let prev_announced = [
            "ich liste dir",
            "ich zähle dir",
            "ich kann dir die",
            "ich zeige dir",
            "ich rufe",
            "möchtest du",
            "soll ich",
            "i can list",
            "i will list",
        ]
        .iter()
        .any(|kw| prev_low.contains(kw));
        if prev_announced {
            return true;
        }
    }

    let mentioned_tool = [
        "apply_house",
        "apply_phrases",
        "apply_lexicon",
        "apply_match",
        "apply_area",
        "apply_aliases",
        "apply_entity",
        "apply_ui",
        "apply_engine",
        "apply_speech",
        "try_sentence",
        "search_house",
        "get_entity",
        "trainer_tool:",
    ]
    .iter()
    .any(|name| p_low.contains(name));
    if mentioned_tool {
        return true;
    }
    // If the operator explicitly asks about an entity_id (e.g. "light.esszimmer?"), always verify via get_entity / search_house.
    if looks_like_entity_id(user_prompt) {
        return true;
    }
    // If the model denies a device/light exists or only announces a read action without calling a tool this turn, nudge it to run live.
    let guessed_or_announced_read = [
        "ich sehe keine",
        "ich habe keine",
        "keine geräte gefunden",
        "zugeordnet sind:",
        "es gibt kein",
        "i don't see any",
        "no devices found",
        "lass mich das überprüfen",
        "ich liste dir",
        "ich zähle dir",
        "ich kann dir die aktuellen",
        "ich kann die aktuelle temperatur",
        "ich zeige dir die",
        "ich schaue nach",
        "i will list the",
        "let me list",
    ]
    .iter()
    .any(|kw| p_low.contains(kw));
    if guessed_or_announced_read {
        return true;
    }
    let user_asked_action = [
        "erstell",
        "leg ",
        "lege ",
        "füg",
        "fueg",
        "hinzufüg",
        "hinzufueg",
        "speicher",
        "aktivier",
        "deaktivier",
        "schalt",
        "stell ",
        "stelle ",
        "warum funktioniert",
        "warum geht",
        "teste ",
        "test ",
        "add ",
        "create ",
        "disable ",
        "enable ",
    ]
    .iter()
    .any(|kw| u_low.contains(kw));
    if !user_asked_action {
        return false;
    }
    let deferred = [
        "ich werde",
        "benötige ich mehr kontext",
        "brauche ich mehr kontext",
        "wird über",
        "kann ich für dich",
        "kann ich das hinzufügen",
        "i will add",
        "i will create",
        "i need more context",
    ]
    .iter()
    .any(|kw| p_low.contains(kw));
    deferred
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

    #[test]
    fn stream_filter_hides_protocol_and_python_tool_lines_across_chunks() {
        let mut f = LotseStreamFilter::default();
        let chunks = [
            "Hallo ",
            "Welt!\nLOTSE_",
            "CHOICES: [\"Ja\",\"Nein\"]\n",
            "Noch eine ",
            "Zeile.\nLOTSE_VIEW: health {}\nTRAINER_TOOL: list_gaps {}\ntry_sentence(text=\"erzähle einen witz\")\nlist_turns(all=true)",
        ];
        let mut out = String::new();
        for c in chunks {
            out.push_str(&f.push(c));
        }
        out.push_str(&f.finish());
        assert_eq!(out, "Hallo Welt!\nNoch eine Zeile.\n");
    }

    #[test]
    fn nudge_and_fallback_cover_announcements_denials_and_meta_questions() {
        let empty: Vec<String> = Vec::new();
        assert!(should_nudge_action("Erstelle eine Hausregel für Rollos", "Dies wird über `apply_house` geschehen.", "", &empty));
        assert!(should_nudge_action("Warum funktioniert der Satz nicht?", "Dafür benötige ich mehr Kontext.", "", &empty));
        assert!(!should_nudge_action("Was ist Klar NLU?", "Klar NLU ist eine deterministische NLU.", "", &empty));
        assert!(should_nudge_action("light.esszimmer?", "Ich habe keine Geräte gefunden.", "", &empty));
        assert!(should_nudge_action("kein licht?", "Ich sehe keine Geräte, die als Licht klassifiziert sind.", "", &empty));

        // Report #10: listing tools on explicit meta-question must NEVER trigger a nudge!
        let prior = vec!["welche tools kennst du?".into(), "zähle sie auf".into()];
        assert!(!should_nudge_action("zähle sie auf", "Haus: `search_house`, `get_entity`", "", &prior));
        assert!(!should_nudge_action("nochmal? es ist gerade einfach verschwunden", "Haus: `search_house`, `get_entity`", "", &prior));

        // Report #12: read announcements and short confirmations ("ja" / "mach das") trigger nudge.
        assert!(should_nudge_action("welche 5?", "Ich liste dir die 5 Entitäten auf, die noch eine Zuordnung benötigen.", "", &empty));
        assert!(should_nudge_action("mach das", "", "Ich liste dir die 5 Entitäten auf, die noch eine Zuordnung benötigen.", &empty));

        let denied = ToolOutcome { any_denied: true, ..Default::default() };
        assert!(fallback_after_tools(&denied, "de").contains("nichts geändert"));
        assert!(fallback_after_tools(&denied, "en").contains("nothing was changed"));

        let written = ToolOutcome { any_written: true, ..Default::default() };
        assert!(fallback_after_tools(&written, "de").contains("gespeichert"));

        // Report #7: strip LaTeX arrows.
        assert_eq!(sanitize_lotse_prose("Input $\\rightarrow$ Match"), "Input → Match");
    }
}
