//! HTTP API for Klar's RBAC policy system (`/api/v2/rbac` & `/api/v2/rbac/evaluate`).

use crate::io::auth::{reads_allowed, writes_allowed};
use crate::io::http_error::HttpError;
use crate::io::state::AppState;
use crate::nlu::parse_with_controls;
use crate::rbac::{
    evaluate_plan, evaluate_target, resolve_user_roles, sanitize_rbac_config, save_rbac, CapabilitySpec, EffectiveRoleRef, EvalQuery,
    RbacConfig, RbacDecision, CAPABILITY_CATALOG, STANDARD_DOMAINS,
};
use crate::types::{AreaRec, EntityRec, FloorRec, HomeGraph, KNOWN_INTENTS};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::SocketAddr;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/v2/rbac", get(get_rbac).post(set_rbac)).route("/api/v2/rbac/evaluate", post(evaluate_rbac))
}

#[derive(Debug, Clone, Serialize)]
pub struct RbacPersonView {
    pub id: String,
    pub name: String,
    pub color: String,
    pub has_voice: bool,
    pub person_entity: Option<String>,
    pub direct_role_ids: Vec<String>,
    pub group_ids: Vec<String>,
    pub effective_roles: Vec<EffectiveRoleRef>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RbacDomainInfo {
    pub domain: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct RbacCatalog {
    pub capabilities: Vec<CapabilitySpec>,
    pub domains: Vec<RbacDomainInfo>,
    pub areas: Vec<AreaRec>,
    pub floors: Vec<FloorRec>,
    pub entities: Vec<EntityRec>,
    pub intents: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RbacBundleOut {
    pub config: RbacConfig,
    pub people: Vec<RbacPersonView>,
    pub unknown_speaker_roles: Vec<EffectiveRoleRef>,
    pub catalog: RbacCatalog,
}

#[derive(Debug, Deserialize)]
pub struct RbacEvaluateIn {
    pub user_id: Option<String>,
    pub group_id: Option<String>,
    pub utterance: Option<String>,
    pub language: Option<String>,
    pub intent: Option<String>,
    pub domain: Option<String>,
    pub area: Option<String>,
    pub floor: Option<String>,
    pub entity_id: Option<String>,
    pub capability: Option<String>,
    #[serde(default)]
    pub area_wide: bool,
    /// Optional unsaved draft config so operators can simulate changes before saving.
    pub config: Option<RbacConfig>,
}

#[derive(Debug, Serialize)]
pub struct RbacEvaluateOut {
    pub decision: RbacDecision,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parsed_intent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parsed_domain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parsed_area: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parsed_entity_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse_decision: Option<String>,
}

async fn get_rbac(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<RbacBundleOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let config = state.rbac.read().clone();
    let home = state.home.snapshot().await;
    Ok(Json(build_bundle(&state, config, &home)))
}

async fn set_rbac(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<RbacConfig>,
) -> Result<Json<RbacBundleOut>, HttpError> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED.into());
    }
    let clean = sanitize_rbac_config(body).map_err(|msg| HttpError::new(StatusCode::BAD_REQUEST, msg).with_path("rbac"))?;
    {
        // Hold write guard across disk persistence + RAM swap so concurrent saves cannot reorder.
        let mut guard = state.rbac.write();
        save_rbac(&state.data_dir, &clean).map_err(|msg| HttpError::new(StatusCode::INTERNAL_SERVER_ERROR, msg))?;
        *guard = clean.clone();
    }
    let home = state.home.snapshot().await;
    Ok(Json(build_bundle(&state, clean, &home)))
}

