//! Reminder phrases must not become a light or a timer.

use klar_nlu::home::default_home;
use klar_nlu::nlu;
use klar_nlu::parse::parse;
use klar_nlu::session::Session;
use klar_nlu::types::{HomeGraph, ParseDecision, ParseOutcome, RejectReason, Settings};

fn run(sentence: &str) -> klar_nlu::types::ParseResult {
    parse(sentence, &HomeGraph::default(), &mut Session::new(), &[], &Settings::pinned("en"))
}

fn run_v2(lang: &str, sentence: &str) -> ParseOutcome {
    nlu::parse(sentence, &default_home(), &mut Session::new(), &[], &Settings::pinned(lang))
}

#[test]
fn remind_me_in_twenty_minutes_sets_a_relative_reminder() {
    let result = run("remind me in 20 minutes to feed the cats");
    assert_eq!(result.intents.len(), 1, "{result:?}");
    let intent = &result.intents[0];
    assert_eq!(intent.name, "SetReminderRelative");
    assert_eq!(intent.slot("count"), Some("20"));
    assert_eq!(intent.slot("unit"), Some("minutes"));
    assert_eq!(intent.slot("task"), Some("feed the cats"));
    assert_eq!(result.speech, "Reminder: feed the cats.");
    assert!(result.intents.iter().all(|intent| !intent.name.starts_with("HassLight") && intent.name != "HassTurnOn"));
}

#[test]
fn remind_me_tomorrow_morning_sets_an_absolute_reminder() {
    let result = run("remind me tomorrow morning to call the bank");
    assert_eq!(result.intents.len(), 1, "{result:?}");
    let intent = &result.intents[0];
    assert_eq!(intent.name, "SetReminderAbsolute");
    assert_eq!(intent.slot("dayref"), Some("tomorrow"));
    assert_eq!(intent.slot("hour"), Some("9"));
    assert_eq!(intent.slot("task"), Some("call the bank"));
    assert!(result.intents.iter().all(|intent| !intent.name.starts_with("HassLight") && intent.name != "HassTurnOn"));
}

#[test]
fn reminder_sentences_flag_delegate_default_on_parse_outcome() {
    let parsed = run_v2("en", "remind me in 20 minutes to feed the cats");
    assert!(matches!(parsed.decision, ParseDecision::Execute), "{parsed:?}");
    assert!(parsed.delegate_default, "{parsed:?}");
    let json = serde_json::to_value(&parsed).expect("json");
    assert_eq!(json["delegate_default"], true);

    for (lang, sentence) in [
        ("en", "remind me at 5 to call mom"),
        ("en", "what are my reminders"),
        ("de", "Erinnere mich in 20 Minuten an die Katzen"),
        ("de", "Kannst du mich an meinen Termin erinnern?"),
        ("de", "Erinnerung an den Müll"),
        ("en", "remind me to turn off all lights except the kitchen"),
        ("de", "erinnere mich ob das Fenster im Bad offen ist"),
    ] {
        let outcome = run_v2(lang, sentence);
        assert!(matches!(outcome.decision, ParseDecision::Reject { reason: RejectReason::OutOfDomain }), "{lang} {sentence}: {outcome:?}");
        assert!(outcome.delegate_default, "{lang} {sentence}: {outcome:?}");
    }
}

#[test]
fn ordinary_utterances_do_not_flag_delegate_default() {
    for (lang, sentence) in [("en", "play katelyn tarver in the bedroom"), ("de", "Mach das Licht im Wohnzimmer an")] {
        let outcome = run_v2(lang, sentence);
        assert!(!outcome.delegate_default, "{lang} {sentence}: {outcome:?}");
        let json = serde_json::to_value(&outcome).expect("json");
        assert!(json.get("delegate_default").is_none(), "{lang} {sentence}: {json}");
    }
}

#[test]
fn reminder_replaces_pending_clarification_and_delegates() {
    let home = default_home();
    let settings = Settings::pinned("de");
    let mut session = Session::new();
    let clarify = nlu::parse("Mach das Licht an", &home, &mut session, &[], &settings);
    assert!(matches!(clarify.decision, ParseDecision::Clarify { .. }), "{clarify:?}");
    assert!(session.pending_clarify().is_some());

    let reminder = nlu::parse("Erinnere mich in 20 Minuten an die Katzen", &home, &mut session, &[], &settings);
    assert!(reminder.delegate_default, "{reminder:?}");
    assert!(session.pending_clarify().is_none());
}
