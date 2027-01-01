//! HTTP API endpoints for Klar Voice Auto-Benchmark, Automatic STT Trainer,
//! Unified TTS Inference (`kokoro`, `neutts-mini`, `ming-tts`, `qwentts`), and STT Boost Verification.

use crate::io::state::AppState;
use crate::io::voice_api::err_json;
use crate::speech::{build_asr_boost_with_options, command_vocabulary_for_catalog, estimate_tokens, AsrBoostOptions, DEFAULT_MAX_TOKENS};
use crate::voice::accel::SttAccelerator;
use crate::voice::benchmark::{load_last_benchmark, run_auto_benchmark};
use crate::voice::config::VoiceSettingsPatch;
use crate::voice::tts::{pcm16_to_wav, TtsEngineKind, TtsSynthOptions};
use crate::voice::tts_voices::{base64_decode, base64_encode, SaveVoiceInput, TtsVoiceKind};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

type ApiResult = Result<Json<Value>, (StatusCode, Json<Value>)>;

pub fn routes() -> Router<AppState> {
    let audio_upload_routes = Router::new()
        .route("/api/v2/voice/tts/synthesize", post(post_tts_synthesize))
        .route("/api/v2/voice/tts/voices", get(get_tts_voices).post(post_tts_voice))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024));

    Router::new()
        .route("/api/v2/voice/benchmark", get(get_benchmark).post(post_benchmark))
        .route("/api/v2/voice/stt-trainer", get(get_stt_trainer))
        .route("/api/v2/voice/stt-trainer/auto-train", post(post_stt_auto_train))
        .route("/api/v2/voice/stt-trainer/rules", post(post_stt_rule))
        .route("/api/v2/voice/stt-trainer/rules/{heard}", delete(delete_stt_rule))
        .route("/api/v2/voice/stt-trainer/correct", post(post_stt_correct))
        .route("/api/v2/voice/tts/status", get(get_tts_status))
        .route("/api/v2/voice/tts/voices/{id}", delete(delete_tts_voice))
        .route("/api/v2/voice/tts/voices/{id}/activate", post(post_tts_voice_activate))
        .route("/api/v2/voice/tts/voices/{id}/export", get(get_tts_voice_export))
        .route("/api/v2/voice/tts/cache/clear", post(post_tts_cache_clear))
        .route("/api/v2/voice/asr-boost/verify", get(get_asr_boost_verify))
        .layer(DefaultBodyLimit::max(512 * 1024))
        .merge(audio_upload_routes)
}

async fn get_benchmark(State(state): State<AppState>) -> ApiResult {
    let last = load_last_benchmark(&state.voice.voice_dir);
    let settings = state.voice.settings.get();
    let hardware = crate::voice::accel::detect_hardware(settings.stt_accelerator);
    Ok(Json(json!({ "hardware": hardware, "last": last })))
}

#[derive(Deserialize)]
struct BenchmarkRunIn {
    run_stt: Option<bool>,
    run_tts: Option<bool>,
    apply: Option<bool>,
    language: Option<String>,
}

async fn post_benchmark(State(state): State<AppState>, Json(body): Json<BenchmarkRunIn>) -> ApiResult {
    let run_stt = body.run_stt.unwrap_or(true);
    let run_tts = body.run_tts.unwrap_or(true);
    let apply = body.apply.unwrap_or(false);
    let report = run_auto_benchmark(&state.voice, run_stt, run_tts, apply, body.language.as_deref())
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!(report)))
}

async fn get_stt_trainer(State(state): State<AppState>) -> ApiResult {
    Ok(Json(json!(state.voice.stt_trainer.status())))
}

