use super::*;
use crate::home::test_dir::TestDir;
use crate::types::{ParseDecision, ParseOutcome, RejectReason};

#[test]
fn confirm_turn_hides_plan() {
    let outcome = ParseOutcome {
        schema_version: "2.0".into(),
        text: "lock the door".into(),
        conversation_id: "c1".into(),
        decision: ParseDecision::Confirm { prompt: "Really?".into(), candidate_id: "sel".into() },
        speech: "Really?".into(),
        confidence: 0.7,
        margin: 1.0,
        selected_candidate_id: None,
        candidates: Vec::new(),
        plan: None,
        evidence: Vec::new(),
        trace: Default::default(),
        briefing: false,
        news_topic: None,
        retrieval: None,
        policy_trace: None,
        clock_answer: false,
        delegate_default: false,
        quiet_ack_eligible: false,
        refine_band: Some(RefineBand::Status),
        teach: None,
    };
    let turn = turn_from_outcome(&outcome, Vec::new(), None);
    assert_eq!(turn.decision, "confirm");
    assert_eq!(turn.text.as_deref(), Some("lock the door"));
    assert_eq!(turn.tokens, replay_tokens("lock the door"));
    assert_eq!(turn.speech, "Really?");
    assert_eq!(turn.confirm_prompt.as_deref(), Some("Really?"));
    assert_eq!(turn.candidate_id.as_deref(), Some("sel"));
    assert_eq!(turn.refine_band.as_deref(), Some("status"));
    let json = serde_json::to_string(&turn).expect("turn json");
    assert!(json.contains("\"last_names\":[]"), "{json}");
    assert!(json.contains("\"evidence_kinds\":[]"), "{json}");
    assert!(!json.contains("plan"), "{json}");
}

#[test]
fn reject_turn_has_no_candidate() {
    let outcome = ParseOutcome {
        schema_version: "2.0".into(),
        text: "x".into(),
        conversation_id: "c1".into(),
        decision: ParseDecision::Reject { reason: RejectReason::NoAction },
        speech: String::new(),
        confidence: 0.0,
        margin: 0.0,
        selected_candidate_id: None,
        candidates: Vec::new(),
        plan: None,
        evidence: Vec::new(),
        trace: Default::default(),
        briefing: false,
        news_topic: None,
        retrieval: None,
        policy_trace: None,
        clock_answer: false,
        delegate_default: false,
        quiet_ack_eligible: false,
        refine_band: None,
        teach: None,
    };
    let turn = turn_from_outcome(&outcome, vec!["Kugel".into()], Some("kueche".into()));
    assert_eq!(turn.preferred_area.as_deref(), Some("kueche"));
    assert_eq!(turn.text.as_deref(), Some("x"));
    assert_eq!(turn.tokens, replay_tokens("x"));
    assert!(turn.candidate_id.is_none());
    assert_eq!(turn.reject_reason.as_deref(), Some("no_action"));
}

#[test]
fn default_journal_keeps_tokens_and_speech_for_the_operator() {
    let spoken = "Mach das Küchenlicht an!";
    let outcome = ParseOutcome {
        schema_version: "2.0".into(),
        text: spoken.into(),
        conversation_id: "c1".into(),
        decision: ParseDecision::Chat,
        speech: "Verstanden.".into(),
        confidence: 0.2,
        margin: 0.0,
        selected_candidate_id: None,
        candidates: Vec::new(),
        plan: None,
        evidence: Vec::new(),
        trace: Default::default(),
        briefing: false,
        news_topic: None,
        retrieval: None,
        policy_trace: None,
        clock_answer: false,
        delegate_default: false,
        quiet_ack_eligible: false,
        refine_band: None,
        teach: None,
    };
    let turn = turn_from_outcome(&outcome, vec!["HassTurnOn".into()], None);
    assert_eq!(turn.text.as_deref(), Some(spoken));
    assert_eq!(turn.tokens, replay_tokens(spoken));
    assert_eq!(turn.speech, "Verstanden.");
    let json = serde_json::to_string(&turn).expect("turn json");
    assert!(json.contains(spoken), "{json}");
    assert!(json.contains("Küchenlicht"), "{json}");
}

