//! Integration tests for embedded Klar Voice engine (DSP, Voice Match, People, Wyoming STT & HTTP API).

use axum::body::{to_bytes, Body};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use klar_nlu::home::{default_home, LoadedHome};
use klar_nlu::io::{web, AppState};
use klar_nlu::types::Settings;
use klar_nlu::voice::audio::{
    consonant_retention_ratio, decode_wav_bytes, encode_wav_bytes, f32_to_pcm16, highpass_filter, highpass_voice, normalize_speech,
    pcm16_to_f32, resample_linear, rms_dbfs, spectral_denoise, speech_retention_ratio, speech_snr_db, waveform_peaks, StreamingAgc,
    StreamingHighpass,
};
use klar_nlu::voice::config::{SpeakerModelKey, SpeakerModelSpec, SAMPLE_RATE};
use klar_nlu::voice::embedder::SpeakerEmbedder;
use klar_nlu::voice::isolator::{fit_sample, loud_sample, VOXLOCK_SAMPLE_SAMPLES};
use klar_nlu::voice::people::{PeopleStore, PersonThings};
use klar_nlu::voice::scoring::{dot, l2_normalize, score_voiceprints, short_answer_threshold, short_command_threshold};
use klar_nlu::voice::stt_upstream::{read_wyoming_event, write_wyoming_event};
use klar_nlu::voice::vad::EnergyVadModel;
use klar_nlu::voice::voice_match::{AccessPolicy, RecognizedSpeaker, VoiceMatchConfig, VoiceMatchSession};
use klar_nlu::voice::voice_match_audio::{classify_wake_chime_frame, WakeChimeKind};
use klar_nlu::voice::wyoming_stt::serve_wyoming_stt_listener;
use serde_json::{json, Value};
use std::f32::consts::PI;
use std::net::SocketAddr;
use std::sync::Arc;
use tempfile::tempdir;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tower::ServiceExt;

fn sine_wave(freq_hz: f32, dur_s: f32, amp: f32) -> Vec<f32> {
    let n = (dur_s * SAMPLE_RATE as f32) as usize;
    (0..n).map(|i| amp * (2.0 * PI * freq_hz * i as f32 / SAMPLE_RATE as f32).sin()).collect()
}

/// Deterministic mock speaker embedder distinguishing low-pitch vs high-pitch synthetic voices.
struct SpectralMockEmbedder;

impl SpeakerEmbedder for SpectralMockEmbedder {
    fn spec(&self) -> SpeakerModelSpec {
        SpeakerModelKey::Accurate.spec()
    }

    fn last_inference_ms(&self) -> f32 {
        1.0
    }

    fn embed(&self, audio: &[f32]) -> Result<Vec<f32>, String> {
        let mut crossings = 0usize;
        for w in audio.windows(2) {
            if (w[0] <= 0.0 && w[1] > 0.0) || (w[0] >= 0.0 && w[1] < 0.0) {
                crossings += 1;
            }
        }
        let zcr = crossings as f32 / audio.len().max(1) as f32;
        let low = (1.0 - (zcr * 12.0)).clamp(0.0, 1.0);
        let high = (zcr * 12.0).clamp(0.0, 1.0);
        Ok(l2_normalize(&[low, high, 0.05, 0.05]))
    }
}

fn test_state() -> (tempfile::TempDir, AppState) {
    let dir = tempdir().expect("tempdir");
    let loaded = LoadedHome {
        graph: default_home(),
        settings: Settings::default(),
        custom: Vec::new(),
        language: Default::default(),
        policies: Vec::new(),
        speech_bank: Default::default(),
        match_controls: Vec::new(),
    };
    let state = AppState::new(loaded, dir.path().to_path_buf(), None);
    (dir, state)
}

#[test]
fn dsp_roundtrip_agc_and_cropping() {
    let tone = sine_wave(220.0, 1.5, 0.03);
    let pcm = f32_to_pcm16(&tone);
    let decoded_pcm = pcm16_to_f32(&pcm);
    assert_eq!(decoded_pcm.len(), tone.len());

    let wav = encode_wav_bytes(&tone, SAMPLE_RATE).expect("wav");
    let back = decode_wav_bytes(&wav, SAMPLE_RATE).expect("decode");
    assert_eq!(back.len(), tone.len());

    let up = resample_linear(&tone, 16_000, 48_000);
    let down = resample_linear(&up, 48_000, 16_000);
    assert!((down.len() as isize - tone.len() as isize).abs() <= 2);

    let mut agc = StreamingAgc::new();
    let boosted = agc.process(&tone);
    assert!(rms_dbfs(&boosted) > rms_dbfs(&tone) + 6.0);
    assert!(agc.current_gain() > 2.0);

    let normed = normalize_speech(&tone, -18.0, 0.85, 30.0);
    assert!(rms_dbfs(&normed) > rms_dbfs(&tone));

    let hp = highpass_filter(&tone, 80.0, SAMPLE_RATE);
    assert_eq!(hp.len(), tone.len());

    let denoised = spectral_denoise(&tone, None, 0.8, 0.14);
    assert_eq!(denoised.len(), tone.len());

    let peaks = waveform_peaks(&tone, 50);
    assert_eq!(peaks.len(), 50);

    let long = sine_wave(300.0, 5.0, 0.4);
    let loud = loud_sample(&long, 3.0, 10.0);
    assert_eq!(loud.len(), VOXLOCK_SAMPLE_SAMPLES);
    let fitted = fit_sample(&long).expect("fit");
    assert_eq!(fitted.len(), VOXLOCK_SAMPLE_SAMPLES);
}

#[test]
fn voice_match_identifies_speaker_and_crops_speech_span() {
    let dir = tempdir().expect("tempdir");
    let people = Arc::new(PeopleStore::load(dir.path()));
    let vad = EnergyVadModel::new(0.015);
    let emb: Arc<dyn SpeakerEmbedder> = Arc::new(SpectralMockEmbedder);

    let alice = people.add("Alice", None, None).expect("add alice");
    let bob = people.add("Bob", None, None).expect("add bob");
    people.add_voice_sample(&alice.id, &sine_wave(180.0, 2.5, 0.4), "browser", &vad, emb.as_ref(), false).expect("alice sample");
    people.add_voice_sample(&bob.id, &sine_wave(1100.0, 2.5, 0.4), "browser", &vad, emb.as_ref(), false).expect("bob sample");

    let (centroids, banks) = people.voiceprints(SpeakerModelKey::Accurate);
    let q = emb.embed(&sine_wave(190.0, 1.5, 0.4)).expect("embed");
    let ranked = score_voiceprints(&q, &centroids, Some(&banks), 0.25);
    assert_eq!(ranked[0].person_id, alice.id);
    assert!(dot(&q, &centroids[&alice.id]) > 0.9);

    let mut mix = vec![0.0_f32; SAMPLE_RATE as usize]; // 1.0 s leading silence
    mix.extend(sine_wave(185.0, 1.4, 0.4));
    mix.extend(vec![0.0_f32; SAMPLE_RATE as usize]); // 1.0 s trailing silence

    let cfg = VoiceMatchConfig {
        policy: AccessPolicy::Enrolled,
        recognition_threshold: 0.70,
        other_voice_threshold: 0.40,
        eos_silence_s: 0.55,
        eos_min_speech_s: 0.55,
        ..VoiceMatchConfig::default()
    };
    let mut session = VoiceMatchSession::new(cfg, Arc::clone(&emb), &vad, Arc::clone(&people));
    for chunk in mix.chunks(1024) {
        let _ = session.feed(chunk);
        if session.is_ended() {
            break;
        }
    }
    let (cleaned, summary) = session.finish();
    assert!(!summary.rejected);
    assert_eq!(summary.speaker.as_ref().and_then(|s| s.name.as_deref()), Some("Alice"));
    assert!(!cleaned.is_empty());

    let span = session.speech_span_samples(0.18).expect("span");
    assert!(span.0 > 0 && span.1 <= session.raw_audio().len());
}

fn harmonic_voice(f0_hz: f32, dur_s: f32, amp: f32) -> Vec<f32> {
    let n = (dur_s * SAMPLE_RATE as f32) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let mut v = 0.0_f32;
            for k in 1..=10 {
                v += (amp / k as f32) * (2.0 * PI * f0_hz * k as f32 * t).sin();
            }
            v.clamp(-0.95, 0.95)
        })
        .collect()
}

#[test]
fn wake_chime_classifier_separates_chimes_from_human_voices() {
    let chime_938 = sine_wave(938.0, 0.04, 0.25);
    let chime_587 = sine_wave(587.0, 0.04, 0.25);
    let two_tone: Vec<f32> = sine_wave(1046.0, 0.04, 0.16).into_iter().zip(sine_wave(1318.0, 0.04, 0.16)).map(|(a, b)| a + b).collect();
    assert_eq!(classify_wake_chime_frame(&chime_938[..512]), WakeChimeKind::Direct);
    assert_eq!(classify_wake_chime_frame(&chime_587[..512]), WakeChimeKind::Direct);
    assert_eq!(classify_wake_chime_frame(&two_tone[..512]), WakeChimeKind::Direct);

    let male = harmonic_voice(130.0, 0.04, 0.25);
    let female = harmonic_voice(240.0, 0.04, 0.25);
    let child = harmonic_voice(350.0, 0.04, 0.25);
    assert_eq!(classify_wake_chime_frame(&male[..512]), WakeChimeKind::None);
    assert_eq!(classify_wake_chime_frame(&female[..512]), WakeChimeKind::None);
    assert_eq!(classify_wake_chime_frame(&child[..512]), WakeChimeKind::None);
}