async fn post_stt_auto_train(State(state): State<AppState>) -> ApiResult {
    let home = state.home.snapshot().await;
    let wrong_cases = state.wrong_cases.load();
    let sessions = state.voice.sessions.list(200);
    let mut rows: Vec<(String, String, String, Option<String>, Option<f32>, Option<f32>)> = sessions
        .into_iter()
        .filter(|s| !s.summary.rejected && !s.transcript.trim().is_empty())
        .map(|s| {
            let wav = state.voice.sessions.wav_path(&s.id, true).map(|p| p.display().to_string());
            (s.id, s.transcript, s.language, wav, None, Some(s.summary.trimmed_speech_s))
        })
        .collect();
    // Also feed successful turns from Klar's Conversation Journal to promote real household vocabulary into Tier-1 STT Boost.
    let def_lang = state.voice.settings.get().default_language;
    for turn in state.journal.list() {
        if turn.decision == "execute" {
            if let Some(txt) = turn.text.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                rows.push((format!("journal-{}", turn.ts_ms), txt.to_string(), def_lang.clone(), None, None, None));
            }
        }
    }
    let report = state.voice.stt_trainer.auto_train(&home, &wrong_cases, &rows);
    state.voice.invalidate_asr_boost_cache();
    Ok(Json(json!({ "report": report, "status": state.voice.stt_trainer.status() })))
}

#[derive(Deserialize)]
struct AddRuleIn {
    heard: String,
    target: String,
    language: Option<String>,
}

async fn post_stt_rule(State(state): State<AppState>, Json(body): Json<AddRuleIn>) -> ApiResult {
    let lang = body.language.unwrap_or_else(|| state.voice.settings.get().default_language);
    let rule = state.voice.stt_trainer.add_rule(&body.heard, &body.target, &lang).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    state.voice.invalidate_asr_boost_cache();
    Ok(Json(json!({ "rule": rule })))
}

async fn delete_stt_rule(State(state): State<AppState>, Path(heard): Path<String>) -> ApiResult {
    let removed = state.voice.stt_trainer.delete_rule(&heard);
    if removed {
        state.voice.invalidate_asr_boost_cache();
    }
    Ok(Json(json!({ "deleted": removed, "heard": heard })))
}

#[derive(Deserialize)]
struct CorrectTranscriptIn {
    raw_transcript: String,
    corrected_transcript: String,
    session_id: Option<String>,
    language: Option<String>,
}

async fn post_stt_correct(State(state): State<AppState>, Json(body): Json<CorrectTranscriptIn>) -> ApiResult {
    let lang = body.language.unwrap_or_else(|| state.voice.settings.get().default_language);
    let (wav_path, snr_db, dur_s) = match body.session_id.as_deref() {
        Some(sid) => {
            let rec = state.voice.sessions.get(sid);
            let wav = state.voice.sessions.wav_path(sid, true).map(|p| p.display().to_string());
            (wav, None, rec.as_ref().map(|r| r.summary.trimmed_speech_s))
        }
        None => (None, None, None),
    };
    let (rules, sample) = state
        .voice
        .stt_trainer
        .learn_correction(
            &body.raw_transcript,
            &body.corrected_transcript,
            &lang,
            body.session_id,
            wav_path,
            snr_db,
            dur_s,
            "session_correction",
        )
        .map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
    state.voice.invalidate_asr_boost_cache();
    Ok(Json(json!({ "learned_rules": rules, "sample": sample, "status": state.voice.stt_trainer.status() })))
}

async fn probe_all_server_voices(state: &AppState) -> (Vec<String>, Vec<(String, String, Vec<String>)>) {
    let settings = state.voice.settings.get();
    let up = settings.tts_upstream_url.clone();
    let qw = settings.tts_qwen_url.clone();
    let qm = settings.tts_qwen_model.clone();
    let (models, nv, mv, qv) = tokio::join!(
        state.voice.tts.probe_upstream_models(&up),
        state.voice.tts.probe_upstream_voices(&up, Some("neutts-mini")),
        state.voice.tts.probe_upstream_voices(&up, Some("ming-tts")),
        async {
            if !qw.trim().is_empty() {
                state.voice.tts.probe_upstream_voices(&qw, None).await
            } else {
                Vec::new()
            }
        }
    );
    let mut probed = Vec::new();
    if !nv.is_empty() {
        probed.push(("neutts_mini".to_string(), "neutts-mini".to_string(), nv));
    }
    if !mv.is_empty() {
        probed.push(("ming_tts".to_string(), "ming-tts".to_string(), mv));
    }
    if !qv.is_empty() {
        probed.push(("qwentts".to_string(), qm, qv));
    }
    (models, probed)
}