async fn evaluate_rbac(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<RbacEvaluateIn>,
) -> Result<Json<RbacEvaluateOut>, HttpError> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED.into());
    }
    let config = match body.config {
        Some(draft) => sanitize_rbac_config(draft).map_err(|msg| HttpError::new(StatusCode::BAD_REQUEST, msg).with_path("config"))?,
        None => state.rbac.read().clone(),
    };
    let home = state.home.snapshot().await;
    let mut settings = state.settings.lock().await.clone();
    let time_zone = settings.time_zone.clone();
    if let Some(lang) = body.language.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        settings.languages = vec![lang.to_string()];
    }

    let effective_subject: Option<String> = body
        .group_id
        .as_deref()
        .map(str::trim)
        .map(|s| s.strip_prefix("group:").unwrap_or(s).trim())
        .filter(|s| !s.is_empty())
        .map(|gid| format!("group:{gid}"))
        .or_else(|| body.user_id.clone());

    // If an utterance is supplied, run the real NLU parser to resolve intent/domain/area/entity!
    if let Some(text) = body.utterance.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if text.chars().count() > crate::io::limits::MAX_PARSE_CHARS {
            return Err(StatusCode::PAYLOAD_TOO_LARGE.into());
        }
        let custom = state.custom.lock().await.clone();
        let policies = state.policies.lock().await.clone();
        let speech_bank = state.speech_bank.lock().await.clone();
        let match_controls = state.match_controls.lock().await.clone();
        let mut session = crate::session::Session::new();
        let outcome = parse_with_controls(text, &home, &mut session, &custom, &settings, &policies, &speech_bank, &match_controls);
        let parse_dec = Some(outcome.decision.type_name().to_string());

        if let Some(plan) = &outcome.plan {
            let decision = evaluate_plan(&config, effective_subject.as_deref(), plan, &home, &time_zone);
            let first = plan.steps.first().map(|s| &s.intent);
            let parsed_intent = first.map(|i| i.name.clone());
            let parsed_entity_id = first.and_then(|i| i.slot("entity_id")).map(str::to_string);
            let parsed_domain = first
                .and_then(|i| i.slot("domain").or_else(|| i.slot("entity_id").and_then(|id| id.split_once('.').map(|(d, _)| d))))
                .map(str::to_string);
            let parsed_area = first.and_then(|i| i.slot("area").or_else(|| i.slot("area_name"))).map(str::to_string);
            return Ok(Json(RbacEvaluateOut {
                decision,
                parsed_intent,
                parsed_domain,
                parsed_area,
                parsed_entity_id,
                parse_decision: parse_dec,
            }));
        }

        // Chat / briefing utterance: check ai.web_lookup or ai.chat capability
        let cap = if outcome.briefing { "ai.web_lookup" } else { "ai.chat" };
        let decision = evaluate_target(
            &config,
            &EvalQuery { user_id: effective_subject.as_deref(), capability: Some(cap), ..EvalQuery::default() },
            &home,
            &time_zone,
        );
        return Ok(Json(RbacEvaluateOut {
            decision,
            parsed_intent: None,
            parsed_domain: None,
            parsed_area: None,
            parsed_entity_id: None,
            parse_decision: parse_dec,
        }));
    }

    let decision = evaluate_target(
        &config,
        &EvalQuery {
            user_id: effective_subject.as_deref(),
            intent: body.intent.as_deref().filter(|s| !s.is_empty()),
            domain: body.domain.as_deref().filter(|s| !s.is_empty()),
            area: body.area.as_deref().filter(|s| !s.is_empty()),
            floor: body.floor.as_deref().filter(|s| !s.is_empty()),
            entity_id: body.entity_id.as_deref().filter(|s| !s.is_empty()),
            capability: body.capability.as_deref().filter(|s| !s.is_empty()),
            area_wide: body.area_wide,
        },
        &home,
        &time_zone,
    );
    Ok(Json(RbacEvaluateOut {
        decision,
        parsed_intent: body.intent,
        parsed_domain: body.domain,
        parsed_area: body.area,
        parsed_entity_id: body.entity_id,
        parse_decision: None,
    }))
}