#[test]
fn voice_match_drops_pre_speech_blips_and_leading_wakeword_chime() {
    let dir = tempdir().expect("tempdir");
    let people = Arc::new(PeopleStore::load(dir.path()));
    let vad = EnergyVadModel::new(0.015);
    let emb: Arc<dyn SpeakerEmbedder> = Arc::new(SpectralMockEmbedder);

    let alice = people.add("Alice", None, None).expect("add alice");
    people.add_voice_sample(&alice.id, &harmonic_voice(160.0, 2.5, 0.35), "browser", &vad, emb.as_ref(), false).expect("alice sample");

    // Case 1: 320 ms melodic 938 Hz wakeword chime at t=0.032..0.352s, silence gap, then Alice speaks at 0.70..1.70s.
    let mut audio = vec![0.0_f32; 512]; // 32 ms
    audio.extend(sine_wave(938.0, 0.32, 0.30));
    audio.extend(vec![0.0_f32; (0.35 * SAMPLE_RATE as f32) as usize]);
    let speech_start_expected = audio.len() as f32 / SAMPLE_RATE as f32;
    audio.extend(harmonic_voice(160.0, 1.0, 0.35));
    audio.extend(vec![0.0_f32; (0.8 * SAMPLE_RATE as f32) as usize]);

    let cfg = VoiceMatchConfig {
        policy: AccessPolicy::Enrolled,
        recognition_threshold: 0.70,
        other_voice_threshold: 0.40,
        eos_silence_s: 0.55,
        eos_min_speech_s: 0.55,
        ..VoiceMatchConfig::default()
    };
    let mut session = VoiceMatchSession::new(cfg.clone(), Arc::clone(&emb), &vad, Arc::clone(&people));
    for chunk in audio.chunks(1024) {
        let _ = session.feed(chunk);
        if session.is_ended() {
            break;
        }
    }
    let (cleaned, summary) = session.finish();
    assert!(!summary.rejected, "real speaker should be accepted after chime suppression");
    assert_eq!(summary.speaker.as_ref().and_then(|s| s.name.as_deref()), Some("Alice"));
    assert!(!cleaned.is_empty());
    assert_eq!(summary.kept_segments.len(), 1, "chime must not appear in kept_segments: {:?}", summary.kept_segments);
    assert!(
        summary.kept_segments[0].0 >= speech_start_expected - 0.04,
        "kept segment started too early (included chime): {:?}",
        summary.kept_segments
    );
    assert!(summary.timeline.iter().any(|ev| ev.kind == "wake_chime"), "expected wake_chime timeline marker");
    let span = session.speech_span_samples(0.18).expect("span");
    assert!(span.0 >= (0.35 * SAMPLE_RATE as f32) as usize, "speech_span_samples reached back into wakeword chime: {span:?}");

    // Case 2: short 1-frame (32 ms) broadband click at t=0.00s before real speech at t=0.60s must never leak into kept_segments.
    let mut blip_audio = harmonic_voice(160.0, 0.032, 0.35);
    blip_audio.extend(vec![0.0_f32; (0.568 * SAMPLE_RATE as f32) as usize]);
    blip_audio.extend(harmonic_voice(160.0, 1.0, 0.35));
    blip_audio.extend(vec![0.0_f32; (0.8 * SAMPLE_RATE as f32) as usize]);

    let mut blip_session = VoiceMatchSession::new(cfg.clone(), Arc::clone(&emb), &vad, Arc::clone(&people));
    for chunk in blip_audio.chunks(1024) {
        let _ = blip_session.feed(chunk);
        if blip_session.is_ended() {
            break;
        }
    }
    let (_, blip_summary) = blip_session.finish();
    assert_eq!(blip_summary.kept_segments.len(), 1, "pre-speech 1-frame blip leaked: {:?}", blip_summary.kept_segments);
    assert!(blip_summary.kept_segments[0].0 >= 0.55, "pre-speech blip leaked: {:?}", blip_summary.kept_segments);

    // Case 3: immediate human speech right at t=0.00s must NOT be clipped.
    let mut immediate = harmonic_voice(230.0, 1.0, 0.35);
    immediate.extend(vec![0.0_f32; (0.8 * SAMPLE_RATE as f32) as usize]);
    let mut imm_session = VoiceMatchSession::new(VoiceMatchConfig { policy: AccessPolicy::Anyone, ..cfg }, emb, &vad, people);
    for chunk in immediate.chunks(1024) {
        let _ = imm_session.feed(chunk);
        if imm_session.is_ended() {
            break;
        }
    }
    let (_, imm_summary) = imm_session.finish();
    assert!(!imm_summary.kept_segments.is_empty());
    assert!(imm_summary.kept_segments[0].0 <= 0.04, "immediate human speech was clipped: {:?}", imm_summary.kept_segments);
}

#[tokio::test]
async fn voice_http_api_status_settings_people_and_models() {
    let (_dir, state) = test_state();
    let app = web::router(state.clone());

    // 1. Public health includes voice summary
    let res = app.clone().oneshot(Request::get("/api/v2/health").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(body["voice"]["enabled"], true);

    let peer = ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap());

    // 2. Voice status & models (core voice + local ONNX STT + local ONNX TTS + native Rust/ONNX LLM models)
    let req = Request::builder().uri("/api/v2/voice/status").extension(peer).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let st: Value = serde_json::from_slice(&to_bytes(res.into_body(), 128 * 1024).await.unwrap()).unwrap();
    assert!(st["models"].as_array().is_some_and(|a| a.len() == klar_nlu::voice::models::MODEL_SPECS.len()));
    assert!(st["hardware"]["supported_modes"].as_array().is_some_and(|a| a.len() == 5));

    // 3. Patch voice settings (including local ONNX STT model + accelerator + configurable LRU cache + LLM accelerator)
    let req = Request::builder()
        .method("PATCH")
        .uri("/api/v2/voice/settings")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(
            serde_json::to_vec(&json!({
                "default_language": "en",
                "auto_asr_boost": true,
                "stt_upstream_mode": "local_onnx",
                "local_stt_model": "parakeet-tdt-0.6b-v3",
                "stt_accelerator": "hybrid",
                "llm_accelerator": "hybrid",
                "tts_cache_max_entries": 256,
                "tts_cache_max_mb": 64,
                "tts_cache_ttl_s": 3600
            }))
            .unwrap(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let patched: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(patched["default_language"], "en");
    assert_eq!(patched["stt_upstream_mode"], "local_onnx");
    assert_eq!(patched["local_stt_model"], "parakeet-tdt-0.6b-v3");
    assert_eq!(patched["stt_accelerator"], "hybrid");
    assert_eq!(patched["llm_accelerator"], "hybrid");
    assert_eq!(patched["tts_cache_max_entries"], 256);
    assert_eq!(patched["tts_cache_max_mb"], 64);
    assert_eq!(patched["tts_cache_ttl_s"], 3600);

    // 4. Create, list, and delete person
    let req = Request::builder()
        .method("POST")
        .uri("/api/v2/voice/people")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "name": "Lars" })).unwrap()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let person: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    let pid = person["id"].as_str().expect("person id");

    let req = Request::builder().method("DELETE").uri(format!("/api/v2/voice/people/{pid}")).extension(peer).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn wyoming_stt_server_describes_pings_and_shuts_down() {
    let (_dir, state) = test_state();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let (stop_tx, stop_rx) = watch::channel(false);
    let rt = Arc::clone(&state.voice);
    let handle = tokio::spawn(async move { serve_wyoming_stt_listener(listener, rt, stop_rx).await });

    let stream = TcpStream::connect(addr).await.expect("connect");
    let (r, mut w) = stream.into_split();
    let mut reader = BufReader::new(r);

    write_wyoming_event(&mut w, "describe", None, None).await.expect("describe");
    w.flush().await.expect("flush");
    let (ev, data, _) = read_wyoming_event(&mut reader).await.expect("read").expect("info");
    assert_eq!(ev, "info");
    assert_eq!(data["asr"][0]["name"], "klar-voice");

    write_wyoming_event(&mut w, "ping", Some(&json!({"text": "ok"})), None).await.expect("ping");
    w.flush().await.expect("flush");
    let (ev, data, _) = read_wyoming_event(&mut reader).await.expect("read").expect("pong");
    assert_eq!(ev, "pong");
    assert_eq!(data["text"], "ok");

    let _ = stop_tx.send(true);
    handle.await.expect("join").expect("clean shutdown");
}

#[tokio::test]
async fn voice_and_conversations_retention_and_bulk_delete_http_endpoints() {
    let (_dir, state) = test_state();
    let app = web::router(state.clone());
    let peer = ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap());

    // 1. Save 3 synthetic Voice sessions and test DELETE /api/v2/voice/sessions validation + bulk delete.
    let samples = vec![0.0_f32; 1600];
    for label in ["one", "two", "three"] {
        state
            .voice
            .sessions
            .save("sat.living", "Living Room", "de", label, 10, &samples, &samples, Default::default(), 14, 200)
            .expect("save session");
    }
    assert_eq!(state.voice.sessions.len(), 3);

    // Missing filter -> 400 Bad Request
    let req = Request::builder().method("DELETE").uri("/api/v2/voice/sessions").extension(peer).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Patching session_retention_days + max_stored_sessions prunes immediately.
    let req = Request::builder()
        .method("PATCH")
        .uri("/api/v2/voice/settings")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "session_retention_days": 7, "max_stored_sessions": 2 })).unwrap()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let patched: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(patched["session_retention_days"], 7);
    assert_eq!(patched["max_stored_sessions"], 2);
    assert_eq!(state.voice.sessions.len(), 2);

    // Delete all remaining Voice sessions via HTTP
    let req = Request::builder().method("DELETE").uri("/api/v2/voice/sessions?all=true").extension(peer).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cleared: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(cleared["deleted"], 2);
    assert_eq!(cleared["remaining"], 0);
    assert_eq!(state.voice.sessions.len(), 0);

    // 2. Conversations retention PATCH + DELETE /api/v2/conversations
    state.journal.note_spoken(Some("conv-a"), "Hallo A", "chat");
    state.journal.note_spoken(Some("conv-b"), "Hallo B", "chat");
    assert_eq!(state.journal.list().len(), 2);

    let req = Request::builder()
        .method("PATCH")
        .uri("/api/settings")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "journal_retention_hours": 168, "journal_max_turns": 1 })).unwrap()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let s: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(s["journal_retention_hours"], 168);
    assert_eq!(s["journal_max_turns"], 1);
    assert_eq!(state.journal.list().len(), 1);

    let req = Request::builder().method("DELETE").uri("/api/v2/conversations").extension(peer).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let req = Request::builder().method("DELETE").uri("/api/v2/conversations?all=true").extension(peer).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cleared: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(cleared["deleted"], 1);
    assert_eq!(cleared["remaining"], 0);
}

#[tokio::test]
async fn parse_knows_recognized_voice_speaker_and_builds_llm_context() {
    let (_dir, state) = test_state();
    let app = web::router(state.clone());
    let peer = ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap());

    let person = state
        .voice
        .people
        .add(
            "lars",
            None,
            Some(PersonThings {
                person_entity: Some("person.lars".into()),
                calendar: Some("calendar.lars".into()),
                todo_list: Some("todo.lars".into()),
                playlist: None,
            }),
        )
        .expect("add person");

    state.voice.record_recent_speaker(
        "assist_satellite.wohnzimmer",
        "Wohnzimmer Satellite",
        &RecognizedSpeaker {
            id: Some(person.id.clone()),
            name: Some("lars".into()),
            color: Some(person.color.clone()),
            person_entity: Some("person.lars".into()),
            score: Some(0.55),
            margin: Some(0.25),
            method: Some("cosine".into()),
        },
    );

    // 1. Direct NLU parse answers "Wer bin ich?" immediately with recognized speaker name.
    let req = Request::builder()
        .method("POST")
        .uri("/api/v2/parse")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "text": "Wer bin ich?", "language": "de" })).unwrap()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let out: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(out["decision"]["type"], "chat");
    assert_eq!(out["speech"], "Du bist lars.");

    // 2. LLM speaker context includes name, satellite, and linked HA entities.
    let llm_ctx = state.voice.speaker_llm_context(30.0, "de").expect("llm context");
    assert!(llm_ctx.contains("lars"), "{llm_ctx}");
    assert!(llm_ctx.contains("person.lars"), "{llm_ctx}");
    assert!(llm_ctx.contains("calendar.lars"), "{llm_ctx}");
    assert!(llm_ctx.contains("todo.lars"), "{llm_ctx}");

    // 3. Clearing speaker (unrecognized voice) never leaks the previous speaker.
    state.voice.clear_recent_speaker();
    let req = Request::builder()
        .method("POST")
        .uri("/api/v2/parse")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "text": "Wer bin ich?", "language": "de" })).unwrap()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let out: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(out["speech"], "Ich habe gerade keine bekannte Stimme erkannt.");
}