async fn get_tts_status(State(state): State<AppState>) -> ApiResult {
    let settings = state.voice.settings.get();
    let (upstream_models, probed) = probe_all_server_voices(&state).await;
    let status = state.voice.tts.status_with_server_voices(&settings, &probed);
    Ok(Json(json!({ "status": status, "upstream_models": upstream_models })))
}

async fn get_tts_voices(State(state): State<AppState>) -> ApiResult {
    let settings = state.voice.settings.get();
    let (upstream_models, probed) = probe_all_server_voices(&state).await;
    let status = state.voice.tts.status_with_server_voices(&settings, &probed);
    Ok(Json(json!({
        "active_engine": settings.tts_engine,
        "resolved_engine": status.active_engine,
        "active_model": settings.tts_model,
        "active_voice": settings.tts_voice,
        "standard_voices": status.standard_voices,
        "saved_voices": status.saved_voices,
        "capabilities": status.capabilities,
        "upstream_models": upstream_models,
    })))
}

#[derive(Deserialize)]
struct SaveTtsVoiceIn {
    id: Option<String>,
    name: String,
    kind: TtsVoiceKind,
    engine: String,
    model: Option<String>,
    language: Option<String>,
    speed: Option<f32>,
    base_voice: Option<String>,
    instruct: Option<String>,
    reference_text: Option<String>,
    reference_audio_base64: Option<String>,
    session_id: Option<String>,
    activate: Option<bool>,
}

async fn post_tts_voice(State(state): State<AppState>, Json(body): Json<SaveTtsVoiceIn>) -> ApiResult {
    let settings = state.voice.settings.get();
    let engine = TtsEngineKind::from_str_loose(&body.engine)
        .filter(|&e| e != TtsEngineKind::Auto)
        .unwrap_or_else(|| state.voice.tts.resolve_engine(&settings, None));
    let model = body.model.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| match engine {
        TtsEngineKind::Kokoro => "kokoro-82m-onnx".into(),
        TtsEngineKind::Piper => "piper-de-thorsten".into(),
        TtsEngineKind::PicoTts => "picotts-svox".into(),
        TtsEngineKind::NeuttsMini => "neutts-mini".into(),
        TtsEngineKind::MingTts => "ming-tts".into(),
        TtsEngineKind::QwenTts => settings.tts_qwen_model.clone(),
        TtsEngineKind::Supertonic => "supertonic".into(),
        TtsEngineKind::PocketTts => "pocket-tts".into(),
        TtsEngineKind::Auto => settings.tts_model.clone(),
    });

    let mut reference_text = body.reference_text.clone();
    let reference_wav_bytes = if let Some(b64) = body.reference_audio_base64.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(base64_decode(b64).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?)
    } else if let Some(sid) = body.session_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let wav_path = state
            .voice
            .sessions
            .wav_path(sid, true)
            .or_else(|| state.voice.sessions.wav_path(sid, false))
            .ok_or_else(|| err_json(StatusCode::NOT_FOUND, format!("voice session '{sid}' has no WAV recording")))?;
        if reference_text.as_deref().map(str::trim).unwrap_or("").is_empty() {
            if let Some(rec) = state.voice.sessions.get(sid) {
                if !rec.transcript.trim().is_empty() {
                    reference_text = Some(rec.transcript);
                }
            }
        }
        Some(std::fs::read(&wav_path).map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, format!("read session WAV failed: {e}")))?)
    } else {
        None
    };

    let saved = state
        .voice
        .tts
        .voices
        .save_profile(SaveVoiceInput {
            id: body.id,
            name: body.name,
            kind: body.kind,
            engine,
            model,
            language: body.language.unwrap_or_else(|| settings.default_language.clone()),
            speed: body.speed.unwrap_or(settings.tts_speed),
            base_voice: body.base_voice,
            instruct: body.instruct,
            reference_text,
            reference_wav_bytes,
        })
        .map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;

    state.voice.tts.clear_cache();
    let activated = if body.activate.unwrap_or(false) {
        let _ = state.voice.settings.update(VoiceSettingsPatch {
            tts_engine: Some(saved.engine),
            tts_model: Some(saved.model.clone()),
            tts_voice: Some(format!("saved:{}", saved.id)),
            tts_speed: Some(saved.speed),
            ..Default::default()
        });
        true
    } else {
        false
    };
    Ok(Json(json!({ "voice": saved, "activated": activated, "saved_voices": state.voice.tts.voices.list() })))
}

