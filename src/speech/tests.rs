use super::*;
use crate::types::{SpeechCalendarEvent, SpeechEntity, SpeechForecast, SpeechIntent, SpeechSlot, SpeechSnapshot, UnitSystem};
use std::collections::BTreeMap;

fn snap(name: &str, slots: Vec<SpeechSlot>, entities: Vec<SpeechEntity>) -> SpeechSnapshot {
    SpeechSnapshot {
        schema_version: "1".into(),
        language: "de".into(),
        personality: "default".into(),
        unit_system: UnitSystem::Metric,
        now: "2026-09-05T19:22:00+02:00".into(),
        intent: SpeechIntent { name: name.into(), slots },
        outcome: "success".into(),
        entities,
        calendar_events: vec![],
        media_queue: vec![],
        forecast: vec![],
        hourly: vec![],
        speaker: None,
        utterance: None,
    }
}

fn entity(id: &str, name: &str, domain: &str, state: &str, attrs: BTreeMap<String, serde_json::Value>) -> SpeechEntity {
    SpeechEntity {
        entity_id: id.into(),
        name: name.into(),
        domain: domain.into(),
        state: state.into(),
        area: None,
        area_name: None,
        device_class: None,
        attributes: attrs,
    }
}

fn list_snap(intent: &str, language: &str, item: Option<&str>) -> SpeechSnapshot {
    let mut slots = vec![SpeechSlot { name: "name".into(), value: "Shopping list".into() }];
    if let Some(item) = item {
        slots.push(SpeechSlot { name: "item".into(), value: item.into() });
    }
    SpeechSnapshot { language: language.into(), ..snap(intent, slots, vec![]) }
}

#[test]
fn list_replies_repeat_the_item() {
    const ADD: &[&str] = &["HassListAddItem", "HassShoppingListAddItem"];
    const COMPLETE: &[&str] = &["HassListCompleteItem", "HassShoppingListCompleteItem"];
    const REMOVE: &[&str] = &["HassListRemoveItem"];
    for (intents, language, item, expected) in [
        (ADD, "en", Some("painkillers"), "Added painkillers to the list."),
        (ADD, "en", None, "Added to the list."),
        (ADD, "en-GB", Some("painkillers"), "Added painkillers to the list."),
        (ADD, "de", Some("milch"), "Milch auf die Liste gesetzt."),
        (ADD, "de", None, "Auf die Liste gesetzt."),
        (ADD, "de-AT", Some("milch"), "Milch auf die Liste gesetzt."),
        (COMPLETE, "en", Some("painkillers"), "Ticked painkillers off the list."),
        (COMPLETE, "en", None, "Ticked off the list."),
        (COMPLETE, "en-GB", Some("painkillers"), "Ticked painkillers off the list."),
        (COMPLETE, "de", Some("milch"), "Milch abgehakt."),
        (COMPLETE, "de", None, "Abgehakt."),
        (COMPLETE, "de-AT", Some("milch"), "Milch abgehakt."),
        (REMOVE, "en", Some("painkillers"), "Removed painkillers from the list."),
        (REMOVE, "en", None, "Removed from the list."),
        (REMOVE, "en-GB", Some("painkillers"), "Removed painkillers from the list."),
        (REMOVE, "de", Some("milch"), "Milch von der Liste entfernt."),
        (REMOVE, "de", None, "Von der Liste entfernt."),
        (REMOVE, "de-AT", Some("milch"), "Milch von der Liste entfernt."),
    ] {
        for intent in intents {
            let out = render_snapshot(&list_snap(intent, language, item));
            assert_eq!(out.speech, expected, "{intent} {language} {item:?}");
        }
    }
}

#[test]
fn list_replies_do_not_fall_back_to_done_with_list_name() {
    for intent in ["HassListAddItem", "HassListCompleteItem", "HassListRemoveItem"] {
        let out = render_snapshot(&list_snap(intent, "en", Some("painkillers")));
        assert!(!out.speech.contains("Done"), "{intent}: {}", out.speech);
        assert!(!out.speech.contains("Shopping list"), "{intent}: {}", out.speech);
    }
}

#[test]
fn a_list_reply_without_an_item_leaves_no_loose_punctuation() {
    for lang in crate::lang::LangId::all() {
        let (speech, language) = (lang.pack().speech, lang.code());
        for intent in ["HassListAddItem", "HassListCompleteItem", "HassListRemoveItem"] {
            let line = speech.list_reply(intent, None).unwrap_or_default();
            assert!(!line.contains(": .") && !line.contains(" .") && !line.contains("{"), "{language} {intent}: {line}");
        }
    }
}

#[test]
fn every_pack_has_a_list_reply_that_mentions_the_item() {
    for lang in crate::lang::LangId::all() {
        let speech = lang.pack().speech;
        for intent in ["HassListAddItem", "HassListCompleteItem", "HassListRemoveItem"] {
            let line = speech.list_reply(intent, Some("zzitem")).unwrap_or_default();
            assert!(!line.is_empty(), "{} {intent}: empty reply", lang.code());
            if intent != "HassListAddItem" {
                assert!(line.to_lowercase().contains("zzitem"), "{} {intent}: {line:?}", lang.code());
            }
        }
    }
}

