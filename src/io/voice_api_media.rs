//! Media, enrollment audio, session playback & Voice Match replay endpoints (`/api/v2/voice/...`).

use crate::io::state::AppState;
use crate::io::voice_api::err_json;
use crate::voice::audio::{decode_wav_bytes, pcm16_to_f32};
use crate::voice::config::{SpeakerModelKey, SAMPLE_RATE};
use crate::voice::enroll::{default_passage, GuidedEnrollment};
use crate::voice::satellites::MAX_CHIME_CUT_MS;
use crate::voice::voice_match::{AccessPolicy, VoiceMatchConfig, VoiceMatchSession};
use crate::voice::BrowserEnrollSession;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

type ApiResult = Result<Json<Value>, (StatusCode, Json<Value>)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v2/voice/enroll/passage", get(get_passage))
        .route("/api/v2/voice/people/{id}/enroll/start", post(post_browser_enroll_start))
        .route("/api/v2/voice/people/{id}/enroll/chunk", post(post_browser_enroll_chunk))
        .route("/api/v2/voice/people/{id}/enroll/finish", post(post_browser_enroll_finish))
        .route("/api/v2/voice/people/{id}/samples", post(post_upload_sample))
        .route("/api/v2/voice/people/{id}/samples/{sample_id}/audio", get(get_sample_audio))
        .route("/api/v2/voice/people/{id}/samples/{sample_id}", delete(delete_sample))
        .route("/api/v2/voice/sessions", get(get_sessions).delete(delete_sessions))
        .route("/api/v2/voice/sessions/{id}", get(get_session).delete(delete_session))
        .route("/api/v2/voice/sessions/{id}/audio", get(get_session_audio))
        .route("/api/v2/voice/sessions/{id}/assign", post(post_assign_session))
        .route("/api/v2/voice/sessions/{id}/replay", post(post_replay_session))
        .layer(DefaultBodyLimit::max(32 * 1024 * 1024))
}

#[derive(Deserialize)]
struct PassageQuery {
    language: Option<String>,
}

async fn get_passage(State(state): State<AppState>, Query(q): Query<PassageQuery>) -> ApiResult {
    let lang = q.language.unwrap_or_else(|| state.voice.settings.get().default_language);
    Ok(Json(json!({ "language": lang, "sentences": default_passage(&lang) })))
}

#[derive(Deserialize)]
struct BrowserEnrollStartIn {
    language: Option<String>,
    target_s: Option<f32>,
}

async fn post_browser_enroll_start(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<BrowserEnrollStartIn>,
) -> ApiResult {
    if state.voice.people.get(&id).is_none() {
        return Err(err_json(StatusCode::NOT_FOUND, "person not found"));
    }
    state.voice.prune_stale_browser_enrolls();
    let settings = state.voice.settings.get();
    let lang = body.language.unwrap_or_else(|| settings.default_language.clone());
    let target_s = body.target_s.unwrap_or(14.0);
    let model_key = settings.resolved_model_key();
    let voice = Arc::clone(&state.voice);
    let embedder = tokio::task::spawn_blocking(move || voice.embedders.get(model_key))
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(|e| err_json(StatusCode::SERVICE_UNAVAILABLE, e))?;
    let vad = state.voice.current_vad();
    let guided = GuidedEnrollment::new(embedder, vad.as_ref(), target_s, &lang);
    let (idx, text, _) = guided.current_sentence();
    let session = Arc::new(BrowserEnrollSession {
        person_id: id.clone(),
        language: lang.clone(),
        created_at: Instant::now(),
        enrollment: Mutex::new(guided),
    });
    state.voice.browser_enrolls.write().insert(id, session);
    Ok(Json(json!({
        "started": true,
        "language": lang,
        "target_s": target_s,
        "sentence_index": idx,
        "sentence_text": text,
    })))
}

async fn post_browser_enroll_chunk(State(state): State<AppState>, Path(id): Path<String>, body: Bytes) -> ApiResult {
    let session = state
        .voice
        .browser_enrolls
        .read()
        .get(&id)
        .cloned()
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "no active enrollment session"))?;
    let samples = pcm16_to_f32(&body);
    let events = tokio::task::spawn_blocking(move || session.enrollment.lock().feed(&samples))
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "events": events })))
}

#[derive(Deserialize)]
struct BrowserEnrollFinishIn {
    save: Option<bool>,
}

