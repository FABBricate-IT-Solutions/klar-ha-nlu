//! HTTP API & SSE stream for the embedded Klar Voice engine (`/api/v2/voice/...`).

use crate::io::state::AppState;
use crate::voice::config::VoiceSettingsPatch;
use crate::voice::enroll::GuidedEnrollment;
use crate::voice::people::PersonThings;
use crate::voice::satellites::{ActiveSatelliteEnroll, SatellitePatch};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;
use tokio_stream::wrappers::UnboundedReceiverStream;

type ApiResult = Result<Json<Value>, (StatusCode, Json<Value>)>;

pub(crate) fn err_json(code: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<Value>) {
    (code, Json(json!({ "error": msg.into() })))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v2/voice/status", get(get_status))
        .route("/api/v2/voice/settings", get(get_settings).patch(patch_settings))
        .route("/api/v2/voice/ha", get(get_ha))
        .route("/api/v2/voice/ha/refresh", post(post_ha_refresh))
        .route("/api/v2/voice/models", get(get_models))
        .route("/api/v2/voice/models/download-all", post(post_download_all_models))
        .route("/api/v2/voice/models/{id}/download", post(post_download_model))
        .route("/api/v2/voice/models/{id}", delete(delete_model))
        .route("/api/v2/voice/people", get(get_people).post(post_person))
        .route("/api/v2/voice/people/{id}", patch(patch_person).delete(delete_person))
        .route("/api/v2/voice/satellites", get(get_satellites))
        .route("/api/v2/voice/satellites/{id}", patch(patch_satellite))
        .route("/api/v2/voice/satellites/{id}/enroll/start", post(post_sat_enroll_start))
        .route("/api/v2/voice/satellites/{id}/enroll/prompt", post(post_sat_enroll_prompt))
        .route("/api/v2/voice/satellites/{id}/enroll/stop", post(post_sat_enroll_stop))
        .route("/api/v2/voice/live", get(get_live_sse))
        .route("/api/v2/voice/logs", get(get_logs))
        .layer(DefaultBodyLimit::max(256 * 1024))
}

pub fn model_upload_routes() -> Router<AppState> {
    Router::new().route("/api/v2/voice/models/{id}/upload", post(post_upload_model)).layer(DefaultBodyLimit::max(220 * 1024 * 1024))
}

async fn get_status(State(state): State<AppState>) -> ApiResult {
    let rt = &state.voice;
    let settings = rt.settings.get();
    let health = rt.health_summary();
    let ha = rt.ha.snapshot();
    let models = rt.models.list();
    let people_count = rt.people.list().len();
    let sessions_count = rt.sessions.len();
    let recent_speaker = rt.recent_speaker(300.0);
    let iso_rtf = rt.current_isolator().map(|i| (i.last_rtf() * 100.0).round() / 100.0);
    let iso_model = rt.current_isolator().map(|i| i.chunk_filename().to_string());
    Ok(Json(json!({
        "health": health,
        "settings": settings.redacted(),
        "ha": ha,
        "models": models,
        "people_count": people_count,
        "sessions_count": sessions_count,
        "recent_speaker": recent_speaker,
        "voxlock_model": iso_model,
        "voxlock_last_rtf": iso_rtf,
    })))
}

async fn get_settings(State(state): State<AppState>) -> ApiResult {
    Ok(Json(json!(state.voice.settings.get().redacted())))
}

async fn patch_settings(State(state): State<AppState>, Json(patch): Json<VoiceSettingsPatch>) -> ApiResult {
    let updated = state.voice.settings.update(patch).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    let pruned = state.voice.sessions.prune(updated.session_retention_days, updated.max_stored_sessions);
    if pruned > 0 {
        state.voice.events.emit("sessions_cleared", json!({ "deleted": pruned, "remaining": state.voice.sessions.len() }));
    }
    Ok(Json(json!(updated.redacted())))
}

async fn get_ha(State(state): State<AppState>) -> ApiResult {
    Ok(Json(json!(state.voice.ha.snapshot())))
}

