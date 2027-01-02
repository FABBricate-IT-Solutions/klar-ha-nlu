use crate::io::auth::reads_allowed;
use crate::io::state::AppState;
use crate::speech::{
    build_asr_boost_with_options, render_snapshot_with_policies, render_snapshot_with_template, AsrBoostOptions, AsrBoostOut,
    DEFAULT_MAX_TOKENS, MAX_MAX_TOKENS,
};
use crate::types::{
    HomeGraph, SnapshotError, SpeechEntity, SpeechIntent, SpeechRenderOut, SpeechSlot, SpeechSnapshot, UnitSystem, SNAPSHOT_SCHEMA,
};
use axum::extract::{ConnectInfo, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::SocketAddr;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v2/speech/render", post(speech_render))
        .route("/api/v2/speech/preview", post(speech_preview))
        .route("/api/v2/speech/asr_boost", get(asr_boost))
}

#[derive(Debug, Deserialize)]
pub struct AsrBoostQuery {
    pub language: Option<String>,
    pub max_tokens: Option<usize>,
    /// `"full"` includes household places, people & all Klar command vocabulary; default omits generic places/commands.
    pub mode: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SpeechPreviewIn {
    #[serde(default)]
    pub template: String,
    #[serde(default)]
    pub intent: String,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub entity_id: Option<String>,
    #[serde(default)]
    pub area: Option<String>,
    #[serde(default)]
    pub floor: Option<String>,
    #[serde(default)]
    pub slots: Vec<SpeechSlot>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub speaker: Option<String>,
    #[serde(default)]
    pub utterance: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SpeechPreviewOut {
    pub speech: String,
    pub default_speech: String,
    pub placeholders: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_entity_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_entity_name: Option<String>,
}

async fn asr_boost(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<AsrBoostQuery>,
) -> Result<Json<AsrBoostOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let settings = state.settings.lock().await;
    let language = query
        .language
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(str::to_string)
        .or_else(|| settings.languages.first().cloned())
        .unwrap_or_else(|| settings.default_pack().to_string());
    let max_tokens = query.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS).clamp(1, MAX_MAX_TOKENS);
    let full_mode = query.mode.as_deref().is_some_and(|m| m.eq_ignore_ascii_case("full"));
    let catalog = crate::lang::catalog_for(std::slice::from_ref(&language));
    let home = state.home.snapshot().await;
    let custom = state.custom.lock().await.clone();
    drop(settings);
    let learned_terms = state.voice.stt_trainer.boost_terms(&language, 32);
    let people_names: Vec<String> = state.voice.people.list().into_iter().map(|p| p.name).collect();
    let opts = AsrBoostOptions {
        learned_terms: &learned_terms,
        people_names: &people_names,
        include_places: full_mode,
        include_commands: full_mode,
    };
    Ok(Json(build_asr_boost_with_options(&home, &catalog, &custom, &language, max_tokens, &opts)))
}

async fn speech_render(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<SpeechSnapshot>,
) -> Result<Json<SpeechRenderOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let mut snap = body.sanitize().map_err(status_for)?;
    snap.unit_system = state.settings.lock().await.unit_system;
    if snap.personality.trim().is_empty() || snap.personality.eq_ignore_ascii_case("default") {
        if let Some(pers) = state.voice.active_speaker_prefs(30.0).and_then(|p| p.personality).filter(|p| !p.trim().is_empty()) {
            snap.personality = pers;
        }
    }
    let policies = state.policies.lock().await.clone();
    Ok(Json(render_snapshot_with_policies(&snap, &policies)))
}

async fn speech_preview(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<SpeechPreviewIn>,
) -> Result<Json<SpeechPreviewOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.template.chars().count() > 500 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let settings = state.settings.lock().await;
    let language = body
        .language
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(str::to_string)
        .or_else(|| settings.languages.first().cloned())
        .unwrap_or_else(|| settings.default_pack().to_string());
    let unit_system = settings.unit_system;
    let personality =
        serde_json::to_value(settings.personality).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "default".into());
    drop(settings);

    let home = state.home.snapshot().await;
    let (snap, sample_entity_id, sample_entity_name) = build_preview_snapshot(&home, &body, language, personality, unit_system);
    let snap = snap.sanitize().map_err(status_for)?;
    let (speech, default_speech, placeholders) = render_snapshot_with_template(&snap, &body.template);
    Ok(Json(SpeechPreviewOut { speech, default_speech, placeholders, sample_entity_id, sample_entity_name }))
}

