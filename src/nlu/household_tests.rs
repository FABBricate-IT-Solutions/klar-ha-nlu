use super::*;
use crate::home::default_home;
use crate::lang::catalog_for;
use crate::nlu::context::ParseContext;
use crate::session::{LastHeard, Session};
use crate::types::{CustomSentence, EntityRec, ParseDecision, Settings};
use std::collections::HashMap;

fn ctx<'a>(text: &'a str, home: &'a crate::types::HomeGraph, session: &'a Session, custom: &'a [CustomSentence]) -> ParseContext<'a> {
    let settings = Box::leak(Box::new(Settings::pinned("de")));
    let catalog = catalog_for(&["de".into()]);
    ParseContext::new(text, home, session, custom, settings, catalog)
}

#[test]
fn inverts_on_off_and_skips_queries() {
    assert_eq!(invert_intent(&Intent::new("HassTurnOn").with("entity_id", "light.a")).unwrap().name, "HassTurnOff");
    assert_eq!(invert_intent(&Intent::new("HassTurnOff").with("entity_id", "light.a")).unwrap().name, "HassTurnOn");
    assert_eq!(invert_intent(&Intent::new("HassOpenCover").with("entity_id", "cover.a")).unwrap().name, "HassCloseCover");
    assert_eq!(invert_intent(&Intent::new("HassLock").with("entity_id", "lock.a")).unwrap().name, "HassUnlock");
    assert!(invert_intent(&Intent::new("HassGetState").with("entity_id", "lock.a")).is_none());
    assert!(invert_intent(&Intent::new("HassLightSet").with("entity_id", "light.a").with("brightness", "30")).is_none());
    assert!(invert_intent(&Intent::new("HassSetPosition").with("entity_id", "cover.a").with("position", "40")).is_none());
    let restored =
        invert_intent(&Intent::new("HassLightSet").with("entity_id", "light.a").with("brightness", "30").with("prior_brightness", "80"))
            .unwrap();
    assert_eq!(restored.slot("brightness"), Some("80"));
}

#[test]
fn teach_needs_last_device() {
    let home = default_home();
    let session = Session::new();
    let custom = Vec::new();
    let context = ctx("nenn das Leselampe", &home, &session, &custom);
    let draft = route(&context, &["nenn".into(), "das".into(), "leselampe".into()]).expect("teach");
    assert!(matches!(draft.decision, ParseDecision::Reject { .. }));
}

#[test]
fn teach_writes_alias_on_last_entity() {
    let home = default_home();
    let mut session = Session::new();
    session.remember(&Intent::new("HassTurnOn").with("entity_id", "light.wohnzimmer"));
    let custom = Vec::new();
    let context = ctx("nenn das Leselampe", &home, &session, &custom);
    let draft = route(&context, &["nenn".into(), "das".into(), "leselampe".into()]).expect("teach");
    assert!(matches!(draft.decision, ParseDecision::Chat));
    assert_eq!(draft.commit.teach.as_ref().map(|(id, alias)| (id.as_str(), alias.as_str())), Some(("light.wohnzimmer", "leselampe")));
}