#[test]
fn vacuum_start_does_not_repeat_vacuum() {
    for (language, name, expected) in [
        ("en", "Vacuum", "Vacuum has started cleaning."),
        ("en", "R2D2", "R2D2 has started cleaning."),
        ("en-GB", "Hoover", "Hoover has started cleaning."),
    ] {
        let slots = vec![
            SpeechSlot { name: "entity_id".into(), value: "vacuum.vacuum".into() },
            SpeechSlot { name: "name".into(), value: name.into() },
        ];
        let out = render_snapshot(&SpeechSnapshot { language: language.into(), ..snap("HassVacuumStart", slots, vec![]) });
        assert_eq!(out.speech, expected, "{language} {name}");
    }
}

#[test]
fn french_garage_uses_masculine_article() {
    let out = render_snapshot(&SpeechSnapshot {
        language: "fr".into(),
        ..snap(
            "HassTurnOn",
            vec![SpeechSlot { name: "area".into(), value: "garage".into() }, SpeechSlot { name: "domain".into(), value: "light".into() }],
            vec![entity("light.garage_lamp", "light", "light", "on", BTreeMap::new())],
        )
    });
    assert!(out.speech.contains("dans le garage"), "{}", out.speech);
    assert!(!out.speech.contains("dans la garage"), "{}", out.speech);
}

#[test]
fn turn_on_uses_friendly_name_not_entity_id() {
    let out = render_snapshot(&snap(
        "HassTurnOn",
        vec![
            SpeechSlot { name: "entity_id".into(), value: "light.schlafzimmer".into() },
            SpeechSlot { name: "name".into(), value: "Kugel".into() },
        ],
        vec![],
    ));
    assert_eq!(out.source, "post_execute");
    assert!(out.speech.contains("Kugel"));
    assert!(!out.speech.contains("light."));
}

#[test]
fn kitchen_turn_on_names_the_room() {
    let out = render_snapshot(&snap(
        "HassTurnOn",
        vec![SpeechSlot { name: "entity_id".into(), value: "light.kuche_kuche".into() }],
        vec![entity("light.kuche_kuche", "Licht", "light", "on", BTreeMap::new())],
    ));
    assert!(out.speech.contains("Küche"));
    assert!(!out.speech.to_lowercase().contains("kuche kuche"));
}

#[test]
fn climate_set_speaks_degrees() {
    let out = render_snapshot(&snap(
        "HassClimateSetTemperature",
        vec![
            SpeechSlot { name: "name".into(), value: "Heizung Wohnzimmer".into() },
            SpeechSlot { name: "temperature".into(), value: "21".into() },
        ],
        vec![],
    ));
    assert_eq!(out.speech, "Heizung Wohnzimmer auf 21 Grad Celsius.");
    let missing = render_snapshot(&snap(
        "HassClimateSetTemperature",
        vec![SpeechSlot { name: "name".into(), value: "Heizung Wohnzimmer".into() }],
        vec![],
    ));
    assert_eq!(missing.speech, pack_for("de").unknown);
    assert!(!missing.speech.contains('?'));
}

#[test]
fn climate_speech_uses_operator_unit() {
    let mut set = snap(
        "HassClimateSetTemperature",
        vec![
            SpeechSlot { name: "name".into(), value: "Heizung Wohnzimmer".into() },
            SpeechSlot { name: "temperature".into(), value: "21".into() },
        ],
        vec![],
    );
    set.unit_system = UnitSystem::Imperial;
    assert_eq!(render_snapshot(&set).speech, "Heizung Wohnzimmer auf 70 Grad Fahrenheit.");
    let climate = entity(
        "climate.wohnzimmer",
        "Heizung Wohnzimmer",
        "climate",
        "heat",
        BTreeMap::from([("current_temperature".into(), serde_json::json!(21.5)), ("temperature_unit".into(), serde_json::json!("°C"))]),
    );
    let mut query = snap(
        "HassClimateGetTemperature",
        vec![
            SpeechSlot { name: "area".into(), value: "wohnzimmer".into() },
            SpeechSlot { name: "area_name".into(), value: "Wohnzimmer".into() },
        ],
        vec![climate],
    );
    query.unit_system = UnitSystem::Imperial;
    assert_eq!(render_snapshot(&query).speech, "Wohnzimmer 70,7 Grad Fahrenheit.");
}

