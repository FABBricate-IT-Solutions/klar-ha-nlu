//! HTTP API & SSE stream for the embedded Klar Voice engine (`/api/v2/voice/...`).

use crate::io::state::AppState;
use crate::voice::accel::detect_hardware;
use crate::voice::config::{RejectFeedbackMode, VoiceSettingsPatch};
use crate::voice::enroll::GuidedEnrollment;
use crate::voice::feedback::{deliver_guard_feedback, sound_wav, GuardRejectKind, GuardRejectNotice};
use crate::voice::people::{PersonPreferences, PersonThings};
use crate::voice::satellites::{ActiveSatelliteEnroll, SatellitePatch};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, StatusCode};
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
use tokio_stream::wrappers::ReceiverStream;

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
        .route("/api/v2/voice/satellites/{id}/test-feedback", post(post_sat_test_feedback))
        .route("/api/v2/voice/satellites/{id}/test-led", post(post_sat_test_led))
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

/// Public synthesized WAV sound endpoints (no token) so ESPHome / HA satellites can fetch cue tones directly.
pub fn public_sound_routes() -> Router<AppState> {
    Router::new().route("/api/v2/voice/sounds/{name}", get(get_voice_sound))
}

async fn get_voice_sound(Path(name): Path<String>) -> axum::response::Response {
    match sound_wav(&name) {
        Some(bytes) => {
            ([(header::CONTENT_TYPE, "audio/wav"), (header::CACHE_CONTROL, "public, max-age=86400")], bytes.to_vec()).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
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
    let hardware = detect_hardware(settings.stt_accelerator);
    let local_stt_ready = rt.local_stt.is_model_installed(&settings.local_stt_model);
    let tts_status = rt.tts.status(&settings);
    let stt_trainer = rt.stt_trainer.status();
    let last_benchmark = crate::voice::benchmark::load_last_benchmark(&rt.voice_dir);
    Ok(Json(json!({
        "health": health,
        "settings": settings.redacted(),
        "ha": ha,
        "models": models,
        "hardware": hardware,
        "local_stt_ready": local_stt_ready,
        "tts": tts_status,
        "stt_trainer": stt_trainer,
        "last_benchmark": last_benchmark,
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
    let ha_creds_changed = patch.ha_url.is_some() || patch.ha_token.as_deref().is_some_and(|t| !t.trim().is_empty());
    let stt_runtime_changed = patch.local_stt_model.is_some() || patch.stt_accelerator.is_some();
    let tts_runtime_changed = patch.tts_engine.is_some()
        || patch.tts_accelerator.is_some()
        || patch.tts_kokoro_dir.is_some()
        || patch.tts_model.is_some()
        || patch.tts_voice.is_some();
    let boost_changed = patch.asr_boost_full_commands.is_some() || patch.auto_asr_boost.is_some();
    let updated = state.voice.settings.update(patch).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    if ha_creds_changed {
        state.voice.ha.notify_credentials_changed();
    }
    if stt_runtime_changed {
        state.voice.local_stt.clear_cache();
    }
    if tts_runtime_changed {
        state.voice.tts.clear_cache();
    }
    state.voice.tts.reconfigure_cache(&updated);
    crate::llm::set_local_llm_accelerator(updated.llm_accelerator);
    if boost_changed {
        state.voice.invalidate_asr_boost_cache();
    }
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
    if models.is_downloading(&id) {
        return Ok(Json(json!({ "started": false, "already_downloading": true })));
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
    let ids: Vec<String> = state
        .voice
        .models
        .list()
        .into_iter()
        .filter(|m| {
            m.role != "stt"
                && m.role != "tts"
                && m.role != "llm"
                && !m.present
                && m.downloadable
                && !state.voice.models.is_downloading(&m.key)
        })
        .map(|m| m.key)
        .collect();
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
    let voice = Arc::clone(&state.voice);
    let info = tokio::task::spawn_blocking(move || {
        let path = voice.models.save_uploaded(&id, &body)?;
        voice.reload_models();
        Ok::<_, String>(path)
    })
    .await
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!(info)))
}

async fn delete_model(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    crate::llm::global_local_llm().unload();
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
    prefs: Option<PersonPreferences>,
}

#[derive(Deserialize)]
struct PersonPatchIn {
    name: Option<String>,
    color: Option<String>,
    things: Option<PersonThings>,
    prefs: Option<PersonPreferences>,
}

async fn get_people(State(state): State<AppState>) -> ApiResult {
    Ok(Json(json!({ "people": state.voice.people.list() })))
}

async fn post_person(State(state): State<AppState>, Json(body): Json<PersonCreateIn>) -> ApiResult {
    let created = state
        .voice
        .people
        .add_with_prefs(&body.name, body.color, body.things, body.prefs)
        .map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!(created)))
}

async fn patch_person(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<PersonPatchIn>) -> ApiResult {
    let updated = state
        .voice
        .people
        .update_with_prefs(&id, body.name, body.color, body.things, body.prefs)
        .map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    Ok(Json(json!(updated)))
}

async fn delete_person(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    state.voice.people.delete(&id).map_err(|e| err_json(StatusCode::NOT_FOUND, e))?;
    state.voice.clear_recent_speaker_if(&id);
    state.voice.browser_enrolls.write().remove(&id);
    state.voice.satellites.stop_enrollments_for_person(&id);
    if let Some(iso) = state.voice.current_isolator() {
        iso.invalidate_person(&id);
    }
    Ok(Json(json!({ "deleted": id })))
}

async fn get_satellites(State(state): State<AppState>) -> ApiResult {
    Ok(Json(json!({ "satellites": state.voice.satellites.list() })))
}

async fn patch_satellite(State(state): State<AppState>, Path(id): Path<String>, Json(patch): Json<SatellitePatch>) -> ApiResult {
    let updated = state.voice.satellites.patch(&id, patch).map_err(|e| {
        let status = if e.contains("not found") { StatusCode::NOT_FOUND } else { StatusCode::BAD_REQUEST };
        err_json(status, e)
    })?;
    Ok(Json(json!(updated)))
}

#[derive(Deserialize)]
struct TestFeedbackIn {
    kind: Option<String>,
    mode: Option<RejectFeedbackMode>,
}

async fn post_sat_test_feedback(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<TestFeedbackIn>) -> ApiResult {
    let settings = state.voice.settings.get();
    let sat_cfg = state.voice.satellites.get_config(&id);
    let kind = if body.kind.as_deref() == Some("authz") { GuardRejectKind::Authz } else { GuardRejectKind::VoiceMatch };
    let mode = body.mode.unwrap_or_else(|| match kind {
        GuardRejectKind::VoiceMatch => match sat_cfg.effective_reject_feedback(settings.reject_feedback) {
            RejectFeedbackMode::Off => RejectFeedbackMode::Sound,
            other => other,
        },
        GuardRejectKind::Authz => match settings.authz_reject_feedback {
            RejectFeedbackMode::Off => RejectFeedbackMode::Sound,
            other => other,
        },
    });
    let notice = GuardRejectNotice {
        satellite_id: id.clone(),
        satellite_name: sat_cfg.name,
        kind,
        mode,
        language: settings.default_language.clone(),
        reason: "test feedback".to_string(),
        score: None,
        threshold: None,
        speaker_name: None,
        custom_sound_url: settings.reject_sound_url,
    };
    let rt = Arc::clone(&state.voice);
    tokio::spawn(async move {
        deliver_guard_feedback(rt, notice).await;
    });
    Ok(Json(json!({ "ok": true, "satellite_id": id, "kind": kind.as_str(), "mode": mode })))
}

#[derive(Deserialize)]
struct TestLedIn {
    led_entity: Option<String>,
    color: Option<String>,
    effect: Option<String>,
}

async fn post_sat_test_led(State(state): State<AppState>, Path(id): Path<String>, Json(body): Json<TestLedIn>) -> ApiResult {
    let sat_cfg = state.voice.satellites.get_config(&id);
    let led_entity = body
        .led_entity
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or(sat_cfg.led_entity)
        .ok_or_else(|| err_json(StatusCode::BAD_REQUEST, "no LED light entity configured on this satellite"))?;
    let color = body
        .color
        .as_deref()
        .map(str::trim)
        .filter(|s| s.starts_with('#'))
        .map(String::from)
        .or_else(|| state.voice.people.list().into_iter().next().map(|p| p.color))
        .unwrap_or_else(|| "#4F8A6E".to_string());
    let effect = body.effect.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(sat_cfg.led_effect.as_str()).to_string();
    let ha = Arc::clone(&state.voice.ha);
    let ent_bg = led_entity.clone();
    let col_bg = color.clone();
    let eff_bg = effect.clone();
    tokio::spawn(async move {
        let _ = ha.flash_person_led(&ent_bg, &col_bg, &eff_bg).await;
    });
    Ok(Json(json!({ "ok": true, "satellite_id": id, "led_entity": led_entity, "color": color, "effect": effect })))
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
    let model_key = settings.resolved_model_key();
    let voice = Arc::clone(&state.voice);
    let embedder = tokio::task::spawn_blocking(move || voice.embedders.get(model_key))
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(|e| err_json(StatusCode::SERVICE_UNAVAILABLE, e))?;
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

    if body.trigger_prompt.unwrap_or(true) {
        let prompt_msg = if lang.starts_with("de") {
            "Stimm-Training gestartet. Lies jetzt die Sätze vor."
        } else {
            "Voice enrollment started. Please read the sentences aloud."
        }
        .to_string();
        let voice_bg = Arc::clone(&state.voice);
        let sat_id_bg = id.clone();
        let person_id_bg = body.person_id.clone();
        // Trigger the HA satellite prompt in the background so `ask_question` does not block the UI
        // from displaying the live enrollment passage while waiting for the first utterance.
        tokio::spawn(async move {
            if let Err(e) = voice_bg.ha.trigger_satellite_enrollment_prompt(&sat_id_bg, &prompt_msg).await {
                voice_bg.events.push_log("warn", "enroll", format!("Satellite prompt error ({sat_id_bg}): {e}"));
                voice_bg
                    .events
                    .emit("satellite_enroll_prompt_error", json!({ "satellite_id": sat_id_bg, "person_id": person_id_bg, "error": e }));
            }
        });
    }

    Ok(Json(json!({
        "active": true,
        "satellite_id": id,
        "person_id": body.person_id,
        "sentence_index": idx,
        "sentence_text": sentence,
        "target_s": target_s,
        "prompt_error": Value::Null,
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
        let speech = {
            let mut g = enr.enrollment.lock();
            let _ = g.flush();
            g.speech_audio()
        };
        let settings = state.voice.settings.get();
        let model_key = settings.resolved_model_key();
        let voice = Arc::clone(&state.voice);
        let pid = enr.person_id.clone();
        let source = format!("satellite:{id}");
        let meta = tokio::task::spawn_blocking(move || {
            let embedder = voice.embedders.get(model_key).map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e))?;
            let vad = voice.current_vad();
            let m = voice
                .people
                .add_voice_sample(&pid, &speech, &source, vad.as_ref(), embedder.as_ref(), true)
                .map_err(|e| (StatusCode::BAD_REQUEST, e))?;
            if let Some(iso) = voice.current_isolator() {
                iso.invalidate_person(&pid);
            }
            Ok::<_, (StatusCode, String)>(m)
        })
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map_err(|(code, e)| err_json(code, e))?;
        return Ok(Json(json!({ "stopped": true, "saved": true, "sample": meta })));
    }
    Ok(Json(json!({ "stopped": true, "saved": false })))
}

async fn get_live_sse(State(state): State<AppState>) -> axum::response::Response {
    let mut rx = state.voice.events.subscribe();
    let (tx, out) = mpsc::channel::<Result<Event, Infallible>>(128);
    let init_health = state.voice.health_summary();
    tokio::spawn(async move {
        let hello = Event::default().event("hello").json_data(&init_health).unwrap_or_else(|_| Event::default().data("{}"));
        if tx.send(Ok(hello)).await.is_err() {
            return;
        }
        loop {
            tokio::select! {
                _ = tx.closed() => break,
                recv = rx.recv() => match recv {
                    Ok(ev) => {
                        let sse = Event::default().event(&ev.event).json_data(&ev).unwrap_or_else(|_| Event::default().data("{}"));
                        match tx.try_send(Ok(sse)) {
                            Ok(()) => {}
                            Err(mpsc::error::TrySendError::Full(_)) => continue,
                            Err(mpsc::error::TrySendError::Closed(_)) => break,
                        }
                    }
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                }
            }
        }
    });
    Sse::new(ReceiverStream::new(out)).keep_alive(KeepAlive::default()).into_response()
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
