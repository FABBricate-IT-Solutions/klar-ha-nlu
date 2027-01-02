//! HTTP API endpoints for Klar Voice Auto-Benchmark, Automatic STT Trainer,
//! Unified TTS Inference (`kokoro`, `neutts-mini`, `ming-tts`, `qwentts`), and STT Boost Verification.

use crate::io::state::AppState;
use crate::io::voice_api::err_json;
use crate::speech::{build_asr_boost_with_options, command_vocabulary_for_catalog, estimate_tokens, AsrBoostOptions, DEFAULT_MAX_TOKENS};
use crate::voice::accel::SttAccelerator;
use crate::voice::benchmark::{load_last_benchmark, run_auto_benchmark_full};
use crate::voice::benchmark_llm::build_local_endpoint;
use crate::voice::config::{EosMode, UpstreamMode, VoiceSettingsPatch};
use crate::voice::tts::{
    pcm16_resample_channels, pcm16_to_wav_channels, streaming_wav_header, TtsAudioChunk, TtsEngineKind, TtsSynthOptions,
};
use crate::voice::tts_voices::{base64_decode, base64_encode, SaveVoiceInput, TtsVoiceKind};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

type ApiResult = Result<Json<Value>, (StatusCode, Json<Value>)>;

pub fn routes() -> Router<AppState> {
    let audio_upload_routes = Router::new()
        .route("/api/v2/voice/tts/synthesize", post(post_tts_synthesize))
        .route("/api/v2/voice/tts/stream", post(post_tts_stream))
        .route("/api/v2/voice/tts/voices", get(get_tts_voices).post(post_tts_voice))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024));

    Router::new()
        .route("/api/v2/voice/benchmark", get(get_benchmark).post(post_benchmark))
        .route("/api/v2/voice/presets/turbo", post(post_turbo_preset))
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
    run_llm: Option<bool>,
    apply: Option<bool>,
    language: Option<String>,
}

async fn post_benchmark(State(state): State<AppState>, Json(body): Json<BenchmarkRunIn>) -> ApiResult {
    let run_stt = body.run_stt.unwrap_or(true);
    let run_tts = body.run_tts.unwrap_or(true);
    let run_llm = body.run_llm.unwrap_or(true);
    let apply = body.apply.unwrap_or(false);
    let active_llm = state.llm.lock().await.clone();
    let report = run_auto_benchmark_full(&state.voice, run_stt, run_tts, run_llm, active_llm.as_ref(), apply, body.language.as_deref())
        .await
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    if apply && report.recommendation.llm_provider.as_deref() == Some("local") {
        if let Some(model_key) = report.recommendation.llm_model.as_deref() {
            if let Ok(ep) = build_local_endpoint(model_key) {
                let mut llm_guard = state.llm.lock().await;
                let can_replace = llm_guard.as_ref().is_none_or(|cur| cur.is_native_local());
                if can_replace && crate::io::llm::save_endpoint(&state.data_dir, &ep).is_ok() {
                    *llm_guard = Some(ep);
                }
            }
        }
    }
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
    sample_rate: Option<u32>,
    channels: Option<u16>,
    bypass_cache: Option<bool>,
    instruct: Option<String>,
    reference_audio_base64: Option<String>,
    reference_text: Option<String>,
    session_id: Option<String>,
}

fn resolve_tts_request_options(state: &AppState, body: &TtsSynthesizeIn) -> (Option<String>, TtsSynthOptions) {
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
    let mut voice_override = body.voice.clone().filter(|v| !v.trim().is_empty());
    if voice_override.is_none() && body.saved_voice_id.is_none() && body.engine.is_none() {
        if let Some(pv) = state.voice.active_speaker_prefs(30.0).and_then(|p| p.tts_voice) {
            voice_override = Some(pv);
        }
    }
    let opts = TtsSynthOptions {
        saved_voice_id: body.saved_voice_id.clone(),
        instruct: body.instruct.clone(),
        reference_audio_base64: ref_b64,
        reference_text: ref_text,
    };
    (voice_override, opts)
}

