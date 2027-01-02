use klar_nlu::home::default_home;
use klar_nlu::nlu;
use klar_nlu::session::Session;
use klar_nlu::types::{Intent, ParseDecision, Settings};

fn plan_names(outcome: &klar_nlu::types::ParseOutcome) -> Vec<String> {
    outcome.plan.as_ref().map(|plan| plan.steps.iter().map(|step| step.intent.name.clone()).collect()).unwrap_or_default()
}

fn de_en() -> Settings {
    Settings { languages: vec!["de".into(), "en".into()], ..Settings::default() }
}

#[test]
fn mid_sentence_ist_and_ein_do_not_replay_last_light() {
    let home = default_home();
    let mut session = Session::new();
    session.preferred_area = Some("wohnzimmer".into());
    session.remember(&Intent::new("HassTurnOff").with("entity_id", "light.wohnzimmer"));

    let text = "Habe ich jetzt nicht mehr ihre Arbeit da hinten gemacht, wieder? Okay, da ist extra das Tat und ein bisschen verschwunden, dass sie da hinschweissen könnte.";
    let outcome = nlu::parse(text, &home, &mut session, &[], &de_en());
    assert!(
        !matches!(outcome.decision, ParseDecision::Execute),
        "expected reject/chat, got decision={:?} names={:?}",
        outcome.decision,
        plan_names(&outcome)
    );
    assert!(plan_names(&outcome).is_empty(), "expected no plan, got {:?}", plan_names(&outcome));
}

#[test]
fn explicit_status_still_replays_last_light() {
    let home = default_home();
    let mut session = Session::new();
    session.remember(&Intent::new("HassTurnOn").with("entity_id", "light.wohnzimmer"));
    let outcome = nlu::parse("wie ist der Status", &home, &mut session, &[], &de_en());
    assert!(matches!(outcome.decision, ParseDecision::Execute), "{:#?}", outcome);
    assert!(plan_names(&outcome).iter().any(|name| name == "HassGetState"), "{:#?}", outcome);
}

#[test]
fn ist_das_licht_an_still_works() {
    let home = default_home();
    let mut session = Session::new();
    let outcome = nlu::parse("Ist das Licht im Wohnzimmer an", &home, &mut session, &[], &de_en());
    assert!(plan_names(&outcome).iter().any(|name| name == "HassGetState"), "{:#?}", outcome);
}

#[test]
fn trailing_ein_still_turns_light_on() {
    let home = default_home();
    let mut session = Session::new();
    let outcome = nlu::parse("Wohnzimmerlicht ein", &home, &mut session, &[], &de_en());
    assert!(plan_names(&outcome).iter().any(|name| name == "HassTurnOn"), "{:#?}", outcome);
}

#[test]
fn schalte_ein_still_works() {
    let home = default_home();
    let mut session = Session::new();
    let outcome = nlu::parse("schalte das Licht im Wohnzimmer ein", &home, &mut session, &[], &de_en());
    assert!(plan_names(&outcome).iter().any(|name| name == "HassTurnOn"), "{:#?}", outcome);
}

#[test]
fn alle_lichter_an_ausser_stays_turn_on_with_merged_packs() {
    let home = klar_nlu::home::load_home_config(std::path::Path::new("tests/datasets/wohnung_mittel/home_config.yaml")).expect("home");
    let mut session = Session::new();
    let outcome = nlu::parse("Alle Lichter an außer der Kugel", &home, &mut session, &[], &de_en());
    assert!(
        plan_names(&outcome).iter().any(|name| name == "HassTurnOn"),
        "expected TurnOn under de+en catalog merge, got {:?}",
        plan_names(&outcome)
    );
}

#[test]
fn multi_ist_flur_an_keeps_get_state() {
    let home = klar_nlu::home::load_home_config(std::path::Path::new("tests/datasets/wohnung_mittel/home_config.yaml")).expect("home");
    let mut session = Session::new();
    let outcome = nlu::parse("Mach die Lichter in der Küche an und Ist Flur an", &home, &mut session, &[], &de_en());
    let names = plan_names(&outcome);
    assert!(names.iter().any(|name| name == "HassTurnOn"), "{names:?}");
    assert!(names.iter().any(|name| name == "HassGetState"), "{names:?}");
}