fn build_bundle(state: &AppState, config: RbacConfig, home: &HomeGraph) -> RbacBundleOut {
    let people = state
        .voice
        .people
        .list()
        .into_iter()
        .map(|person| {
            let direct_role_ids =
                config.user_bindings.iter().find(|b| b.user_id == person.id).map(|b| b.role_ids.clone()).unwrap_or_default();
            let group_ids: Vec<String> =
                config.groups.iter().filter(|g| g.member_ids.iter().any(|m| m == &person.id)).map(|g| g.id.clone()).collect();
            let effective_roles = resolve_user_roles(&config, Some(&person.id)).into_iter().map(|(_, r)| r).collect();
            RbacPersonView {
                id: person.id,
                name: person.name,
                color: person.color,
                has_voice: person.has_voice,
                person_entity: person.things.person_entity,
                direct_role_ids,
                group_ids,
                effective_roles,
            }
        })
        .collect();

    let unknown_speaker_roles = resolve_user_roles(&config, None).into_iter().map(|(_, r)| r).collect();

    let mut domain_counts: BTreeMap<String, usize> = STANDARD_DOMAINS.iter().map(|&d| (d.to_string(), 0usize)).collect();
    for entity in &home.entities {
        *domain_counts.entry(entity.domain.clone()).or_insert(0) += 1;
    }
    let domains = domain_counts.into_iter().map(|(domain, count)| RbacDomainInfo { domain, count }).collect();

    let mut intents: Vec<String> = KNOWN_INTENTS.iter().map(|s| (*s).to_string()).collect();
    for extra in &home.registered_intents {
        if !intents.iter().any(|existing| existing == extra) {
            intents.push(extra.clone());
        }
    }

    RbacBundleOut {
        config,
        people,
        unknown_speaker_roles,
        catalog: RbacCatalog {
            capabilities: CAPABILITY_CATALOG.to_vec(),
            domains,
            areas: home.areas.clone(),
            floors: home.floors.clone(),
            entities: home.entities.clone(),
            intents,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;
    use crate::home::{default_home, LoadedHome};
    use crate::rbac::{PermEffect, RbacRole, RolePermissions, UserRoleBinding};
    use crate::types::Settings;

    fn test_state() -> (TestDir, AppState) {
        let scratch = TestDir::new("rbac-api");
        let state = AppState::new(
            LoadedHome {
                graph: default_home(),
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
        (scratch, state)
    }

    #[tokio::test]
    async fn get_and_set_rbac_persists_custom_role_and_evaluates_utterance() {
        let peer = ConnectInfo("127.0.0.1:9".parse().unwrap());
        let (_scratch, state) = test_state();
        let initial = get_rbac(State(state.clone()), peer, HeaderMap::new()).await.expect("get").0;
        assert_eq!(initial.config.roles.len(), 1);
        assert_eq!(initial.config.roles[0].id, "user");
        assert!(initial.config.roles[0].builtin);

        let mut guest_perms = RolePermissions::allow_all();
        guest_perms.domains.insert("lock".into(), PermEffect::Deny);
        guest_perms.domains.insert("light".into(), PermEffect::Allow);

        let mut next = initial.config.clone();
        next.roles.push(RbacRole {
            id: "guest".into(),
            name: "Gast".into(),
            description: "Nur Lichter".into(),
            color: "#3B82F6".into(),
            icon: "key-round".into(),
            builtin: false,
            permissions: guest_perms,
        });
        next.user_bindings.push(UserRoleBinding { user_id: "u-1".into(), role_ids: vec!["guest".into()] });

        let saved = set_rbac(State(state.clone()), peer, HeaderMap::new(), Json(next)).await.expect("save").0;
        assert_eq!(saved.config.roles.len(), 2);

        // Reload from disk matches!
        let reloaded = crate::rbac::load_rbac(&state.data_dir);
        assert_eq!(reloaded.roles.len(), 2);

        // Evaluate blocked lock domain for u-1
        let eval = evaluate_rbac(
            State(state),
            peer,
            HeaderMap::new(),
            Json(RbacEvaluateIn {
                user_id: Some("u-1".into()),
                group_id: None,
                utterance: None,
                language: Some("de".into()),
                intent: Some("HassTurnOff".into()),
                domain: Some("lock".into()),
                area: None,
                floor: None,
                entity_id: None,
                capability: None,
                area_wide: false,
                config: None,
            }),
        )
        .await
        .expect("eval")
        .0;
        assert_eq!(eval.decision.effect, PermEffect::Deny);
        assert_eq!(eval.decision.matched_role_id.as_deref(), Some("guest"));
    }
}