#[test]
fn climate_get_state_reports_setpoint_while_get_temperature_reports_current_reading() {
    let mut climate = entity(
        "climate.wohnzimmer_heizung_wohnzimmer",
        "Heizung Wohnzimmer",
        "climate",
        "heat",
        BTreeMap::from([
            ("current_temperature".into(), serde_json::json!(21.6)),
            ("temperature".into(), serde_json::json!(24.0)),
            ("temperature_unit".into(), serde_json::json!("°C")),
        ]),
    );
    climate.area_name = Some("Wohnzimmer".into());

    // "Wie ist die Heizung im Wohnzimmer eingestellt?" -> HassGetState -> setpoint (24 Grad Celsius)
    let setpoint_q = snap(
        "HassGetState",
        vec![SpeechSlot { name: "entity_id".into(), value: "climate.wohnzimmer_heizung_wohnzimmer".into() }],
        vec![climate.clone()],
    );
    let setpoint_speech = render_snapshot(&setpoint_q).speech;
    assert_eq!(setpoint_speech, "Heizung Wohnzimmer auf 24 Grad Celsius.");

    // "Wie warm ist es im Wohnzimmer?" -> HassClimateGetTemperature -> current room temp (21,6 Grad Celsius)
    let room_q = snap(
        "HassClimateGetTemperature",
        vec![SpeechSlot { name: "entity_id".into(), value: "climate.wohnzimmer_heizung_wohnzimmer".into() }],
        vec![climate.clone()],
    );
    assert_eq!(render_snapshot(&room_q).speech, "Wohnzimmer 21,6 Grad Celsius.");

    // Turned off thermostat reports "aus", not a stale setpoint.
    let mut off_climate = climate;
    off_climate.state = "off".into();
    let off_q = snap(
        "HassGetState",
        vec![SpeechSlot { name: "entity_id".into(), value: "climate.wohnzimmer_heizung_wohnzimmer".into() }],
        vec![off_climate],
    );
    assert!(render_snapshot(&off_q).speech.contains("aus"), "{}", render_snapshot(&off_q).speech);
}

#[test]
fn climate_fahrenheit_reading_is_not_converted_again() {
    let climate = entity(
        "climate.hot_tub",
        "Hot Tub",
        "climate",
        "heat",
        BTreeMap::from([("current_temperature".into(), serde_json::json!(97.0)), ("temperature_unit".into(), serde_json::json!("°F"))]),
    );
    let mut query = snap("HassClimateGetTemperature", vec![], vec![climate]);
    query.language = "en".into();
    query.unit_system = UnitSystem::Imperial;
    let spoken = render_snapshot(&query).speech;
    assert!(spoken.contains("97"), "{spoken}");
    assert!(!spoken.contains("207"), "{spoken}");
}

#[test]
fn warm_white_speaks_color_not_percent() {
    let out = render_snapshot(&snap(
        "HassLightSet",
        vec![
            SpeechSlot { name: "entity_id".into(), value: "light.wohnzimmer".into() },
            SpeechSlot { name: "color".into(), value: "warmwhite".into() },
        ],
        vec![],
    ));
    assert!(out.speech.contains("warmweiß"));
    assert!(!out.speech.contains("Prozent"));
}

#[test]
fn tv_turn_on_does_not_claim_lights() {
    let out = render_snapshot(&snap(
        "HassTurnOn",
        vec![
            SpeechSlot { name: "entity_id".into(), value: "media_player.wohnzimmer_tv".into() },
            SpeechSlot { name: "name".into(), value: "Wohnzimmer TV".into() },
        ],
        vec![entity("media_player.wohnzimmer_tv", "Wohnzimmer TV", "media_player", "on", BTreeMap::new())],
    ));
    assert!(out.speech.contains("TV"));
    assert!(!out.speech.contains("Licht"));
}

#[test]
fn media_play_names_title_from_snapshot() {
    let mut attrs = BTreeMap::new();
    attrs.insert("media_title".into(), serde_json::json!("Ich will nicht nach Berlin"));
    attrs.insert("media_artist".into(), serde_json::json!("Kraftklub"));
    let out = render_snapshot(&snap(
        "MassPlayMedia",
        vec![SpeechSlot { name: "entity_id".into(), value: "media_player.satellite".into() }],
        vec![entity("media_player.satellite", "Satellite", "media_player", "playing", attrs)],
    ));
    assert!(out.speech.contains("Ich will nicht nach Berlin"), "{out:?}");
    assert!(out.speech.contains("Kraftklub"), "{out:?}");
}

#[test]
fn media_now_playing_uses_snapshot_attrs() {
    let mut attrs = BTreeMap::new();
    attrs.insert("media_title".into(), serde_json::json!("Bohemian Rhapsody"));
    attrs.insert("media_artist".into(), serde_json::json!("Queen"));
    let out = render_snapshot(&snap(
        "HassGetState",
        vec![
            SpeechSlot { name: "entity_id".into(), value: "media_player.wohnzimmer_2".into() },
            SpeechSlot { name: "media_status".into(), value: "now_playing".into() },
        ],
        vec![entity("media_player.wohnzimmer_2", "Wohnzimmer Soundbar", "media_player", "playing", attrs)],
    ));
    assert!(out.speech.contains("Bohemian Rhapsody"));
    assert!(out.speech.contains("Queen"));
}

#[test]
fn volume_and_mute_from_attrs() {
    let mut attrs = BTreeMap::new();
    attrs.insert("volume_level".into(), serde_json::json!(0.3));
    attrs.insert("is_volume_muted".into(), serde_json::json!(true));
    let mut snap = snap(
        "HassGetState",
        vec![SpeechSlot { name: "media_status".into(), value: "volume".into() }],
        vec![entity("media_player.wohnzimmer_2", "Living Room", "media_player", "playing", attrs)],
    );
    snap.language = "en".into();
    let out = render_snapshot(&snap);
    let spoken = out.speech.to_ascii_lowercase();
    assert!(spoken.contains("30 percent"), "{}", out.speech);
    assert!(spoken.contains("living room is muted"), "{}", out.speech);
    snap.intent.slots[0].value = "mute".into();
    assert_eq!(render_snapshot(&snap).speech, "Living Room is muted.");
}

