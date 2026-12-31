//! Shared proposal validation for both the HTTP route and the Lotse `validate_proposal` tool.

use crate::home::overlay::load_overlay;
use crate::io::auth::reads_allowed;
use crate::io::house_regression::{self, RegressionImpact, RunConfig};
use crate::io::limits::{MAX_PARSE_CHARS, MAX_PROPOSAL_CUSTOM, MAX_PROPOSAL_MATCH_CONTROLS, MAX_PROPOSAL_UTTERANCES};
use crate::io::state::AppState;
use crate::io::trainer::{pin_language, reads::with_view};
use crate::lang::{catalog_for, validate_custom, validate_language, LanguageOverlay};
use crate::nlu::{parse_with_controls, safety_decide_policies};
use crate::parse::{match_control_warnings, sanitize_match_controls};
use crate::session::Session;
use crate::types::{
    sanitize_rules, CustomSentence, HomeGraph, Intent, IntentPlan, MatchControl, ParseDecision, PolicyEffect, PolicyRule, Settings,
    SpeechBank, MAX_POLICY_RULES,
};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

const SMOKES: &[(&str, &str)] = &[
    ("de", "licht wohnzimmer an"),
    ("en", "turn on the living room light"),
    ("fr", "allume la lumiere salon"),
    ("ja", "つけて 電気 リビング"),
    ("ar", "شغل ضوء صالون"),
    ("pt-BR", "liga luz sala"),
    ("de-CH", "mach liecht wohnzimmer"),
    ("zh-CN", "打开 灯 客厅"),
];