async fn post_tts_voice_activate(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    let Some(sv) = state.voice.tts.voices.get(&id) else {
        return Err(err_json(StatusCode::NOT_FOUND, format!("saved voice '{id}' not found")));
    };
    let updated = state
        .voice
        .settings
        .update(VoiceSettingsPatch {
            tts_engine: Some(sv.engine),
            tts_model: Some(sv.model.clone()),
            tts_voice: Some(format!("saved:{}", sv.id)),
            tts_speed: Some(sv.speed),
            ..Default::default()
        })
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({
        "activated": true,
        "voice": sv,
        "settings": {
            "tts_engine": updated.tts_engine,
            "tts_model": updated.tts_model,
            "tts_voice": updated.tts_voice,
            "tts_speed": updated.tts_speed,
        }
    })))
}

async fn get_tts_voice_export(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    let Some(exported) = state.voice.tts.voices.export_profile(&id) else {
        return Err(err_json(StatusCode::NOT_FOUND, format!("saved voice '{id}' not found")));
    };
    Ok(Json(exported))
}

async fn delete_tts_voice(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    let deleted = state.voice.tts.voices.delete(&id);
    if deleted {
        state.voice.tts.clear_cache();
        let cur = state.voice.settings.get();
        let key = id.strip_prefix("saved:").unwrap_or(&id);
        if cur.tts_voice == format!("saved:{key}") || cur.tts_voice == key {
            let _ = state.voice.settings.update(VoiceSettingsPatch { tts_voice: Some("lena".to_string()), ..Default::default() });
        }
    }
    Ok(Json(json!({ "deleted": deleted, "id": id, "saved_voices": state.voice.tts.voices.list() })))
}

#[derive(Deserialize)]
struct TtsSynthesizeIn {
    text: String,
    engine: Option<String>,
    model: Option<String>,
    voice: Option<String>,
    saved_voice_id: Option<String>,
    language: Option<String>,
    speed: Option<f32>,
    accelerator: Option<String>,
    format: Option<String>, // "wav" (default) | "pcm"
    bypass_cache: Option<bool>,
    instruct: Option<String>,
    reference_audio_base64: Option<String>,
    reference_text: Option<String>,
    session_id: Option<String>,
}