#[test]
fn journal_roundtrip_keeps_utterance_for_the_operator() {
    let scratch = TestDir::new("journal-tokens");
    let dir = scratch.path().to_path_buf();
    let spoken = "Küche AN!";
    let outcome = ParseOutcome {
        schema_version: "2.0".into(),
        text: spoken.into(),
        conversation_id: "c9".into(),
        decision: ParseDecision::Execute,
        speech: "An.".into(),
        confidence: 0.9,
        margin: 1.0,
        selected_candidate_id: None,
        candidates: Vec::new(),
        plan: None,
        evidence: Vec::new(),
        trace: Default::default(),
        briefing: false,
        news_topic: None,
        retrieval: None,
        policy_trace: None,
        clock_answer: false,
        delegate_default: false,
        quiet_ack_eligible: false,
        refine_band: None,
        teach: None,
    };
    let journal = ConversationJournal::open(&dir);
    journal.append(turn_from_outcome(&outcome, Vec::new(), None));
    let reloaded = ConversationJournal::open(&dir);
    let turns = reloaded.list();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].text.as_deref(), Some(spoken));
    assert_eq!(turns[0].tokens, replay_tokens(spoken));
    assert_eq!(turns[0].speech, "An.");
    let raw = crate::home::paths::read_to_string_confined(&dir, JOURNAL_FILE).expect("journal file");
    assert!(raw.contains(spoken), "{raw}");
}

#[test]
fn legacy_journal_line_defaults_empty_tokens() {
    let line = r#"{"conversation_id":"c1","ts_ms":1,"decision":"chat","speech":"hi","confidence":0.1,"briefing":false}"#;
    let turn: ConversationTurn = serde_json::from_str(line).expect("legacy turn");
    assert!(turn.tokens.is_empty());
    assert!(turn.text.is_none());
    assert!(turn.speech_source.is_none());
}

#[test]
fn note_spoken_patches_chat_reply_on_latest_turn() {
    let scratch = TestDir::new("journal-chat");
    let dir = scratch.path().to_path_buf();
    let outcome = ParseOutcome {
        schema_version: "2.0".into(),
        text: "erzähl einen witz".into(),
        conversation_id: "c-chat".into(),
        decision: ParseDecision::Chat,
        speech: "Verstanden.".into(),
        confidence: 0.2,
        margin: 0.0,
        selected_candidate_id: None,
        candidates: Vec::new(),
        plan: None,
        evidence: Vec::new(),
        trace: Default::default(),
        briefing: false,
        news_topic: None,
        retrieval: None,
        policy_trace: None,
        clock_answer: false,
        delegate_default: false,
        quiet_ack_eligible: false,
        refine_band: None,
        teach: None,
    };
    let journal = ConversationJournal::open(&dir);
    journal.append(turn_from_outcome(&outcome, Vec::new(), None));
    let spoken_at = journal.list()[0].ts_ms;
    journal.note_spoken(Some("c-chat"), "Zwei Roboter gehen in eine Bar.", "chat");
    journal.note_spoken(Some("c-chat"), "KLAR_PARSE: licht an", "chat");
    let turns = journal.list();
    assert_eq!(turns.len(), 1, "patching the reply must not add a second card");
    assert_eq!(turns[0].speech, "Zwei Roboter gehen in eine Bar.");
    assert_eq!(turns[0].speech_source.as_deref(), Some("chat"));
    assert_eq!(turns[0].decision, "chat");
    assert_eq!(turns[0].ts_ms, spoken_at, "the card keeps the request time, not the reply time");
}