#[test]
fn a_taught_name_keeps_its_spelling() {
    let name = |words: &[&str]| join_name(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
    assert_eq!(name(&["客", "厅", "灯"]), "客厅灯");
    assert_eq!(name(&["lese", "lampe"]), "lese lampe");
    assert_eq!(name(&["거실", "조명"]), "거실 조명");
}

#[test]
fn explain_uses_last_heard() {
    let home = default_home();
    let mut session = Session::new();
    session.last_heard = Some(LastHeard {
        text: "Licht an".into(),
        decision: "execute".into(),
        speech: "an".into(),
        reason: None,
        area: Some("kueche".into()),
        names: vec!["HassTurnOn".into()],
        trigger_word: Some("an".into()),
    });
    let custom = Vec::new();
    let context = ctx("was hast du gehört", &home, &session, &custom);
    let draft = route(&context, &["was".into(), "hast".into(), "du".into(), "gehoert".into()]).expect("explain");
    assert!(draft.speech.contains("Licht an"));
    assert!(draft.speech.contains("kueche"));
    assert!(draft.speech.contains("an"));
}

#[test]
fn weather_without_entity_is_spoken() {
    let home = default_home();
    let session = Session::new();
    let custom = Vec::new();
    let context = ctx("Wie ist das Wetter", &home, &session, &custom);
    let draft = route(&context, &["wie".into(), "ist".into(), "das".into(), "wetter".into()]).expect("weather");
    assert!(matches!(draft.decision, ParseDecision::Chat));
}

#[test]
fn climate_room_query_is_not_forecast() {
    let mut home = default_home();
    home.areas.push(crate::types::AreaRec { area_id: "salon".into(), name: "salon".into(), floor_id: None, aliases: vec!["salon".into()] });
    home.entities.push(EntityRec {
        entity_id: "weather.home".into(),
        name: "Home".into(),
        domain: "weather".into(),
        platform: None,
        area: None,
        aliases: Vec::new(),
        tags: Vec::new(),
    });
    home.entities.push(EntityRec {
        entity_id: "climate.salon".into(),
        name: "clim salon".into(),
        domain: "climate".into(),
        platform: None,
        area: Some("salon".into()),
        aliases: vec!["clim".into()],
        tags: Vec::new(),
    });
    let session = Session::new();
    let custom = Vec::new();
    let settings = Box::leak(Box::new(Settings::pinned("fr")));
    let catalog = catalog_for(&["fr".into()]);
    let context = ParseContext::new("quel clim salon", &home, &session, &custom, settings, catalog);
    assert!(route(&context, &["quel".into(), "clim".into(), "salon".into()]).is_none());
}

#[test]
fn weather_binds_weather_entity() {
    let mut home = default_home();
    home.entities.push(EntityRec {
        entity_id: "weather.home".into(),
        name: "Home".into(),
        domain: "weather".into(),
        platform: None,
        area: None,
        aliases: Vec::new(),
        tags: Vec::new(),
    });
    let session = Session::new();
    let custom = Vec::new();
    let context = ctx("Wie ist das Wetter", &home, &session, &custom);
    let draft = route(&context, &["wie".into(), "ist".into(), "das".into(), "wetter".into()]).expect("weather");
    assert!(matches!(draft.decision, ParseDecision::Execute));
    assert_eq!(draft.plan.as_ref().unwrap().intents()[0].slot("entity_id"), Some("weather.home"));
    assert_eq!(draft.plan.as_ref().unwrap().intents()[0].slot("weather_ask"), Some("now"));
}

#[test]
fn weather_tomorrow_is_still_forecast() {
    let mut home = default_home();
    home.entities.push(EntityRec {
        entity_id: "weather.home".into(),
        name: "Home".into(),
        domain: "weather".into(),
        platform: None,
        area: None,
        aliases: Vec::new(),
        tags: Vec::new(),
    });
    let session = Session::new();
    let custom = Vec::new();
    let context = ctx("Wie wird das Wetter morgen", &home, &session, &custom);
    let draft = route(&context, &["wie".into(), "wird".into(), "das".into(), "wetter".into(), "morgen".into()]).expect("weather");
    assert!(matches!(draft.decision, ParseDecision::Execute));
    assert_eq!(draft.plan.as_ref().unwrap().intents()[0].name, "HassGetState");
    assert_eq!(draft.plan.as_ref().unwrap().intents()[0].slot("entity_id"), Some("weather.home"));
    assert_eq!(draft.plan.as_ref().unwrap().intents()[0].slot("weather_ask"), Some("tomorrow"));
}

#[test]
fn routine_beats_greeting() {
    let home = default_home();
    let session = Session::new();
    let custom = vec![CustomSentence {
        phrase: "Gute Nacht".into(),
        intent: "HassTurnOn".into(),
        slots: HashMap::from([("entity_id".into(), "script.good_night".into())]),
    }];
    let context = ctx("Gute Nacht", &home, &session, &custom);
    let draft = route(&context, &["gute".into(), "nacht".into()]).expect("routine");
    assert!(matches!(draft.decision, ParseDecision::Execute));
    assert_eq!(draft.plan.as_ref().unwrap().intents()[0].slot("entity_id"), Some("script.good_night"));
}

#[test]
fn clock_does_not_steal_timer() {
    let home = default_home();
    let session = Session::new();
    let custom = Vec::new();
    let context = ctx("Timer eine Minute", &home, &session, &custom);
    assert!(route(&context, &["timer".into(), "eine".into(), "minute".into()]).is_none());
}

#[test]
fn clock_formats_in_home_assistant_zone() {
    let home = default_home();
    let session = Session::new();
    let custom = Vec::new();
    let settings = Box::leak(Box::new(Settings { time_zone: "America/New_York".into(), ..Settings::pinned("en") }));
    let catalog = catalog_for(&["en".into()]);
    let context = ParseContext::new("what time is it", &home, &session, &custom, settings, catalog);
    let spoken = spoken_clock(&context);
    assert!(spoken.starts_with("It is "), "{spoken}");
    assert_eq!(spoken.matches(':').count(), 1, "{spoken}");
    assert!(!spoken.contains("sekunde"));
}

#[test]
fn calendar_query_is_not_forecast() {
    let mut home = default_home();
    home.entities.push(EntityRec {
        entity_id: "weather.home".into(),
        name: "Home".into(),
        domain: "weather".into(),
        platform: None,
        area: None,
        aliases: Vec::new(),
        tags: Vec::new(),
    });
    let session = Session::new();
    let custom = Vec::new();
    let settings = Box::leak(Box::new(Settings::pinned("en")));
    let catalog = catalog_for(&["en".into()]);
    let context = ParseContext::new("What's on my calendar tomorrow?", &home, &session, &custom, settings, catalog);
    assert!(
        route(&context, &["what".into(), "on".into(), "calendar".into(), "tomorrow".into()]).is_none(),
        "calendar query must not become household weather"
    );
}

#[test]
fn german_calendar_query_is_not_forecast() {
    let mut home = default_home();
    home.entities.push(EntityRec {
        entity_id: "weather.home".into(),
        name: "Zuhause".into(),
        domain: "weather".into(),
        platform: None,
        aliases: Vec::new(),
        tags: Vec::new(),
        area: None,
    });
    let session = Session::new();
    let custom = Vec::new();
    let settings = Box::leak(Box::new(Settings::pinned("de")));
    let catalog = catalog_for(&["de".into()]);
    let context = ParseContext::new("Was steht morgen im Kalender?", &home, &session, &custom, settings, catalog);
    assert!(
        route(&context, &["was".into(), "steht".into(), "morgen".into(), "im".into(), "kalender".into()]).is_none(),
        "German calendar query must not become household weather"
    );
}

#[test]
fn english_weather_keeps_apostrophe() {
    let home = default_home();
    let session = Session::new();
    let custom = Vec::new();
    let settings = Box::leak(Box::new(Settings::pinned("en")));
    let catalog = catalog_for(&["en".into()]);
    let context = ParseContext::new("What's the weather?", &home, &session, &custom, settings, catalog);
    let draft = route(&context, &["what".into(), "s".into(), "the".into(), "weather".into()]).expect("weather");
    assert!(matches!(draft.decision, ParseDecision::Chat | ParseDecision::Execute), "{:?}", draft.decision);
}

#[test]
fn outdoor_temperature_binds_weather_not_climate() {
    let mut home = default_home();
    home.entities.push(EntityRec {
        entity_id: "weather.home".into(),
        name: "Home".into(),
        domain: "weather".into(),
        platform: None,
        area: None,
        aliases: Vec::new(),
        tags: Vec::new(),
    });
    home.entities.push(EntityRec {
        entity_id: "climate.thermostat".into(),
        name: "Thermostat".into(),
        domain: "climate".into(),
        platform: None,
        area: None,
        aliases: Vec::new(),
        tags: Vec::new(),
    });
    let session = Session::new();
    let custom = Vec::new();
    let settings = Box::leak(Box::new(Settings::pinned("en")));
    let catalog = catalog_for(&["en".into()]);
    let context = ParseContext::new("What's the temperature outside?", &home, &session, &custom, settings, catalog);
    let draft = route(&context, &["what".into(), "s".into(), "the".into(), "temperature".into(), "outside".into()]).expect("outdoor temp");
    assert!(matches!(draft.decision, ParseDecision::Execute), "{:?}", draft.decision);
    let intent = &draft.plan.as_ref().unwrap().intents()[0];
    assert_eq!(intent.name, "HassGetState");
    assert_eq!(intent.slot("entity_id"), Some("weather.home"));
    assert_eq!(intent.slot("domain"), Some("weather"));
}

#[test]
fn french_clock_and_weather_phrases() {
    let home = default_home();
    let session = Session::new();
    let custom = Vec::new();
    let settings = Box::leak(Box::new(Settings::pinned("fr")));
    let catalog = catalog_for(&["fr".into()]);
    for text in ["Quelle heure est-il ?", "il est quelle heure", "tu as l'heure", "quel temps fait-il"] {
        let context = ParseContext::new(text, &home, &session, &custom, settings, catalog.clone());
        assert!(route(&context, &crate::parse::normalize::tokenize(text)).is_some(), "{text}");
    }
    let text = "quel minuteur";
    let context = ParseContext::new(text, &home, &session, &custom, settings, catalog.clone());
    assert!(route(&context, &crate::parse::normalize::tokenize(text)).is_none(), "{text}");
}

#[test]
fn speaker_identity_queries_report_active_speaker_or_unknown() {
    let home = default_home();
    let custom = Vec::new();
    let settings_de = Box::leak(Box::new(Settings::pinned("de")));
    let catalog_de = catalog_for(&["de".into()]);
    let _bind_de = crate::lang::bind_speech(crate::lang::LangId::from_code("de").expect("de"));

    let mut session = Session::new();
    session.active_speaker = Some(crate::session::ActiveSpeaker {
        id: Some("p1".into()),
        name: "lars".into(),
        score: Some(0.52),
        satellite_name: "Wohnzimmer".into(),
        person_entity: Some("person.lars".into()),
        calendar: None,
        todo_list: None,
        playlist: None,
    });
    for q in ["Wer bin ich?", "Erkennst du meine Stimme?", "Wie heiße ich?", "Wer spricht hier?"] {
        let context = ParseContext::new(q, &home, &session, &custom, settings_de, catalog_de.clone());
        let draft = route(&context, &crate::parse::normalize::tokenize(q)).expect(q);
        assert!(matches!(draft.decision, ParseDecision::Chat));
        assert_eq!(draft.speech, "Du bist lars.", "{q}");
    }

    session.active_speaker = None;
    let context = ParseContext::new("Wer bin ich?", &home, &session, &custom, settings_de, catalog_de);
    let draft = route(&context, &crate::parse::normalize::tokenize("Wer bin ich?")).expect("unknown de");
    assert!(matches!(draft.decision, ParseDecision::Chat));
    assert_eq!(draft.speech, "Ich habe gerade keine bekannte Stimme erkannt.");

    let settings_en = Box::leak(Box::new(Settings::pinned("en")));
    let catalog_en = catalog_for(&["en".into()]);
    let _bind_en = crate::lang::bind_speech(crate::lang::LangId::from_code("en").expect("en"));
    session.active_speaker = Some(crate::session::ActiveSpeaker {
        id: Some("p1".into()),
        name: "Lars".into(),
        score: Some(0.61),
        satellite_name: "Living Room".into(),
        person_entity: None,
        calendar: None,
        todo_list: None,
        playlist: None,
    });
    let context = ParseContext::new("Who am I?", &home, &session, &custom, settings_en, catalog_en);
    let draft = route(&context, &crate::parse::normalize::tokenize("Who am I?")).expect("known en");
    assert!(matches!(draft.decision, ParseDecision::Chat));
    assert_eq!(draft.speech, "You are Lars.");
}
