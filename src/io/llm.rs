use crate::home::paths::{confined_file, read_to_string_confined, remove_confined, sweep_temp_files, write_private_confined};
use crate::io::auth::{reads_allowed, writes_allowed};
use crate::io::llm_calls::record_llm;
use crate::io::state::AppState;
use crate::llm::{
    assist, assist_on, chat_stream_turn, chat_turn, evaluate_tool_call, generate_custom_voice, list_models, personality_preview_for,
    refine, refine_on, AssistRequest, ChatEvent, ChatRequest, CustomVoiceRequest, LlmEndpoint, LlmError, LlmProviderKind, LlmPublic,
    PersonContextSlotView, PersonContextStore, PersonalityPreview, RefineRequest, ToolGuardOutcome, ToolGuardRequest, TurnToolTrace,
};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path as AxumPath, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::fs::Permissions;
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Instant;
use tokio_stream::wrappers::UnboundedReceiverStream;

pub(crate) const LLM_FILE: &str = "llm_endpoint.json";

#[path = "llm_eval.rs"]
mod llm_eval;
#[path = "llm_probe.rs"]
mod llm_probe;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct StoredEndpoint {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    #[serde(default)]
    pub enable_thinking: bool,
    #[serde(default)]
    pub provider: LlmProviderKind,
}

pub(crate) fn load_stored_endpoint(dir: &Path) -> Option<StoredEndpoint> {
    let raw = match read_to_string_confined(dir, LLM_FILE) {
        Ok(raw) => raw,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return None,
        Err(err) => {
            tracing::warn!("{LLM_FILE} nicht lesbar: {err}");
            return None;
        }
    };
    match serde_json::from_str(&raw) {
        Ok(stored) => Some(stored),
        Err(err) => {
            tracing::warn!("{LLM_FILE} ungültig: {err}");
            None
        }
    }
}

/// The file holds the API key, so only the owner may read it.
pub(crate) fn save_stored_endpoint(dir: &Path, stored: &StoredEndpoint) -> std::io::Result<()> {
    write_private_confined(dir, LLM_FILE, &serde_json::to_vec_pretty(stored).unwrap_or_default())
}

/// Startup: take read access from group and others on a key file an older version wrote,
/// and remove temp files a crash left behind.
pub(crate) fn secure_endpoint_file(dir: &Path) {
    sweep_temp_files(dir, LLM_FILE);
    let Ok(path) = confined_file(dir, LLM_FILE) else {
        return;
    };
    let Ok(meta) = std::fs::metadata(&path) else {
        return;
    };
    if meta.permissions().mode() & 0o777 != 0o600 {
        if let Err(err) = std::fs::set_permissions(&path, Permissions::from_mode(0o600)) {
            tracing::warn!("{LLM_FILE}: Dateirechte nicht auf 0600 gesetzt: {err}");
        }
    }
}

/// The stored key, for the address it is stored for. A request that names another address
/// gets no key, so the key cannot be sent to a host the operator did not enter it for.
fn stored_key_for(current: Option<&LlmEndpoint>, base_url: &str) -> String {
    current.filter(|endpoint| endpoint.same_base(base_url)).map(|endpoint| endpoint.api_key.clone()).unwrap_or_default()
}

pub fn load_endpoint(dir: &Path) -> Option<LlmEndpoint> {
    // Env still wins on boot (ADR 0002); `source` makes that visible to the UI.
    if let Some(from_env) = LlmEndpoint::from_env() {
        return Some(from_env.with_source(crate::llm::LlmConfigSource::Env));
    }
    from_file(dir)
}

fn from_file(dir: &Path) -> Option<LlmEndpoint> {
    let stored = load_stored_endpoint(dir)?;
    LlmEndpoint::from_parts(&stored.base_url, &stored.api_key, &stored.model).ok().map(|endpoint| {
        let provider =
            if stored.provider == LlmProviderKind::Custom { LlmProviderKind::from_url(&endpoint.base_url) } else { stored.provider };
        endpoint.with_thinking(stored.enable_thinking).with_provider(provider).with_source(crate::llm::LlmConfigSource::File)
    })
}

pub(crate) fn save_endpoint(dir: &Path, endpoint: &LlmEndpoint) -> std::io::Result<()> {
    save_stored_endpoint(
        dir,
        &StoredEndpoint {
            base_url: endpoint.base_url.clone(),
            api_key: endpoint.api_key.clone(),
            model: endpoint.model.clone(),
            enable_thinking: endpoint.enable_thinking,
            provider: endpoint.provider,
        },
    )
}