#[test]
fn news_briefing_and_external_data_turns_classify_as_chat_data_external() {
    let scratch = TestDir::new("journal-external-data");
    let dir = scratch.path().to_path_buf();
    let journal = ConversationJournal::open(&dir);

    let briefing_outcome = ParseOutcome {
        schema_version: "2.0".into(),
        text: "Was gibt's Neues?".into(),
        conversation_id: "c-news".into(),
        decision: ParseDecision::Chat,
        speech: String::new(),
        confidence: 1.0,
        margin: 1.0,
        selected_candidate_id: None,
        candidates: Vec::new(),
        plan: None,
        evidence: Vec::new(),
        trace: Default::default(),
        briefing: true,
        news_topic: None,
        retrieval: None,
        policy_trace: None,
        clock_answer: false,
        delegate_default: false,
        quiet_ack_eligible: false,
        refine_band: None,
        teach: None,
    };
    journal.append(turn_from_outcome(&briefing_outcome, Vec::new(), None));
    assert_eq!(journal.list()[0].decision, "chat_data_external");

    let lookup_outcome = ParseOutcome {
        conversation_id: "c-lookup".into(),
        text: "Wie hoch ist der Eiffelturm?".into(),
        briefing: false,
        ..briefing_outcome
    };
    journal.append(turn_from_outcome(&lookup_outcome, Vec::new(), None));
    journal.note_spoken_with_decision(
        Some("c-lookup"),
        "Der Eiffelturm ist 330 Meter hoch.",
        "chat",
        Some("chat_data_external"),
        Some(412),
        Some(128),
    );
    let turns = journal.list();
    let lookup_turn = turns.iter().find(|t| t.conversation_id == "c-lookup").expect("lookup turn");
    assert_eq!(lookup_turn.decision, "chat_data_external");
    assert_eq!(lookup_turn.llm_ms, Some(412));
    assert_eq!(lookup_turn.llm_ttft_ms, Some(128));

    journal.note_tts_ms(1450);
    let after_tts = journal.list();
    assert_eq!(after_tts.iter().find(|t| t.conversation_id == "c-lookup").and_then(|t| t.tts_ms), Some(1450));
}

#[test]
fn journal_append_keeps_prior_lines_readable() {
    let scratch = TestDir::new("journal-append");
    let dir = scratch.path().to_path_buf();
    let journal = ConversationJournal::open(&dir);
    let mut first = turn_from_outcome(
        &ParseOutcome {
            schema_version: "2.0".into(),
            text: "a".into(),
            conversation_id: "c1".into(),
            decision: ParseDecision::Chat,
            speech: String::new(),
            confidence: 0.0,
            margin: 0.0,
            selected_candidate_id: None,
            candidates: Vec::new(),
            plan: None,
            evidence: Vec::new(),
            trace: Default::default(),
            briefing: false,
            news_topic: None,
            retrieval: None,
            policy_trace: None,
            clock_answer: false,
            delegate_default: false,
            quiet_ack_eligible: false,
            refine_band: None,
            teach: None,
        },
        Vec::new(),
        None,
    );
    first.ts_ms = 1;
    let mut second = first.clone();
    journal.append(first);
    second.conversation_id = "c2".into();
    second.ts_ms = 2;
    journal.append(second);
    let raw = crate::home::paths::read_to_string_confined(&dir, JOURNAL_FILE).expect("journal");
    let lines: Vec<_> = raw.lines().filter(|line| !line.is_empty()).collect();
    assert_eq!(lines.len(), 2, "{raw}");
    assert!(lines[0].contains("\"c1\""), "{raw}");
    assert!(lines[1].contains("\"c2\""), "{raw}");
}

fn synthetic_turn(id: &str, ts_ms: u64) -> ConversationTurn {
    ConversationTurn {
        conversation_id: id.into(),
        ts_ms,
        text: Some(format!("turn {id}")),
        tokens: Vec::new(),
        decision: "chat".into(),
        reject_reason: None,
        speech: "ok".into(),
        speech_source: None,
        refine_band: None,
        confidence: 1.0,
        briefing: false,
        evidence_kinds: Vec::new(),
        last_names: Vec::new(),
        entity_ids: Vec::new(),
        intent: None,
        domain: None,
        area: None,
        confirm_prompt: None,
        candidate_id: None,
        preferred_area: None,
        speaker_id: None,
        speaker_name: None,
        speaker_color: None,
        speaker_score: None,
        parse_us: None,
        llm_ms: None,
        llm_ttft_ms: None,
        tts_ms: None,
        tts_ttfb_ms: None,
        tts_synth_ms: None,
        ..ConversationTurn::default()
    }
}