async fn post_tts_synthesize(State(state): State<AppState>, Json(body): Json<TtsSynthesizeIn>) -> Response {
    if body.text.trim().is_empty() || body.text.chars().count() > 2000 {
        return err_json(StatusCode::BAD_REQUEST, "text must be 1..=2000 characters").into_response();
    }
    let settings = state.voice.settings.get();
    let eng = body.engine.as_deref().and_then(TtsEngineKind::from_str_loose);
    let acc = body.accelerator.as_deref().and_then(SttAccelerator::from_str_loose);
    let want_pcm = body.format.as_deref().is_some_and(|f| f.eq_ignore_ascii_case("pcm"));
    let target_sr = body.sample_rate.filter(|&sr| (8_000..=48_000).contains(&sr));
    let target_ch = body.channels.unwrap_or(1).clamp(1, 2);
    let (voice_override, opts) = resolve_tts_request_options(&state, &body);

    match state
        .voice
        .tts
        .synthesize_pcm_with_options(
            &settings,
            &body.text,
            eng,
            body.model.as_deref(),
            voice_override.as_deref(),
            body.language.as_deref(),
            body.speed,
            acc,
            body.bypass_cache.unwrap_or(false),
            opts,
        )
        .await
    {
        Ok((pcm, meta)) => {
            state.journal.note_tts_synth(meta.ttfb_ms, meta.total_ms);
            let out_sr = target_sr.unwrap_or(meta.sample_rate);
            let final_pcm = pcm16_resample_channels(&pcm, meta.sample_rate, out_sr, target_ch);
            let (content_type, payload) =
                if want_pcm { ("audio/pcm", final_pcm) } else { ("audio/wav", pcm16_to_wav_channels(&final_pcm, out_sr, target_ch)) };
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
            if let Ok(v) = HeaderValue::from_str(&out_sr.to_string()) {
                h.insert("x-sample-rate", v);
            }
            h.insert("x-klar-tts-cache", HeaderValue::from_static(if meta.cache_hit { "hit" } else { "miss" }));
            resp
        }
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e).into_response(),
    }
}

/// True zero-buffer HTTP chunked streaming TTS endpoint (`/api/v2/voice/tts/stream`).
/// Emits the first audio bytes as soon as the engine yields its first PCM chunk (~20–60 ms TTFB)
/// and resamples in pure Rust (<0.05 ms/chunk) so Home Assistant satellites never spawn FFmpeg.
async fn post_tts_stream(State(state): State<AppState>, Json(body): Json<TtsSynthesizeIn>) -> Response {
    if body.text.trim().is_empty() || body.text.chars().count() > 2000 {
        return err_json(StatusCode::BAD_REQUEST, "text must be 1..=2000 characters").into_response();
    }
    let settings = state.voice.settings.get();
    let eng = body.engine.as_deref().and_then(TtsEngineKind::from_str_loose);
    let acc = body.accelerator.as_deref().and_then(SttAccelerator::from_str_loose);
    let want_pcm = body.format.as_deref().is_some_and(|f| f.eq_ignore_ascii_case("pcm"));
    let target_sr = body.sample_rate.filter(|&sr| (8_000..=48_000).contains(&sr));
    let target_ch = body.channels.unwrap_or(1).clamp(1, 2);
    let (voice_override, opts) = resolve_tts_request_options(&state, &body);

    let (tx, mut rx) = tokio::sync::mpsc::channel::<TtsAudioChunk>(64);
    let tts = Arc::clone(&state.voice.tts);
    let journal = state.journal.clone();
    let settings_bg = settings.clone();
    let text_bg = body.text.clone();
    let model_bg = body.model.clone();
    let lang_bg = body.language.clone();
    let speed_bg = body.speed;
    let bypass_bg = body.bypass_cache.unwrap_or(false);

    let synth_task = tokio::spawn(async move {
        let res = tts
            .synthesize_stream_with_options(
                &settings_bg,
                &text_bg,
                eng,
                model_bg.as_deref(),
                voice_override.as_deref(),
                lang_bg.as_deref(),
                speed_bg,
                acc,
                bypass_bg,
                opts,
                tx,
            )
            .await;
        if let Ok(ref meta) = res {
            journal.note_tts_synth(meta.ttfb_ms, meta.total_ms);
        }
        res
    });

    // Wait only for the FIRST audio chunk (~20–60 ms) so errors still return HTTP 502 and sample_rate is exact.
    let Some(first) = rx.recv().await else {
        let err_msg = match synth_task.await {
            Ok(Err(e)) => e,
            Ok(Ok(_)) => "TTS produced empty stream".to_string(),
            Err(e) => format!("TTS task failed: {e}"),
        };
        return err_json(StatusCode::BAD_GATEWAY, err_msg).into_response();
    };

    let out_sr = target_sr.unwrap_or(first.sample_rate);
    let mut initial_bytes = Vec::with_capacity(44 + first.pcm16.len());
    if !want_pcm {
        initial_bytes.extend_from_slice(&streaming_wav_header(out_sr, target_ch));
    }
    initial_bytes.extend_from_slice(&pcm16_resample_channels(&first.pcm16, first.sample_rate, out_sr, target_ch));

    let body_stream =
        futures_util::stream::unfold((Some(initial_bytes), rx, out_sr, target_ch), |(mut init, mut rx, out_sr, out_ch)| async move {
            if let Some(buf) = init.take() {
                return Some((Ok::<Vec<u8>, std::io::Error>(buf), (None, rx, out_sr, out_ch)));
            }
            rx.recv().await.map(|chunk| {
                let resampled = pcm16_resample_channels(&chunk.pcm16, chunk.sample_rate, out_sr, out_ch);
                (Ok::<Vec<u8>, std::io::Error>(resampled), (None, rx, out_sr, out_ch))
            })
        });

    let mut resp = Response::new(axum::body::Body::from_stream(body_stream));
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(if want_pcm { "audio/pcm" } else { "audio/wav" }));
    if let Ok(v) = HeaderValue::from_str(&out_sr.to_string()) {
        h.insert("x-sample-rate", v);
    }
    h.insert("x-klar-tts-streaming", HeaderValue::from_static("true"));
    resp
}