fn clear_endpoint(dir: &Path) -> std::io::Result<()> {
    match remove_confined(dir, LLM_FILE) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

const LLM_BODY_LIMIT: usize = 256 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v2/llm/endpoint", get(get_endpoint).post(set_endpoint))
        .route("/api/v2/llm/local/status", get(get_local_llm_status))
        .route("/api/v2/llm/local/unload", post(post_local_llm_unload))
        .route("/api/v2/llm/kv-slots", get(get_kv_slots).delete(clear_all_kv_slots))
        .route("/api/v2/llm/kv-slots/{slot}", delete(clear_one_kv_slot))
        .route("/api/v2/llm/guard-tool", post(post_guard_tool))
        .route("/api/v2/llm/voice", get(get_voice))
        .route("/api/v2/llm/custom-voice", post(make_custom_voice))
        .route("/api/v2/llm/models", post(list_endpoint_models))
        .route("/api/v2/llm/probe", post(llm_probe::llm_probe))
        .route("/api/v2/llm/chat", post(llm_chat))
        .route("/api/v2/llm/evaluate", post(llm_eval::llm_evaluate))
        .route("/api/v2/llm/refine", post(llm_refine))
        .route("/api/v2/llm/assist", post(llm_assist))
        .route("/api/v2/policies/trainer/chat", post(crate::io::trainer::trainer_chat))
        .route("/api/v2/policies/trainer/consent", post(crate::io::trainer::trainer_consent))
        .layer(DefaultBodyLimit::max(LLM_BODY_LIMIT))
}

#[derive(Debug, Deserialize)]
pub struct EndpointIn {
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model: Option<String>,
    pub configured: Option<bool>,
    pub enable_thinking: Option<bool>,
    pub provider: Option<String>,
}

async fn get_endpoint(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<LlmPublic>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(state.llm.lock().await.as_ref().map(LlmEndpoint::public).unwrap_or_else(LlmPublic::empty)))
}

async fn get_local_llm_status(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<crate::llm::LocalLlmStatus>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(crate::llm::global_local_llm().status()))
}

async fn post_local_llm_unload(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<crate::llm::LocalLlmStatus>, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    crate::llm::global_local_llm().unload();
    Ok(Json(crate::llm::global_local_llm().status()))
}

async fn get_kv_slots(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<Vec<PersonContextSlotView>>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let live_kv = crate::llm::global_local_llm().kv_slots();
    Ok(Json(state.person_contexts.snapshot(&live_kv)))
}

async fn clear_all_kv_slots(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<Vec<PersonContextSlotView>>, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    state.person_contexts.clear_slot(None);
    crate::llm::global_local_llm().clear_kv_slot(None);
    Ok(Json(Vec::new()))
}

async fn clear_one_kv_slot(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    AxumPath(slot): AxumPath<String>,
) -> Result<Json<Vec<PersonContextSlotView>>, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let clean = slot.trim();
    if clean.is_empty() || clean.len() > 128 || clean.chars().any(char::is_control) {
        return Err(StatusCode::BAD_REQUEST);
    }
    state.person_contexts.clear_slot(Some(clean));
    crate::llm::global_local_llm().clear_kv_slot(Some(clean));
    let live_kv = crate::llm::global_local_llm().kv_slots();
    Ok(Json(state.person_contexts.snapshot(&live_kv)))
}

async fn post_guard_tool(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(mut body): Json<ToolGuardRequest>,
) -> Result<Json<ToolGuardOutcome>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.speaker_id.as_deref().map(str::trim).unwrap_or("").is_empty() {
        body.speaker_id = state.voice.recent_speaker(60.0).and_then(|r| r.speaker.id);
    }
    let rbac = state.rbac.read().clone();
    let policies = state.policies.lock().await.clone();
    let settings = state.settings.lock().await.clone();
    let home = state.home.snapshot().await;
    let outcome = evaluate_tool_call(&body, &rbac, &policies, &home, &settings);
    state.journal.note_tool_trace(
        body.conversation_id.as_deref(),
        TurnToolTrace {
            name: outcome.tool_name.clone(),
            target: outcome.target.clone(),
            verdict: outcome.verdict,
            reason: Some(outcome.reason.clone()),
            latency_ms: Some(outcome.latency_ms),
        },
    );
    Ok(Json(outcome))
}