#[derive(Debug, Serialize, Deserialize)]
pub struct ProposalIn {
    pub layer: Option<String>,
    pub language: Option<String>,
    pub policies: Option<Vec<PolicyRule>>,
    pub match_controls: Option<Vec<MatchControl>>,
    pub language_overlay: Option<LanguageOverlay>,
    #[serde(default)]
    pub custom: Option<Vec<CustomSentence>>,
    pub utterances: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct Issue {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct DryRunRow {
    pub text: String,
    pub decision: String,
    pub seed: Option<String>,
    pub house: Option<String>,
    pub compiled_risky: bool,
}

#[derive(Debug, Serialize)]
pub struct ValidateOut {
    pub ok: bool,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    pub dry_run: Vec<DryRunRow>,
    /// Saved per-home cases whose parse fingerprint moves under this proposal.
    #[serde(default)]
    pub regression: RegressionImpact,
}

pub async fn validate_proposal(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<ProposalIn>,
) -> Result<Json<ValidateOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if !proposal_within_limits(&body) {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let settings = state.settings.lock().await.clone();
    let language = pin_language(body.language.as_deref(), &settings).map_err(|_| StatusCode::BAD_REQUEST)?;
    Ok(Json(evaluate_proposal(&state, &settings, &language, &body).await))
}

pub async fn validate_args(state: &AppState, args: &serde_json::Value) -> Result<serde_json::Value, String> {
    let proposal: ProposalIn = serde_json::from_value(args.clone()).map_err(|_| "invalid proposal")?;
    if !proposal_within_limits(&proposal) {
        return Err("proposal exceeds size limits".into());
    }
    let settings = state.settings.lock().await.clone();
    let language =
        proposal.language.clone().or_else(|| settings.languages.first().cloned()).unwrap_or_else(|| settings.default_pack().to_string());
    let out = evaluate_proposal(state, &settings, &language, &proposal).await;
    serde_json::to_value(out).map(|value| with_view("validate", value)).map_err(|_| "validate encode".into())
}

async fn evaluate_proposal(state: &AppState, settings: &Settings, language: &str, body: &ProposalIn) -> ValidateOut {
    let home = state.home.snapshot().await;
    let current_house = state.policies.lock().await.clone();
    let current_match = state.match_controls.lock().await.clone();
    let current_custom = state.custom.lock().await.clone();
    let house = body.policies.clone().unwrap_or_else(|| current_house.clone());
    let match_controls = body.match_controls.clone().unwrap_or_else(|| current_match.clone());
    let speech_bank = state.speech_bank.lock().await.clone();
    let overlay = match body.language_overlay.clone() {
        Some(language_overlay) => language_overlay,
        None => load_overlay(&state.data_dir).language,
    };
    let custom = body.custom.clone().unwrap_or_else(|| current_custom.clone());
    let mut out = validate(
        &home,
        settings,
        language,
        body.layer.as_deref().unwrap_or("all"),
        house.clone(),
        match_controls.clone(),
        overlay,
        &speech_bank,
        body.utterances.as_deref().unwrap_or(&[]),
        &custom,
    );
    if out.ok {
        let wrong_cases = state.wrong_cases.load();
        let mut pinned = settings.clone();
        pinned.languages = vec![language.to_string()];
        let before = RunConfig {
            settings: &pinned,
            house: &current_house,
            match_controls: &current_match,
            custom: &current_custom,
            speech_bank: &speech_bank,
        };
        let after =
            RunConfig { settings: &pinned, house: &house, match_controls: &match_controls, custom: &custom, speech_bank: &speech_bank };
        out.regression = house_regression::trainer_impact(&wrong_cases, &before, &after);
    }
    out
}

fn proposal_within_limits(body: &ProposalIn) -> bool {
    body.utterances
        .as_ref()
        .is_none_or(|rows| rows.len() <= MAX_PROPOSAL_UTTERANCES && rows.iter().all(|text| text.chars().count() <= MAX_PARSE_CHARS))
        && body.policies.as_ref().is_none_or(|rows| rows.len() <= MAX_POLICY_RULES)
        && body.match_controls.as_ref().is_none_or(|rows| rows.len() <= MAX_PROPOSAL_MATCH_CONTROLS)
        && body.custom.as_ref().is_none_or(|rows| rows.len() <= MAX_PROPOSAL_CUSTOM)
}

#[allow(clippy::too_many_arguments)]
pub fn validate(
    home: &HomeGraph,
    settings: &Settings,
    language: &str,
    layer: &str,
    house: Vec<PolicyRule>,
    match_controls: Vec<MatchControl>,
    overlay: LanguageOverlay,
    speech_bank: &SpeechBank,
    extra: &[String],
    custom: &[CustomSentence],
) -> ValidateOut {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let catalog = catalog_for(&[language.to_string()]);
    if layer_includes(layer, "house") {
        match sanitize_rules(house.clone()) {
            Ok(rules) => errors.extend(ground_rules(home, &rules)),
            Err(message) => errors.push(issue("policies", message)),
        }
    }
    if layer_includes(layer, "match") {
        match sanitize_match_controls(match_controls.clone()) {
            Ok(rows) => warnings.extend(match_control_warnings(&rows).into_iter().map(|message| issue("match_controls", message))),
            Err(message) => errors.push(issue("match_controls", message)),
        }
    }
    if layer_includes(layer, "language") {
        for row in validate_language(&overlay) {
            errors.push(Issue { path: row.path, message: row.message });
        }
        for row in validate_custom(custom) {
            errors.push(Issue { path: row.path, message: row.message });
        }
        errors.extend(blocked_lexicon_tokens(&catalog, &overlay));
    }
    let mut pinned = settings.clone();
    pinned.languages = vec![language.to_string()];
    let dry_run = if errors.is_empty() {
        dry_run_rows(home, &pinned, &house, &match_controls, speech_bank, language, extra, custom)
    } else {
        Vec::new()
    };
    ValidateOut { ok: errors.is_empty(), errors, warnings, dry_run, regression: RegressionImpact::default() }
}

fn layer_includes(layer: &str, name: &str) -> bool {
    layer == "all" || layer == name
}

fn issue(path: &str, message: impl Into<String>) -> Issue {
    Issue { path: path.into(), message: message.into() }
}

fn ground_rules(home: &HomeGraph, rules: &[PolicyRule]) -> Vec<Issue> {
    let mut errors = Vec::new();
    for rule in rules {
        if let Some(entity_id) = rule.when.entity_id.as_deref() {
            if !home.entities.iter().any(|entity| entity.entity_id == entity_id) {
                errors.push(issue(&format!("policies.{}.when.entity_id", rule.id), "entity is not on the graph"));
            }
        }
        if let Some(area) = rule.when.area.as_deref() {
            if !home.areas.iter().any(|record| record.area_id == area) {
                errors.push(issue(&format!("policies.{}.when.area", rule.id), "area is not on the graph"));
            }
        }
        if let Some(floor) = rule.when.floor.as_deref() {
            if home.floor(floor).is_none() {
                errors.push(issue(&format!("policies.{}.when.floor", rule.id), "floor is not on the graph"));
            }
        }
        match rule.effect {
            PolicyEffect::PreferEntity => {
                if rule.prefer.as_ref().is_some_and(|id| !home.entities.iter().any(|entity| entity.entity_id == *id)) {
                    errors.push(issue(&format!("policies.{}.prefer", rule.id), "prefer entity is not on the graph"));
                }
            }
            PolicyEffect::PreferArea => {
                if rule.prefer.as_ref().is_some_and(|id| !home.areas.iter().any(|record| record.area_id == *id)) {
                    errors.push(issue(&format!("policies.{}.prefer", rule.id), "prefer area is not on the graph"));
                }
            }
            PolicyEffect::Confirm
            | PolicyEffect::Block
            | PolicyEffect::Allow
            | PolicyEffect::Reply
            | PolicyEffect::Script
            | PolicyEffect::Template
            | PolicyEffect::Llm
            | PolicyEffect::FormatReply => {}
        }
    }
    errors
}

fn blocked_lexicon_tokens(catalog: &crate::lang::Catalog, overlay: &LanguageOverlay) -> Vec<Issue> {
    let mut errors = Vec::new();
    for (path, delta) in &overlay.sets {
        for token in delta.add.iter().chain(delta.remove.iter()) {
            let word = token.trim();
            if catalog.is_particle(word)
                || catalog.is_filler(word)
                || catalog.on_words().contains(word)
                || catalog.off_words().contains(word)
            {
                errors.push(issue(&format!("language.sets.{path}"), format!("token {word} is a particle or filler of the bound locale")));
            }
        }
    }
    errors
}

fn dry_run_rows(
    home: &HomeGraph,
    settings: &Settings,
    house: &[PolicyRule],
    match_controls: &[MatchControl],
    speech_bank: &SpeechBank,
    language: &str,
    extra: &[String],
    custom: &[CustomSentence],
) -> Vec<DryRunRow> {
    let mut rows = Vec::new();
    for text in smokes(language).into_iter().chain(extra.iter().map(String::as_str)) {
        let mut session = Session::new();
        let outcome = parse_with_controls(text, home, &mut session, custom, settings, house, speech_bank, match_controls);
        let trace = outcome.policy_trace.clone().unwrap_or_default();
        rows.push(DryRunRow {
            text: text.to_string(),
            decision: outcome.decision.type_name().into(),
            seed: trace.seed.map(|layer| layer.id),
            house: trace.house.map(|layer| layer.id),
            compiled_risky: trace.compiled_risky,
        });
    }
    rows.extend(plan_rows(home, settings, house, speech_bank));
    rows
}

fn smokes(language: &str) -> Vec<&'static str> {
    SMOKES.iter().filter(|(code, _)| *code == language).map(|(_, text)| *text).collect()
}

fn plan_rows(home: &HomeGraph, settings: &Settings, house: &[PolicyRule], speech_bank: &SpeechBank) -> Vec<DryRunRow> {
    let lock =
        IntentPlan::from_intents(vec![Intent::new("HassTurnOff").with("entity_id", "lock.wohnungstuer").with("domain", "lock")], 0.9, &[]);
    let cover = IntentPlan::from_intents(
        vec![Intent::new("HassTurnOff").with("entity_id", "cover.wohnzimmer_rollo").with("domain", "cover")],
        0.9,
        &[],
    );
    [("lock.entity", lock), ("cover.close", cover)]
        .into_iter()
        .filter(|(_, plan)| {
            home.entities
                .iter()
                .any(|entity| plan.steps.iter().any(|step| step.intent.slot("entity_id") == Some(entity.entity_id.as_str())))
        })
        .map(|(label, plan)| {
            let (decision, _) = safety_decide_policies(home, settings, plan, 0.9, 1.0, false, (house, speech_bank));
            DryRunRow {
                text: label.into(),
                decision: decision_label(&decision),
                seed: None,
                house: None,
                compiled_risky: matches!(decision, ParseDecision::Confirm { .. }),
            }
        })
        .collect()
}

fn decision_label(decision: &ParseDecision) -> String {
    decision.type_name().into()
}