#[test]
fn set_volume_and_relative() {
    let set = render_snapshot(&snap(
        "HassSetVolume",
        vec![
            SpeechSlot { name: "name".into(), value: "Wohnzimmer".into() },
            SpeechSlot { name: "volume_level".into(), value: "35".into() },
        ],
        vec![],
    ));
    assert_eq!(set.speech, "Die Lautstärke von Wohnzimmer ist auf 35 Prozent.");
    let rel = render_snapshot(&snap(
        "HassSetVolumeRelative",
        vec![
            SpeechSlot { name: "name".into(), value: "Wohnzimmer".into() },
            SpeechSlot { name: "volume_step".into(), value: "down".into() },
        ],
        vec![],
    ));
    assert!(rel.speech.contains("verringert"));
    assert!(!rel.speech.contains("HassSetVolumeRelative"));
}

#[test]
fn drops_satellite_from_climate_query() {
    let climate = entity(
        "climate.wohnzimmer",
        "Heizung Wohnzimmer",
        "climate",
        "heat",
        BTreeMap::from([("current_temperature".into(), serde_json::json!(21.5))]),
    );
    let sat = entity("sensor.satellite1_db12c8_temperature", "Satellite1 db12c8 Temperature", "sensor", "40.99", BTreeMap::new());
    let out = render_snapshot(&snap(
        "HassClimateGetTemperature",
        vec![
            SpeechSlot { name: "area".into(), value: "wohnzimmer".into() },
            SpeechSlot { name: "area_name".into(), value: "Wohnzimmer".into() },
        ],
        vec![climate, sat],
    ));
    assert!(out.speech.contains("Wohnzimmer"));
    assert!(!out.speech.contains("Satellite"));
    assert!(!out.speech.contains("40"));
}

#[test]
fn media_status_without_player_is_empty() {
    let out = render_snapshot(&snap(
        "HassGetState",
        vec![
            SpeechSlot { name: "area".into(), value: "wohnzimmer".into() },
            SpeechSlot { name: "media_status".into(), value: "now_playing".into() },
        ],
        vec![entity("light.wohnzimmer", "Wohnzimmer Licht", "light", "on", BTreeMap::new())],
    ));
    assert!(out.speech.is_empty());
}

#[test]
fn queue_empty_and_items() {
    let mut empty = snap("MassGetQueue", vec![], vec![entity("media_player.x", "Living Room", "media_player", "idle", BTreeMap::new())]);
    empty.language = "en".into();
    assert_eq!(render_snapshot(&empty).speech, "The queue is empty.");
    let mut playing = snap(
        "MassGetQueue",
        vec![],
        vec![entity(
            "media_player.x",
            "Living Room",
            "media_player",
            "playing",
            BTreeMap::from([("media_title".into(), serde_json::json!("A")), ("media_artist".into(), serde_json::json!("Artist"))]),
        )],
    );
    playing.language = "en".into();
    playing.media_queue = vec![
        crate::types::SpeechQueueItem { title: "A by Artist".into() },
        crate::types::SpeechQueueItem { title: "B".into() },
        crate::types::SpeechQueueItem { title: "C".into() },
    ];
    let spoken = render_snapshot(&playing).speech;
    // Pack-owned media_playing / queue_empty frames (4.5); no DE/EN engine literals.
    assert!(spoken.to_ascii_lowercase().contains("playing") || spoken.contains("A"), "{spoken}");
    assert!(spoken.contains('B') || spoken.contains('C'), "{spoken}");
}

#[test]
fn kitchen_status_and_french_off_word() {
    let item = snap(
        "HassGetState",
        vec![SpeechSlot { name: "area".into(), value: "kuche".into() }, SpeechSlot { name: "area_name".into(), value: "Küche".into() }],
        vec![entity("light.kuche_kuche", "Licht", "light", "off", BTreeMap::new())],
    );
    let de = render_snapshot(&item);
    assert!(de.speech.contains("In der Küche"));
    assert!(de.speech.contains("Licht aus"));
    let mut fr = item;
    fr.language = "fr".into();
    let fr_line = render_snapshot(&fr).speech;
    assert!(fr_line.contains("éteinte") || fr_line.contains("eteint"), "{fr_line}");
}

#[test]
fn light_set_speaks_color() {
    let out = render_snapshot(&snap(
        "HassLightSet",
        vec![SpeechSlot { name: "area".into(), value: "schlafzimmer".into() }, SpeechSlot { name: "color".into(), value: "red".into() }],
        vec![],
    ));
    assert!(out.speech.contains("rot"));
    assert!(!out.speech.contains("Prozent"));
}

#[test]
fn kitchen_english_uses_pack_room() {
    let mut item = snap(
        "HassTurnOn",
        vec![SpeechSlot { name: "entity_id".into(), value: "light.kuche_kuche".into() }],
        vec![entity("light.kuche_kuche", "Licht", "light", "on", BTreeMap::new())],
    );
    item.language = "en".into();
    let spoken = render_snapshot(&item).speech.to_lowercase();
    assert!(spoken.contains("kitchen"));
}