async fn post_ha_refresh(State(state): State<AppState>) -> ApiResult {
    let snap = state.voice.ha.refresh_now().await.map_err(|e| err_json(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(json!(snap)))
}

async fn get_models(State(state): State<AppState>) -> ApiResult {
    Ok(Json(json!({
        "onnx_compiled": cfg!(feature = "voice-onnx"),
        "models_dir": state.voice.models_dir.display().to_string(),
        "models": state.voice.models.list(),
    })))
}

async fn post_download_model(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    let models = Arc::clone(&state.voice.models);
    let voice = Arc::clone(&state.voice);
    if crate::voice::models::find_spec(&id).is_none() {
        return Err(err_json(StatusCode::NOT_FOUND, format!("unknown model '{id}'")));
    }
    models.mark_queued(std::slice::from_ref(&id));
    tokio::spawn(async move {
        if models.download(&id).await.is_ok() {
            let v = Arc::clone(&voice);
            let _ = tokio::task::spawn_blocking(move || v.reload_models()).await;
        }
    });
    Ok(Json(json!({ "started": true })))
}

async fn post_download_all_models(State(state): State<AppState>) -> ApiResult {
    let voice = Arc::clone(&state.voice);
    let ids: Vec<String> = state.voice.models.list().into_iter().filter(|m| !m.present && m.downloadable).map(|m| m.key).collect();
    if ids.is_empty() {
        return Ok(Json(json!({ "started": false, "message": "all models already installed" })));
    }
    voice.models.mark_queued(&ids);
    let started_ids = ids.clone();
    tokio::spawn(async move {
        let mut any_ok = false;
        for id in ids {
            if voice.models.download(&id).await.is_ok() {
                any_ok = true;
            }
        }
        if any_ok {
            let v = Arc::clone(&voice);
            let _ = tokio::task::spawn_blocking(move || v.reload_models()).await;
        }
    });
    Ok(Json(json!({ "started": true, "queued": started_ids })))
}

async fn post_upload_model(State(state): State<AppState>, Path(id): Path<String>, body: Bytes) -> ApiResult {
    let info = state.voice.models.save_uploaded(&id, &body).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    let voice = Arc::clone(&state.voice);
    let _ = tokio::task::spawn_blocking(move || voice.reload_models()).await;
    Ok(Json(json!(info)))
}

async fn delete_model(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    state.voice.models.delete(&id).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    let voice = Arc::clone(&state.voice);
    let _ = tokio::task::spawn_blocking(move || voice.reload_models()).await;
    Ok(Json(json!({ "deleted": id })))
}

#[derive(Deserialize)]
struct PersonCreateIn {
    name: String,
    color: Option<String>,
    things: Option<PersonThings>,
}

#[derive(Deserialize)]
struct PersonPatchIn {
    name: Option<String>,
    color: Option<String>,
    things: Option<PersonThings>,
}

async fn get_people(State(state): State<AppState>) -> ApiResult {
    Ok(Json(json!({ "people": state.voice.people.list() })))
}

async fn post_person(State(state): State<AppState>, Json(body): Json<PersonCreateIn>) -> ApiResult {
    let created = state.voice.people.add(&body.name, body.color, body.things).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!(created)))
}

async fn patch_person(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<PersonPatchIn>) -> ApiResult {
    let updated = state.voice.people.update(&id, body.name, body.color, body.things).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!(updated)))
}

async fn delete_person(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    state.voice.people.delete(&id).map_err(|e| err_json(StatusCode::NOT_FOUND, e))?;
    if let Some(iso) = state.voice.current_isolator() {
        iso.invalidate_person(&id);
    }
    Ok(Json(json!({ "deleted": id })))
}

async fn get_satellites(State(state): State<AppState>) -> ApiResult {
    Ok(Json(json!({ "satellites": state.voice.satellites.list() })))
}

async fn patch_satellite(State(state): State<AppState>, Path(id): Path<String>, Json(patch): Json<SatellitePatch>) -> ApiResult {
    let updated = state.voice.satellites.patch(&id, patch).map_err(|e| err_json(StatusCode::NOT_FOUND, e))?;
    Ok(Json(json!(updated)))
}

#[derive(Deserialize)]
struct SatEnrollStartIn {
    person_id: String,
    language: Option<String>,
    target_s: Option<f32>,
    trigger_prompt: Option<bool>,
}