fn build_preview_snapshot(
    home: &HomeGraph,
    body: &SpeechPreviewIn,
    language: String,
    personality: String,
    unit_system: UnitSystem,
) -> (SpeechSnapshot, Option<String>, Option<String>) {
    let intent_name = if body.intent.trim().is_empty() { "HassGetState".to_string() } else { body.intent.trim().to_string() };
    let mut slots = body.slots.clone();
    let entity_rec = pick_preview_entity(home, body);

    let area_rec = body
        .area
        .as_deref()
        .and_then(|wanted| home.areas.iter().find(|a| a.area_id.eq_ignore_ascii_case(wanted) || a.name.eq_ignore_ascii_case(wanted)))
        .or_else(|| {
            entity_rec.and_then(|e| e.area.as_deref()).and_then(|aid| home.areas.iter().find(|a| a.area_id.eq_ignore_ascii_case(aid)))
        });

    let mut add_slot = |key: &str, value: Option<String>| {
        if let Some(val) = value.filter(|v| !v.trim().is_empty()) {
            if !slots.iter().any(|s| s.name == key) {
                slots.push(SpeechSlot { name: key.into(), value: val });
            }
        }
    };

    if let Some(rec) = entity_rec {
        add_slot("entity_id", Some(rec.entity_id.clone()));
        add_slot("name", Some(rec.name.clone()));
        add_slot("domain", Some(rec.domain.clone()));
    } else {
        add_slot("entity_id", body.entity_id.clone());
        add_slot("domain", body.domain.clone());
    }
    if let Some(area) = area_rec {
        add_slot("area", Some(area.area_id.clone()));
        add_slot("area_name", Some(area.name.clone()));
    } else {
        add_slot("area", body.area.clone());
    }
    add_slot("floor", body.floor.clone());

    let mut entities = Vec::new();
    let (sample_id, sample_name) = if let Some(rec) = entity_rec {
        let live = home.entity_state(&rec.entity_id);
        let state = live.as_ref().map(|s| s.state.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| default_state(&rec.domain));
        let mut attributes: BTreeMap<String, serde_json::Value> = live.map(|s| s.attributes.into_iter().collect()).unwrap_or_default();
        if rec.domain == "climate" {
            attributes.entry("current_temperature".into()).or_insert_with(|| serde_json::json!(21.5));
            attributes.entry("temperature".into()).or_insert_with(|| serde_json::json!(22));
            attributes
                .entry("temperature_unit".into())
                .or_insert_with(|| serde_json::json!(if unit_system == UnitSystem::Imperial { "°F" } else { "°C" }));
        }
        entities.push(SpeechEntity {
            entity_id: rec.entity_id.clone(),
            name: rec.name.clone(),
            domain: rec.domain.clone(),
            state,
            area: rec.area.clone(),
            area_name: area_rec.map(|a| a.name.clone()),
            device_class: home.device_class(&rec.entity_id).map(str::to_string),
            attributes,
        });
        (Some(rec.entity_id.clone()), Some(rec.name.clone()))
    } else {
        (None, None)
    };

    let snap = SpeechSnapshot {
        schema_version: SNAPSHOT_SCHEMA.into(),
        language,
        personality,
        unit_system,
        now: "2026-12-31T12:00:00+00:00".into(),
        intent: SpeechIntent { name: intent_name, slots },
        outcome: "success".into(),
        entities,
        calendar_events: Vec::new(),
        media_queue: Vec::new(),
        forecast: Vec::new(),
        hourly: Vec::new(),
        speaker: body.speaker.clone(),
        utterance: body.utterance.clone(),
    };
    (snap, sample_id, sample_name)
}