async fn post_tts_synthesize(State(state): State<AppState>, Json(body): Json<TtsSynthesizeIn>) -> Response {
    if body.text.trim().is_empty() || body.text.chars().count() > 2000 {
        return err_json(StatusCode::BAD_REQUEST, "text must be 1..=2000 characters").into_response();
    }
    let settings = state.voice.settings.get();
    let eng = body.engine.as_deref().and_then(TtsEngineKind::from_str_loose);
    let acc = body.accelerator.as_deref().and_then(SttAccelerator::from_str_loose);
    let want_pcm = body.format.as_deref().is_some_and(|f| f.eq_ignore_ascii_case("pcm"));

    let mut ref_b64 = body.reference_audio_base64.clone();
    let mut ref_text = body.reference_text.clone();
    if ref_b64.as_deref().map(str::trim).unwrap_or("").is_empty() {
        if let Some(sid) = body.session_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(p) = state.voice.sessions.wav_path(sid, true).or_else(|| state.voice.sessions.wav_path(sid, false)) {
                if let Ok(bytes) = std::fs::read(&p) {
                    ref_b64 = Some(base64_encode(&bytes));
                    if ref_text.as_deref().map(str::trim).unwrap_or("").is_empty() {
                        if let Some(rec) = state.voice.sessions.get(sid) {
                            if !rec.transcript.trim().is_empty() {
                                ref_text = Some(rec.transcript);
                            }
                        }
                    }
                }
            }
        }
    }

    let opts = TtsSynthOptions {
        saved_voice_id: body.saved_voice_id.clone(),
        instruct: body.instruct.clone(),
        reference_audio_base64: ref_b64,
        reference_text: ref_text,
    };

    match state
        .voice
        .tts
        .synthesize_pcm_with_options(
            &settings,
            &body.text,
            eng,
            body.model.as_deref(),
            body.voice.as_deref(),
            body.language.as_deref(),
            body.speed,
            acc,
            body.bypass_cache.unwrap_or(false),
            opts,
        )
        .await
    {
        Ok((pcm, meta)) => {
            let (content_type, payload) = if want_pcm { ("audio/pcm", pcm) } else { ("audio/wav", pcm16_to_wav(&pcm, meta.sample_rate)) };
            let mut resp = Response::new(axum::body::Body::from(payload));
            let h = resp.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
            if let Ok(v) = HeaderValue::from_str(&meta.engine) {
                h.insert("x-klar-tts-engine", v);
            }
            if let Ok(v) = HeaderValue::from_str(&meta.model) {
                h.insert("x-klar-tts-model", v);
            }
            if let Ok(v) = HeaderValue::from_str(&meta.voice) {
                h.insert("x-klar-tts-voice", v);
            }
            if let Ok(v) = HeaderValue::from_str(&meta.ttfb_ms.to_string()) {
                h.insert("x-klar-tts-ttfb-ms", v);
            }
            if let Ok(v) = HeaderValue::from_str(&meta.total_ms.to_string()) {
                h.insert("x-klar-tts-total-ms", v);
            }
            if let Ok(v) = HeaderValue::from_str(&meta.sample_rate.to_string()) {
                h.insert("x-sample-rate", v);
            }
            h.insert("x-klar-tts-cache", HeaderValue::from_static(if meta.cache_hit { "hit" } else { "miss" }));
            resp
        }
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e).into_response(),
    }
}

async fn post_tts_cache_clear(State(state): State<AppState>) -> ApiResult {
    state.voice.tts.clear_cache();
    Ok(Json(json!({ "cleared": true })))
}

#[derive(Deserialize)]
struct VerifyBoostQuery {
    language: Option<String>,
    max_tokens: Option<usize>,
}

async fn get_asr_boost_verify(State(state): State<AppState>, Query(q): Query<VerifyBoostQuery>) -> ApiResult {
    let settings = state.voice.settings.get();
    let lang = q.language.unwrap_or_else(|| settings.default_language.clone());
    let max_tokens = q.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS);
    let home = state.home.snapshot().await;
    let custom = state.custom.lock().await.clone();
    let catalog = crate::lang::catalog_for(std::slice::from_ref(&lang));
    let learned = state.voice.stt_trainer.boost_terms(&lang, 32);
    let people: Vec<String> = state.voice.people.list().into_iter().map(|p| p.name).collect();
    let opts = AsrBoostOptions {
        learned_terms: &learned,
        people_names: &people,
        include_places: true,
        include_commands: settings.asr_boost_full_commands,
    };
    let out = build_asr_boost_with_options(&home, &catalog, &custom, &lang, max_tokens, &opts);
    let cmd_vocab = command_vocabulary_for_catalog(&catalog, &lang);
    let prompt_tokens = estimate_tokens(&out.prompt);
    let noise_leaks: Vec<&str> = out.terms.iter().map(|t| t.text.as_str()).filter(|t| crate::speech::is_technical_noise_token(t)).collect();
    Ok(Json(json!({
        "language": lang,
        "prompt": out.prompt,
        "estimated_tokens": prompt_tokens,
        "max_tokens": out.max_tokens,
        "term_count": out.terms.len(),
        "dropped": out.dropped,
        "learned_terms_injected": learned.len(),
        "command_vocab_pool": cmd_vocab.len(),
        "noise_leaks": noise_leaks,
        "terms": out.terms,
    })))
}