#[test]
fn streaming_highpass_attenuates_50hz_hum_and_preserves_speech_across_chunks() {
    let n = SAMPLE_RATE as usize; // 1.0 s
    let hum: Vec<f32> = (0..n).map(|i| 0.3 * (2.0 * PI * 50.0 * i as f32 / SAMPLE_RATE as f32).sin()).collect();
    let speech: Vec<f32> = (0..n).map(|i| 0.3 * (2.0 * PI * 300.0 * i as f32 / SAMPLE_RATE as f32).sin()).collect();

    // Streaming chunk-by-chunk must match one-shot highpass_voice without boundary clicks.
    let mut hp = StreamingHighpass::voice();
    let mut streamed = Vec::with_capacity(n);
    for chunk in hum.chunks(320) {
        streamed.extend_from_slice(&hp.process(chunk));
    }
    let oneshot = highpass_voice(&hum);
    let max_diff = streamed.iter().zip(&oneshot).map(|(a, b)| (a - b).abs()).fold(0.0_f32, f32::max);
    assert!(max_diff < 1e-6, "streaming highpass drifted from oneshot by {max_diff}");

    // Steady-state 50 Hz mains hum is attenuated by at least 18 dB (>98% power reduction).
    let in_hum_db = rms_dbfs(&hum[n / 4..]);
    let out_hum_db = rms_dbfs(&streamed[n / 4..]);
    assert!(in_hum_db - out_hum_db > 18.0, "50 Hz hum attenuation too weak: {in_hum_db} dB -> {out_hum_db} dB");

    // 300 Hz speech band passes through transparently (<0.5 dB attenuation).
    let out_speech = highpass_voice(&speech);
    let in_sp_db = rms_dbfs(&speech[n / 4..]);
    let out_sp_db = rms_dbfs(&out_speech[n / 4..]);
    assert!((in_sp_db - out_sp_db).abs() < 0.5, "300 Hz speech attenuated too much: {in_sp_db} dB -> {out_sp_db} dB");
}

#[test]
fn speech_retention_ratio_detects_voxlock_collapse_and_ignores_silence_padding() {
    let pad = vec![0.002_f32; 4000]; // 250 ms quiet padding
    let voice: Vec<f32> = (0..12_000).map(|i| 0.25 * (2.0 * PI * 440.0 * i as f32 / SAMPLE_RATE as f32).sin()).collect();
    let mut input = Vec::new();
    input.extend_from_slice(&pad);
    input.extend_from_slice(&voice);
    input.extend_from_slice(&pad);

    // Healthy isolation: silence padding cleaned to 0, speech retained at 80%.
    let mut healthy = vec![0.0_f32; pad.len()];
    healthy.extend(voice.iter().map(|&s| s * 0.8));
    healthy.extend(vec![0.0_f32; pad.len()]);
    let r_healthy = speech_retention_ratio(&input, &healthy);
    assert!(r_healthy > 0.75 && r_healthy < 0.85, "expected ~0.80 retention, got {r_healthy}");

    // Collapsed isolation: speech wiped out to 10%.
    let collapsed: Vec<f32> = input.iter().map(|&s| s * 0.1).collect();
    let r_collapsed = speech_retention_ratio(&input, &collapsed);
    assert!(r_collapsed < 0.15, "expected <0.15 collapsed retention, got {r_collapsed}");
}

#[test]
fn streaming_agc_lifts_quiet_far_field_satellite_audio() {
    // Mimics quiet far-field satellite PCM (~-49 dBFS speech after 90 Hz HP).
    let quiet = harmonic_voice(150.0, 0.8, 0.005);
    let mut agc = StreamingAgc::new();
    let mut out = Vec::with_capacity(quiet.len());
    for chunk in quiet.chunks(512) {
        out.extend(agc.process(chunk));
    }
    let tail = &out[out.len() / 4..];
    let peak = tail.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
    let rms_db = rms_dbfs(tail);
    assert!(peak > 0.25 && peak <= 0.98, "expected AGC peak in (0.25, 0.98], got {peak}");
    assert!(rms_db > -20.0, "expected AGC rms > -20 dBFS for quiet far-field audio, got {rms_db} dB");
}

struct LevelCheckingEmbedder;

impl SpeakerEmbedder for LevelCheckingEmbedder {
    fn spec(&self) -> SpeakerModelSpec {
        SpeakerModelKey::Accurate.spec()
    }

    fn last_inference_ms(&self) -> f32 {
        1.0
    }

    fn embed(&self, audio: &[f32]) -> Result<Vec<f32>, String> {
        let db = rms_dbfs(audio);
        // Only returns the "Alice" vector when input is normalized close to -18 dBFS.
        if db > -24.0 && db < -10.0 {
            Ok(vec![1.0, 0.0, 0.0, 0.0])
        } else {
            Ok(vec![0.0, 1.0, 0.0, 0.0])
        }
    }
}

#[test]
fn voice_match_normalizes_quiet_turn_before_embedding() {
    let dir = tempdir().expect("tempdir");
    let people = Arc::new(PeopleStore::load(dir.path()));
    let vad = EnergyVadModel::new(0.008);
    let emb: Arc<dyn SpeakerEmbedder> = Arc::new(LevelCheckingEmbedder);

    let alice = people.add("Alice", None, None).expect("add alice");
    people.add_voice_sample(&alice.id, &harmonic_voice(160.0, 2.0, 0.35), "browser", &vad, emb.as_ref(), false).expect("alice sample");

    // Quiet turn (~-35 dBFS RMS) that would fail LevelCheckingEmbedder without pre-embed normalization.
    let mut turn = vec![0.0_f32; 4000];
    turn.extend(harmonic_voice(160.0, 0.9, 0.025));
    turn.extend(vec![0.0_f32; 12_000]);

    let cfg = VoiceMatchConfig {
        policy: AccessPolicy::Enrolled,
        recognition_threshold: 0.70,
        other_voice_threshold: 0.40,
        eos_silence_s: 0.55,
        eos_min_speech_s: 0.55,
        ..VoiceMatchConfig::default()
    };
    let mut session = VoiceMatchSession::new(cfg, Arc::clone(&emb), &vad, Arc::clone(&people));
    for chunk in turn.chunks(1024) {
        let _ = session.feed(chunk);
        if session.is_ended() {
            break;
        }
    }
    let (cleaned, summary) = session.finish();
    assert!(!summary.rejected, "quiet turn should be recognized after normalization");
    assert_eq!(summary.speaker.as_ref().and_then(|s| s.name.as_deref()), Some("Alice"));
    assert!(!cleaned.is_empty());
}

#[test]
fn consonant_retention_ratio_catches_high_band_muffling() {
    let n = 12_000;
    let pad = vec![0.002_f32; 3200];
    let vowel: Vec<f32> = (0..n).map(|i| 0.25 * (2.0 * PI * 260.0 * i as f32 / SAMPLE_RATE as f32).sin()).collect();
    let consonant: Vec<f32> = (0..n).map(|i| 0.08 * (2.0 * PI * 2600.0 * i as f32 / SAMPLE_RATE as f32).sin()).collect();

    let mut input = pad.clone();
    input.extend(vowel.iter().zip(&consonant).map(|(v, c)| v + c));
    input.extend_from_slice(&pad);

    // Intact isolation: both vowel and consonant preserved.
    let mut intact = vec![0.0_f32; pad.len()];
    intact.extend(vowel.iter().zip(&consonant).map(|(v, c)| 0.9 * (v + c)));
    intact.extend(vec![0.0_f32; pad.len()]);
    let hi_intact = consonant_retention_ratio(&input, &intact);
    assert!(hi_intact > 0.90 && hi_intact < 1.10, "expected intact consonant retention ~1.0, got {hi_intact}");

    // Muffled isolation (like VoxLock stripping sibilants): broadband RMS stays >0.9, high-band collapses.
    let mut muffled = vec![0.0_f32; pad.len()];
    muffled.extend(vowel.iter().zip(&consonant).map(|(v, c)| v + 0.25 * c));
    muffled.extend(vec![0.0_f32; pad.len()]);
    assert!(speech_retention_ratio(&input, &muffled) > 0.90, "broadband retention should remain high");
    let hi_muffled = consonant_retention_ratio(&input, &muffled);
    assert!(hi_muffled < 0.35, "expected muffled consonant retention < 0.35, got {hi_muffled}");
}

#[test]
fn speech_snr_db_distinguishes_clean_room_from_noisy_background() {
    let quiet_floor = sine_wave(220.0, 0.8, 0.01);
    let speech = harmonic_voice(150.0, 0.8, 0.25);
    let mut clean = quiet_floor.clone();
    clean.extend_from_slice(&speech);
    clean.extend_from_slice(&quiet_floor);
    assert!(speech_snr_db(&clean) > 18.0, "expected clean room SNR > 18 dB, got {}", speech_snr_db(&clean));

    let loud_bg = sine_wave(220.0, 0.8, 0.09);
    let mut noisy = loud_bg.clone();
    noisy.extend(speech.iter().zip(&loud_bg).map(|(s, b)| (s + b).clamp(-0.95, 0.95)));
    noisy.extend_from_slice(&loud_bg);
    assert!(speech_snr_db(&noisy) < 12.0, "expected noisy room SNR < 12 dB, got {}", speech_snr_db(&noisy));
}

#[test]
fn wake_chime_classifier_does_not_clip_voiced_vowel_with_531hz_formant() {
    // Models a male vowel ("oh" in "Wohnzimmerlicht"): F0=133 Hz + strong F1=531 Hz (hi_ratio ~0.60).
    let vowel_531: Vec<f32> = (0..512)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            0.09 * (2.0 * PI * 133.0 * t).sin() + 0.07 * (2.0 * PI * 266.0 * t).sin() + 0.14 * (2.0 * PI * 531.0 * t).sin()
        })
        .collect();
    assert_eq!(
        classify_wake_chime_frame(&vowel_531),
        WakeChimeKind::None,
        "voiced vowel with 531 Hz F1 must not trigger wake_chime suppression"
    );
}