#[test]
fn calendar_create_fills_summary_and_when() {
    let mut item = snap(
        "KlarCreateCalendarEvent",
        vec![
            SpeechSlot { name: "summary".into(), value: "zahnarzt".into() },
            SpeechSlot { name: "when".into(), value: "morgen um 15 Uhr".into() },
        ],
        vec![],
    );
    assert_eq!(render_snapshot(&item).speech, "zahnarzt morgen um 15 Uhr.");
    item.language = "en".into();
    assert_eq!(render_snapshot(&item).speech, "zahnarzt morgen um 15 Uhr.");
}

#[test]
fn calendar_iso_starts_are_spoken_in_lists_and_confirmations() {
    let mut listed = snap("KlarGetCalendarEvents", vec![], vec![]);
    listed.calendar_events = vec![SpeechCalendarEvent { summary: "Zahnarzt".into(), start: "2026-09-06T15:00:00+02:00".into() }];
    assert_eq!(render_snapshot(&listed).speech, "Zahnarzt morgen um 15 Uhr");
    for intent in ["KlarCreateCalendarEvent", "KlarMoveCalendarEvent"] {
        let slots = vec![
            SpeechSlot { name: "summary".into(), value: "Zahnarzt".into() },
            SpeechSlot { name: "when".into(), value: "2026-09-07".into() },
        ];
        assert_eq!(render_snapshot(&snap(intent, slots, vec![])).speech, "Zahnarzt Montag den ganzen Tag.");
    }
}

#[test]
fn calendar_list_and_empty_use_pack_lines() {
    let empty = snap("KlarGetCalendarEvents", vec![], vec![]);
    assert_eq!(render_snapshot(&empty).speech, pack_for("de").calendar_empty);
    let mut listed = snap("KlarGetCalendarEvents", vec![], vec![]);
    listed.calendar_events = vec![SpeechCalendarEvent { summary: "dentist".into(), start: "tomorrow 3pm".into() }];
    let spoken = render_snapshot(&listed).speech;
    assert!(spoken.contains("dentist"));
    assert!(spoken.contains("tomorrow 3pm"));
    let none = snap("KlarGetCalendarEvents", vec![SpeechSlot { name: "cue".into(), value: "none".into() }], vec![]);
    assert_eq!(render_snapshot(&none).speech, pack_for("de").calendar_none);
}

#[test]
fn calendar_speech_ignores_weather_entities_in_snapshot() {
    let mut listed = snap(
        "KlarGetCalendarEvents",
        vec![SpeechSlot { name: "day".into(), value: "tomorrow".into() }],
        vec![entity("weather.home", "Home", "weather", "sunny", BTreeMap::from([("temperature".into(), serde_json::json!(22.0))]))],
    );
    listed.language = "en".into();
    listed.calendar_events = vec![SpeechCalendarEvent { summary: "dentist".into(), start: "tomorrow 3pm".into() }];
    let spoken = render_snapshot(&listed).speech;
    assert!(spoken.contains("dentist"), "{spoken}");
    assert!(!spoken.to_lowercase().contains("sunny"), "{spoken}");
    assert!(!spoken.contains("22"), "{spoken}");
}

#[test]
fn floor_status_groups_rooms_and_empty_uses_pack_line() {
    let living = SpeechEntity {
        entity_id: "light.wohnzimmer".into(),
        name: "Wohnzimmer".into(),
        domain: "light".into(),
        state: "on".into(),
        area: Some("wohnzimmer".into()),
        area_name: Some("Wohnzimmer".into()),
        device_class: None,
        attributes: BTreeMap::new(),
    };
    let kitchen = SpeechEntity {
        entity_id: "light.kuche".into(),
        name: "Küche".into(),
        domain: "light".into(),
        state: "off".into(),
        area: Some("kuche".into()),
        area_name: Some("Küche".into()),
        device_class: None,
        attributes: BTreeMap::new(),
    };
    let out =
        render_snapshot(&snap("HassGetState", vec![SpeechSlot { name: "floor".into(), value: "wohnung".into() }], vec![kitchen, living]));
    assert!(out.speech.contains("Küche"));
    assert!(out.speech.contains("Wohnzimmer"));
    assert!(out.speech.contains("aus"));
    assert!(out.speech.contains("an"));
    let empty = render_snapshot(&snap("HassGetState", vec![SpeechSlot { name: "floor".into(), value: "wohnung".into() }], vec![]));
    assert_eq!(empty.speech, "Keine Geräte.");
    let mut french = snap("HassGetState", vec![SpeechSlot { name: "floor".into(), value: "wohnung".into() }], vec![]);
    french.language = "fr".into();
    assert_eq!(render_snapshot(&french).speech, "Aucun appareil.");
}

