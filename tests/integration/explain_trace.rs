//! Package 6.4: every benchmark catalog case exposes the action trigger word in the trace.

use klar_nlu::eval::benchmark::{benchmark_sentences, reference_home};
use klar_nlu::lang::LangId;
use klar_nlu::nlu;
use klar_nlu::session::Session;
use klar_nlu::types::{ParseDecision, Settings};

#[test]
fn benchmark_de_trace_shows_trigger_word() {
    assert_catalog_triggers(LangId::from_code("de").expect("de"));
}

#[test]
fn benchmark_en_trace_shows_trigger_word() {
    assert_catalog_triggers(LangId::from_code("en").expect("en"));
}

fn assert_catalog_triggers(lang: LangId) {
    let home = reference_home(lang);
    let settings = Settings::pinned(lang.code());
    let mut missing = Vec::new();
    let action_prefixes = [
        "light_",
        "floor_",
        "except_",
        "cover_",
        "climate_set",
        "fan_",
        "lock_",
        "unlock_",
        "switch_",
        "vacuum_",
        "media_",
        "timer_",
        "list_",
        "scene_",
        "script_",
    ];
    for (label, turns) in benchmark_sentences(lang) {
        if !action_prefixes.iter().any(|prefix| label.starts_with(prefix)) {
            continue;
        }
        let Some(sentence) = turns.first() else {
            continue;
        };
        let mut session = Session::new();
        let outcome = nlu::parse(sentence, &home, &mut session, &[], &settings);
        if !matches!(outcome.decision, ParseDecision::Execute | ParseDecision::Confirm { .. }) {
            continue;
        }
        let Some(word) = outcome.trace.trigger_word.as_deref().filter(|word| !word.is_empty()) else {
            missing.push(format!("{label}::{sentence}: no trigger_word (decision={})", outcome.decision.type_name()));
            continue;
        };
        let in_tokens = outcome.trace.tokens.iter().any(|token| token == word);
        let in_remaining = outcome.trace.remaining_tokens.iter().any(|token| token == word);
        let in_text = outcome.trace.normalized.contains(word) || sentence.to_lowercase().contains(&word.to_lowercase());
        if !(in_tokens || in_remaining || in_text) {
            missing.push(format!("{label}::{sentence}: trigger_word={word:?} missing from tokens/normalized"));
        }
    }
    assert!(missing.is_empty(), "catalog cases without a speakable trigger word:\n{}", missing.join("\n"));
}

#[test]
fn warum_speaks_trigger_word_from_last_turn() {
    let home = reference_home(LangId::from_code("de").expect("de"));
    let settings = Settings::pinned("de");
    let mut session = Session::new();
    let first = nlu::parse("lichter wohnzimmer an", &home, &mut session, &[], &settings);
    assert!(matches!(first.decision, ParseDecision::Execute), "setup execute: {:?}", first.decision);
    assert_eq!(first.trace.trigger_word.as_deref(), Some("an"));
    let explain = nlu::parse("warum", &home, &mut session, &[], &settings);
    assert!(matches!(explain.decision, ParseDecision::Chat), "explain chat: {:?}", explain.decision);
    assert!(explain.speech.contains("an"), "speech should name the trigger: {}", explain.speech);
}

#[test]
fn discarded_clause_reason_is_traced() {
    let home = reference_home(LangId::from_code("de").expect("de"));
    let settings = Settings::pinned("de");
    let mut session = Session::new();
    let negated = nlu::parse("schalte das licht nicht an", &home, &mut session, &[], &settings);
    assert!(matches!(negated.decision, ParseDecision::Reject { .. }), "negated reject: {:?}", negated.decision);
    assert!(
        negated.trace.discarded_clauses.iter().any(|row| row.reason == "negated"),
        "expected negated clause reason: {:?}",
        negated.trace.discarded_clauses
    );
    let conditional = nlu::parse("mach das licht an wenn es regnet", &home, &mut session, &[], &settings);
    assert!(matches!(conditional.decision, ParseDecision::Reject { .. }), "conditional reject: {:?}", conditional.decision);
    assert!(
        conditional.trace.discarded_clauses.iter().any(|row| row.reason == "conditional"),
        "expected conditional clause reason: {:?}",
        conditional.trace.discarded_clauses
    );
}

#[test]
fn stage_timings_include_mood_guard() {
    let home = reference_home(LangId::from_code("de").expect("de"));
    let settings = Settings::pinned("de");
    let mut session = Session::new();
    let outcome = nlu::parse("lichter wohnzimmer an", &home, &mut session, &[], &settings);
    let names: Vec<&str> = outcome.trace.stages.iter().map(|stage| stage.stage.as_str()).collect();
    for required in ["normalize", "features", "ranking", "safety_decision", "mood_guard", "planning"] {
        assert!(names.contains(&required), "missing stage {required} in {names:?}");
    }
}