#[tokio::test]
async fn voice_settings_preserves_secrets_enforces_0600_and_blocks_prompt_traversal() {
    let (_dir, state) = test_state();
    let app = web::router(state.clone());
    let peer = ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap());

    // 1. Save HA token and STT API key; verify redacted response exposes *_set booleans without leaking values.
    let req = Request::builder()
        .method("PATCH")
        .uri("/api/v2/voice/settings")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(
            serde_json::to_vec(&json!({
                "ha_url": "http://127.0.0.1:8123",
                "ha_token": "secret-ha-token",
                "stt_upstream_api_key": "secret-stt-key"
            }))
            .unwrap(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(body["ha_token"], "");
    assert_eq!(body["stt_upstream_api_key"], "");
    assert_eq!(body["ha_token_set"], true);
    assert_eq!(body["stt_upstream_api_key_set"], true);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(state.voice.voice_dir.join("settings.json")).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "voice/settings.json must be owner-rw only (0600)");
    }

    // 2. Patching with blank secret fields must preserve existing secrets (never wipe them).
    let req = Request::builder()
        .method("PATCH")
        .uri("/api/v2/voice/settings")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(
            serde_json::to_vec(&json!({
                "default_language": "en",
                "ha_token": "",
                "stt_upstream_api_key": ""
            }))
            .unwrap(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let stored = state.voice.settings.get();
    assert_eq!(stored.ha_token, "secret-ha-token");
    assert_eq!(stored.stt_upstream_api_key, "secret-stt-key");

    // 3. Reject path traversal or outside-dir paths in stt_prompt_file, invalid URLs, and port 0.
    for bad_patch in [
        json!({ "stt_prompt_file": "../../etc/passwd" }),
        json!({ "stt_prompt_file": "/etc/passwd" }),
        json!({ "ha_url": "ftp://invalid.local" }),
        json!({ "stt_upstream_url": "file:///etc/passwd" }),
        json!({ "stt_upstream_wyoming_port": 0 }),
    ] {
        let req = Request::builder()
            .method("PATCH")
            .uri("/api/v2/voice/settings")
            .header("content-type", "application/json")
            .extension(peer)
            .body(Body::from(serde_json::to_vec(&bad_patch).unwrap()))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST, "expected 400 for {bad_patch}");
    }
}

#[tokio::test]
async fn sessions_and_wyoming_reject_path_traversal_and_oversized_frames() {
    let (_dir, state) = test_state();
    // Path traversal against SessionStore must fail closed.
    assert!(state.voice.sessions.wav_path("../voices", false).is_none());
    assert!(state.voice.sessions.wav_path("..", false).is_none());
    assert!(state.voice.sessions.delete("../voices").is_err());

    // Oversized Wyoming frame lengths must be rejected without allocating.
    let huge_payload = b"{\"type\":\"audio-chunk\",\"payload_length\":999999999}\n";
    let mut reader = BufReader::new(&huge_payload[..]);
    let err = read_wyoming_event(&mut reader).await.unwrap_err();
    assert!(err.contains("exceeds limit"), "{err}");

    let huge_data = b"{\"type\":\"transcribe\",\"data_length\":999999999}\n";
    let mut reader = BufReader::new(&huge_data[..]);
    let err = read_wyoming_event(&mut reader).await.unwrap_err();
    assert!(err.contains("exceeds limit"), "{err}");

    let long_line = vec![b'a'; 20_000];
    let mut reader = BufReader::new(&long_line[..]);
    let err = read_wyoming_event(&mut reader).await.unwrap_err();
    assert!(err.contains("exceeds"), "{err}");
}

#[test]
fn wav_decode_sanitizes_non_finite_floats_and_rejects_bad_sample_rates() {
    use hound::{SampleFormat, WavSpec, WavWriter};
    use std::io::Cursor;

    // 32-bit float WAV with NaN and Inf must decode to clean finite samples.
    let mut cur = Cursor::new(Vec::new());
    {
        let mut w = WavWriter::new(
            &mut cur,
            WavSpec { channels: 1, sample_rate: SAMPLE_RATE, bits_per_sample: 32, sample_format: SampleFormat::Float },
        )
        .unwrap();
        w.write_sample(0.25_f32).unwrap();
        w.write_sample(f32::NAN).unwrap();
        w.write_sample(f32::INFINITY).unwrap();
        w.write_sample(-2.5_f32).unwrap();
        w.finalize().unwrap();
    }
    let decoded = decode_wav_bytes(cur.get_ref(), SAMPLE_RATE).expect("decode float wav");
    assert_eq!(decoded.len(), 4);
    assert!(decoded.iter().all(|s| s.is_finite() && *s >= -1.0 && *s <= 1.0));

    // Extreme low sample rate (resampling OOM bomb) must be rejected.
    let mut bad = Cursor::new(Vec::new());
    {
        let mut w =
            WavWriter::new(&mut bad, WavSpec { channels: 1, sample_rate: 10, bits_per_sample: 16, sample_format: SampleFormat::Int })
                .unwrap();
        w.write_sample(0_i16).unwrap();
        w.finalize().unwrap();
    }
    assert!(decode_wav_bytes(bad.get_ref(), SAMPLE_RATE).is_err());
}

struct LightMockEmbedder;

impl SpeakerEmbedder for LightMockEmbedder {
    fn spec(&self) -> SpeakerModelSpec {
        SpeakerModelKey::Light.spec()
    }
    fn last_inference_ms(&self) -> f32 {
        1.0
    }
    fn embed(&self, _audio: &[f32]) -> Result<Vec<f32>, String> {
        Ok(l2_normalize(&[0.5, 0.5, 0.5, 0.5]))
    }
}

#[tokio::test]
async fn people_invalidates_other_model_voiceprints_and_delete_clears_recent_speaker() {
    let (_dir, state) = test_state();
    let app = web::router(state.clone());
    let peer = ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap());
    let vad = EnergyVadModel::new(0.015);
    let acc = SpectralMockEmbedder;
    let light = LightMockEmbedder;

    let person = state.voice.people.add("Anna", Some("#10B981".into()), None).expect("add");
    let sample =
        state.voice.people.add_voice_sample(&person.id, &harmonic_voice(220.0, 2.0, 0.35), "browser", &vad, &acc, false).expect("sample");
    // Build Light profile cache as well.
    state.voice.people.ensure_profiles(&light).expect("light profiles");
    assert!(state.voice.people.voiceprints(SpeakerModelKey::Light).0.contains_key(&person.id));

    // Mutating samples under Accurate must invalidate the stale Light voiceprint cache.
    state.voice.people.delete_voice_sample(&person.id, &sample.id, &acc).expect("delete sample");
    assert!(
        !state.voice.people.voiceprints(SpeakerModelKey::Light).0.contains_key(&person.id),
        "other model profile cache should be invalidated when person samples change"
    );

    // Deleting a person via HTTP must also clear recent_speaker if it matched that person.
    state.voice.record_recent_speaker(
        "assist_satellite.kitchen",
        "Kitchen",
        &RecognizedSpeaker {
            id: Some(person.id.clone()),
            name: Some("Anna".into()),
            color: Some("#10B981".into()),
            person_entity: None,
            score: Some(0.8),
            margin: Some(0.4),
            method: Some("voice".into()),
        },
    );
    assert!(state.voice.recent_speaker(60.0).is_some());
    let req =
        Request::builder().method("DELETE").uri(format!("/api/v2/voice/people/{}", person.id)).extension(peer).body(Body::empty()).unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(state.voice.recent_speaker(60.0).is_none());
}

#[test]
fn voice_match_eos_fires_promptly_without_silence_check_reset() {
    use klar_nlu::voice::voice_match::LiveEvent;
    let dir = tempfile::TempDir::new().expect("tempdir");
    let people = Arc::new(PeopleStore::load(dir.path()));
    let vad = EnergyVadModel::new(0.015);
    let emb: Arc<dyn SpeakerEmbedder> = Arc::new(SpectralMockEmbedder);

    let lars = people.add("Lars", Some("#E5533D".into()), None).expect("add");
    people.add_voice_sample(&lars.id, &harmonic_voice(180.0, 2.0, 0.35), "browser", &vad, emb.as_ref(), false).expect("enroll");

    let cfg = VoiceMatchConfig { eos_silence_s: 0.35, check_cadence_s: 0.20, trimming_enabled: true, ..VoiceMatchConfig::default() };
    let mut session = VoiceMatchSession::new(cfg, emb, &vad, Arc::clone(&people));

    // 0.3s pre-silence + 1.0s speech + 0.9s trailing silence, fed in 32ms frames.
    let mut stream = vec![0.0_f32; 4_800];
    stream.extend_from_slice(&harmonic_voice(180.0, 1.0, 0.35));
    stream.extend_from_slice(&vec![0.0_f32; 14_400]);

    let mut ended_at_s: Option<f32> = None;
    for (idx, chunk) in stream.chunks(512).enumerate() {
        let evs = session.feed(chunk);
        if evs.iter().any(|e| matches!(e, LiveEvent::EndOfSpeech { .. })) {
            ended_at_s = Some(((idx + 1) * 512) as f32 / SAMPLE_RATE as f32);
            break;
        }
    }
    let ended = ended_at_s.expect("EOS must fire during trailing silence");
    // Speech ends at 1.30s; with eos_silence_s=0.35s, EOS must fire around ~1.66s (never stalled to >2.0s by silence checks).
    assert!(ended <= 1.75, "EOS stalled too late at {ended:.3}s (expected <= 1.75s)");
    let (_, summary) = session.finish();
    assert_eq!(summary.speaker.as_ref().and_then(|s| s.name.as_deref()), Some("Lars"));
    assert_eq!(summary.checks, 0, "other-voice checks must not run during trailing silence");
}

