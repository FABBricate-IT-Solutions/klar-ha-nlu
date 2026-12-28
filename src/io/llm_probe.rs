//! `POST /api/v2/llm/probe`: live voice-readiness & no-thinking check for a stored or draft endpoint.

use crate::io::auth::writes_allowed;
use crate::io::state::AppState;
use crate::llm::{probe_endpoint, LlmEndpoint, LlmProviderKind, ProbeOutcome};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use std::net::SocketAddr;

#[derive(Debug, Default, Deserialize)]
pub struct ProbeIn {
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model: Option<String>,
    pub enable_thinking: Option<bool>,
    pub provider: Option<String>,
}

pub(super) async fn llm_probe(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<ProbeIn>,
) -> Result<Json<ProbeOutcome>, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let endpoint = {
        let current = state.llm.lock().await;
        let base_url = match body.base_url.as_deref() {
            Some(url) if !url.trim().is_empty() => url.to_string(),
            _ => current.as_ref().map(|ep| ep.base_url.clone()).unwrap_or_default(),
        };
        let model = match body.model.as_deref() {
            Some(model) if !model.trim().is_empty() => model.to_string(),
            _ => current.as_ref().map(|ep| ep.model.clone()).unwrap_or_default(),
        };
        if base_url.trim().is_empty() || model.trim().is_empty() {
            return Err(StatusCode::BAD_REQUEST);
        }
        let api_key = match body.api_key.as_deref() {
            Some(key) if !key.is_empty() => key.to_string(),
            _ => super::stored_key_for(current.as_ref(), &base_url),
        };
        let thinking = body.enable_thinking.unwrap_or_else(|| current.as_ref().map(|ep| ep.enable_thinking).unwrap_or(false));
        let provider = body
            .provider
            .as_deref()
            .map(LlmProviderKind::parse)
            .unwrap_or_else(|| current.as_ref().map(|ep| ep.provider).unwrap_or_else(|| LlmProviderKind::from_url(&base_url)));
        LlmEndpoint::from_parts(&base_url, &api_key, &model)
            .map_err(|_| StatusCode::BAD_REQUEST)?
            .with_thinking(thinking)
            .with_provider(provider)
    };
    Ok(Json(probe_endpoint(&endpoint).await))
}