#[derive(Debug, Deserialize)]
pub struct VoiceQuery {
    pub personality: Option<String>,
    pub language: Option<String>,
}

async fn get_voice(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<VoiceQuery>,
) -> Result<Json<PersonalityPreview>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let language = query.language.as_deref().unwrap_or("de");
    let personality = query.personality.as_deref().unwrap_or("default");
    if language.chars().count() > 32 || language.chars().any(char::is_control) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if personality.chars().count() > 32 || personality.chars().any(char::is_control) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let custom = if personality.eq_ignore_ascii_case("custom") { state.settings.lock().await.custom_voice.clone() } else { String::new() };
    Ok(Json(personality_preview_for(language, personality, &custom)))
}

async fn make_custom_voice(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<CustomVoiceRequest>,
) -> Result<Json<crate::llm::CustomVoiceOut>, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let endpoint = state.llm.lock().await.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    match generate_custom_voice(&endpoint, body).await {
        Ok(out) => Ok(Json(out)),
        Err(err) => Err(status_for(&err)),
    }
}

async fn set_endpoint(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<EndpointIn>,
) -> Result<Json<LlmPublic>, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.configured == Some(false) {
        clear_endpoint(&state.data_dir).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        *state.llm.lock().await = None;
        return Ok(Json(LlmPublic::empty()));
    }
    let mut current = state.llm.lock().await;
    let requested_provider = body.provider.as_deref().map(LlmProviderKind::parse);
    let base_url = match body.base_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(url) => url,
        None if requested_provider == Some(LlmProviderKind::Local) => crate::llm::LOCAL_LLM_BASE_URL,
        None => "",
    };
    let api_key = match body.api_key.as_deref() {
        Some(key) if !key.is_empty() => key.to_string(),
        _ => stored_key_for(current.as_ref(), base_url),
    };
    let fallback_local_model =
        crate::llm::global_local_llm().first_installed_key().unwrap_or_else(|| crate::llm::DEFAULT_LOCAL_LLM_MODEL.to_string());
    let model = match body.model.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(m) => m,
        None if requested_provider == Some(LlmProviderKind::Local) || base_url.starts_with("local://") => fallback_local_model.as_str(),
        None => "",
    };
    let thinking = body.enable_thinking.unwrap_or_else(|| current.as_ref().map(|ep| ep.enable_thinking).unwrap_or(false));
    let provider = body
        .provider
        .as_deref()
        .map(LlmProviderKind::parse)
        .unwrap_or_else(|| current.as_ref().map(|ep| ep.provider).unwrap_or_else(|| LlmProviderKind::from_url(base_url)));
    let endpoint = LlmEndpoint::from_parts(base_url, &api_key, model)
        .map_err(|_| StatusCode::BAD_REQUEST)?
        .with_thinking(thinking)
        .with_provider(provider)
        .with_source(crate::llm::LlmConfigSource::File);
    save_endpoint(&state.data_dir, &endpoint).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let public = endpoint.public();
    *current = Some(endpoint);
    Ok(Json(public))
}