async fn post_browser_enroll_finish(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<BrowserEnrollFinishIn>,
) -> ApiResult {
    let Some(session) = state.voice.browser_enrolls.write().remove(&id) else {
        return Err(err_json(StatusCode::NOT_FOUND, "no active enrollment session"));
    };
    if !body.save.unwrap_or(true) {
        return Ok(Json(json!({ "saved": false })));
    }
    let speech = {
        let mut g = session.enrollment.lock();
        let _ = g.flush();
        g.speech_audio()
    };
    let settings = state.voice.settings.get();
    let embedder = state.voice.embedders.get(settings.resolved_model_key()).map_err(|e| err_json(StatusCode::SERVICE_UNAVAILABLE, e))?;
    let vad = state.voice.current_vad();
    let voice = Arc::clone(&state.voice);
    let pid = session.person_id.clone();
    let meta = tokio::task::spawn_blocking(move || {
        let m = voice.people.add_voice_sample(&pid, &speech, "browser", vad.as_ref(), embedder.as_ref(), true)?;
        if let Some(iso) = voice.current_isolator() {
            iso.invalidate_person(&pid);
        }
        Ok::<_, String>(m)
    })
    .await
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!({ "saved": true, "sample": meta })))
}

async fn post_upload_sample(State(state): State<AppState>, Path(id): Path<String>, body: Bytes) -> ApiResult {
    if state.voice.people.get(&id).is_none() {
        return Err(err_json(StatusCode::NOT_FOUND, "person not found"));
    }
    let audio = decode_wav_bytes(&body, SAMPLE_RATE).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    let settings = state.voice.settings.get();
    let embedder = state.voice.embedders.get(settings.resolved_model_key()).map_err(|e| err_json(StatusCode::SERVICE_UNAVAILABLE, e))?;
    let vad = state.voice.current_vad();
    let voice = Arc::clone(&state.voice);
    let meta = tokio::task::spawn_blocking(move || {
        let m = voice.people.add_voice_sample(&id, &audio, "upload", vad.as_ref(), embedder.as_ref(), false)?;
        if let Some(iso) = voice.current_isolator() {
            iso.invalidate_person(&id);
        }
        Ok::<_, String>(m)
    })
    .await
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!(meta)))
}

async fn get_sample_audio(State(state): State<AppState>, Path((id, sample_id)): Path<(String, String)>) -> Response {
    let Some(path) = state.voice.people.sample_wav_path(&id, &sample_id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, "audio/wav")], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn delete_sample(State(state): State<AppState>, Path((id, sample_id)): Path<(String, String)>) -> ApiResult {
    let model_key = state.voice.settings.get().resolved_model_key();
    let voice = Arc::clone(&state.voice);
    let sid = sample_id.clone();
    tokio::task::spawn_blocking(move || {
        let embedder = voice.embedders.get(model_key).map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e))?;
        voice.people.delete_voice_sample(&id, &sid, embedder.as_ref()).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
        if let Some(iso) = voice.current_isolator() {
            iso.invalidate_person(&id);
        }
        Ok::<_, (StatusCode, String)>(())
    })
    .await
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|(code, e)| err_json(code, e))?;
    Ok(Json(json!({ "deleted": sample_id })))
}

#[derive(Deserialize)]
struct SessionsQuery {
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct DeleteSessionsQuery {
    #[serde(default)]
    all: bool,
    older_than_hours: Option<f64>,
    from_ms: Option<u64>,
    to_ms: Option<u64>,
}

async fn get_sessions(State(state): State<AppState>, Query(q): Query<SessionsQuery>) -> ApiResult {
    let limit = q.limit.unwrap_or(50).clamp(1, 2000);
    Ok(Json(json!({ "sessions": state.voice.sessions.list(limit) })))
}

async fn delete_sessions(State(state): State<AppState>, Query(q): Query<DeleteSessionsQuery>) -> ApiResult {
    let (deleted, remaining) = state
        .voice
        .sessions
        .delete_matching(q.all, q.older_than_hours, q.from_ms, q.to_ms)
        .map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    if deleted > 0 {
        state.voice.events.emit("sessions_cleared", json!({ "deleted": deleted, "remaining": remaining }));
    }
    Ok(Json(json!({ "deleted": deleted, "remaining": remaining })))
}

async fn get_session(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    let rec = state.voice.sessions.get(&id).ok_or_else(|| err_json(StatusCode::NOT_FOUND, "session not found"))?;
    Ok(Json(json!(rec)))
}

async fn delete_session(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    state.voice.sessions.delete(&id).map_err(|e| err_json(StatusCode::NOT_FOUND, e))?;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Deserialize)]
struct AudioQuery {
    variant: Option<String>,
}

async fn get_session_audio(State(state): State<AppState>, Path(id): Path<String>, Query(q): Query<AudioQuery>) -> Response {
    let clean = q.variant.as_deref() == Some("clean");
    let Some(path) = state.voice.sessions.wav_path(&id, clean).or_else(|| state.voice.sessions.wav_path(&id, false)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, "audio/wav")], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct AssignIn {
    person_id: String,
    use_clean: Option<bool>,
}

