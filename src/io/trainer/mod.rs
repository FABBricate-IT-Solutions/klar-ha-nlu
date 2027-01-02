//! Lotse (operator trainer) subsystem: context, validation, SSE chat, consent, and tools.

pub(crate) mod apply;
pub(crate) mod args;
pub(crate) mod auto_config;
pub(crate) mod chat;
pub(crate) mod chat_heuristics;
pub(crate) mod consent;
pub(crate) mod entity;
pub(crate) mod house;
pub(crate) mod phrases;
pub(crate) mod reads;
pub(crate) mod settings;
pub(crate) mod turns;
pub(crate) mod validate;

#[cfg(test)]
mod tests;

pub use chat::{trainer_chat, trainer_consent};
pub use consent::TrainerConsentHub;
pub(crate) use settings::{checked_time_zone, patch_settings_http};
#[cfg(test)]
pub(crate) use validate::validate;
pub use validate::validate_proposal;

use crate::home::gaps::open_leftover;
use crate::home::overlay::load_overlay;
use crate::io::auth::reads_allowed;
use crate::io::state::AppState;
use crate::lang::{catalog_for, LanguageOverlay};
use crate::parse::match_catalog;
use crate::types::{
    govern_safety_seeds, AreaRec, EntityRec, FloorRec, MatchCatalogRow, MatchControl, PolicyRule, Settings, MAX_POLICY_RULES,
};
use axum::extract::{ConnectInfo, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

const PROMPT_VERSION: &str = "3";

#[derive(Debug, Deserialize)]
pub struct TrainerQuery {
    pub layer: Option<String>,
    pub language: Option<String>,
}

/// Optional view hint sent by the operator UI so Lotse knows which screen/device is open.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrainerPageContext {
    #[serde(default)]
    pub tab: Option<String>,
    #[serde(default)]
    pub subview: Option<String>,
    #[serde(default)]
    pub entity_id: Option<String>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub visible_entities: Vec<String>,
    #[serde(default)]
    pub visible_total: Option<usize>,
}

impl TrainerPageContext {
    pub fn sanitized(&self) -> Option<serde_json::Value> {
        let mut map = serde_json::Map::new();
        for (key, value) in [
            ("tab", &self.tab),
            ("subview", &self.subview),
            ("entity_id", &self.entity_id),
            ("search", &self.search),
            ("domain", &self.domain),
        ] {
            if let Some(raw) = value.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                if raw.chars().count() <= 128 && !raw.chars().any(char::is_control) {
                    map.insert(key.into(), serde_json::Value::String(raw.to_string()));
                }
            }
        }
        let clean_visible: Vec<serde_json::Value> = self
            .visible_entities
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && s.chars().count() <= 128 && !s.chars().any(char::is_control))
            .take(12)
            .map(|s| serde_json::Value::String(s.to_string()))
            .collect();
        if !clean_visible.is_empty() {
            map.insert("visible_entities".into(), serde_json::Value::Array(clean_visible));
        }
        if let Some(total) = self.visible_total {
            map.insert("visible_total".into(), serde_json::json!(total));
        }
        if map.is_empty() {
            None
        } else {
            Some(serde_json::Value::Object(map))
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TrainerContext {
    pub language: String,
    pub layer: String,
    pub prompt_version: String,
    pub graph: GraphOut,
    pub gaps: Vec<String>,
    pub matches: Vec<MatchCatalogRow>,
    pub seeds: Vec<PolicyRule>,
    pub overlays: OverlaysOut,
    pub schema: SchemaOut,
}

#[derive(Debug, Serialize)]
pub struct GraphOut {
    pub areas: Vec<AreaRec>,
    pub floors: Vec<FloorRec>,
    pub entities: Vec<EntityRec>,
}

#[derive(Debug, Serialize)]
pub struct OverlaysOut {
    pub policies: Vec<PolicyRule>,
    pub match_controls: Vec<MatchControl>,
    pub language: LanguageOverlay,
}

#[derive(Debug, Serialize)]
pub struct SchemaOut {
    pub effects: Vec<&'static str>,
    pub when_fields: Vec<&'static str>,
    pub max_rules: usize,
    pub seed_ids: Vec<String>,
    pub match_ids: Vec<String>,
}

pub async fn trainer_context(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(query): Query<TrainerQuery>,
) -> Result<Json<TrainerContext>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(load_context(&state, &query).await?))
}

