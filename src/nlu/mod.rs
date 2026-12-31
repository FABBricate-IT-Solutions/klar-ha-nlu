#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod answer;
mod ask;
mod binding;
mod clock_time;
mod context;
mod date_names;
mod decision;
mod draft;
mod dutch;
mod evidence;
mod except;
mod explain_trace;
mod heard;
mod household;
mod mood;
mod mood_plan;
mod pending;
mod phrase;
mod pipeline;
mod policy_route;
mod ranking;
mod reach;
mod reminder;
mod retrieval;
mod risk;
pub mod semantic;
mod sensor_query;
mod speech;
pub(crate) mod undo;
mod unmet;
mod validation;
mod weather_lex;
mod weather_words;

pub use undo::UndoPrior;

use crate::session::Session;
use crate::types::{
    CustomSentence, HomeGraph, IntentPlan, MatchControl, ParseDecision, ParseOutcome, ParseResult, PolicyRule, Settings, SpeechBank,
};

pub use context::ParseContext;

pub fn plan_requires_confirmation(plan: &IntentPlan, home: &HomeGraph) -> bool {
    risk::requires_confirmation(plan, home)
}

/// Production `safety_decision` on an execute draft. Used by calibration tests.
pub fn safety_decide(
    home: &HomeGraph,
    settings: &Settings,
    plan: IntentPlan,
    confidence: f64,
    margin: f64,
    competing: bool,
) -> (ParseDecision, Option<IntentPlan>) {
    safety_decide_policies(home, settings, plan, confidence, margin, competing, (&[], &SpeechBank::default()))
}

pub fn safety_decide_policies(
    home: &HomeGraph,
    settings: &Settings,
    plan: IntentPlan,
    confidence: f64,
    margin: f64,
    competing: bool,
    overlay: (&[PolicyRule], &SpeechBank),
) -> (ParseDecision, Option<IntentPlan>) {
    let draft = draft::decide_execute_plan(home, settings, plan, confidence, margin, competing, overlay);
    (draft.decision, draft.plan)
}

pub fn parse(text: &str, home: &HomeGraph, session: &mut Session, custom: &[CustomSentence], settings: &Settings) -> ParseOutcome {
    parse_with_policies(text, home, session, custom, settings, &[], &SpeechBank::default())
}

pub fn parse_with_policies(
    text: &str,
    home: &HomeGraph,
    session: &mut Session,
    custom: &[CustomSentence],
    settings: &Settings,
    policies: &[PolicyRule],
    speech_bank: &SpeechBank,
) -> ParseOutcome {
    parse_with_controls(text, home, session, custom, settings, policies, speech_bank, &[])
}

pub fn parse_with_controls(
    text: &str,
    home: &HomeGraph,
    session: &mut Session,
    custom: &[CustomSentence],
    settings: &Settings,
    policies: &[PolicyRule],
    speech_bank: &SpeechBank,
    match_controls: &[MatchControl],
) -> ParseOutcome {
    parse_with_rbac(text, home, session, custom, settings, policies, speech_bank, match_controls, None)
}

#[allow(clippy::too_many_arguments)]
pub fn parse_with_rbac(
    text: &str,
    home: &HomeGraph,
    session: &mut Session,
    custom: &[CustomSentence],
    settings: &Settings,
    policies: &[PolicyRule],
    speech_bank: &SpeechBank,
    match_controls: &[MatchControl],
    rbac: Option<&crate::rbac::RbacConfig>,
) -> ParseOutcome {
    let catalog = crate::lang::bound_catalog(settings);
    if catalog.pack_intents.is_empty() {
        let context = ParseContext::new(text, home, session, custom, settings, catalog)
            .with_policies(policies, speech_bank)
            .with_match_controls(match_controls)
            .with_rbac(rbac);
        return pipeline::run(context).commit(session);
    }
    let mut sentences = custom.to_vec();
    sentences.extend(catalog.pack_intents.iter().cloned());
    let context = ParseContext::new(text, home, session, &sentences, settings, catalog)
        .with_policies(policies, speech_bank)
        .with_match_controls(match_controls)
        .with_rbac(rbac);
    pipeline::run(context).commit(session)
}

pub fn parse_compatible(
    text: &str,
    home: &HomeGraph,
    session: &mut Session,
    custom: &[CustomSentence],
    settings: &Settings,
) -> ParseResult {
    legacy_result(parse(text, home, session, custom, settings))
}

pub fn legacy_result(outcome: ParseOutcome) -> ParseResult {
    let intents = match &outcome.decision {
        ParseDecision::Execute => outcome.plan.as_ref().map_or_else(Vec::new, |plan| plan.intents()),
        ParseDecision::Clarify { .. }
        | ParseDecision::Confirm { .. }
        | ParseDecision::Reject { .. }
        | ParseDecision::Chat
        | ParseDecision::Error { .. } => Vec::new(),
    };
    let clarify = match &outcome.decision {
        ParseDecision::Clarify { .. } | ParseDecision::Confirm { .. } => true,
        ParseDecision::Execute | ParseDecision::Reject { .. } | ParseDecision::Chat | ParseDecision::Error { .. } => false,
    };
    let chat = match &outcome.decision {
        ParseDecision::Chat => true,
        ParseDecision::Execute
        | ParseDecision::Clarify { .. }
        | ParseDecision::Confirm { .. }
        | ParseDecision::Reject { .. }
        | ParseDecision::Error { .. } => false,
    };
    ParseResult {
        text: outcome.text,
        intents,
        speech: outcome.speech,
        clarify,
        conversation_id: outcome.conversation_id,
        chat,
        briefing: outcome.briefing,
    }
}