#[derive(Debug, Default, Deserialize)]
pub struct ModelsIn {
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub provider: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ModelsOut {
    pub models: Vec<String>,
}

async fn list_endpoint_models(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<ModelsIn>,
) -> Result<Json<ModelsOut>, StatusCode> {
    // The call makes the engine contact a host the caller names, so it is a write.
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let (base_url, api_key) = {
        let current = state.llm.lock().await;
        let base_url = match body.base_url.as_deref() {
            Some(url) if !url.trim().is_empty() => url.to_string(),
            _ => current.as_ref().map(|ep| ep.base_url.clone()).unwrap_or_default(),
        };
        let api_key = match body.api_key.as_deref() {
            Some(key) if !key.is_empty() => key.to_string(),
            _ => stored_key_for(current.as_ref(), &base_url),
        };
        (base_url, api_key)
    };
    if base_url.trim().is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let provider = body.provider.as_deref().map(LlmProviderKind::parse).unwrap_or_else(|| LlmProviderKind::from_url(&base_url));
    let endpoint = LlmEndpoint::for_discovery(&base_url, &api_key).map_err(|_| StatusCode::BAD_REQUEST)?.with_provider(provider);
    match list_models(&endpoint).await {
        Ok(models) => Ok(Json(ModelsOut { models })),
        Err(err) => Err(status_for(&err)),
    }
}

pub async fn llm_chat(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<ChatRequest>,
) -> Result<axum::response::Response, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let endpoint = state.llm.lock().await.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let mut body = body;
    let lang = {
        let settings = state.settings.lock().await;
        settings.languages.first().cloned().unwrap_or_else(|| settings.default_language.clone())
    };
    if let Some(note) = state.voice.speaker_llm_context(30.0, &lang) {
        inject_chat_speaker(&mut body, &note);
    }
    if body.kv_slot.as_deref().map(str::trim).unwrap_or("").is_empty() {
        let spk_id = state.voice.recent_speaker(60.0).and_then(|r| r.speaker.id);
        body.kv_slot = Some(PersonContextStore::slot_key_for(spk_id.as_deref(), None));
    }
    let stream = body.stream.unwrap_or(true);
    let model = endpoint.model.clone();
    let calls = state.llm_calls.clone();
    if stream {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<Event, Infallible>>();
        tokio::spawn(async move {
            if tx.is_closed() {
                return;
            }
            let started = Instant::now();
            let result =
                chat_stream_turn(&endpoint, body, |delta| tx.send(Ok(json_event(&ChatEvent::Delta { text: delta.to_string() }))).is_ok())
                    .await;
            if tx.is_closed() {
                return;
            }
            match result {
                Ok(turn) => {
                    record_llm(&calls, "chat", started, &model, true, None, turn.usage.as_ref());
                    let _ = tx.send(Ok(json_event(&ChatEvent::Done { text: turn.text })));
                }
                Err(err) => {
                    record_llm(&calls, "chat", started, &model, false, None, None);
                    let _ = tx.send(Ok(json_event(&ChatEvent::Error { message: err.to_string() })));
                }
            }
        });
        Ok(Sse::new(UnboundedReceiverStream::new(rx)).keep_alive(KeepAlive::default()).into_response())
    } else {
        let started = Instant::now();
        match chat_turn(&endpoint, body).await {
            Ok(turn) => {
                record_llm(&calls, "chat", started, &model, true, None, turn.usage.as_ref());
                Ok(Json(ChatEvent::Done { text: turn.text }).into_response())
            }
            Err(err) => {
                record_llm(&calls, "chat", started, &model, false, None, None);
                Err(status_for(&err))
            }
        }
    }
}

pub async fn llm_refine(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<RefineRequest>,
) -> Result<axum::response::Response, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let mut body = body;
    if body.custom_voice.is_empty() {
        body.custom_voice = state.settings.lock().await.custom_voice.clone();
    }
    let stream = body.stream.unwrap_or(false);
    let conversation_id = body.conversation_id.clone();
    let endpoint = state.llm.lock().await.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let journal = state.journal.clone();
    let model = endpoint.model.clone();
    let calls = state.llm_calls.clone();
    if stream {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<Event, Infallible>>();
        tokio::spawn(async move {
            let started = Instant::now();
            match refine_on(&endpoint, body, |event| {
                let _ = tx.send(Ok(json_event(event)));
            })
            .await
            {
                Ok(out) => {
                    record_llm(&calls, "refine", started, &model, true, Some(out.accepted), out.usage.as_ref());
                    if out.accepted {
                        let ms = started.elapsed().as_millis() as u64;
                        journal.note_spoken_with_latency(Some(&conversation_id), &out.text, "refine", Some(ms));
                    }
                    let _ = tx.send(Ok(json_data(&out)));
                }
                Err(err) => {
                    record_llm(&calls, "refine", started, &model, false, None, None);
                    let _ = tx.send(Ok(json_event(&ChatEvent::Error { message: err.to_string() })));
                }
            }
        });
        Ok(Sse::new(UnboundedReceiverStream::new(rx)).keep_alive(KeepAlive::default()).into_response())
    } else {
        let started = Instant::now();
        match refine(&endpoint, body).await {
            Ok(out) => {
                record_llm(&calls, "refine", started, &model, true, Some(out.accepted), out.usage.as_ref());
                if out.accepted {
                    let ms = started.elapsed().as_millis() as u64;
                    journal.note_spoken_with_latency(Some(&conversation_id), &out.text, "refine", Some(ms));
                }
                Ok(Json(out).into_response())
            }
            Err(err) => {
                record_llm(&calls, "refine", started, &model, false, None, None);
                Err(status_for(&err))
            }
        }
    }
}

