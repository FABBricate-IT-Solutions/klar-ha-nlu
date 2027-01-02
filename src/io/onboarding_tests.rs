use super::*;
use crate::home::test_dir::TestDir;
use crate::home::LoadedHome;
use crate::types::{HomeGraph, Settings};
use axum::body::to_bytes;
use axum::extract::ConnectInfo;
use axum::http::Request;
use tower::ServiceExt;

fn sample_home() -> HomeSummary {
    HomeSummary { areas: 5, entities: 18, leftover: 3 }
}

#[test]
fn greeting_works_offline_without_llm_and_mentions_home_counts() {
    let out = evaluate_interview(&InterviewIn { step: 0, locale: "de".into(), message: String::new() }, sample_home(), false);
    assert_eq!(out.engine, "rust_deterministic");
    assert!(!out.llm_configured);
    assert!(out.reply.contains("18 Geräte"));
    assert!(out.reply.contains("5 Räumen"));
    assert_eq!(out.next_step, 0);
    assert!(!out.choices.is_empty());
}

#[test]
fn extracts_multi_preference_german_reply_in_one_turn() {
    let out = evaluate_interview(
        &InterviewIn { step: 0, locale: "en".into(), message: "Bitte auf Deutsch, hell und Jarvis".into() },
        sample_home(),
        false,
    );
    assert_eq!(out.patch.locale.as_deref(), Some("de"));
    assert_eq!(out.patch.theme.as_deref(), Some("light"));
    assert_eq!(out.patch.personality.as_deref(), Some("jarvis"));
    assert_eq!(out.next_step, 1);
    assert!(out.reply.contains("Übernommen:"));
}

#[test]
fn nlu_only_choice_advances_past_llm_step() {
    let out = evaluate_interview(&InterviewIn { step: 2, locale: "en".into(), message: "NLU only, no LLM".into() }, sample_home(), false);
    assert_eq!(out.patch.llm_preset.as_deref(), Some("nlu_only"));
    assert_eq!(out.next_step, 3);
    assert!(!out.complete);
}

#[test]
fn reports_dual_ready_when_llm_is_configured() {
    let out = evaluate_interview(&InterviewIn { step: 2, locale: "en".into(), message: String::new() }, sample_home(), true);
    assert_eq!(out.engine, "dual_ready");
    assert!(out.llm_configured);
    assert!(out.reply.contains("Dual-Engine"));
}

#[test]
fn finish_reply_marks_onboarding_complete() {
    let out = evaluate_interview(&InterviewIn { step: 6, locale: "de".into(), message: "Fertig".into() }, sample_home(), false);
    assert!(out.complete);
    assert_eq!(out.next_step, 6);
}

#[test]
fn klar_voice_step_extracts_local_stt_model_and_hardware_accelerator() {
    let prompt = evaluate_interview(&InterviewIn { step: 3, locale: "de".into(), message: String::new() }, sample_home(), false);
    assert!(prompt.reply.contains("Klar Voice"));
    assert!(prompt.choices.iter().any(|c| c.label.contains("Parakeet")));

    let out = evaluate_interview(&InterviewIn { step: 3, locale: "de".into(), message: "Parakeet auf GPU".into() }, sample_home(), false);
    assert_eq!(out.patch.stt_mode.as_deref(), Some("local_onnx"));
    assert_eq!(out.patch.local_stt_model.as_deref(), Some("parakeet-tdt-0.6b-v3"));
    assert_eq!(out.patch.stt_accelerator.as_deref(), Some("gpu"));
    assert_eq!(out.next_step, 4);
}

#[test]
fn onboarding_extracts_local_rust_llm_and_lotse_auto_setup() {
    let local = evaluate_interview(
        &InterviewIn { step: 2, locale: "de".into(), message: "Klar Rust LLM mit Qwen3 0.6B".into() },
        sample_home(),
        false,
    );
    assert_eq!(local.patch.llm_preset.as_deref(), Some("local"));
    assert_eq!(local.patch.local_llm_model.as_deref(), Some("qwen3-0.6b-q4"));

    let auto = evaluate_interview(
        &InterviewIn { step: 0, locale: "de".into(), message: "Lotse Auto-Setup Turbo starten".into() },
        sample_home(),
        false,
    );
    assert_eq!(auto.patch.auto_profile.as_deref(), Some("turbo"));
}

#[tokio::test]
async fn http_route_serves_deterministic_interview_on_loopback() {
    let scratch = TestDir::new("onboarding-http");
    let state = AppState::new(
        LoadedHome {
            graph: HomeGraph::default(),
            settings: Settings::default(),
            custom: Vec::new(),
            language: Default::default(),
            policies: Vec::new(),
            speech_bank: Default::default(),
            match_controls: Vec::new(),
        },
        scratch.path().to_path_buf(),
        None,
    );
    let mut request = Request::builder()
        .method("POST")
        .uri("/api/v2/onboarding/interview")
        .header("content-type", "application/json")
        .body(axum::body::Body::from(r#"{"step":1,"locale":"en","message":"imperial and butler"}"#))
        .unwrap();
    request.extensions_mut().insert(ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap()));
    let response = crate::io::web::router(state).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: serde_json::Value = serde_json::from_slice(&to_bytes(response.into_body(), 64 * 1024).await.unwrap()).unwrap();
    assert_eq!(body["engine"], "rust_deterministic");
    assert_eq!(body["patch"]["unit_system"], "imperial");
    assert_eq!(body["patch"]["personality"], "butler");
    assert_eq!(body["next_step"], 2);
}