pub async fn load_context(state: &AppState, query: &TrainerQuery) -> Result<TrainerContext, StatusCode> {
    let settings = state.settings.lock().await.clone();
    let language = pin_language(query.language.as_deref(), &settings).map_err(|_| StatusCode::BAD_REQUEST)?;
    let home = state.home.snapshot().await;
    let catalog = catalog_for(std::slice::from_ref(&language));
    let overlay = load_overlay(&state.data_dir);
    Ok(TrainerContext {
        language,
        layer: query.layer.clone().unwrap_or_else(|| "all".into()),
        prompt_version: PROMPT_VERSION.into(),
        graph: GraphOut { areas: home.areas.clone(), floors: home.floors.clone(), entities: home.entities.clone() },
        gaps: open_leftover(&home, &catalog, &overlay.ui.dismissed).into_iter().map(|entity| entity.entity_id).collect(),
        matches: match_catalog(),
        seeds: govern_safety_seeds().to_vec(),
        overlays: OverlaysOut {
            policies: state.policies.lock().await.clone(),
            match_controls: state.match_controls.lock().await.clone(),
            language: overlay.language,
        },
        schema: schema_out(),
    })
}

pub fn context_stub(ctx: &TrainerContext, languages: &[String], page: Option<&TrainerPageContext>) -> String {
    let mut obj = serde_json::json!({
        "prompt_version": ctx.prompt_version,
        "languages": languages,
        "reply_language": ctx.language,
        "layer": ctx.layer,
        "schema": ctx.schema,
        "gap_count": ctx.gaps.len(),
        "policy_count": ctx.overlays.policies.len(),
        "match_overlay_count": ctx.overlays.match_controls.len(),
    });
    if let Some(view) = page.and_then(TrainerPageContext::sanitized) {
        obj["current_view"] = view;
    }
    obj.to_string()
}

pub(crate) fn schema_out() -> SchemaOut {
    SchemaOut {
        effects: vec!["confirm", "block", "allow", "prefer_entity", "prefer_area", "reply", "script", "template", "llm"],
        when_fields: vec!["intent", "domain", "area", "entity_id", "floor", "name", "phrase", "area_wide"],
        max_rules: MAX_POLICY_RULES,
        seed_ids: govern_safety_seeds().iter().map(|rule| rule.id.clone()).collect(),
        match_ids: match_catalog().into_iter().map(|row| row.id).collect(),
    }
}

pub(crate) fn pin_language(requested: Option<&str>, settings: &Settings) -> Result<String, &'static str> {
    let code = requested
        .filter(|item| !item.is_empty())
        .map(ToString::to_string)
        .or_else(|| settings.languages.first().cloned())
        .unwrap_or_else(|| settings.default_pack().to_string());
    if crate::lang::LangId::from_code(&code).is_none() && crate::lang::LangId::from_tag(&code).is_none() {
        return Err("unknown language");
    }
    Ok(code)
}

#[cfg(test)]
pub(crate) fn test_state(tag: &str) -> (crate::home::test_dir::TestDir, AppState) {
    let scratch = crate::home::test_dir::TestDir::new(&format!("trainer-{tag}"));
    let dir = scratch.path().to_path_buf();
    let state = AppState::new(
        crate::home::LoadedHome {
            graph: crate::home::default_home(),
            settings: Settings::pinned("de"),
            custom: Vec::new(),
            language: Default::default(),
            policies: Vec::new(),
            speech_bank: Default::default(),
            match_controls: Vec::new(),
        },
        dir,
        None,
    );
    (scratch, state)
}