pub async fn llm_assist(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<AssistRequest>,
) -> Result<axum::response::Response, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let mut body = body;
    if body.custom_voice.as_ref().is_none_or(|voice| voice.is_empty()) {
        body.custom_voice = Some(state.settings.lock().await.custom_voice.clone());
    }
    if body.system_prompt.as_ref().is_none_or(|prompt| prompt.trim().is_empty()) {
        body.system_prompt = Some(state.settings.lock().await.system_prompt.clone());
    }
    if let Some(note) = state.voice.speaker_llm_context(30.0, &body.language) {
        inject_assist_speaker(&mut body, &note);
    }
    // Honor per-person Klar personality & extra prompt when a household speaker was recently identified.
    if let Some(prefs) = state.voice.active_speaker_prefs(30.0) {
        if let Some(pers) = prefs.personality.filter(|p| !p.trim().is_empty()) {
            body.personality = pers;
        }
        if let Some(extra) = prefs.extra_prompt.filter(|e| !e.trim().is_empty()) {
            inject_assist_speaker(&mut body, &extra);
        }
    }
    // Resolve detected person -> dedicated KV-cache slot & isolated multi-turn follow-up context!
    let recent_spk = state.voice.recent_speaker(60.0);
    let speaker_id = body
        .speaker_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| recent_spk.as_ref().and_then(|r| r.speaker.id.clone()));
    let speaker_person = speaker_id.as_deref().and_then(|id| state.voice.people.get(id));
    let speaker_name = speaker_person.as_ref().map(|p| p.name.clone()).or_else(|| recent_spk.as_ref().and_then(|r| r.speaker.name.clone()));
    let speaker_color =
        speaker_person.as_ref().map(|p| p.color.clone()).or_else(|| recent_spk.as_ref().and_then(|r| r.speaker.color.clone()));
    let slot_key = body
        .kv_slot
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| PersonContextStore::slot_key_for(speaker_id.as_deref(), Some(&body.conversation_id)));
    body.kv_slot = Some(slot_key.clone());

    // When a person is detected, isolate their follow-up history from any other person who spoke on
    // the same satellite by preferring their dedicated PersonContextStore slot history.
    let stored_history = state.person_contexts.history_for(&slot_key);
    if speaker_id.is_some() {
        if !stored_history.is_empty() {
            body.history = stored_history;
        }
    } else if body.history.is_empty() && !stored_history.is_empty() {
        body.history = stored_history;
    }
    if let Some(actions_note) = state.person_contexts.recent_actions_note(&slot_key, &body.language) {
        inject_assist_speaker(&mut body, &actions_note);
    }

    let stream = body.stream.unwrap_or(true);
    let conversation_id = body.conversation_id.clone();
    let user_utterance = body.text.clone();
    let decision_override = uses_external_data(&body).then_some("chat_data_external");
    let endpoint = state.llm.lock().await.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let journal = state.journal.clone();
    let person_contexts = state.person_contexts.clone();
    let model = endpoint.model.clone();
    let calls = state.llm_calls.clone();
    if stream {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<Event, Infallible>>();
        tokio::spawn(async move {
            let started = Instant::now();
            let mut ttft_ms: Option<u64> = None;
            let result = assist_on(&endpoint, body, |event| {
                if ttft_ms.is_none() {
                    if let ChatEvent::Delta { text } = event {
                        if !text.is_empty() {
                            ttft_ms = Some(started.elapsed().as_millis() as u64);
                        }
                    }
                }
                let _ = tx.send(Ok(json_event(event)));
            })
            .await;
            match result {
                Ok(out) => {
                    record_llm(&calls, "assist", started, &model, true, None, out.usage.as_ref());
                    if out.tool.is_none() && out.tool_calls.is_empty() && !out.text.trim().is_empty() {
                        let ms = started.elapsed().as_millis() as u64;
                        person_contexts.record_chat_turn(
                            &slot_key,
                            speaker_id.as_deref(),
                            speaker_name.as_deref(),
                            speaker_color.as_deref(),
                            &user_utterance,
                            &out.text,
                            out.kv_cached_tokens,
                            out.kv_prompt_tokens,
                        );
                        journal.note_spoken_full(
                            Some(&conversation_id),
                            &out.text,
                            "chat",
                            decision_override,
                            Some(ms),
                            ttft_ms,
                            Some(&slot_key),
                            out.kv_cached_tokens,
                            out.kv_prompt_tokens,
                        );
                    }
                }
                Err(err) => {
                    record_llm(&calls, "assist", started, &model, false, None, None);
                    let _ = tx.send(Ok(json_event(&ChatEvent::Error { message: err.to_string() })));
                }
            }
        });
        Ok(Sse::new(UnboundedReceiverStream::new(rx)).keep_alive(KeepAlive::default()).into_response())
    } else {
        let started = Instant::now();
        match assist(&endpoint, body).await {
            Ok(out) => {
                record_llm(&calls, "assist", started, &model, true, None, out.usage.as_ref());
                if out.tool.is_none() && out.tool_calls.is_empty() && !out.text.trim().is_empty() {
                    let ms = started.elapsed().as_millis() as u64;
                    person_contexts.record_chat_turn(
                        &slot_key,
                        speaker_id.as_deref(),
                        speaker_name.as_deref(),
                        speaker_color.as_deref(),
                        &user_utterance,
                        &out.text,
                        out.kv_cached_tokens,
                        out.kv_prompt_tokens,
                    );
                    journal.note_spoken_full(
                        Some(&conversation_id),
                        &out.text,
                        "chat",
                        decision_override,
                        Some(ms),
                        None,
                        Some(&slot_key),
                        out.kv_cached_tokens,
                        out.kv_prompt_tokens,
                    );
                }
                if let Some(tool) = out.tool {
                    Ok(Json(tool.event()).into_response())
                } else {
                    Ok(Json(ChatEvent::Done { text: out.text }).into_response())
                }
            }
            Err(err) => {
                record_llm(&calls, "assist", started, &model, false, None, None);
                Err(status_for(&err))
            }
        }
    }
}