async fn post_sat_enroll_start(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<SatEnrollStartIn>) -> ApiResult {
    if state.voice.people.get(&body.person_id).is_none() {
        return Err(err_json(StatusCode::NOT_FOUND, "person not found"));
    }
    let settings = state.voice.settings.get();
    let lang = body.language.unwrap_or_else(|| settings.default_language.clone());
    let target_s = body.target_s.unwrap_or(14.0);
    let embedder = state.voice.embedders.get(settings.resolved_model_key()).map_err(|e| err_json(StatusCode::SERVICE_UNAVAILABLE, e))?;
    let vad = state.voice.current_vad();
    let guided = GuidedEnrollment::new(embedder, vad.as_ref(), target_s, &lang);
    let (idx, sentence, _) = guided.current_sentence();
    let active = Arc::new(ActiveSatelliteEnroll {
        person_id: body.person_id.clone(),
        satellite_id: id.clone(),
        language: lang.clone(),
        enrollment: Mutex::new(guided),
    });
    state.voice.satellites.start_enrollment(active);

    let mut prompt_error: Option<String> = None;
    if body.trigger_prompt.unwrap_or(true) {
        let prompt_msg = if lang.starts_with("de") {
            "Stimm-Training gestartet. Lies jetzt die Sätze vor."
        } else {
            "Voice enrollment started. Please read the sentences aloud."
        };
        if let Err(e) = state.voice.ha.trigger_satellite_enrollment_prompt(&id, prompt_msg).await {
            prompt_error = Some(e);
        }
    }

    Ok(Json(json!({
        "active": true,
        "satellite_id": id,
        "person_id": body.person_id,
        "sentence_index": idx,
        "sentence_text": sentence,
        "target_s": target_s,
        "prompt_error": prompt_error,
    })))
}

#[derive(Deserialize)]
struct SatPromptIn {
    prompt: Option<String>,
}

async fn post_sat_enroll_prompt(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<SatPromptIn>) -> ApiResult {
    let lang = state
        .voice
        .satellites
        .active_enrollment(&id)
        .map(|e| e.language.clone())
        .unwrap_or_else(|| state.voice.settings.get().default_language);
    let msg = body.prompt.unwrap_or_else(|| {
        if lang.starts_with("de") {
            "Weiter geht's — lies einfach die nächsten Sätze vor."
        } else {
            "Continue reading the next sentences."
        }
        .to_string()
    });
    state.voice.ha.trigger_satellite_enrollment_prompt(&id, &msg).await.map_err(|e| err_json(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct SatEnrollStopIn {
    save: Option<bool>,
}

async fn post_sat_enroll_stop(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<SatEnrollStopIn>) -> ApiResult {
    let Some(enr) = state.voice.satellites.stop_enrollment(&id) else {
        return Ok(Json(json!({ "stopped": true, "saved": false })));
    };
    if body.save.unwrap_or(false) {
        let speech = enr.enrollment.lock().speech_audio();
        let settings = state.voice.settings.get();
        let embedder =
            state.voice.embedders.get(settings.resolved_model_key()).map_err(|e| err_json(StatusCode::SERVICE_UNAVAILABLE, e))?;
        let vad = state.voice.current_vad();
        let meta = state
            .voice
            .people
            .add_voice_sample(&enr.person_id, &speech, &format!("satellite:{id}"), vad.as_ref(), embedder.as_ref(), true)
            .map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
        if let Some(iso) = state.voice.current_isolator() {
            iso.invalidate_person(&enr.person_id);
        }
        return Ok(Json(json!({ "stopped": true, "saved": true, "sample": meta })));
    }
    Ok(Json(json!({ "stopped": true, "saved": false })))
}

async fn get_live_sse(State(state): State<AppState>) -> axum::response::Response {
    let mut rx = state.voice.events.subscribe();
    let (tx, out) = mpsc::unbounded_channel::<Result<Event, Infallible>>();
    let init_health = state.voice.health_summary();
    tokio::spawn(async move {
        let _ = tx.send(Ok(Event::default().event("hello").json_data(&init_health).unwrap_or_else(|_| Event::default().data("{}"))));
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let sse = Event::default().event(&ev.event).json_data(&ev).unwrap_or_else(|_| Event::default().data("{}"));
                    if tx.send(Ok(sse)).is_err() {
                        break;
                    }
                }
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            }
        }
    });
    Sse::new(UnboundedReceiverStream::new(out)).keep_alive(KeepAlive::default()).into_response()
}

#[derive(Deserialize)]
struct LogsQuery {
    limit: Option<usize>,
}

async fn get_logs(State(state): State<AppState>, Query(q): Query<LogsQuery>) -> ApiResult {
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let entries = state.voice.events.recent_logs(limit);
    Ok(Json(json!({ "logs": entries })))
}
