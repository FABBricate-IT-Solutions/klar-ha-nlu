//! Integration tests for embedded Klar Voice engine (DSP, Voice Match, People, Wyoming STT & HTTP API).

use axum::body::{to_bytes, Body};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use klar_nlu::home::{default_home, LoadedHome};
use klar_nlu::io::{web, AppState};
use klar_nlu::types::Settings;
use klar_nlu::voice::audio::{
    decode_wav_bytes, encode_wav_bytes, f32_to_pcm16, highpass_filter, normalize_speech, pcm16_to_f32, resample_linear, rms_dbfs,
    spectral_denoise, waveform_peaks, StreamingAgc,
};
use klar_nlu::voice::config::{SpeakerModelKey, SpeakerModelSpec, SAMPLE_RATE};
use klar_nlu::voice::embedder::SpeakerEmbedder;
use klar_nlu::voice::isolator::{fit_sample, loud_sample, VOXLOCK_SAMPLE_SAMPLES};
use klar_nlu::voice::people::PeopleStore;
use klar_nlu::voice::scoring::{dot, l2_normalize, score_voiceprints};
use klar_nlu::voice::stt_upstream::{read_wyoming_event, write_wyoming_event};
use klar_nlu::voice::vad::EnergyVadModel;
use klar_nlu::voice::voice_match::{AccessPolicy, VoiceMatchConfig, VoiceMatchSession};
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

    // 2. Voice status & models
    let req = Request::builder().uri("/api/v2/voice/status").extension(peer).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let st: Value = serde_json::from_slice(&to_bytes(res.into_body(), 128 * 1024).await.unwrap()).unwrap();
    assert!(st["models"].as_array().is_some_and(|a| a.len() == 5));

    // 3. Patch voice settings
    let req = Request::builder()
        .method("PATCH")
        .uri("/api/v2/voice/settings")
        .header("content-type", "application/json")
        .extension(peer)
        .body(Body::from(serde_json::to_vec(&json!({ "default_language": "en", "auto_asr_boost": true })).unwrap()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let patched: Value = serde_json::from_slice(&to_bytes(res.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(patched["default_language"], "en");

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