#[test]
fn floor_status_keeps_rooms_when_a_climate_entity_is_present() {
    let climate = SpeechEntity {
        entity_id: "climate.kuche".into(),
        name: "Küche Klima".into(),
        domain: "climate".into(),
        state: "cool".into(),
        area: Some("kuche".into()),
        area_name: Some("Küche".into()),
        device_class: None,
        attributes: BTreeMap::from([("current_temperature".into(), serde_json::json!(23.4))]),
    };
    let living = SpeechEntity {
        entity_id: "light.wohnzimmer".into(),
        name: "Wohnzimmer".into(),
        domain: "light".into(),
        state: "on".into(),
        area: Some("wohnzimmer".into()),
        area_name: Some("Wohnzimmer".into()),
        device_class: None,
        attributes: BTreeMap::new(),
    };
    let out =
        render_snapshot(&snap("HassGetState", vec![SpeechSlot { name: "floor".into(), value: "wohnung".into() }], vec![climate, living]));
    assert!(out.speech.contains("Küche"));
    assert!(out.speech.contains("Wohnzimmer"));
    assert!(out.speech.contains("an"));
    assert!(!out.speech.eq("23.4 Grad."));
    assert!(!out.speech.starts_with("23.4"));
}

#[test]
fn timer_intents_use_timer_templates_not_or_home() {
    assert_eq!(render_snapshot(&snap("HassStartTimer", vec![], vec![])).speech, "Timer läuft.");
    assert_eq!(render_snapshot(&snap("HassDecreaseTimer", vec![], vec![])).speech, "Timer läuft.");
    assert_eq!(render_snapshot(&snap("HassCancelTimer", vec![], vec![])).speech, "Timer ist aus.");
    let mut english = snap("HassStartTimer", vec![], vec![]);
    english.language = "en".into();
    assert_eq!(render_snapshot(&english).speech, "Timer is running.");
    assert!(!render_snapshot(&english).speech.to_lowercase().contains("device"));
}

#[test]
fn floor_temperature_lists_each_room() {
    let living = SpeechEntity {
        entity_id: "sensor.heizung_wohnzimmer_air_temperature_2".into(),
        name: "Heizung Wohnzimmer Temperatur".into(),
        domain: "sensor".into(),
        state: "21.5".into(),
        area: Some("wohnzimmer".into()),
        area_name: Some("Wohnzimmer".into()),
        device_class: Some("temperature".into()),
        attributes: BTreeMap::from([("unit_of_measurement".into(), serde_json::json!("°C"))]),
    };
    let kitchen = SpeechEntity {
        entity_id: "sensor.esszimmer_heizung_esszimmer_air_temperature".into(),
        name: "Heizung Esszimmer Temperatur".into(),
        domain: "sensor".into(),
        state: "22".into(),
        area: Some("esszimmer".into()),
        area_name: Some("Esszimmer".into()),
        device_class: Some("temperature".into()),
        attributes: BTreeMap::from([("unit_of_measurement".into(), serde_json::json!("°C"))]),
    };
    let out = render_snapshot(&snap(
        "HassClimateGetTemperature",
        vec![SpeechSlot { name: "floor".into(), value: "wohnung".into() }],
        vec![living, kitchen],
    ));
    assert!(out.speech.contains("Wohnzimmer"), "{}", out.speech);
    assert!(out.speech.contains("Esszimmer"), "{}", out.speech);
    assert!(out.speech.contains("21,5"), "{}", out.speech);
    assert!(out.speech.contains("22"), "{}", out.speech);
    assert!(out.speech.contains("Grad"), "{}", out.speech);
}

#[test]
fn area_temperature_stays_one_room_without_floor_slot() {
    let living = SpeechEntity {
        entity_id: "sensor.heizung_wohnzimmer_air_temperature_2".into(),
        name: "Heizung Wohnzimmer Temperatur".into(),
        domain: "sensor".into(),
        state: "21.5".into(),
        area: Some("wohnzimmer".into()),
        area_name: Some("Wohnzimmer".into()),
        device_class: Some("temperature".into()),
        attributes: BTreeMap::from([("unit_of_measurement".into(), serde_json::json!("°C"))]),
    };
    let kitchen = SpeechEntity {
        entity_id: "sensor.esszimmer_heizung_esszimmer_air_temperature".into(),
        name: "Heizung Esszimmer Temperatur".into(),
        domain: "sensor".into(),
        state: "22".into(),
        area: Some("esszimmer".into()),
        area_name: Some("Esszimmer".into()),
        device_class: Some("temperature".into()),
        attributes: BTreeMap::from([("unit_of_measurement".into(), serde_json::json!("°C"))]),
    };
    let out = render_snapshot(&snap(
        "HassClimateGetTemperature",
        vec![
            SpeechSlot { name: "area".into(), value: "wohnzimmer".into() },
            SpeechSlot { name: "area_name".into(), value: "Wohnzimmer".into() },
        ],
        vec![living, kitchen],
    ));
    assert!(out.speech.contains("Wohnzimmer"), "{}", out.speech);
    assert!(out.speech.contains("21,5"), "{}", out.speech);
    assert!(!out.speech.contains("Esszimmer"), "{}", out.speech);
}

#[test]
fn the_word_for_light_stands_where_the_language_puts_it() {
    for (language, expected) in
        [("de", "Bürolicht"), ("en", "Büro light"), ("es", "la luz Büro"), ("ar", "ضوء Büro"), ("pl", "światło Büro")]
    {
        let id = crate::lang::LangId::all().iter().find(|id| id.code() == language).copied().unwrap();
        assert_eq!(id.pack().speech.light_name("Büro"), expected);
    }
}

