//! HTTP routes for the news briefing (`POST /api/v2/news/prepare`, `POST /api/v2/news/compose`).

use crate::io::auth::reads_allowed;
use crate::io::state::AppState;
use crate::news::{compose_briefing, prepare_briefing, NewsComposeOut, NewsPrepareOut, PrepareInput};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use std::net::SocketAddr;

const MAX_TEXT: usize = 2048;
const MAX_ITEMS: usize = 20;

#[derive(Debug, Deserialize)]
struct PrepareIn {
    #[serde(default)]
    language: String,
    #[serde(default)]
    utterance: String,
    #[serde(default)]
    earlier: String,
    #[serde(default)]
    intro: String,
    #[serde(default)]
    topic: String,
    #[serde(default)]
    reader_titles: Vec<String>,
    #[serde(default)]
    reader_urls: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ComposeIn {
    #[serde(default)]
    language: String,
    #[serde(default)]
    intro: String,
    #[serde(default)]
    llm: String,
    #[serde(default)]
    headlines: Vec<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/v2/news/prepare", post(handle_prepare)).route("/api/v2/news/compose", post(handle_compose))
}

async fn handle_prepare(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    State(state): State<AppState>,
    Json(body): Json<PrepareIn>,
) -> Result<Json<NewsPrepareOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.utterance.len() > MAX_TEXT
        || body.earlier.len() > MAX_TEXT * 2
        || body.intro.len() > MAX_TEXT
        || body.topic.len() > 256
        || body.language.len() > 32
        || body.reader_titles.len() > MAX_ITEMS
        || body.reader_urls.len() > MAX_ITEMS
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let (enabled, feeds) = {
        let settings = state.settings.lock().await;
        (settings.news_briefing, settings.news_feeds.clone())
    };
    if !enabled {
        return Err(StatusCode::FORBIDDEN);
    }
    let pack = if body.language.trim().is_empty() { "en" } else { body.language.trim() };
    let out = prepare_briefing(PrepareInput {
        pack,
        utterance: &body.utterance,
        earlier: &body.earlier,
        intro: &body.intro,
        topic: &body.topic,
        feeds: &feeds,
        reader_titles: &body.reader_titles,
        reader_urls: &body.reader_urls,
    })
    .await;
    Ok(Json(out))
}

async fn handle_compose(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    State(state): State<AppState>,
    Json(body): Json<ComposeIn>,
) -> Result<Json<NewsComposeOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.intro.len() > MAX_TEXT || body.llm.len() > MAX_TEXT * 4 || body.language.len() > 32 || body.headlines.len() > MAX_ITEMS {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !state.settings.lock().await.news_briefing {
        return Err(StatusCode::FORBIDDEN);
    }
    let pack = if body.language.trim().is_empty() { "en" } else { body.language.trim() };
    Ok(Json(compose_briefing(pack, &body.intro, &body.llm, &body.headlines)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;
    use crate::home::{default_home, LoadedHome};
    use crate::types::Settings;

    fn state(news_briefing: bool) -> (TestDir, AppState) {
        let scratch = TestDir::new("news-http");
        let settings = Settings { news_briefing, ..Settings::default() };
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
    async fn news_routes_are_forbidden_when_news_briefing_is_off() {
        let (_scratch, state) = state(false);
        let peer = ConnectInfo("127.0.0.1:9".parse().unwrap());
        let prep = handle_prepare(
            peer,
            HeaderMap::new(),
            State(state.clone()),
            Json(PrepareIn {
                language: "de".into(),
                utterance: "was gibt es neues".into(),
                earlier: String::new(),
                intro: "Nachrichten.".into(),
                topic: String::new(),
                reader_titles: Vec::new(),
                reader_urls: Vec::new(),
            }),
        )
        .await;
        assert_eq!(prep.unwrap_err(), StatusCode::FORBIDDEN);

        let comp = handle_compose(
            peer,
            HeaderMap::new(),
            State(state),
            Json(ComposeIn { language: "de".into(), intro: "Intro.".into(), llm: "Text.".into(), headlines: Vec::new() }),
        )
        .await;
        assert_eq!(comp.unwrap_err(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn compose_adds_nudge_and_falls_back_to_headlines() {
        let (_scratch, state) = state(true);
        let peer = ConnectInfo("127.0.0.1:9".parse().unwrap());
        let out = handle_compose(
            peer,
            HeaderMap::new(),
            State(state),
            Json(ComposeIn {
                language: "de".into(),
                intro: "Nachrichten.".into(),
                llm: String::new(),
                headlines: vec!["Erste Meldung".into(), "Zweite.".into()],
            }),
        )
        .await
        .unwrap()
        .0;
        assert!(out.speech.starts_with("Nachrichten. Erste Meldung. Zweite"));
        assert!(out.speech.contains(crate::news::nudge("de")));
    }

    #[tokio::test]
    async fn lan_without_token_is_unauthorized() {
        let (_scratch, state) = state(true);
        let peer = ConnectInfo("192.168.1.50:9".parse().unwrap());
        let err = handle_compose(
            peer,
            HeaderMap::new(),
            State(state),
            Json(ComposeIn { language: "de".into(), intro: "Intro.".into(), llm: "Text.".into(), headlines: Vec::new() }),
        )
        .await
        .unwrap_err();
        assert_eq!(err, StatusCode::UNAUTHORIZED);
    }
}