#[tokio::test]
async fn ha_stt_upstream_resolves_language_and_posts_pcm16_to_ha_entity() {
    use axum::{body::Bytes, extract::State as AxumState, http::HeaderMap, routing::get, Json, Router};
    use klar_nlu::voice::config::{UpstreamMode, VoiceSettings};
    use klar_nlu::voice::stt_upstream::SttUpstream;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Capture {
        auth: Option<String>,
        speech_header: Option<String>,
        body_len: usize,
    }
    let cap = Arc::new(Mutex::new(Capture::default()));
    let app = Router::new()
        .route(
            "/api/stt/stt.home_assistant_cloud",
            get(|| async {
                Json(serde_json::json!({
                    "languages": ["de-AT", "de-CH", "de-DE", "en-US"],
                    "formats": ["wav"],
                    "codecs": ["pcm"],
                    "sample_rates": [16000],
                    "bit_rates": [16],
                    "channels": [1]
                }))
            })
            .post(|AxumState(cap): AxumState<Arc<Mutex<Capture>>>, headers: HeaderMap, body: Bytes| async move {
                let mut g = cap.lock().unwrap();
                g.auth = headers.get("authorization").and_then(|v| v.to_str().ok()).map(String::from);
                g.speech_header = headers.get("x-speech-content").and_then(|v| v.to_str().ok()).map(String::from);
                g.body_len = body.len();
                Json(serde_json::json!({ "result": "success", "text": "Licht im Wohnzimmer an" }))
            }),
        )
        .with_state(Arc::clone(&cap));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let upstream = SttUpstream::new();
    let mut settings = VoiceSettings {
        stt_upstream_mode: UpstreamMode::HaStt,
        stt_upstream_ha_entity: "stt.home_assistant_cloud".to_string(),
        ha_url: format!("http://{addr}"),
        ha_token: "ha-test-token".to_string(),
        ..VoiceSettings::default()
    };

    let samples = vec![0.1_f32; 1600]; // 100ms at 16 kHz -> 3200 bytes PCM16
    let res = upstream.transcribe(&settings, &samples, "de", None).await.expect("ha_stt transcribe");
    assert_eq!(res.text, "Licht im Wohnzimmer an");
    assert_eq!(res.backend, "ha_stt:stt.home_assistant_cloud");

    {
        let g = cap.lock().unwrap();
        assert_eq!(g.auth.as_deref(), Some("Bearer ha-test-token"));
        let hdr = g.speech_header.as_deref().unwrap_or("");
        assert!(hdr.contains("format=wav"), "unexpected header: {hdr}");
        assert!(hdr.contains("codec=pcm"), "unexpected header: {hdr}");
        assert!(hdr.contains("sample_rate=16000"), "unexpected header: {hdr}");
        assert!(hdr.contains("language=de-DE"), "short 'de' should resolve to 'de-DE': {hdr}");
        assert_eq!(g.body_len, 3200);
    }

    // Self-loop protection: selecting Klar Voice's own entity must fail cleanly.
    settings.stt_upstream_ha_entity = "stt.klar_voice".to_string();
    assert!(upstream.transcribe(&settings, &samples, "de", None).await.is_err());

    server.abort();
}

#[tokio::test]
async fn satellite_threshold_and_eos_overrides_patch_preserve_and_reset_to_global() {
    let (_dir, state) = test_state();
    let app = web::router(state.clone());
    let peer = ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap());
    let sat_id = "assist_satellite.wohnzimmer_sat1";
    state.voice.satellites.upsert_discovered(sat_id, "Wohnzimmer Satellite", "idle", Some("Wohnzimmer".into()));

    // 1. Set per-satellite recognition/other threshold overrides + EOS override + Enrolled policy.
    let req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/v2/voice/satellites/{sat_id}"))
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(
            serde_json::to_vec(&json!({
                "policy": "enrolled",
                "eos_override": "fast",
                "recognition_threshold_override": 0.37,
                "other_voice_threshold_override": 0.24
            }))
            .unwrap(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(body["policy"], "enrolled");
    assert_eq!(body["eos_override"], "fast");
    assert!((body["recognition_threshold_override"].as_f64().unwrap() - 0.37).abs() < 1e-3);
    assert!((body["other_voice_threshold_override"].as_f64().unwrap() - 0.24).abs() < 1e-3);

    // 2. Patching unrelated field must preserve existing overrides.
    let req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/v2/voice/satellites/{sat_id}"))
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "name": "Wohnzimmer Sat1" })).unwrap()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cfg = state.voice.satellites.get_config(sat_id);
    assert!((cfg.effective_recognition_threshold(0.50) - 0.37).abs() < 1e-3);
    assert!((cfg.effective_other_voice_threshold(0.29) - 0.24).abs() < 1e-3);
    assert_eq!(cfg.eos_override, Some(klar_nlu::voice::config::EosMode::Fast));

    // 3. Explicit null resets overrides back to global inheritance.
    let req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/v2/voice/satellites/{sat_id}"))
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(
            serde_json::to_vec(&json!({
                "eos_override": null,
                "recognition_threshold_override": null,
                "other_voice_threshold_override": null
            }))
            .unwrap(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cfg = state.voice.satellites.get_config(sat_id);
    assert_eq!(cfg.eos_override, None);
    assert_eq!(cfg.recognition_threshold_override, None);
    assert_eq!(cfg.other_voice_threshold_override, None);
    assert!((cfg.effective_recognition_threshold(0.50) - 0.50).abs() < 1e-6);

    // 4. Out-of-range overrides clamp safely.
    let req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/v2/voice/satellites/{sat_id}"))
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "recognition_threshold_override": 0.02 })).unwrap()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!((state.voice.satellites.get_config(sat_id).effective_recognition_threshold(0.50) - 0.10).abs() < 1e-6);

    // 5. Follow-up window activates after responding -> idle or responding -> listening.
    assert!(!state.voice.satellites.is_followup_turn(sat_id, 15.0));
    state.voice.satellites.update_state(sat_id, "responding", None);
    state.voice.satellites.update_state(sat_id, "listening", None);
    assert!(state.voice.satellites.is_followup_turn(sat_id, 15.0));
}

#[test]
fn wake_chime_tail_does_not_clip_speech_onset_after_silence_gap() {
    let dir = tempdir().expect("tempdir");
    let people = Arc::new(PeopleStore::load(dir.path()));
    let vad = EnergyVadModel::new(0.015);
    let emb: Arc<dyn SpeakerEmbedder> = Arc::new(SpectralMockEmbedder);

    let alice = people.add("Alice", None, None).expect("add alice");
    people.add_voice_sample(&alice.id, &harmonic_voice(160.0, 2.5, 0.35), "browser", &vad, emb.as_ref(), false).expect("alice sample");

    // Reproduces Satellite1 turn cb7afb03bb22:
    // - 0.064s..0.096s: faint 938 Hz chime tail (sets chime_seen=true)
    // - 0.096s..0.544s: 448 ms silence (> WAKE_CHIME_TAIL_FRAMES -> chime is finished)
    // - 0.544s..0.608s: 2 frames of voiced speech onset (160 Hz harmonic)
    // - 0.608s..0.640s: 3rd frame (frame 19, still < WAKE_CHIME_WINDOW_FRAMES=20) with strong 587 Hz formant
    // - 0.640s..1.200s: rest of speech, then trailing silence.
    let mut audio = vec![0.0_f32; 2 * 512];
    audio.extend(sine_wave(938.0, 0.032, 0.05));
    audio.extend(vec![0.0_f32; 14 * 512]);
    let speech_start_s = audio.len() as f32 / SAMPLE_RATE as f32; // 0.544s
    audio.extend(harmonic_voice(160.0, 0.064, 0.30));
    audio.extend(sine_wave(587.0, 0.032, 0.30)); // would falsely match Direct chime if chime_seen never expired
    audio.extend(harmonic_voice(160.0, 0.56, 0.30));
    audio.extend(vec![0.0_f32; (0.8 * SAMPLE_RATE as f32) as usize]);

    let cfg = VoiceMatchConfig {
        policy: AccessPolicy::Enrolled,
        recognition_threshold: 0.70,
        other_voice_threshold: 0.40,
        eos_silence_s: 0.55,
        eos_min_speech_s: 0.55,
        ..VoiceMatchConfig::default()
    };
    let mut session = VoiceMatchSession::new(cfg, Arc::clone(&emb), &vad, Arc::clone(&people));
    for chunk in audio.chunks(512) {
        let _ = session.feed(chunk);
        if session.is_ended() {
            break;
        }
    }
    let (_, summary) = session.finish();
    assert!(!summary.rejected, "speech after expired chime tail must not be rejected: {:?}", summary.reject_reason);
    assert_eq!(summary.speaker.as_ref().and_then(|s| s.name.as_deref()), Some("Alice"));
    assert!(!summary.kept_segments.is_empty());
    assert!(
        summary.kept_segments[0].0 <= speech_start_s + 0.02,
        "speech onset at {speech_start_s:.3}s was clipped by stale chime_seen: {:?}",
        summary.kept_segments
    );
}

struct FixedVectorEmbedder(Vec<f32>);

impl SpeakerEmbedder for FixedVectorEmbedder {
    fn spec(&self) -> SpeakerModelSpec {
        SpeakerModelKey::Accurate.spec()
    }
    fn last_inference_ms(&self) -> f32 {
        1.0
    }
    fn embed(&self, _audio: &[f32]) -> Result<Vec<f32>, String> {
        Ok(l2_normalize(&self.0))
    }
}