fn pick_preview_entity<'a>(home: &'a HomeGraph, body: &SpeechPreviewIn) -> Option<&'a crate::types::EntityRec> {
    if let Some(eid) = body.entity_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(found) = home.entities.iter().find(|e| e.entity_id.eq_ignore_ascii_case(eid)) {
            return Some(found);
        }
    }
    let want_domain = body.domain.as_deref().map(str::trim).filter(|s| !s.is_empty()).or_else(|| {
        if matches!(body.intent.as_str(), "HassClimateGetTemperature" | "HassClimateSetTemperature") {
            Some("climate")
        } else if body.intent == "HassLightSet" {
            Some("light")
        } else {
            None
        }
    });
    let want_area = body.area.as_deref().map(str::trim).filter(|s| !s.is_empty()).and_then(|raw| {
        home.areas
            .iter()
            .find(|a| a.area_id.eq_ignore_ascii_case(raw) || a.name.eq_ignore_ascii_case(raw))
            .map(|a| a.area_id.as_str())
            .or(Some(raw))
    });
    if let (Some(domain), Some(area)) = (want_domain, want_area) {
        if let Some(found) = home
            .entities
            .iter()
            .find(|e| e.domain.eq_ignore_ascii_case(domain) && e.area.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(area)))
        {
            return Some(found);
        }
    }
    if let Some(domain) = want_domain {
        if let Some(found) = home.entities.iter().find(|e| e.domain.eq_ignore_ascii_case(domain)) {
            return Some(found);
        }
    }
    if let Some(area) = want_area {
        if let Some(found) = home.entities.iter().find(|e| e.area.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(area))) {
            return Some(found);
        }
    }
    home.entities.first()
}

fn default_state(domain: &str) -> String {
    match domain {
        "climate" => "heat".into(),
        "cover" => "open".into(),
        "lock" => "locked".into(),
        _ => "on".into(),
    }
}

