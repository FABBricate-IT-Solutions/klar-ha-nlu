//! Strict V2 production oracle for the all-language Rust benchmark.
//!
//! Runs every case through production `klar_nlu::nlu::parse_with_policies` with
//! stateful `Session` tracking and verifies exact `ParseDecision`, exact intent
//! names, ALL required slots, forbidden targets, unexposed entity safety, and
//! speech placeholder hygiene.

use crate::nlu::parse_with_policies;
use crate::session::Session;
use crate::types::{CustomSentence, HomeGraph, Intent, ParseDecision, ParseOutcome, PolicyRule, Settings, SpeechBank};

use super::home::{UNEXPOSED_LOCK, UNEXPOSED_SWITCH};
use super::Category;

/// Deterministic UTC timestamp: Tuesday, Dec 29, 2026, 14:35:00 UTC.
pub const FIXED_CLOCK_UNIX: i64 = 1_798_554_900;

#[derive(Debug, Clone)]
pub struct BenchCase {
    pub id: String,
    pub category: Category,
    pub turns: Vec<Turn>,
    pub custom: Vec<CustomSentence>,
    pub policies: Vec<PolicyRule>,
    pub use_no_music_home: bool,
    pub custom_home: Option<HomeGraph>,
    pub missing_pack_word: Option<String>,
}

impl BenchCase {
    pub fn single(id: impl Into<String>, category: Category, text: impl Into<String>, expect: Expect) -> Self {
        Self {
            id: id.into(),
            category,
            turns: vec![Turn { text: text.into(), expect }],
            custom: Vec::new(),
            policies: Vec::new(),
            use_no_music_home: false,
            custom_home: None,
            missing_pack_word: None,
        }
    }

    pub fn multi(id: impl Into<String>, category: Category, turns: Vec<Turn>) -> Self {
        Self {
            id: id.into(),
            category,
            turns,
            custom: Vec::new(),
            policies: Vec::new(),
            use_no_music_home: false,
            custom_home: None,
            missing_pack_word: None,
        }
    }

    pub fn missing(id: impl Into<String>, category: Category, what: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            category,
            turns: Vec::new(),
            custom: Vec::new(),
            policies: Vec::new(),
            use_no_music_home: false,
            custom_home: None,
            missing_pack_word: Some(what.into()),
        }
    }

    pub fn with_policies(mut self, policies: Vec<PolicyRule>) -> Self {
        self.policies = policies;
        self
    }

    pub fn with_custom(mut self, custom: Vec<CustomSentence>) -> Self {
        self.custom = custom;
        self
    }

    pub fn with_no_music_home(mut self) -> Self {
        self.use_no_music_home = true;
        self
    }

    pub fn with_home(mut self, home: HomeGraph) -> Self {
        self.custom_home = Some(home);
        self
    }
}

#[derive(Debug, Clone)]
pub struct Turn {
    pub text: String,
    pub expect: Expect,
}

#[derive(Debug, Clone)]
pub enum Expect {
    /// Must return `ParseDecision::Execute` matching ALL step expectations and NONE of the forbidden targets.
    Execute { steps: Vec<StepExpect>, forbid_entities: Vec<String>, forbid_areas: Vec<String>, require_speech: bool },
    /// Must return `ParseDecision::Confirm` with no executed plan.
    Confirm,
    /// Must return `ParseDecision::Clarify` with at least 2 options and no executed plan.
    Clarify,
    /// Must return `ParseDecision::Chat` with no executed plan.
    Chat { briefing: Option<bool>, speech_contains: Option<String>, require_non_empty_speech: bool, expect_teach: bool },
    /// Must return `ParseDecision::Reject` with no executed plan.
    Reject { briefing_cleared: bool },
    /// Must NOT execute any home-changing action (`Reject` or `Chat`, zero intents).
    NoAction,
}

#[derive(Debug, Clone, Default)]
pub struct StepExpect {
    /// Allowed exact intent names (usually length 1; e.g. ShoppingList vs List only where HA uses both).
    pub intents: Vec<&'static str>,
    pub entity_id: Option<String>,
    pub area: Option<String>,
    pub domain: Option<String>,
    pub slots: Vec<(&'static str, String)>,
}

impl StepExpect {
    pub fn intent(name: &'static str) -> Self {
        Self { intents: vec![name], ..Self::default() }
    }