async fn post_assign_session(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<AssignIn>) -> ApiResult {
    let use_clean = body.use_clean.unwrap_or(true);
    let model_key = state.voice.settings.get().resolved_model_key();
    let voice = Arc::clone(&state.voice);
    let pid = body.person_id.clone();
    let sid = id.clone();
    let meta = tokio::task::spawn_blocking(move || {
        let audio = voice.sessions.read_audio(&sid, use_clean).map_err(|e| (StatusCode::NOT_FOUND, e))?;
        let embedder = voice.embedders.get(model_key).map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e))?;
        let vad = voice.current_vad();
        let m = voice
            .people
            .add_voice_sample(&pid, &audio, &format!("session:{sid}"), vad.as_ref(), embedder.as_ref(), false)
            .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
        let _ = voice.sessions.mark_assigned(&sid, &pid);
        if let Some(iso) = voice.current_isolator() {
            iso.invalidate_person(&pid);
        }
        Ok::<_, (StatusCode, String)>(m)
    })
    .await
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|(code, e)| err_json(code, e))?;
    Ok(Json(json!({ "assigned": true, "sample": meta })))
}

#[derive(Deserialize)]
struct ReplayIn {
    recognition_threshold: Option<f32>,
    other_voice_threshold: Option<f32>,
    trimming_enabled: Option<bool>,
    denoise_enabled: Option<bool>,
    policy: Option<AccessPolicy>,
    take_short_answers: Option<bool>,
    is_followup: Option<bool>,
    chime_cut_ms: Option<u32>,
    model: Option<SpeakerModelKey>,
}

async fn post_replay_session(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<ReplayIn>) -> ApiResult {
    let settings = state.voice.settings.get();
    let model_key = body.model.unwrap_or_else(|| settings.resolved_model_key());
    let voice = Arc::clone(&state.voice);
    let sat_cfg = voice.sessions.get(&id).map(|rec| voice.satellites.get_config(&rec.satellite_id));
    let default_policy =
        sat_cfg.as_ref().map(|s| if s.voice_match_enabled { s.policy } else { AccessPolicy::Anyone }).unwrap_or(AccessPolicy::Anyone);
    let effective_policy = body.policy.unwrap_or(default_policy);
    let allowed_people = if effective_policy == AccessPolicy::Groups {
        sat_cfg.as_ref().map(|s| voice.resolve_group_people(&s.allowed_groups)).unwrap_or_default()
    } else {
        sat_cfg.as_ref().map(|s| s.allowed_people.clone()).unwrap_or_default()
    };
    let default_rec_thr = sat_cfg
        .as_ref()
        .map(|s| s.effective_recognition_threshold(settings.recognition_threshold(model_key)))
        .unwrap_or_else(|| settings.recognition_threshold(model_key));
    let default_other_thr = sat_cfg
        .as_ref()
        .map(|s| s.effective_other_voice_threshold(settings.other_voice_threshold(model_key)))
        .unwrap_or_else(|| settings.other_voice_threshold(model_key));
    let default_trimming = sat_cfg.as_ref().map(|s| s.voice_match_enabled && s.trimming_enabled).unwrap_or(true);
    let default_denoise = sat_cfg.as_ref().map(|s| s.denoise_enabled && settings.spectral_denoise).unwrap_or(settings.spectral_denoise);
    let default_chime_cut_ms = sat_cfg.as_ref().map(|s| s.effective_chime_cut_ms()).unwrap_or(0);
    let eos = sat_cfg.as_ref().and_then(|s| s.eos_override).unwrap_or(settings.finished_speaking);

    let cfg = VoiceMatchConfig {
        policy: effective_policy,
        allowed_people,
        recognition_threshold: body.recognition_threshold.filter(|v| v.is_finite()).map(|v| v.clamp(0.10, 0.95)).unwrap_or(default_rec_thr),
        other_voice_threshold: body
            .other_voice_threshold
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.05, 0.85))
            .unwrap_or(default_other_thr),
        trimming_enabled: body.trimming_enabled.unwrap_or(default_trimming),
        denoise_enabled: body.denoise_enabled.unwrap_or(default_denoise),
        eos_silence_s: eos.silence_seconds(),
        trailing_silence_s: settings.trailing_silence_s,
        take_short_answers: body.take_short_answers.unwrap_or(settings.take_short_answers),
        is_followup: body.is_followup.unwrap_or(false),
        chime_cut_ms: body.chime_cut_ms.map(|v| v.min(MAX_CHIME_CUT_MS)).unwrap_or(default_chime_cut_ms),
        ..VoiceMatchConfig::default()
    };
    let summary = tokio::task::spawn_blocking(move || {
        let audio = voice.sessions.read_audio(&id, false).map_err(|e| (StatusCode::NOT_FOUND, e))?;
        let embedder = voice.embedders.get(model_key).map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e))?;
        let vad = voice.current_vad();
        let _ = voice.people.ensure_profiles(embedder.as_ref());
        let mut session = VoiceMatchSession::new(cfg, embedder, vad.as_ref(), Arc::clone(&voice.people));
        for chunk in audio.chunks(1024) {
            let _ = session.feed(chunk);
            if session.is_ended() {
                break;
            }
        }
        let (_, summary) = session.finish();
        Ok::<_, (StatusCode, String)>(summary)
    })
    .await
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|(code, e)| err_json(code, e))?;
    Ok(Json(json!({ "summary": summary })))
}