#[test]
fn short_utterance_and_followup_thresholds_respect_toggle_and_margin() {
    assert!((short_command_threshold(1.2, 0.43, 0.29) - 0.43).abs() < 1e-5);
    assert!(short_command_threshold(0.6, 0.43, 0.29) < 0.40);
    assert!(short_command_threshold(0.4, 0.43, 0.29) >= 0.33);
    assert!(short_answer_threshold(0.6, 0.43, 0.29) < 0.32);

    let dir = tempdir().expect("tempdir");
    let people = Arc::new(PeopleStore::load(dir.path()));
    let vad = EnergyVadModel::new(0.015);
    let alice = people.add("Alice", None, None).expect("alice");
    let bob = people.add("Bob", None, None).expect("bob");

    // Enroll Alice along [1, 0, 0, 0] and Bob along [0, 1, 0, 0].
    let alice_emb = FixedVectorEmbedder(vec![1.0, 0.0, 0.0, 0.0]);
    let bob_emb = FixedVectorEmbedder(vec![0.0, 1.0, 0.0, 0.0]);
    people.add_voice_sample(&alice.id, &harmonic_voice(160.0, 2.0, 0.35), "browser", &vad, &alice_emb, false).unwrap();
    people.add_voice_sample(&bob.id, &harmonic_voice(260.0, 2.0, 0.35), "browser", &vad, &bob_emb, false).unwrap();

    // Short 0.65s turn + trailing silence.
    let mut short_turn = vec![0.0_f32; 3200];
    short_turn.extend(harmonic_voice(160.0, 0.65, 0.35));
    short_turn.extend(vec![0.0_f32; 12_800]);

    // Case 1: Clear-margin short command scoring ~0.40 vs Alice (0.0 vs Bob -> margin 0.40) against rec_thr=0.43.
    // With take_short_answers=true, accepted as short_utterance.
    let clear_emb: Arc<dyn SpeakerEmbedder> = Arc::new(FixedVectorEmbedder(vec![0.40, 0.0, 0.9165, 0.0]));
    let base_cfg = VoiceMatchConfig {
        policy: AccessPolicy::Enrolled,
        recognition_threshold: 0.43,
        other_voice_threshold: 0.29,
        take_short_answers: true,
        is_followup: false,
        ..VoiceMatchConfig::default()
    };
    let mut s1 = VoiceMatchSession::new(base_cfg.clone(), Arc::clone(&clear_emb), &vad, Arc::clone(&people));
    for chunk in short_turn.chunks(512) {
        let _ = s1.feed(chunk);
        if s1.is_ended() {
            break;
        }
    }
    let (_, sum1) = s1.finish();
    assert!(!sum1.rejected, "clear-margin short command should be accepted");
    assert_eq!(sum1.speaker.as_ref().and_then(|s| s.name.as_deref()), Some("Alice"));
    assert_eq!(sum1.speaker.as_ref().and_then(|s| s.method.as_deref()), Some("short_utterance"));
    assert_eq!(sum1.applied_recognition_threshold, Some(0.43));

    // Case 2: Same clip with take_short_answers=false must be strictly rejected with threshold details.
    let mut s2 =
        VoiceMatchSession::new(VoiceMatchConfig { take_short_answers: false, ..base_cfg.clone() }, clear_emb, &vad, Arc::clone(&people));
    for chunk in short_turn.chunks(512) {
        let _ = s2.feed(chunk);
        if s2.is_ended() {
            break;
        }
    }
    let (_, sum2) = s2.finish();
    assert!(sum2.rejected);
    assert!(sum2.reject_reason.as_deref().unwrap_or("").contains("0.43"), "reject_reason should cite threshold: {:?}", sum2.reject_reason);

    // Case 3: Ambiguous voice (0.40 Alice vs 0.35 Bob -> margin 0.05 < 0.15) must NOT pass short_command relief.
    let ambig_emb: Arc<dyn SpeakerEmbedder> = Arc::new(FixedVectorEmbedder(vec![0.40, 0.35, 0.847, 0.0]));
    let mut s3 = VoiceMatchSession::new(base_cfg.clone(), ambig_emb, &vad, Arc::clone(&people));
    for chunk in short_turn.chunks(512) {
        let _ = s3.feed(chunk);
        if s3.is_ended() {
            break;
        }
    }
    let (_, sum3) = s3.finish();
    assert!(sum3.rejected, "ambiguous low-margin short command must still be rejected");

    // Case 4: Follow-up turn scoring 0.34 against Alice (margin 0.34) passes short_answer_threshold (~0.31).
    let followup_emb: Arc<dyn SpeakerEmbedder> = Arc::new(FixedVectorEmbedder(vec![0.34, 0.0, 0.9404, 0.0]));
    let mut s4 = VoiceMatchSession::new(VoiceMatchConfig { is_followup: true, ..base_cfg }, followup_emb, &vad, people);
    for chunk in short_turn.chunks(512) {
        let _ = s4.feed(chunk);
        if s4.is_ended() {
            break;
        }
    }
    let (_, sum4) = s4.finish();
    assert!(!sum4.rejected, "follow-up reply above short_answer_threshold should be accepted");
    assert_eq!(sum4.speaker.as_ref().and_then(|s| s.method.as_deref()), Some("short_answer"));
}

#[tokio::test]
async fn enrollment_prompt_treats_no_answer_received_as_ok_without_double_prompting() {
    use axum::{extract::State as AxumState, routing::post, Json, Router};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct Counts {
        ask_calls: AtomicUsize,
        start_calls: AtomicUsize,
        ask_status: AtomicUsize,
    }
    let counts = Arc::new(Counts { ask_calls: AtomicUsize::new(0), start_calls: AtomicUsize::new(0), ask_status: AtomicUsize::new(500) });
    let app = Router::new()
        .route(
            "/api/services/assist_satellite/ask_question",
            post(|AxumState(c): AxumState<Arc<Counts>>| async move {
                c.ask_calls.fetch_add(1, Ordering::Relaxed);
                let code = c.ask_status.load(Ordering::Relaxed);
                if code == 500 {
                    (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "message": "No answer received from the satellite" })))
                } else {
                    (StatusCode::NOT_FOUND, Json(json!({ "message": "Service not found" })))
                }
            }),
        )
        .route(
            "/api/services/assist_satellite/start_conversation",
            post(|AxumState(c): AxumState<Arc<Counts>>| async move {
                c.start_calls.fetch_add(1, Ordering::Relaxed);
                (StatusCode::OK, Json(json!([])))
            }),
        )
        .with_state(Arc::clone(&counts));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let (_dir, state) = test_state();
    state
        .voice
        .settings
        .update(klar_nlu::voice::config::VoiceSettingsPatch {
            ha_url: Some(format!("http://{addr}")),
            ha_token: Some("tok".into()),
            ..Default::default()
        })
        .unwrap();

    // 1. HTTP 500 "No answer received" must NOT fall back to start_conversation.
    state.voice.ha.trigger_satellite_enrollment_prompt("assist_satellite.sat1", "Lies vor").await.expect("ok on captured silence");
    assert_eq!(counts.ask_calls.load(Ordering::Relaxed), 1);
    assert_eq!(counts.start_calls.load(Ordering::Relaxed), 0);

    // 2. HTTP 404 (older HA without ask_question) still falls back cleanly to start_conversation.
    counts.ask_status.store(404, Ordering::Relaxed);
    state.voice.ha.trigger_satellite_enrollment_prompt("assist_satellite.sat1", "Lies vor").await.expect("fallback ok");
    assert_eq!(counts.ask_calls.load(Ordering::Relaxed), 2);
    assert_eq!(counts.start_calls.load(Ordering::Relaxed), 1);

    server.abort();
}

#[tokio::test]
async fn public_reject_sounds_and_guard_feedback_delivery_wait_for_idle() {
    use axum::{extract::State as AxumState, routing::post, Json, Router};
    use klar_nlu::voice::config::RejectFeedbackMode;
    use klar_nlu::voice::feedback::{deliver_guard_feedback, GuardRejectKind, GuardRejectNotice};
    use std::sync::Mutex;

    let (_dir, state) = test_state();
    let app = web::router(state.clone());
    let peer = ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap());

    // 1. Public WAV routes require no token and decode cleanly as 16 kHz PCM WAV.
    for file in ["reject.wav", "authz_denied.wav"] {
        let res = app.clone().oneshot(Request::get(format!("/api/v2/voice/sounds/{file}")).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "expected 200 for {file}");
        let bytes = to_bytes(res.into_body(), 128 * 1024).await.unwrap();
        let decoded = decode_wav_bytes(&bytes, SAMPLE_RATE).expect("valid wav");
        assert!(decoded.len() > 2_000, "tone {file} too short: {} samples", decoded.len());
    }
    let res = app.clone().oneshot(Request::get("/api/v2/voice/sounds/unknown.wav").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // 2. Settings + per-satellite reject_feedback_override validation & persistence.
    let req = Request::builder()
        .method("PATCH")
        .uri("/api/v2/voice/settings")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(
            serde_json::to_vec(&json!({
                "reject_feedback": "sound",
                "authz_reject_feedback": "sound",
                "reject_sound_url": ""
            }))
            .unwrap(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(state.voice.settings.get().reject_feedback, RejectFeedbackMode::Sound);
    assert_eq!(state.voice.settings.get().authz_reject_feedback, RejectFeedbackMode::Sound);

    let bad_req = Request::builder()
        .method("PATCH")
        .uri("/api/v2/voice/settings")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "reject_sound_url": "ftp://invalid" })).unwrap()))
        .unwrap();
    assert_eq!(app.clone().oneshot(bad_req).await.unwrap().status(), StatusCode::BAD_REQUEST);

    let sat_id = "assist_satellite.wohnzimmer_sat1";
    state.voice.satellites.upsert_discovered(sat_id, "Wohnzimmer Satellite", "listening", None);
    let patch_req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/v2/voice/satellites/{sat_id}"))
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "reject_feedback_override": "speech" })).unwrap()))
        .unwrap();
    assert_eq!(app.clone().oneshot(patch_req).await.unwrap().status(), StatusCode::OK);
    assert_eq!(state.voice.satellites.get_config(sat_id).effective_reject_feedback(RejectFeedbackMode::Off), RejectFeedbackMode::Speech);

    // 3. Deadlock-free delivery waits for satellite idle, posts HA event, and calls assist_satellite.announce.
    #[derive(Default)]
    struct MockHa {
        events: Mutex<Vec<Value>>,
        announces: Mutex<Vec<Value>>,
    }
    let mock = Arc::new(MockHa::default());
    let ha_app = Router::new()
        .route(
            "/api/events/klar_voice_guard_rejected",
            post(|AxumState(m): AxumState<Arc<MockHa>>, Json(v): Json<Value>| async move {
                m.events.lock().unwrap().push(v);
                (StatusCode::OK, Json(json!({"message": "event fired"})))
            }),
        )
        .route(
            "/api/services/assist_satellite/announce",
            post(|AxumState(m): AxumState<Arc<MockHa>>, Json(v): Json<Value>| async move {
                m.announces.lock().unwrap().push(v);
                (StatusCode::OK, Json(json!([])))
            }),
        )
        .with_state(Arc::clone(&mock));
    let ha_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let ha_addr = ha_listener.local_addr().expect("addr");
    let ha_server = tokio::spawn(async move {
        let _ = axum::serve(ha_listener, ha_app).await;
    });

    state
        .voice
        .settings
        .update(klar_nlu::voice::config::VoiceSettingsPatch {
            ha_url: Some(format!("http://{ha_addr}")),
            ha_token: Some("tok".into()),
            ..Default::default()
        })
        .unwrap();
    state.voice.http_port.store(10520, std::sync::atomic::Ordering::Relaxed);

    // Flip satellite to idle shortly after delivery starts.
    let sats_bg = Arc::clone(&state.voice.satellites);
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        sats_bg.update_state(sat_id, "idle", None);
    });

    deliver_guard_feedback(
        Arc::clone(&state.voice),
        GuardRejectNotice {
            satellite_id: sat_id.into(),
            satellite_name: "Wohnzimmer Satellite".into(),
            kind: GuardRejectKind::VoiceMatch,
            mode: RejectFeedbackMode::Sound,
            language: "de".into(),
            reason: "voice did not reach recognition threshold (0.39 < 0.43)".into(),
            score: Some(0.39),
            threshold: Some(0.43),
            speaker_name: None,
            custom_sound_url: String::new(),
        },
    )
    .await;

    {
        let evs = mock.events.lock().unwrap();
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0]["kind"], "voice_match");
        let anns = mock.announces.lock().unwrap();
        assert_eq!(anns.len(), 1);
        assert_eq!(anns[0]["entity_id"], sat_id);
        assert_eq!(anns[0]["preannounce"], false);
        assert!(
            anns[0]["media_id"].as_str().unwrap_or("").ends_with("/api/v2/voice/sounds/reject.wav"),
            "unexpected media_id: {:?}",
            anns[0]
        );
    }

    // Speech mode sends localized German message.
    deliver_guard_feedback(
        Arc::clone(&state.voice),
        GuardRejectNotice {
            satellite_id: sat_id.into(),
            satellite_name: "Wohnzimmer Satellite".into(),
            kind: GuardRejectKind::VoiceMatch,
            mode: RejectFeedbackMode::Speech,
            language: "de".into(),
            reason: "voice did not reach recognition threshold".into(),
            score: Some(0.36),
            threshold: Some(0.43),
            speaker_name: None,
            custom_sound_url: String::new(),
        },
    )
    .await;
    {
        let anns = mock.announces.lock().unwrap();
        assert_eq!(anns.len(), 2);
        assert_eq!(anns[1]["message"], "Stimme nicht erkannt.");
    }

    // Off mode fires event only, never announces.
    deliver_guard_feedback(
        Arc::clone(&state.voice),
        GuardRejectNotice {
            satellite_id: sat_id.into(),
            satellite_name: "Wohnzimmer Satellite".into(),
            kind: GuardRejectKind::VoiceMatch,
            mode: RejectFeedbackMode::Off,
            language: "de".into(),
            reason: "voice rejected".into(),
            score: None,
            threshold: None,
            speaker_name: None,
            custom_sound_url: String::new(),
        },
    )
    .await;
    assert_eq!(mock.announces.lock().unwrap().len(), 2);
    assert_eq!(mock.events.lock().unwrap().len(), 3);

    ha_server.abort();
}

