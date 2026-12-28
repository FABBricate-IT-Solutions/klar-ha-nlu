//! HTTP routes for opt-in Wikipedia/Wikidata factual lookup (`web_lookup`).

use crate::io::auth::reads_allowed;
use crate::io::state::AppState;
use crate::lookup::{ground_reply, run_lookup, GroundOut, LookupOut};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use std::net::SocketAddr;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/v2/lookup", post(api_lookup)).route("/api/v2/lookup/ground", post(api_lookup_ground))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LookupIn {
    text: String,
    language: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GroundIn {
    asked: String,
    reply: String,
    facts: Vec<String>,
}

async fn api_lookup(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<LookupIn>,
) -> Result<Json<LookupOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if !state.settings.lock().await.web_lookup {
        return Err(StatusCode::FORBIDDEN);
    }
    if body.language.len() > 35 || body.text.chars().count() > 512 {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(Json(run_lookup(&body.language, &body.text).await))
}

async fn api_lookup_ground(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<GroundIn>,
) -> Result<Json<GroundOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.asked.chars().count() > 512 || body.reply.chars().count() > 4096 || body.facts.len() > 8 {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(Json(ground_reply(&body.asked, &body.reply, &body.facts)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;
    use crate::home::{default_home, LoadedHome};
    use crate::types::Settings;

    fn state(web_lookup: bool) -> (TestDir, AppState) {
        let scratch = TestDir::new("lookup-http");
        let settings = Settings { web_lookup, ..Settings::default() };
        let state = AppState::new(
            LoadedHome {
                graph: default_home(),
                settings,
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            scratch.path().to_path_buf(),
            None,
        );
        (scratch, state)
    }

    #[tokio::test]
    async fn lookup_is_forbidden_when_web_lookup_is_off() {
        let (_scratch, state) = state(false);
        let peer = ConnectInfo("127.0.0.1:9".parse().unwrap());
        let err = api_lookup(State(state), peer, HeaderMap::new(), Json(LookupIn { text: "test".into(), language: "de".into() }))
            .await
            .unwrap_err();
        assert_eq!(err, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn lan_without_token_is_unauthorized() {
        let (_scratch, state) = state(true);
        let peer = ConnectInfo("10.0.0.8:9".parse().unwrap());
        let err = api_lookup_ground(
            State(state),
            peer,
            HeaderMap::new(),
            Json(GroundIn { asked: "Wer?".into(), reply: "Berlin".into(), facts: vec!["Berlin".into()] }),
        )
        .await
        .unwrap_err();
        assert_eq!(err, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn ground_route_accepts_grounded_and_falls_back_on_invention() {
        let (_scratch, state) = state(false);
        let peer = ConnectInfo("172.30.32.1:9".parse().unwrap());
        let fact = "Präsident der Vereinigten Staaten. Der Amtsinhaber ist Donald Trump.".to_string();
        let ok = api_lookup_ground(
            State(state.clone()),
            peer,
            HeaderMap::new(),
            Json(GroundIn {
                asked: "Wer ist der Präsident der USA".into(),
                reply: "Der Amtsinhaber ist Donald Trump.".into(),
                facts: vec![fact.clone()],
            }),
        )
        .await
        .unwrap()
        .0;
        assert!(ok.grounded);
        assert_eq!(ok.speech, "Der Amtsinhaber ist Donald Trump.");

        let fallback = api_lookup_ground(
            State(state),
            peer,
            HeaderMap::new(),
            Json(GroundIn {
                asked: "Wer ist der Präsident der USA".into(),
                reply: "Der Präsident ist Joe Biden.".into(),
                facts: vec![fact.clone()],
            }),
        )
        .await
        .unwrap()
        .0;
        assert!(!fallback.grounded);
        assert_eq!(fallback.speech, fact);
    }
}