#[test]
fn journal_retention_policy_prunes_by_age_and_count_and_supports_unlimited() {
    let scratch = TestDir::new("journal-retention");
    let dir = scratch.path().to_path_buf();
    let now = now_ms();
    let hour = 3_600_000u64;

    // Unlimited age (0) keeps turns from 10 days ago.
    let journal = ConversationJournal::open_with_retention(&dir, 0, 10);
    journal.append(synthetic_turn("old", now.saturating_sub(240 * hour)));
    journal.append(synthetic_turn("mid", now.saturating_sub(12 * hour)));
    journal.append(synthetic_turn("fresh", now.saturating_sub(hour)));
    assert_eq!(journal.list().len(), 3);

    // Tighten retention to 24 h -> drops the 10-day-old turn immediately & persists to disk.
    let pruned = journal.configure(24, 10);
    assert_eq!(pruned, 1);
    let ids: Vec<_> = journal.list().into_iter().map(|t| t.conversation_id).collect();
    assert_eq!(ids, vec!["mid", "fresh"]);

    // Tighten max_turns to 1 -> drops "mid", keeps only "fresh".
    let pruned_cap = journal.configure(24, 1);
    assert_eq!(pruned_cap, 1);
    let reopened = ConversationJournal::open_with_retention(&dir, 24, 1);
    assert_eq!(reopened.list().len(), 1);
    assert_eq!(reopened.list()[0].conversation_id, "fresh");

    // Setting max_turns = 0 clears existing entries and disables recording new ones.
    assert_eq!(reopened.configure(24, 0), 1);
    reopened.append(synthetic_turn("ignored", now));
    assert!(reopened.list().is_empty());
}

#[test]
fn journal_delete_matching_supports_age_range_and_all() {
    let scratch = TestDir::new("journal-delete-matching");
    let dir = scratch.path().to_path_buf();
    let now = now_ms();
    let hour = 3_600_000u64;

    let journal = ConversationJournal::open_with_retention(&dir, 0, 50);
    journal.append(synthetic_turn("t1", now.saturating_sub(100 * hour)));
    journal.append(synthetic_turn("t2", now.saturating_sub(10 * hour)));
    journal.append(synthetic_turn("t3", now.saturating_sub(2 * hour)));
    journal.append(synthetic_turn("t4", now.saturating_sub(10 * 60_000)));

    // Empty filter is refused to avoid accidental wipes.
    assert!(journal.delete_matching_at(now, false, None, None, None).is_err());
    assert!(journal.delete_matching_at(now, false, None, Some(now), Some(now - 1000)).is_err());

    // Delete older than 24 h -> removes t1.
    let (deleted, remaining) = journal.delete_matching_at(now, false, Some(24.0), None, None).unwrap();
    assert_eq!((deleted, remaining), (1, 3));

    // Delete custom range [now - 12h, now - 1h] -> removes t2 and t3, keeps t4.
    let (deleted, remaining) =
        journal.delete_matching_at(now, false, None, Some(now.saturating_sub(12 * hour)), Some(now.saturating_sub(hour))).unwrap();
    assert_eq!((deleted, remaining), (2, 1));
    assert_eq!(journal.list()[0].conversation_id, "t4");

    // Delete all -> removes t4 and persists empty journal.
    let (deleted, remaining) = journal.delete_matching_at(now, true, None, None, None).unwrap();
    assert_eq!((deleted, remaining), (1, 0));
    let reopened = ConversationJournal::open_with_retention(&dir, 0, 50);
    assert!(reopened.list().is_empty());
}