#[tokio::test]
async fn per_satellite_chime_cut_strips_arbitrary_wake_sound_and_skips_followups() {
    let (_dir, state) = test_state();
    let app = web::router(state.clone());
    let peer = ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap());
    let sat_id = "assist_satellite.sat1_assist_satellite";
    state.voice.satellites.upsert_discovered(sat_id, "Sat1 Voice Assistant", "idle", Some("Wohnzimmer".into()));

    // 1. Default is 0 ms; patching persists, clamps >2000 ms, and resets cleanly to 0 ms.
    assert_eq!(state.voice.satellites.get_config(sat_id).effective_chime_cut_ms(), 0);
    let patch = |ms: u32| {
        Request::builder()
            .method("PATCH")
            .uri(format!("/api/v2/voice/satellites/{sat_id}"))
            .header("content-type", "application/json")
            .extension(peer)
            .body(Body::from(serde_json::to_vec(&json!({ "chime_cut_ms": ms })).unwrap()))
            .unwrap()
    };
    let res = app.clone().oneshot(patch(700)).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(body["chime_cut_ms"], 700);
    assert_eq!(state.voice.satellites.get_config(sat_id).effective_chime_cut_ms(), 700);

    let res = app.clone().oneshot(patch(5000)).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(state.voice.satellites.get_config(sat_id).effective_chime_cut_ms(), 2000);

    // 2. Broadband custom wake sound (low-frequency harmonic like Bob's voice, NOT caught by spectral tone detector)
    // followed by Alice's speech at 0.72 s: chime_cut_ms=700 strips the custom sound and identifies Alice cleanly.
    let dir = tempdir().expect("tempdir");
    let people = Arc::new(PeopleStore::load(dir.path()));
    let vad = EnergyVadModel::new(0.015);
    let emb: Arc<dyn SpeakerEmbedder> = Arc::new(SpectralMockEmbedder);

    let alice = people.add("Alice", None, None).expect("add alice");
    people.add_voice_sample(&alice.id, &harmonic_voice(150.0, 2.5, 0.35), "browser", &vad, emb.as_ref(), false).expect("alice sample");
    let bob = people.add("Bob", None, None).expect("add bob");
    people.add_voice_sample(&bob.id, &harmonic_voice(460.0, 2.5, 0.35), "browser", &vad, emb.as_ref(), false).expect("bob sample");

    let mut turn = harmonic_voice(460.0, 0.65, 0.35); // custom broadband wake sound (0.00..0.65s)
    turn.extend(vec![0.0_f32; (0.07 * SAMPLE_RATE as f32) as usize]); // tiny gap to 0.72s
    turn.extend(harmonic_voice(150.0, 1.0, 0.30)); // Alice speaks (0.72..1.72s)
    turn.extend(vec![0.0_f32; (0.8 * SAMPLE_RATE as f32) as usize]);

    let base_cfg = VoiceMatchConfig {
        policy: AccessPolicy::Enrolled,
        recognition_threshold: 0.70,
        other_voice_threshold: 0.40,
        eos_silence_s: 0.55,
        eos_min_speech_s: 0.55,
        chime_cut_ms: 700,
        ..VoiceMatchConfig::default()
    };
    let mut s1 = VoiceMatchSession::new(base_cfg.clone(), Arc::clone(&emb), &vad, Arc::clone(&people));
    for chunk in turn.chunks(512) {
        let _ = s1.feed(chunk);
        if s1.is_ended() {
            break;
        }
    }
    let (cleaned1, sum1) = s1.finish();
    assert!(!sum1.rejected, "Alice after 700ms chime cut should be accepted: {:?}", sum1.reject_reason);
    assert_eq!(sum1.speaker.as_ref().and_then(|s| s.name.as_deref()), Some("Alice"));
    assert!(!cleaned1.is_empty());
    assert!(sum1.kept_segments[0].0 >= 0.70, "chime window must be excluded from kept_segments: {:?}", sum1.kept_segments);
    assert!(
        sum1.timeline.iter().any(|e| e.kind == "wake_chime" && e.detail.as_deref() == Some("cut 700ms")),
        "expected wake_chime timeline marker: {:?}",
        sum1.timeline
    );
    assert!(s1.chime_floor_sample() >= (0.70 * SAMPLE_RATE as f32) as usize);

    // 3. Follow-up turn (continued conversation) must NOT cut leading speech even when chime_cut_ms=700.
    let mut followup_turn = harmonic_voice(150.0, 0.9, 0.30);
    followup_turn.extend(vec![0.0_f32; (0.8 * SAMPLE_RATE as f32) as usize]);
    let mut s2 =
        VoiceMatchSession::new(VoiceMatchConfig { is_followup: true, ..base_cfg.clone() }, Arc::clone(&emb), &vad, Arc::clone(&people));
    for chunk in followup_turn.chunks(512) {
        let _ = s2.feed(chunk);
        if s2.is_ended() {
            break;
        }
    }
    let (_, sum2) = s2.finish();
    assert!(!sum2.rejected, "follow-up turn must keep leading speech");
    assert_eq!(s2.chime_floor_sample(), 0);
    assert!(sum2.kept_segments[0].0 <= 0.05, "follow-up onset must not be cut: {:?}", sum2.kept_segments);

    // 4. Clip shorter than chime_cut_ms with trimming_enabled=false must yield empty audio (never leak chime to STT).
    let chime_only = harmonic_voice(460.0, 0.45, 0.35);
    let mut s3 =
        VoiceMatchSession::new(VoiceMatchConfig { policy: AccessPolicy::Anyone, trimming_enabled: false, ..base_cfg }, emb, &vad, people);
    for chunk in chime_only.chunks(512) {
        let _ = s3.feed(chunk);
    }
    let (cleaned3, _) = s3.finish();
    assert!(cleaned3.is_empty(), "pure wake chime shorter than chime_cut_ms must produce empty cleaned audio");
}

#[test]
fn streaming_agc_never_clips_speech_onset_or_pumps_silence_gaps() {
    // Reproduces Tater Native Sat1 (20 ms chunks = 320 samples):
    // 0.30s quiet room noise (peak 0.008) -> 0.50s speech (peak 0.25) -> 0.60s pause (peak 0.008) -> 0.50s speech (peak 0.25).
    let quiet1 = sine_wave(180.0, 0.30, 0.008);
    let speech1 = harmonic_voice(150.0, 0.50, 0.25);
    let pause = sine_wave(180.0, 0.60, 0.008);
    let speech2 = harmonic_voice(150.0, 0.50, 0.25);

    let mut input = Vec::new();
    input.extend_from_slice(&quiet1);
    input.extend_from_slice(&speech1);
    input.extend_from_slice(&pause);
    input.extend_from_slice(&speech2);

    let mut agc = StreamingAgc::new();
    let mut out = Vec::with_capacity(input.len());
    for chunk in input.chunks(320) {
        out.extend(agc.process(chunk));
    }

    let clipped = out.iter().filter(|&&s| s.abs() >= 0.99).count();
    assert_eq!(clipped, 0, "StreamingAgc must never hard-clip speech onsets after quiet room noise");
    let peak = out.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
    assert!(peak <= 0.85, "expected output peak <= 0.85, got {peak}");

    // Inter-word pause must NOT be pumped up near speech level (preserve >18 dB SNR).
    let pause_start = (0.80 * SAMPLE_RATE as f32) as usize;
    let pause_end = (1.40 * SAMPLE_RATE as f32) as usize;
    let speech2_start = pause_end;
    let pause_db = rms_dbfs(&out[pause_start..pause_end]);
    let speech_db = rms_dbfs(&out[speech2_start..]);
    assert!(
        speech_db - pause_db > 18.0,
        "StreamingAgc pumped inter-word silence: speech={speech_db:.1}dB pause={pause_db:.1}dB (snr={:.1}dB)",
        speech_db - pause_db
    );
}

