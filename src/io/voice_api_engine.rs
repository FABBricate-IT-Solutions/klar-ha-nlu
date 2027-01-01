//! HTTP API endpoints for Klar Voice Auto-Benchmark, Automatic STT Trainer,
//! Unified TTS Inference (`kokoro`, `neutts-mini`, `ming-tts`, `qwentts`), and STT Boost Verification.

use crate::io::state::AppState;
use crate::io::voice_api::err_json;
use crate::speech::{build_asr_boost_with_options, command_vocabulary_for_catalog, estimate_tokens, AsrBoostOptions, DEFAULT_MAX_TOKENS};
use crate::voice::accel::SttAccelerator;
use crate::voice::benchmark::{load_last_benchmark, run_auto_benchmark};
use crate::voice::tts::{pcm16_to_wav, TtsEngineKind};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

type ApiResult = Result<Json<Value>, (StatusCode, Json<Value>)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v2/voice/benchmark", get(get_benchmark).post(post_benchmark))
        .route("/api/v2/voice/stt-trainer", get(get_stt_trainer))
        .route("/api/v2/voice/stt-trainer/auto-train", post(post_stt_auto_train))
        .route("/api/v2/voice/stt-trainer/rules", post(post_stt_rule))
        .route("/api/v2/voice/stt-trainer/rules/{heard}", delete(delete_stt_rule))
        .route("/api/v2/voice/stt-trainer/correct", post(post_stt_correct))
        .route("/api/v2/voice/tts/status", get(get_tts_status))
        .route("/api/v2/voice/tts/synthesize", post(post_tts_synthesize))
        .route("/api/v2/voice/tts/cache/clear", post(post_tts_cache_clear))
        .route("/api/v2/voice/asr-boost/verify", get(get_asr_boost_verify))
        .layer(DefaultBodyLimit::max(512 * 1024))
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
    let rows: Vec<(String, String, String, Option<String>, Option<f32>, Option<f32>)> = sessions
        .into_iter()
        .filter(|s| !s.summary.rejected && !s.transcript.trim().is_empty())
        .map(|s| {
            let wav = state.voice.sessions.wav_path(&s.id, true).map(|p| p.display().to_string());
            (s.id, s.transcript, s.language, wav, None, Some(s.summary.trimmed_speech_s))
        })
        .collect();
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

async fn get_tts_status(State(state): State<AppState>) -> ApiResult {
    let settings = state.voice.settings.get();
    let status = state.voice.tts.status(&settings);
    let upstream_models = state.voice.tts.probe_upstream_models(&settings.tts_upstream_url).await;
    Ok(Json(json!({ "status": status, "upstream_models": upstream_models })))
}

#[derive(Deserialize)]
struct TtsSynthesizeIn {
    text: String,
    engine: Option<String>,
    model: Option<String>,
    voice: Option<String>,
    language: Option<String>,
    speed: Option<f32>,
    accelerator: Option<String>,
    format: Option<String>, // "wav" (default) | "pcm"
    bypass_cache: Option<bool>,
}

async fn post_tts_synthesize(State(state): State<AppState>, Json(body): Json<TtsSynthesizeIn>) -> Response {
    if body.text.trim().is_empty() || body.text.chars().count() > 2000 {
        return err_json(StatusCode::BAD_REQUEST, "text must be 1..=2000 characters").into_response();
    }
    let settings = state.voice.settings.get();
    let eng = body.engine.as_deref().and_then(TtsEngineKind::from_str_loose);
    let acc = body.accelerator.as_deref().and_then(SttAccelerator::from_str_loose);
    let want_pcm = body.format.as_deref().is_some_and(|f| f.eq_ignore_ascii_case("pcm"));

    match state
        .voice
        .tts
        .synthesize_pcm(
            &settings,
            &body.text,
            eng,
            body.model.as_deref(),
            body.voice.as_deref(),
            body.language.as_deref(),
            body.speed,
            acc,
            body.bypass_cache.unwrap_or(false),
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
