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
use klar_nlu::voice::scoring::{dot, l2_normalize, score_voiceprints};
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

    // 2. Voice status & models (5 core voice + 5 local ONNX STT models)
    let req = Request::builder().uri("/api/v2/voice/status").extension(peer).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let st: Value = serde_json::from_slice(&to_bytes(res.into_body(), 128 * 1024).await.unwrap()).unwrap();
    assert!(st["models"].as_array().is_some_and(|a| a.len() == 10));
    assert!(st["hardware"]["supported_modes"].as_array().is_some_and(|a| a.len() == 5));

    // 3. Patch voice settings (including local ONNX STT model + accelerator)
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
                "stt_accelerator": "hybrid"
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