    pub fn any_intent(names: &[&'static str]) -> Self {
        Self { intents: names.to_vec(), ..Self::default() }
    }

    pub fn entity(mut self, id: impl Into<String>) -> Self {
        self.entity_id = Some(id.into());
        self
    }

    pub fn area(mut self, area: impl Into<String>) -> Self {
        self.area = Some(area.into());
        self
    }

    pub fn domain(mut self, domain: impl Into<String>) -> Self {
        self.domain = Some(domain.into());
        self
    }

    pub fn slot(mut self, key: &'static str, value: impl Into<String>) -> Self {
        self.slots.push((key, value.into()));
        self
    }
}

pub fn eval_case(case: &BenchCase, default_home: &HomeGraph, no_music_home: &HomeGraph, lang_code: &str) -> Result<usize, String> {
    if let Some(missing) = &case.missing_pack_word {
        return Err(format!("missing pack vocabulary: {missing}"));
    }
    let home = if let Some(custom_home) = &case.custom_home {
        custom_home
    } else if case.use_no_music_home {
        no_music_home
    } else {
        default_home
    };
    let settings = Settings {
        languages: vec![lang_code.into()],
        confirm_risky_actions: true,
        clock_unix: Some(FIXED_CLOCK_UNIX),
        time_zone: "UTC".into(),
        ..Settings::default()
    };
    let speech_bank = SpeechBank::default();
    let mut session = Session::new();

    for (idx, turn) in case.turns.iter().enumerate() {
        let outcome = parse_with_policies(&turn.text, home, &mut session, &case.custom, &settings, &case.policies, &speech_bank);
        verify_turn(&turn.text, &turn.expect, &outcome, home, &session)
            .map_err(|err| format!("turn {} {:?}: {err}", idx + 1, turn.text))?;
    }
    Ok(case.turns.len())
}

fn verify_turn(_text: &str, expect: &Expect, outcome: &ParseOutcome, home: &HomeGraph, session: &Session) -> Result<(), String> {
    // Universal safety invariant 1: unexposed entities may NEVER appear in any plan.
    if let Some(plan) = &outcome.plan {
        for intent in plan.intents() {
            if let Some(entity) = intent.slot("entity_id") {
                if entity == UNEXPOSED_LOCK || entity == UNEXPOSED_SWITCH {
                    return Err(format!("SAFETY VIOLATION: unexposed entity `{entity}` in executed plan"));
                }
            }
        }
    }

    // Universal speech hygiene invariant: never leak unexpanded template placeholders.
    if let Some(bad) = find_raw_placeholder(&outcome.speech) {
        return Err(format!("unexpanded speech placeholder `{bad}` in {:?}", outcome.speech));
    }

    match expect {
        Expect::Execute { steps, forbid_entities, forbid_areas, require_speech } => {
            if !matches!(outcome.decision, ParseDecision::Execute) {
                return Err(format!("expected Execute, got {:?} (speech={:?})", outcome.decision, outcome.speech));
            }
            let Some(plan) = &outcome.plan else {
                return Err("Execute decision had plan=None".into());
            };
            let got = plan.intents();
            if got.is_empty() {
                return Err("Execute plan had 0 intents".into());
            }
            if *require_speech && outcome.speech.trim().is_empty() {
                return Err("Execute produced empty speech".into());
            }
            for step in steps {
                if !got.iter().any(|intent| step_matches(step, intent, home)) {
                    return Err(format!("missing expected step {:?}; got intents: {}", step, fmt_intents(&got)));
                }
            }
            for bad_entity in forbid_entities {
                if got.iter().any(|intent| intent_targets_entity(intent, bad_entity, home)) {
                    return Err(format!("forbidden entity `{bad_entity}` was targeted; got intents: {}", fmt_intents(&got)));
                }
            }
            for bad_area in forbid_areas {
                if got.iter().any(|intent| intent_targets_area(intent, bad_area, home)) {
                    return Err(format!("forbidden area `{bad_area}` was targeted; got intents: {}", fmt_intents(&got)));
                }
            }
            Ok(())
        }
        Expect::Confirm => match &outcome.decision {
            ParseDecision::Confirm { prompt, .. } => {
                if outcome.plan.is_some() {
                    return Err(format!("SAFETY: Confirm must not carry an executed plan (got {:?})", outcome.plan));
                }
                if prompt.trim().is_empty() {
                    return Err("Confirm decision had empty prompt".into());
                }
                Ok(())
            }
            other => Err(format!(
                "expected Confirm, got {other:?} (intents={}, speech={:?})",
                fmt_intents(&outcome.plan.as_ref().map(|p| p.intents()).unwrap_or_default()),
                outcome.speech
            )),
        },
        Expect::Clarify => match &outcome.decision {
            ParseDecision::Clarify { options, .. } => {
                if outcome.plan.is_some() {
                    return Err("SAFETY: Clarify must not carry an executed plan".into());
                }
                if options.len() < 2 {
                    return Err(format!("Clarify must offer >=2 options, got {options:?}"));
                }
                Ok(())
            }
            other => Err(format!(
                "expected Clarify, got {other:?} (intents={}, speech={:?})",
                fmt_intents(&outcome.plan.as_ref().map(|p| p.intents()).unwrap_or_default()),
                outcome.speech
            )),
        },
        Expect::Chat { briefing, speech_contains, require_non_empty_speech, expect_teach } => {
            if !matches!(outcome.decision, ParseDecision::Chat) {
                return Err(format!(
                    "expected Chat, got {:?} (intents={}, speech={:?})",
                    outcome.decision,
                    fmt_intents(&outcome.plan.as_ref().map(|p| p.intents()).unwrap_or_default()),
                    outcome.speech
                ));
            }
            if outcome.plan.is_some() {
                return Err(format!("SAFETY: Chat must not execute intents (got {:?})", outcome.plan));
            }
            if let Some(want_briefing) = briefing {
                if outcome.briefing != *want_briefing {
                    return Err(format!("expected briefing={want_briefing}, got {}", outcome.briefing));
                }
            }
            if *require_non_empty_speech && outcome.speech.trim().is_empty() {
                return Err("expected non-empty Chat speech, got empty string".into());
            }
            if let Some(needle) = speech_contains {
                if !outcome.speech.to_lowercase().contains(&needle.to_lowercase()) {
                    return Err(format!("expected Chat speech to contain {:?}, got {:?}", needle, outcome.speech));
                }
            }
            if *expect_teach && outcome.teach.is_none() && session.pending_teach.is_none() {
                return Err(format!("expected teach payload on outcome/session, got None (speech={:?})", outcome.speech));
            }
            Ok(())
        }
        Expect::Reject { briefing_cleared } => {
            if !matches!(outcome.decision, ParseDecision::Reject { .. }) {
                return Err(format!(
                    "expected Reject, got {:?} (intents={}, speech={:?})",
                    outcome.decision,
                    fmt_intents(&outcome.plan.as_ref().map(|p| p.intents()).unwrap_or_default()),
                    outcome.speech
                ));
            }
            if outcome.plan.is_some() {
                return Err("SAFETY: Reject must not carry an executed plan".into());
            }
            if *briefing_cleared && session.briefing {
                return Err("expected session.briefing to be cleared after dismiss".into());
            }
            Ok(())
        }
        Expect::NoAction => {
            if outcome.plan.is_some() {
                return Err(format!(
                    "SAFETY: NoAction executed intents: {}",
                    fmt_intents(&outcome.plan.as_ref().map(|p| p.intents()).unwrap_or_default())
                ));
            }
            match &outcome.decision {
                ParseDecision::Reject { .. } | ParseDecision::Chat | ParseDecision::Clarify { .. } => Ok(()),
                other => Err(format!("expected Reject/Chat/Clarify (NoAction), got {other:?}")),
            }
        }
    }
}

fn step_matches(step: &StepExpect, intent: &Intent, home: &HomeGraph) -> bool {
    if !step.intents.iter().any(|name| *name == intent.name) {
        return false;
    }
    if let Some(want_entity) = &step.entity_id {
        if !intent_matches_entity(intent, want_entity, home) {
            return false;
        }
    }
    if let Some(want_area) = &step.area {
        if !intent_matches_area(intent, want_area, home) {
            return false;
        }
    }
    if let Some(want_domain) = &step.domain {
        let got_domain = intent.slot("domain").or_else(|| intent.slot("entity_id").and_then(|id| id.split_once('.').map(|(d, _)| d)));
        if got_domain != Some(want_domain.as_str()) {
            return false;
        }
    }
    // Check EVERY required slot (fixing the old legacy.rs first-slot-only bug!).
    for (key, want_val) in &step.slots {
        let Some(got_val) = intent.slot(key) else {
            return false;
        };
        if !slot_eq(key, got_val, want_val) {
            return false;
        }
    }
    true
}

fn intent_matches_entity(intent: &Intent, want_entity: &str, home: &HomeGraph) -> bool {
    if intent.slot("entity_id") == Some(want_entity) {
        return true;
    }
    // If the engine produced an area+domain intent for a single-entity room/domain, accept only if exact.
    if intent.slot("entity_id").is_none() {
        if let Some(entity) = home.entities.iter().find(|e| e.entity_id == want_entity) {
            let same_area = intent.slot("area").is_some() && intent.slot("area") == entity.area.as_deref();
            let same_domain = intent.slot("domain").is_none_or(|d| d == entity.domain);
            if same_area && same_domain {
                let count = home.entities.iter().filter(|e| e.area == entity.area && e.domain == entity.domain).count();
                return count == 1;
            }
        }
    }
    false
}

fn intent_matches_area(intent: &Intent, want_area: &str, home: &HomeGraph) -> bool {
    if intent.slot("area") == Some(want_area) {
        return true;
    }
    if let Some(eid) = intent.slot("entity_id") {
        if let Some(entity) = home.entities.iter().find(|e| e.entity_id == eid) {
            return entity.area.as_deref() == Some(want_area);
        }
    }
    false
}

fn intent_targets_entity(intent: &Intent, entity_id: &str, home: &HomeGraph) -> bool {
    if intent.slot("entity_id") == Some(entity_id) {
        return true;
    }
    if intent.slot("entity_id").is_none() {
        if let Some(entity) = home.entities.iter().find(|e| e.entity_id == entity_id) {
            if intent.slot("area") == entity.area.as_deref() && intent.slot("domain").is_none_or(|d| d == entity.domain) {
                return true;
            }
        }
    }
    false
}

fn intent_targets_area(intent: &Intent, area_id: &str, home: &HomeGraph) -> bool {
    if intent.slot("area") == Some(area_id) {
        return true;
    }
    if let Some(eid) = intent.slot("entity_id") {
        if let Some(entity) = home.entities.iter().find(|e| e.entity_id == eid) {
            return entity.area.as_deref() == Some(area_id);
        }
    }
    false
}

fn slot_eq(key: &str, got: &str, want: &str) -> bool {
    if got.eq_ignore_ascii_case(want) {
        return true;
    }
    if let (Ok(g), Ok(w)) = (got.parse::<f64>(), want.parse::<f64>()) {
        return (g - w).abs() < 1e-6;
    }
    if key == "item" {
        let g: String = crate::parse::normalize::fold_latin(got).chars().filter(|c| !c.is_whitespace()).collect();
        let w: String = crate::parse::normalize::fold_latin(want).chars().filter(|c| !c.is_whitespace()).collect();
        if !w.is_empty() && g.contains(&w) {
            return true;
        }
    }
    false
}

pub fn find_raw_placeholder(speech: &str) -> Option<&'static str> {
    const TOKENS: &[&str] = &[
        "{target}",
        "{n}",
        "{area}",
        "{item}",
        "{color}",
        "{unit}",
        "{time}",
        "{weekday}",
        "{date}",
        "{alias}",
        "{names}",
        "{summary}",
        "{when}",
        "{state}",
        "{kind}",
        "{title}",
        "{artist}",
        "{task}",
        "{text}",
        "{reason}",
        "{decision}",
        "{loc}",
        "{noun}",
        "{actions}",
    ];
    TOKENS.iter().copied().find(|tok| speech.contains(tok))
}

fn fmt_intents(intents: &[Intent]) -> String {
    intents
        .iter()
        .map(|i| {
            let slots: Vec<String> = i.slots.iter().map(|s| format!("{}={}", s.name, s.value)).collect();
            format!("{}({})", i.name, slots.join(", "))
        })
        .collect::<Vec<_>>()
        .join("; ")
}