#[test]
fn auto_wake_chime_detector_catches_late_preroll_chime_and_strips_raw_timeline() {
    let dir = tempdir().expect("tempdir");
    let people = Arc::new(PeopleStore::load(dir.path()));
    let vad = EnergyVadModel::new(0.015);
    let emb: Arc<dyn SpeakerEmbedder> = Arc::new(SpectralMockEmbedder);

    let alice = people.add("Alice", None, None).expect("add alice");
    people.add_voice_sample(&alice.id, &harmonic_voice(150.0, 2.5, 0.35), "browser", &vad, emb.as_ref(), false).expect("alice sample");

    // Reproduces Tater Sat1 with Wake Boundary pre-roll (e.g. turn 70a3fd97b015 & 9bb86ddcca8d):
    // 0.00..0.77s silence -> 0.77..0.80s quiet chime onset -> 0.80..1.18s 938 Hz chime -> 1.18..1.65s silence -> 1.65..2.55s Alice speech.
    let mut audio = vec![0.0_f32; (0.768 * SAMPLE_RATE as f32) as usize];
    audio.extend(sine_wave(781.0, 0.032, 0.025)); // onset frame before main burst
    audio.extend(sine_wave(938.0, 0.384, 0.35)); // main wake chime burst (0.80..1.184s)
    audio.extend(vec![0.0_f32; (0.48 * SAMPLE_RATE as f32) as usize]); // post-chime pause (1.184..1.664s)
    audio.extend(harmonic_voice(150.0, 0.90, 0.30)); // Alice speaks
    audio.extend(vec![0.0_f32; (0.80 * SAMPLE_RATE as f32) as usize]);

    for is_followup in [false, true] {
        let cfg = VoiceMatchConfig {
            policy: AccessPolicy::Enrolled,
            recognition_threshold: 0.70,
            other_voice_threshold: 0.40,
            eos_silence_s: 0.55,
            eos_min_speech_s: 0.55,
            chime_cut_ms: 0, // pure automatic detection!
            is_followup,
            ..VoiceMatchConfig::default()
        };
        let mut session = VoiceMatchSession::new(cfg, Arc::clone(&emb), &vad, Arc::clone(&people));
        for chunk in audio.chunks(320) {
            let _ = session.feed(chunk);
            if session.is_ended() {
                break;
            }
        }
        let (cleaned, mut summary) = session.finish();
        assert!(!summary.rejected, "Alice should be accepted after auto-stripped late chime (followup={is_followup})");
        assert_eq!(summary.speaker.as_ref().and_then(|s| s.name.as_deref()), Some("Alice"));
        assert!(!cleaned.is_empty());

        let floor = session.chime_floor_sample();
        let floor_s = floor as f32 / SAMPLE_RATE as f32;
        assert!(floor_s >= 1.15, "late chime at 0.80..1.18s must be detected automatically (got floor={floor_s:.3}s)");
        assert!(summary.kept_segments[0].0 >= 1.60, "chime must not enter kept_segments: {:?}", summary.kept_segments);

        let raw = session.raw_audio();
        let remaining = raw.len().saturating_sub(floor);
        summary.strip_leading_chime(floor_s, remaining);
        assert!(
            summary.kept_segments[0].0 <= 0.55,
            "shifted kept_segments must align with stripped raw audio: {:?}",
            summary.kept_segments
        );
        assert!(
            summary.timeline.iter().any(|e| e.kind == "wake_chime" && e.t == 0.0),
            "stripped timeline must preserve wake_chime notice at t=0: {:?}",
            summary.timeline
        );
    }
}

#[test]
fn stationary_whine_suppressor_notches_electrical_comb_and_preserves_speech() {
    use klar_nlu::voice::audio::suppress_stationary_whine;

    // 2.4 s turn: 0.7 s silence -> 1.0 s speech (varying pitch 135..210 Hz + sibilant burst) -> 0.7 s silence,
    // contaminated continuously with a 535.5 Hz switching/PWM harmonic comb (1x..5x) + 150 Hz mains hum.
    let n = (2.4 * SAMPLE_RATE as f32) as usize;
    let sp_lo = (0.7 * SAMPLE_RATE as f32) as usize;
    let sp_hi = (1.7 * SAMPLE_RATE as f32) as usize;
    let mut speech_only = vec![0.0_f32; n];
    let mut whine_only = vec![0.0_f32; n];
    let mut mask = vec![false; n];
    let mut phase = 0.0_f32;
    let mut rng: u64 = 0x9e37_79b9_7f4a_7c15;
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        // Mild broadband room floor (~-45 dBFS) so local spectral median is realistic.
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let white = (((rng >> 33) as f32) / (u32::MAX as f32) - 0.5) * 0.012;
        let whine = 0.025 * (2.0 * PI * 150.0 * t).sin()
            + 0.028 * (2.0 * PI * 535.5 * t).sin()
            + 0.022 * (2.0 * PI * 1071.0 * t).sin()
            + 0.016 * (2.0 * PI * 1606.5 * t).sin()
            + 0.012 * (2.0 * PI * 2142.0 * t).sin();
        whine_only[i] = whine + white;

        if i >= sp_lo && i < sp_hi {
            mask[i] = true;
            let f0 = 135.0 + 75.0 * ((i - sp_lo) as f32 / (sp_hi - sp_lo) as f32);
            phase += 2.0 * PI * f0 / SAMPLE_RATE as f32;
            speech_only[i] = 0.16 * phase.sin() + 0.09 * (2.0 * phase).sin() + 0.05 * (3.0 * phase).sin();
        }
    }
    let mixed: Vec<f32> = speech_only.iter().zip(&whine_only).map(|(s, w)| (s + w).clamp(-1.0, 1.0)).collect();

    let cleaned = suppress_stationary_whine(&mixed, Some(&mask));
    assert_eq!(cleaned.len(), mixed.len());

    // Silence segment RMS must drop significantly (>10 dB) as the 150/535/1071/1606/2142 Hz comb is notched.
    let before_sil_db = rms_dbfs(&mixed[1600..sp_lo - 1600]);
    let after_sil_db = rms_dbfs(&cleaned[1600..sp_lo - 1600]);
    assert!(
        before_sil_db - after_sil_db > 10.0,
        "expected >10 dB whine attenuation in silence: {before_sil_db:.1} dB -> {after_sil_db:.1} dB"
    );

    // Active speech RMS retention must stay >92% (no speech muffling).
    let ret = speech_retention_ratio(&speech_only[sp_lo..sp_hi], &cleaned[sp_lo..sp_hi]);
    assert!(ret > 0.92 && ret < 1.08, "speech retention degraded by whine notch: {ret:.3}");

    // Clean broadband noise + speech without any tonal whine must pass through cleanly.
    let clean_no_whine: Vec<f32> = speech_only
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let r = ((i as u64).wrapping_mul(2862933555777941757).wrapping_add(3037000493) >> 33) as f32 / (u32::MAX as f32) - 0.5;
            (s + r * 0.01).clamp(-1.0, 1.0)
        })
        .collect();
    let passed = suppress_stationary_whine(&clean_no_whine, Some(&mask));
    let ret_clean = speech_retention_ratio(&clean_no_whine[sp_lo..sp_hi], &passed[sp_lo..sp_hi]);
    assert!(ret_clean > 0.98, "clean audio without whine should remain untouched, got {ret_clean:.3}");
}

#[test]
fn speculative_eos_pre_stt_window_triggers_mid_silence_and_invalidates_on_resumed_speech() {
    use klar_nlu::voice::voice_match::LiveEvent;

    let dir = tempdir().expect("tempdir");
    let people = Arc::new(PeopleStore::load(dir.path()));
    let vad = EnergyVadModel::new(0.015);
    let emb: Arc<dyn SpeakerEmbedder> = Arc::new(SpectralMockEmbedder);

    // Scenario 1 (Turbo 140 ms EOS): 0.2s pre-silence + 0.6s speech + 0.3s trailing silence.
    let cfg = VoiceMatchConfig {
        policy: AccessPolicy::Anyone,
        eos_silence_s: 0.14,
        eos_min_speech_s: 0.25,
        trimming_enabled: true,
        ..VoiceMatchConfig::default()
    };
    let mut session = VoiceMatchSession::new(cfg, Arc::clone(&emb), &vad, Arc::clone(&people));

    // Pre-speech silence must never trigger speculative STT.
    for chunk in vec![0.0_f32; 3_200].chunks(512) {
        let _ = session.feed(chunk);
        assert!(!session.ready_for_speculative_stt());
    }
    // Active speech must never trigger speculative STT.
    for chunk in harmonic_voice(180.0, 0.60, 0.35).chunks(512) {
        let _ = session.feed(chunk);
        assert!(!session.ready_for_speculative_stt());
    }

    // Trailing silence: speculative window MUST open BEFORE EOS fires, and speech_end_sample stays stable until EOS.
    let mut spec_speech_end: Option<usize> = None;
    let mut eos_fired = false;
    for chunk in vec![0.0_f32; 8_000].chunks(512) {
        let evs = session.feed(chunk);
        if evs.iter().any(|e| matches!(e, LiveEvent::EndOfSpeech { .. })) {
            eos_fired = true;
            break;
        }
        if spec_speech_end.is_none() && session.ready_for_speculative_stt() {
            spec_speech_end = Some(session.last_speech_end_sample());
        }
    }
    let captured_end = spec_speech_end.expect("speculative STT window must open before Turbo EOS fires");
    assert!(eos_fired, "EOS must fire after trailing silence");
    assert_eq!(captured_end, session.last_speech_end_sample(), "speech_end_sample must stay identical from pre-decode to EOS");

    // Scenario 2 (Pause & resume mid-sentence on 350 ms EOS): resumed speech advances speech_end_sample and clears ready flag.
    let cfg2 = VoiceMatchConfig {
        policy: AccessPolicy::Anyone,
        eos_silence_s: 0.35,
        eos_min_speech_s: 0.25,
        trimming_enabled: true,
        ..VoiceMatchConfig::default()
    };
    let mut s2 = VoiceMatchSession::new(cfg2, emb, &vad, people);
    for chunk in harmonic_voice(180.0, 0.45, 0.35).chunks(512) {
        let _ = s2.feed(chunk);
    }
    let mut pause_spec_end: Option<usize> = None;
    // 224 ms mid-sentence pause (< 350 ms EOS, >= 160 ms trigger) -> speculative window opens.
    for chunk in vec![0.0_f32; 7 * 512].chunks(512) {
        let _ = s2.feed(chunk);
        if pause_spec_end.is_none() && s2.ready_for_speculative_stt() {
            pause_spec_end = Some(s2.last_speech_end_sample());
        }
    }
    let first_end = pause_spec_end.expect("mid-sentence pause >=160ms should open speculative window");
    assert!(!s2.is_ended());

    // User resumes speaking -> speech_end_sample advances (invalidating stale speculative job) and ready flag drops.
    for chunk in harmonic_voice(180.0, 0.40, 0.35).chunks(512) {
        let _ = s2.feed(chunk);
    }
    assert!(s2.last_speech_end_sample() > first_end, "resumed speech must advance speech_end_sample");
    assert!(!s2.ready_for_speculative_stt(), "active resumed speech must clear speculative ready flag");
}

#[tokio::test]
async fn speculative_eos_upstream_never_double_fires_cloud_or_live_backends() {
    use klar_nlu::voice::config::{UpstreamMode, VoiceSettings};
    use klar_nlu::voice::stt_upstream::SttUpstream;

    let upstream = Arc::new(SttUpstream::new());
    let samples = vec![0.1_f32; 3200];

    for mode in [UpstreamMode::OpenaiHttp, UpstreamMode::AudiocppLive, UpstreamMode::Wyoming, UpstreamMode::HaStt] {
        let settings = VoiceSettings { stt_upstream_mode: mode, ..VoiceSettings::default() };
        assert!(
            upstream.start_speculative_eos(settings, samples.clone(), "de".into(), None, 3200).is_none(),
            "non-LocalOnnx mode {mode:?} must not spawn speculative LocalOnnx EOS pre-decode"
        );
    }
    // Empty audio or missing LocalSttEngine must also cleanly return None.
    let local_settings = VoiceSettings { stt_upstream_mode: UpstreamMode::LocalOnnx, ..VoiceSettings::default() };
    assert!(upstream.start_speculative_eos(local_settings, Vec::new(), "de".into(), None, 0).is_none());
}