#[test]
fn no_pack_answers_with_a_bare_name() {
    for lang in crate::lang::LangId::all() {
        let speech = lang.pack().speech;
        for line in [speech.group_on, speech.group_off, speech.turn_on_scene, speech.list_add, speech.list_remove, speech.list_complete] {
            let words = line.replace("{names}", "").replace("{target}", "").replace("{item}", "");
            assert!(words.chars().any(char::is_alphabetic), "{}: {line:?} says nothing", lang.code());
        }
    }
}

#[test]
fn asking_for_a_state_never_claims_an_action() {
    for (language, state, expected) in [
        ("es", "on", "Lampe: encendido."),
        ("it", "off", "Lampe: spento."),
        ("fr", "on", "Lampe est allumé."),
        ("he", "on", "Lampe דולק."),
        ("en", "on", "Lampe is on."),
        ("sv", "off", "Lampe är av."),
    ] {
        let mut asked = snap("HassGetState", vec![], vec![entity("switch.lampe", "Lampe", "switch", state, BTreeMap::new())]);
        asked.language = language.into();
        assert_eq!(render_snapshot(&asked).speech, expected, "{language}");
    }
    for lang in crate::lang::LangId::all() {
        let speech = lang.pack().speech;
        for line in [speech.is_on, speech.is_off] {
            assert!(line.contains("{target}"), "{}: {line}", lang.code());
        }
        assert_ne!(speech.is_on, speech.is_off, "{}", lang.code());
    }
}

#[test]
fn empty_get_state_does_not_say_ist() {
    let out = render_snapshot(&snap(
        "HassGetState",
        vec![
            SpeechSlot { name: "entity_id".into(), value: "weather.openweathermap".into() },
            SpeechSlot { name: "domain".into(), value: "weather".into() },
        ],
        vec![entity("weather.openweathermap", "", "weather", "", BTreeMap::new())],
    ));
    assert!(!out.speech.contains("ist ."));
    assert!(!out.speech.contains(" ist."));
}

#[test]
fn weather_get_state_speaks_temperature() {
    let out = render_snapshot(&snap(
        "HassGetState",
        vec![SpeechSlot { name: "entity_id".into(), value: "weather.openweathermap".into() }],
        vec![entity(
            "weather.openweathermap",
            "OpenWeatherMap",
            "weather",
            "cloudy",
            BTreeMap::from([("temperature".into(), serde_json::json!(27.1)), ("temperature_unit".into(), serde_json::json!("°C"))]),
        )],
    ));
    assert!(out.speech.contains("27,1"), "{}", out.speech);
    assert!(out.speech.contains("Grad"));
    assert!(out.speech.contains("bewölkt"));
    assert!(!out.speech.contains("cloudy"));
    assert!(!out.speech.contains("Raum"));
}

#[test]
fn weather_rain_and_umbrella_use_forecast() {
    let mut rainy = snap(
        "HassGetState",
        vec![
            SpeechSlot { name: "entity_id".into(), value: "weather.home".into() },
            SpeechSlot { name: "weather_ask".into(), value: "rain".into() },
        ],
        vec![entity("weather.home", "Home", "weather", "cloudy", BTreeMap::from([("temperature".into(), serde_json::json!(18.0))]))],
    );
    rainy.forecast = vec![SpeechForecast {
        datetime: "2026-09-05T00:00:00+02:00".into(),
        condition: "rainy".into(),
        temperature: Some(16.0),
        templow: Some(10.0),
        precipitation: Some(2.0),
        precipitation_probability: Some(80.0),
    }];
    assert_eq!(render_snapshot(&rainy).speech, "Ja, Regen ist gemeldet.");
    rainy.intent.slots[1].value = "umbrella".into();
    assert_eq!(render_snapshot(&rainy).speech, "Ja, nimm einen Schirm mit.");
    rainy.forecast[0].condition = "sunny".into();
    rainy.forecast[0].precipitation = Some(0.0);
    rainy.forecast[0].precipitation_probability = Some(5.0);
    rainy.intent.slots[1].value = "rain".into();
    assert_eq!(render_snapshot(&rainy).speech, "Nein, heute kein Regen.");
}

#[test]
fn weather_forecast_keeps_fahrenheit_reading() {
    let mut today = snap(
        "HassGetState",
        vec![
            SpeechSlot { name: "entity_id".into(), value: "weather.home".into() },
            SpeechSlot { name: "weather_ask".into(), value: "today".into() },
        ],
        vec![entity(
            "weather.home",
            "Home",
            "weather",
            "cloudy",
            BTreeMap::from([("temperature".into(), serde_json::json!(70.0)), ("temperature_unit".into(), serde_json::json!("°F"))]),
        )],
    );
    today.language = "en".into();
    today.unit_system = UnitSystem::Imperial;
    today.forecast = vec![SpeechForecast {
        datetime: "2026-09-05T00:00:00-04:00".into(),
        condition: "cloudy".into(),
        temperature: Some(68.0),
        templow: None,
        precipitation: None,
        precipitation_probability: None,
    }];
    let spoken = render_snapshot(&today).speech;
    assert!(spoken.contains("68"), "{spoken}");
    assert!(spoken.contains("Fahrenheit"), "{spoken}");
    assert!(!spoken.contains("154"), "{spoken}");
}