#[derive(Deserialize, Default)]
struct TurboPresetIn {
    apply: Option<bool>,
}

/// One-click Turbo Low-Latency Preset: selects the fastest verified live-streaming STT + Turbo EOS (0.14 s)
/// + ultra-low-TTFB streaming TTS + pre-warms frequent confirmations into the <1 ms LRU cache.
async fn post_turbo_preset(State(state): State<AppState>, body: Option<Json<TurboPresetIn>>) -> ApiResult {
    let apply = body.and_then(|b| b.0.apply).unwrap_or(true);
    let current = state.voice.settings.get();
    let stt_probe_url = if !current.stt_upstream_url.trim().is_empty() {
        current.stt_upstream_url.trim().to_string()
    } else if !current.tts_upstream_url.trim().is_empty() {
        current.tts_upstream_url.trim().to_string()
    } else {
        "http://127.0.0.1:8092/v1".to_string()
    };
    let tts_probe_url =
        if !current.tts_upstream_url.trim().is_empty() { current.tts_upstream_url.trim().to_string() } else { stt_probe_url.clone() };

    let (stt_remote_models, tts_remote_models) = if stt_probe_url == tts_probe_url {
        let list = if !stt_probe_url.is_empty() { state.voice.tts.probe_upstream_models(&stt_probe_url).await } else { Vec::new() };
        (list.clone(), list)
    } else {
        tokio::join!(state.voice.tts.probe_upstream_models(&stt_probe_url), state.voice.tts.probe_upstream_models(&tts_probe_url),)
    };
    let has_stt_remote = |needle: &str| stt_remote_models.iter().any(|m| m.eq_ignore_ascii_case(needle));
    let has_remote = |needle: &str| tts_remote_models.iter().any(|m| m.eq_ignore_ascii_case(needle));
    let models_mgr = Arc::clone(&state.voice.models);
    let local_models = tokio::task::spawn_blocking(move || models_mgr.list()).await.unwrap_or_default();
    let has_local = |key: &str| local_models.iter().any(|m| m.key == key && m.present);

    // 1. Pick fastest verified STT (preferring speculative live-streamed GPU Cohere Nano: ~25–35 ms post-EOS + 100% DE accuracy!)
    let (stt_mode, stt_model, stt_local_model, stt_est_ms, stt_reason) = if has_stt_remote("cohere-transcribe-nano") {
        (
            UpstreamMode::AudiocppLive,
            Some("cohere-transcribe-nano".to_string()),
            None,
            30u64,
            "Speculative live-streamed Cohere Transcribe Nano on Vulkan GPU (~25–35 ms post-EOS, 100% DE accuracy)".to_string(),
        )
    } else if has_stt_remote("lfm3-asr") {
        (UpstreamMode::OpenaiHttp, Some("lfm3-asr".to_string()), None, 115u64, "Vulkan GPU lfm3-asr (~115 ms)".to_string())
    } else if has_local("parakeet-tdt-0.6b-v3") {
        (
            UpstreamMode::LocalOnnx,
            None,
            Some("parakeet-tdt-0.6b-v3".to_string()),
            45u64,
            "In-process ONNX NVIDIA Parakeet TDT v3 (~45 ms CPU)".to_string(),
        )
    } else if has_local("cohere-transcribe-03-2026") {
        (
            UpstreamMode::LocalOnnx,
            None,
            Some("cohere-transcribe-03-2026".to_string()),
            160u64,
            "In-process ONNX Cohere Transcribe Q4 (~160 ms CPU)".to_string(),
        )
    } else if has_local("whisper-base") {
        (UpstreamMode::LocalOnnx, None, Some("whisper-base".to_string()), 290u64, "In-process ONNX Whisper Base (~290 ms CPU)".to_string())
    } else {
        (current.stt_upstream_mode, None, None, 220u64, "Kept active STT backend (no faster local/GPU model detected)".to_string())
    };

    // 2. Pick lowest-TTFB streaming TTS
    let (tts_engine, tts_model, tts_voice, tts_ttfb_est_ms, tts_reason) = if has_remote("neutts-mini") {
        let keep_voice = if current.tts_engine == TtsEngineKind::NeuttsMini && !current.tts_voice.trim().is_empty() {
            current.tts_voice.clone()
        } else {
            "felix".to_string()
        };
        (
            TtsEngineKind::NeuttsMini,
            "neutts-mini".to_string(),
            keep_voice,
            45u64,
            "Streaming NeuTTS-Mini on Vulkan GPU (~20–55 ms TTFB)".to_string(),
        )
    } else if state.voice.tts.piper.is_available() {
        let pv = if current.default_language.to_ascii_lowercase().starts_with("en") { "piper-en-lessac" } else { "piper-de-thorsten" };
        (TtsEngineKind::Piper, pv.to_string(), pv.to_string(), 98u64, "In-process Pure-Rust Piper VITS ONNX (~98 ms TTFB CPU)".to_string())
    } else if state.voice.tts.kokoro.is_available(&current.tts_kokoro_dir) {
        (
            TtsEngineKind::Kokoro,
            "kokoro-82m-onnx".to_string(),
            "martin".to_string(),
            220u64,
            "In-process Pure-Rust Kokoro 82M ONNX (~220 ms TTFB CPU)".to_string(),
        )
    } else {
        (current.tts_engine, current.tts_model.clone(), current.tts_voice.clone(), 120u64, "Kept active TTS engine".to_string())
    };

    // 3. Pick fastest local Rust LLM (preferring GPU/NPU ONNX when GPU/NPU EP + ONNX model are available, else Pure-Rust GGUF CPU)
    let active_llm = state.llm.lock().await.clone();
    let gpu_or_npu_ready = crate::voice::accel::has_dynamic_gpu_ep() || crate::voice::accel::has_npu_ep();
    let best_onnx_llm = ["qwen3-0.6b-onnx", "qwen2.5-0.5b-onnx", "smollm2-360m-onnx"].into_iter().find(|k| has_local(k));
    let best_gguf_llm =
        ["qwen3-0.6b-q4", "qwen2.5-0.5b-q4", "smollm2-360m-q4", "qwen3-1.7b-q4", "qwen2.5-1.5b-q4"].into_iter().find(|k| has_local(k));
    let best_local_llm = if gpu_or_npu_ready { best_onnx_llm.or(best_gguf_llm) } else { best_gguf_llm.or(best_onnx_llm) };
    let target_llm_accel = if gpu_or_npu_ready && best_onnx_llm.is_some() {
        if crate::voice::accel::has_dynamic_gpu_ep() && crate::voice::accel::has_npu_ep() {
            SttAccelerator::Hybrid
        } else if crate::voice::accel::has_dynamic_gpu_ep() {
            SttAccelerator::Gpu
        } else {
            SttAccelerator::Npu
        }
    } else {
        SttAccelerator::Auto
    };
    let (llm_model_label, llm_est_ms, llm_reason, activate_local_llm): (Option<String>, Option<u64>, String, Option<String>) =
        if let Some(ep) = active_llm.as_ref().filter(|e| !e.is_native_local()) {
            (
                Some(ep.model.clone()),
                Some(180),
                format!("Kept active external LLM {} ({}, no-thinking guard active)", ep.model, ep.provider.as_str()),
                None,
            )
        } else if let Some(key) = best_local_llm {
            let is_onnx = key.ends_with("-onnx");
            (
                Some(key.to_string()),
                Some(if is_onnx && gpu_or_npu_ready { 90 } else { 180 }),
                if is_onnx && gpu_or_npu_ready {
                    format!("Built-in ONNX LLM {key} on {} (no-thinking prefill)", target_llm_accel.as_str().to_uppercase())
                } else {
                    format!("Built-in Pure-Rust GGUF {key} (KV-prefix cache + no-thinking prefill)")
                },
                Some(key.to_string()),
            )
        } else {
            (
                None,
                None,
                "Pure deterministic NLU (<1 ms) — download Qwen3 0.6B (GGUF CPU or ONNX GPU/NPU) for built-in refinement".to_string(),
                None,
            )
        };

    let patch = VoiceSettingsPatch {
        finished_speaking: Some(EosMode::Turbo),
        trailing_silence_s: Some(0.02),
        stt_upstream_mode: Some(stt_mode),
        stt_upstream_url: if matches!(stt_mode, UpstreamMode::AudiocppLive | UpstreamMode::OpenaiHttp) {
            Some(stt_probe_url.clone())
        } else {
            None
        },
        stt_upstream_model: stt_model.clone(),
        local_stt_model: stt_local_model.clone(),
        auto_asr_boost: Some(true),
        auto_stt_repair: Some(true),
        asr_boost_full_commands: Some(true),
        tts_engine: Some(tts_engine),
        tts_model: Some(tts_model.clone()),
        tts_voice: Some(tts_voice.clone()),
        tts_streaming: Some(true),
        tts_cache_enabled: Some(true),
        tts_cache_max_entries: Some(current.tts_cache_max_entries.max(256)),
        tts_cache_max_mb: Some(current.tts_cache_max_mb.max(64)),
        tts_cache_ttl_s: Some(0),
        tts_speed: Some(1.08),
        llm_accelerator: Some(target_llm_accel),
        ..Default::default()
    };

    let updated = if apply {
        let s = state.voice.settings.update(patch).map_err(|e| err_json(StatusCode::BAD_REQUEST, e))?;
        state.voice.local_stt.clear_cache();
        state.voice.tts.clear_cache();
        state.voice.tts.reconfigure_cache(&s);
        state.voice.invalidate_asr_boost_cache();
        crate::llm::set_local_llm_accelerator(s.llm_accelerator);
        if let Some(ref key) = activate_local_llm {
            if let Ok(ep) = build_local_endpoint(key) {
                if crate::io::llm::save_endpoint(&state.data_dir, &ep).is_ok() {
                    *state.llm.lock().await = Some(ep);
                }
            }
            let key_bg = key.clone();
            let lang_bg = s.default_language.clone();
            tokio::task::spawn_blocking(move || {
                let _ = crate::llm::global_local_llm().benchmark_model(&key_bg, &lang_bg);
            });
        }
        let tts_arc = Arc::clone(&state.voice.tts);
        let s_bg = s.clone();
        let lang_bg = s.default_language.clone();
        tokio::spawn(async move {
            let _ = tts_arc.prewarm_common_phrases(&s_bg, &lang_bg).await;
        });
        state.voice.events.push_log(
            "info",
            "turbo",
            format!(
                "Activated Turbo Preset: EOS=0.14s, STT={} ({stt_est_ms}ms), TTS={} ({tts_ttfb_est_ms}ms TTFB), LRU={}/{}, LLM={}",
                stt_model.as_deref().or(stt_local_model.as_deref()).unwrap_or("current"),
                tts_engine.as_str(),
                s.tts_cache_max_entries,
                s.tts_cache_max_mb,
                llm_model_label.as_deref().unwrap_or("nlu-only"),
            ),
        );
        s.redacted()
    } else {
        current.redacted()
    };

    let eos_ms = (EosMode::Turbo.silence_seconds() * 1000.0).round() as u64;
    let nlu_ms = 1u64;
    let estimated_pipeline_ms = eos_ms + stt_est_ms + nlu_ms + tts_ttfb_est_ms;

    Ok(Json(json!({
        "applied": apply,
        "estimated_pipeline_ms": estimated_pipeline_ms,
        "breakdown": {
            "eos_ms": eos_ms,
            "stt_ms": stt_est_ms,
            "nlu_ms": nlu_ms,
            "tts_ttfb_ms": tts_ttfb_est_ms,
            "llm_refine_ms": llm_est_ms,
        },
        "stt_reason": stt_reason,
        "tts_reason": tts_reason,
        "llm_model": llm_model_label,
        "llm_reason": llm_reason,
        "settings": updated,
    })))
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