fn status_for(err: SnapshotError) -> StatusCode {
    match err {
        SnapshotError::Schema | SnapshotError::Outcome | SnapshotError::Language | SnapshotError::Now => StatusCode::BAD_REQUEST,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;
    use crate::home::{default_home, LoadedHome};
    use crate::types::{PolicyEffect, PolicyMatch, PolicyRule, Settings};

    fn snap() -> SpeechSnapshot {
        SpeechSnapshot {
            schema_version: "1".into(),
            language: "de".into(),
            personality: "default".into(),
            unit_system: UnitSystem::Metric,
            now: "2026-09-06T22:26:00+02:00".into(),
            intent: SpeechIntent {
                name: "HassTurnOn".into(),
                slots: vec![
                    SpeechSlot { name: "entity_id".into(), value: "light.kuche_kuche".into() },
                    SpeechSlot { name: "name".into(), value: "Küche Licht".into() },
                ],
            },
            outcome: "success".into(),
            entities: vec![],
            calendar_events: vec![],
            media_queue: vec![],
            forecast: vec![],
            hourly: vec![],
            speaker: None,
            utterance: None,
        }
    }

    fn state_with_policies(policies: Vec<PolicyRule>) -> (TestDir, AppState) {
        let scratch = TestDir::new("speech");
        let state = AppState::new(
            LoadedHome {
                graph: default_home(),
                settings: Settings::default(),
                custom: Vec::new(),
                language: Default::default(),
                policies,
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            scratch.path().to_path_buf(),
            None,
        );
        (scratch, state)
    }

    fn state() -> (TestDir, AppState) {
        state_with_policies(Vec::new())
    }

    #[tokio::test]
    async fn supervisor_core_renders_without_token() {
        let peer = ConnectInfo("172.30.32.1:9".parse().unwrap());
        let (_scratch, state) = state();
        let out = speech_render(State(state), peer, HeaderMap::new(), Json(snap())).await.expect("supervisor render").0;
        assert_eq!(out.source, "post_execute");
        assert!(out.speech.contains("Küche Licht"), "{:?}", out.speech);
    }

    #[tokio::test]
    async fn speech_render_applies_matching_format_reply_policy() {
        let peer = ConnectInfo("172.30.32.1:9".parse().unwrap());
        let rules = vec![PolicyRule {
            id: "fmt-light-on".into(),
            enabled: true,
            label: "Kurzes Licht".into(),
            when: PolicyMatch { intent: Some("HassTurnOn".into()), domain: Some("light".into()), ..PolicyMatch::default() },
            effect: PolicyEffect::FormatReply,
            prefer: None,
            payload: Some("Erledigt: {name} leuchtet.".into()),
        }];
        let (_scratch, state) = state_with_policies(rules);
        let out = speech_render(State(state), peer, HeaderMap::new(), Json(snap())).await.expect("render with policy").0;
        assert_eq!(out.matched_rule.as_deref(), Some("fmt-light-on"));
        assert_eq!(out.speech, "Erledigt: Küche Licht leuchtet.");
    }

    #[tokio::test]
    async fn speech_preview_hydrates_home_entity_and_returns_placeholders() {
        let peer = ConnectInfo("172.30.32.1:9".parse().unwrap());
        let (_scratch, state) = state();
        let body = SpeechPreviewIn {
            template: "Im {area} steht {name} auf {setpoint} {unit}.".into(),
            intent: "HassGetState".into(),
            domain: Some("climate".into()),
            entity_id: None,
            area: None,
            floor: None,
            slots: vec![],
            language: Some("de".into()),
            speaker: Some("Lars".into()),
            utterance: None,
        };
        let out = speech_preview(State(state), peer, HeaderMap::new(), Json(body)).await.expect("preview").0;
        assert!(out.speech.contains("Grad Celsius"), "{:?}", out.speech);
        assert_eq!(out.placeholders.get("speaker").map(String::as_str), Some("Lars"));
        assert!(out.placeholders.contains_key("setpoint"));
    }

    #[tokio::test]
    async fn lan_render_without_token_is_unauthorized() {
        let peer = ConnectInfo("10.0.0.8:9".parse().unwrap());
        let (_scratch, state) = state();
        let err = speech_render(State(state), peer, HeaderMap::new(), Json(snap())).await.unwrap_err();
        assert_eq!(err, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn supervisor_reads_asr_boost() {
        let peer = ConnectInfo("172.30.32.1:9".parse().unwrap());
        let (_scratch, state) = state();
        let out = asr_boost(
            State(state),
            peer,
            HeaderMap::new(),
            Query(AsrBoostQuery { language: Some("de".into()), max_tokens: Some(80), mode: None }),
        )
        .await
        .expect("asr boost")
        .0;
        assert_eq!(out.schema_version, "1");
        assert_eq!(out.language, "de");
        assert_eq!(out.max_tokens, 80);
        assert!(!out.prompt.is_empty());
        assert!(
            out.terms.iter().any(|t| {
                let t = t.text.as_str();
                t.eq_ignore_ascii_case("kugel") || t.eq_ignore_ascii_case("rollo") || t.contains("Vorhang")
            }),
            "expected hard name in {:?}",
            out.prompt
        );
        assert!(!out.prompt.split_whitespace().any(|w| w.eq_ignore_ascii_case("licht")), "generic Licht leaked: {}", out.prompt);
    }

    #[tokio::test]
    async fn lan_asr_boost_without_token_is_unauthorized() {
        let peer = ConnectInfo("10.0.0.8:9".parse().unwrap());
        let (_scratch, state) = state();
        let err = asr_boost(State(state), peer, HeaderMap::new(), Query(AsrBoostQuery { language: None, max_tokens: None, mode: None }))
            .await
            .unwrap_err();
        assert_eq!(err, StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn route_uses_read_gate() {
        let src = include_str!("speech.rs");
        let body = src.split("#[cfg(test)]").next().expect("prod");
        assert!(body.contains("reads_allowed"));
        assert!(!body.contains("writes_allowed"));
        assert!(body.contains("/api/v2/speech/asr_boost"));
        assert!(body.contains("/api/v2/speech/preview"));
    }
}