#[test]
fn bare_interrogative_aber_was_does_not_replay_room_get_state() {
    let home = default_home();
    for phrase in
        ["Aber was?", "Was?", "Ach was?", "Und was?", "Und jetzt?", "Und jetzt.", "Und nun?", "And now?", "Auch.", "But what?", "Why?"]
    {
        let mut session = Session::new();
        session.preferred_area = Some("wohnzimmer".into());
        session.remember(&Intent::new("HassGetState").with("area", "wohnzimmer"));
        let outcome = nlu::parse(phrase, &home, &mut session, &[], &de_en());
        assert!(
            !matches!(outcome.decision, ParseDecision::Execute),
            "{phrase} must never replay HassGetState, got decision={:?} names={:?}",
            outcome.decision,
            plan_names(&outcome)
        );
        assert!(plan_names(&outcome).is_empty(), "{phrase}: {:?}", plan_names(&outcome));
    }
}

#[test]
fn percent_followup_after_heating_never_sets_thermostat_to_fifty_degrees() {
    let home = default_home();
    for phrase in ["50%.", "50 Prozent", "50 percent"] {
        let mut session = Session::new();
        session.preferred_area = Some("wohnzimmer".into());
        session.remember(&Intent::new("HassClimateSetTemperature").with("entity_id", "climate.wohnzimmer").with("temperature", "22"));
        let outcome = nlu::parse(phrase, &home, &mut session, &[], &de_en());
        assert!(
            !plan_names(&outcome).iter().any(|n| n == "HassClimateSetTemperature"),
            "{phrase} must never become 50°C climate setpoint: {outcome:#?}"
        );
    }
}

#[test]
fn story_request_with_room_alias_word_lounge_stays_chat_not_room_status() {
    let mut home = default_home();
    if let Some(area) = home.areas.iter_mut().find(|a| a.area_id == "wohnzimmer") {
        area.aliases.push("lounge".into());
    }
    let mut session = Session::new();
    session.preferred_area = Some("wohnzimmer".into());
    let outcome = nlu::parse("Erzähle eine sehr lounge Geschichte.", &home, &mut session, &[], &de_en());
    assert!(
        matches!(outcome.decision, ParseDecision::Chat),
        "story ask mentioning room alias 'lounge' must route to Chat, got: {outcome:#?}"
    );
}

#[test]
fn light_color_query_glued_color_and_light_warmer_cooler_route_to_light_never_heating() {
    let home = default_home();
    let mut session = Session::new();
    session.preferred_area = Some("wohnzimmer".into());

    // 1. "Welche Farbe ist im Wohnzimmer eingestellt?" must scope to domain=light (not full room dump).
    let color_q = nlu::parse("Welche Farbe ist im Wohnzimmer eingestellt?", &home, &mut session, &[], &de_en());
    assert!(matches!(color_q.decision, ParseDecision::Execute), "{color_q:#?}");
    let step = &color_q.plan.as_ref().unwrap().steps[0].intent;
    assert_eq!(step.name, "HassGetState");
    assert_eq!(step.slot("domain"), Some("light"), "color query must target domain=light: {step:?}");

    // 2. Glued ASR "Lichtorange." must split and execute HassLightSet(color=orange).
    let glued = nlu::parse("Lichtorange.", &home, &mut session, &[], &de_en());
    assert!(matches!(glued.decision, ParseDecision::Execute), "{glued:#?}");
    let gstep = &glued.plan.as_ref().unwrap().steps[0].intent;
    assert_eq!(gstep.name, "HassLightSet");
    assert_eq!(gstep.slot("color"), Some("orange"));

    // 3. "Licht wärmer" / "Licht kälter" must adjust light color temperature, NEVER climate heating.
    for (phrase, expected_color) in [
        ("Licht wärmer", "warmwhite"),
        ("Mach das Licht wärmer", "warmwhite"),
        ("Make the light warmer", "warmwhite"),
        ("Licht kälter", "coolwhite"),
        ("Make the light cooler", "coolwhite"),
    ] {
        let out = nlu::parse(phrase, &home, &mut session, &[], &de_en());
        assert!(matches!(out.decision, ParseDecision::Execute), "{phrase}: {out:#?}");
        let s = &out.plan.as_ref().unwrap().steps[0].intent;
        assert_eq!(s.name, "HassLightSet", "{phrase} must be HassLightSet, not {s:?}");
        assert_eq!(s.slot("color"), Some(expected_color), "{phrase}: {s:?}");
    }

    // 4. "Heizung wärmer" stays HassClimateSetTemperature and never responds with GetState ("Ich schaue nach").
    let heat = nlu::parse("Heizung wärmer", &home, &mut session, &[], &de_en());
    assert!(matches!(heat.decision, ParseDecision::Execute), "{heat:#?}");
    assert_eq!(heat.plan.as_ref().unwrap().steps[0].intent.name, "HassClimateSetTemperature");
    assert!(!heat.speech.to_lowercase().contains("schaue nach"), "unexpected GetState speech: {}", heat.speech);
}