pub fn json_event(event: &ChatEvent) -> Event {
    json_data(event)
}

fn json_data(event: &impl serde::Serialize) -> Event {
    Event::default().json_data(event).unwrap_or_else(|_| Event::default().data("{}"))
}

pub fn status_for(err: &LlmError) -> StatusCode {
    match err {
        LlmError::NotConfigured => StatusCode::SERVICE_UNAVAILABLE,
        LlmError::InvalidEndpoint(_) | LlmError::InvalidRequest(_) => StatusCode::BAD_REQUEST,
        LlmError::Timeout => StatusCode::GATEWAY_TIMEOUT,
        LlmError::Upstream(429) => StatusCode::TOO_MANY_REQUESTS,
        LlmError::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        LlmError::Upstream(_) | LlmError::Transport | LlmError::Response | LlmError::ThinkingTrap => StatusCode::BAD_GATEWAY,
    }
}

const ASSIST_EXTRA_LIMIT: usize = 2048;
const CHAT_MESSAGES_LIMIT: usize = 48;
const CHAT_MESSAGE_CHARS_LIMIT: usize = 32_768;

fn uses_external_data(body: &AssistRequest) -> bool {
    let kind = body.kind.trim().to_ascii_lowercase();
    if matches!(kind.as_str(), "news" | "lookup" | "web_lookup" | "briefing") {
        return true;
    }
    if body.facts.is_some() {
        return true;
    }
    body.tool_messages.iter().any(|msg| {
        msg.tool_calls.iter().any(|tc| {
            let name = tc.function.name.trim().to_ascii_lowercase();
            name == "klar.news" || name == "klar.lookup" || name.contains("news") || name.contains("lookup")
        })
    })
}

fn inject_assist_speaker(body: &mut AssistRequest, note: &str) {
    let existing = body.extra_system.as_deref().map(str::trim).unwrap_or("");
    let merged = if existing.is_empty() { note.to_string() } else { format!("{existing}\n{note}") };
    if merged.chars().count() <= ASSIST_EXTRA_LIMIT {
        body.extra_system = Some(merged);
    }
}

fn inject_chat_speaker(body: &mut ChatRequest, note: &str) {
    if let Some(sys) = body.messages.iter_mut().find(|m| m.role == "system") {
        let trimmed = sys.content.trim();
        let merged = if trimmed.is_empty() { note.to_string() } else { format!("{trimmed}\n\n{note}") };
        if merged.chars().count() <= CHAT_MESSAGE_CHARS_LIMIT {
            sys.content = merged;
        }
    } else if body.messages.len() < CHAT_MESSAGES_LIMIT {
        body.messages.insert(0, crate::llm::ChatMessage::new("system", note));
    }
}

#[cfg(test)]
#[path = "llm_endpoint_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "llm_models_auth_tests.rs"]
mod models_auth_tests;