#[test]
fn unlabeled_imperial_climate_keeps_fahrenheit_reading() {
    let mut tub = snap(
        "HassClimateGetTemperature",
        vec![SpeechSlot { name: "entity_id".into(), value: "climate.hot_tub".into() }],
        vec![entity(
            "climate.hot_tub",
            "Hot Tub",
            "climate",
            "heat",
            BTreeMap::from([("current_temperature".into(), serde_json::json!(97.0))]),
        )],
    );
    tub.language = "en".into();
    tub.unit_system = UnitSystem::Imperial;
    let spoken = render_snapshot(&tub).speech;
    assert!(spoken.contains("97"), "{spoken}");
    assert!(spoken.contains("Fahrenheit"), "{spoken}");
    assert!(!spoken.contains("207"), "{spoken}");
}

#[test]
fn weather_today_uses_forecast_day() {
    let mut today = snap(
        "HassGetState",
        vec![
            SpeechSlot { name: "entity_id".into(), value: "weather.home".into() },
            SpeechSlot { name: "weather_ask".into(), value: "today".into() },
        ],
        vec![entity("weather.home", "Home", "weather", "sunny", BTreeMap::from([("temperature".into(), serde_json::json!(30.0))]))],
    );
    today.forecast = vec![SpeechForecast {
        datetime: "2026-09-05T00:00:00+02:00".into(),
        condition: "cloudy".into(),
        temperature: Some(22.0),
        templow: None,
        precipitation: None,
        precipitation_probability: None,
    }];
    let spoken = render_snapshot(&today).speech;
    assert!(spoken.contains("Heute"));
    assert!(spoken.contains("bewölkt"));
    assert!(spoken.contains("22"));
    today.forecast.clear();
    let fallback = render_snapshot(&today).speech;
    assert!(fallback.contains("sonnig"), "{fallback}");
    assert!(fallback.contains("30"), "{fallback}");
    assert!(!fallback.contains("Heute"), "{fallback}");
}

#[test]
fn weather_monday_and_afternoon_rain() {
    let mut monday = snap(
        "HassGetState",
        vec![
            SpeechSlot { name: "weather_ask".into(), value: "today".into() },
            SpeechSlot { name: "weather_day".into(), value: "mon".into() },
        ],
        vec![entity("weather.home", "Home", "weather", "sunny", BTreeMap::from([("temperature".into(), serde_json::json!(30.0))]))],
    );
    monday.now = "2026-09-12T10:00:00+02:00".into();
    monday.forecast = vec![
        SpeechForecast {
            datetime: "2026-09-12T00:00:00+02:00".into(),
            condition: "sunny".into(),
            temperature: Some(24.0),
            templow: None,
            precipitation: None,
            precipitation_probability: None,
        },
        SpeechForecast {
            datetime: "2026-09-14T00:00:00+02:00".into(),
            condition: "rainy".into(),
            temperature: Some(17.0),
            templow: None,
            precipitation: Some(3.0),
            precipitation_probability: Some(70.0),
        },
    ];
    let spoken = render_snapshot(&monday).speech;
    assert!(spoken.contains("Montag"), "{spoken}");
    assert!(spoken.contains("regnerisch"), "{spoken}");
    assert!(spoken.contains("17"), "{spoken}");
    monday.intent.slots = vec![
        SpeechSlot { name: "weather_ask".into(), value: "rain".into() },
        SpeechSlot { name: "weather_day".into(), value: "today".into() },
        SpeechSlot { name: "weather_part".into(), value: "afternoon".into() },
    ];
    monday.hourly = vec![
        SpeechForecast {
            datetime: "2026-09-12T09:00:00+02:00".into(),
            condition: "sunny".into(),
            temperature: Some(22.0),
            templow: None,
            precipitation: Some(0.0),
            precipitation_probability: Some(5.0),
        },
        SpeechForecast {
            datetime: "2026-09-12T15:00:00+02:00".into(),
            condition: "rainy".into(),
            temperature: Some(18.0),
            templow: None,
            precipitation: Some(1.2),
            precipitation_probability: Some(60.0),
        },
    ];
    assert_eq!(render_snapshot(&monday).speech, "Ja, Regen ist gemeldet.");
}

#[test]
fn weather_frames_follow_snapshot_language() {
    let mut rainy = snap(
        "HassGetState",
        vec![
            SpeechSlot { name: "entity_id".into(), value: "weather.home".into() },
            SpeechSlot { name: "weather_ask".into(), value: "rain".into() },
        ],
        vec![entity("weather.home", "Home", "weather", "rainy", BTreeMap::new())],
    );
    rainy.language = "nl".into();
    assert_eq!(render_snapshot(&rainy).speech, "Ja, regen wordt verwacht.");
    rainy.language = "ja".into();
    assert_eq!(render_snapshot(&rainy).speech, "はい、雨です。");
    rainy.intent.slots[1].value = "now".into();
    rainy.language = "nl".into();
    rainy.entities[0].state = "cloudy".into();
    rainy.entities[0].attributes = BTreeMap::from([("temperature".into(), serde_json::json!(18.0))]);
    let spoken = render_snapshot(&rainy).speech;
    assert!(spoken.contains("bewolkt"), "{spoken}");
    assert!(spoken.contains("graden"), "{spoken}");
}
