//! Covers and locks speak their own state words instead of on/off.

use super::*;
use crate::types::{SpeechEntity, SpeechIntent, SpeechSlot, SpeechSnapshot, UnitSystem};
use std::collections::BTreeMap;

fn snap(language: &str, name: &str, slots: &[(&str, &str)], entities: Vec<SpeechEntity>) -> SpeechSnapshot {
    SpeechSnapshot {
        schema_version: "1".into(),
        language: language.into(),
        personality: "default".into(),
        unit_system: UnitSystem::Metric,
        now: "2026-10-24T19:49:00+01:00".into(),
        intent: SpeechIntent {
            name: name.into(),
            slots: slots.iter().map(|(name, value)| SpeechSlot { name: (*name).into(), value: (*value).into() }).collect(),
        },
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

fn entity(id: &str, name: &str, domain: &str, state: &str) -> SpeechEntity {
    SpeechEntity {
        entity_id: id.into(),
        name: name.into(),
        domain: domain.into(),
        state: state.into(),
        area: None,
        area_name: None,
        device_class: None,
        attributes: BTreeMap::new(),
    }
}

fn say(language: &str, intent: &str, id: &str, name: &str, domain: &str) -> String {
    render_snapshot(&snap(language, intent, &[("entity_id", id), ("domain", domain)], vec![entity(id, name, domain, "unknown")])).speech
}

#[test]
fn cover_open_and_close_use_cover_words() {
    let open = say("en", "HassTurnOn", "cover.bedroom_blinds", "Bedroom Blinds", "cover");
    assert_eq!(open, "Opened Bedroom Blinds.");
    let close = say("en", "HassTurnOff", "cover.bedroom_blinds", "Bedroom Blinds", "cover");
    assert_eq!(close, "Closed Bedroom Blinds.");
}

#[test]
fn lock_and_unlock_use_lock_words() {
    let lock = say("en", "HassTurnOn", "lock.front_door", "Front Door", "lock");
    assert_eq!(lock, "Locked Front Door.");
    let unlock = say("en", "HassTurnOff", "lock.front_door", "Front Door", "lock");
    assert_eq!(unlock, "Unlocked Front Door.");
}

#[test]
fn german_cover_words() {
    let open = say("de", "HassTurnOn", "cover.rollo", "Rollo", "cover");
    assert_eq!(open, "Rollo ist geöffnet.");
    let close = say("de", "HassTurnOff", "cover.rollo", "Rollo", "cover");
    assert_eq!(close, "Rollo ist geschlossen.");
}

#[test]
fn area_wide_covers_use_cover_words() {
    let entities = vec![
        entity("cover.bedroom_blinds", "Bedroom Blinds", "cover", "closed"),
        entity("cover.bedroom_curtains", "Bedroom Curtains", "cover", "open"),
    ];
    let out = render_snapshot(&snap("en", "HassTurnOn", &[("area", "bedroom"), ("domain", "cover")], entities)).speech;
    assert_eq!(out, "Opened Bedroom Blinds and Bedroom Curtains.");
}

#[test]
fn lights_still_say_on_and_off() {
    let on = say("en", "HassTurnOn", "light.bedroom_light", "Bedroom Light", "light");
    assert_eq!(on, "Bedroom Light is on.");
    let off = say("en", "HassTurnOff", "light.bedroom_light", "Bedroom Light", "light");
    assert_eq!(off, "Bedroom Light is off.");
}

#[test]
fn area_wide_covers_close_names_both() {
    let entities = vec![
        entity("cover.bedroom_blinds", "Bedroom Blinds", "cover", "open"),
        entity("cover.bedroom_curtains", "Bedroom Curtains", "cover", "open"),
    ];
    let out = render_snapshot(&snap("en", "HassTurnOff", &[("area", "bedroom"), ("domain", "cover")], entities)).speech;
    assert_eq!(out, "Closed Bedroom Blinds and Bedroom Curtains.");
}

#[test]
fn two_lights_use_plural_group_line() {
    let lights = || {
        vec![entity("light.bedroom_light", "Bedroom Light", "light", "off"), entity("light.bedroom_lamp", "Bedroom Lamp", "light", "off")]
    };
    let on = render_snapshot(&snap("en", "HassTurnOn", &[("area", "bedroom"), ("domain", "light")], lights())).speech;
    assert_eq!(on, "Bedroom Light and Bedroom Lamp are on.");
    let off = render_snapshot(&snap("en", "HassTurnOff", &[("area", "bedroom"), ("domain", "light")], lights())).speech;
    assert_eq!(off, "Bedroom Light and Bedroom Lamp are off.");
}

#[test]
fn three_targets_use_commas_then_and() {
    let entities = vec![
        entity("light.bedroom_light", "Bedroom Light", "light", "off"),
        entity("light.bedroom_lamp", "Bedroom Lamp", "light", "off"),
        entity("light.bedside_lamp", "Bedside Lamp", "light", "off"),
    ];
    let out = render_snapshot(&snap("en", "HassTurnOn", &[("area", "bedroom"), ("domain", "light")], entities)).speech;
    assert_eq!(out, "Bedroom Light, Bedroom Lamp and Bedside Lamp are on.");
}

#[test]
fn duplicate_names_are_spoken_once() {
    let entities = vec![
        entity("light.bedroom_light", "Bedroom Light", "light", "off"),
        entity("light.bedroom_light_2", "Bedroom Light", "light", "off"),
    ];
    let out = render_snapshot(&snap("en", "HassTurnOn", &[("area", "bedroom"), ("domain", "light")], entities)).speech;
    assert_eq!(out, "Bedroom Light is on.");
}

#[test]
fn five_targets_fall_back_to_the_room() {
    let entities: Vec<_> = (1..=5).map(|n| entity(&format!("light.bedroom_{n}"), &format!("Bedroom Lamp {n}"), "light", "off")).collect();
    let out = render_snapshot(&snap("en", "HassTurnOn", &[("area", "bedroom"), ("domain", "light")], entities)).speech;
    assert_eq!(out, "The lights in the bedroom are on.");
}

#[test]
fn german_two_lights_use_plural() {
    let entities = vec![
        entity("light.schlafzimmer_licht", "Deckenlicht", "light", "off"),
        entity("light.schlafzimmer_lampe", "Nachttischlampe", "light", "off"),
    ];
    let out = render_snapshot(&snap("de", "HassTurnOn", &[("area", "schlafzimmer"), ("domain", "light")], entities)).speech;
    assert!(out.ends_with("sind an."), "got {out:?}");
}

#[test]
fn generated_locales_name_the_cover_action() {
    // Package 4.4: generated packs must not speak bare "{target}." for open/close (L-18/L-19).
    let open = say("fr", "HassTurnOn", "cover.volet", "Volet", "cover");
    let close = say("fr", "HassTurnOff", "cover.volet", "Volet", "cover");
    assert_ne!(open, "Volet.");
    assert_ne!(close, "Volet.");
    assert_ne!(open, close);
    assert!(open.contains("Volet"), "got {open:?}");
    assert!(close.contains("Volet"), "got {close:?}");
}

#[test]
fn french_covers_are_worded() {
    let out = say("fr", "HassTurnOn", "cover.volet", "Volet", "cover");
    assert_eq!(out, "J'ai ouvert Volet.");
}

#[test]
fn french_area_lights_use_room_gender() {
    let say_area = |room: &str| render_snapshot(&snap("fr", "HassTurnOn", &[("area", room), ("domain", "light")], vec![])).speech;
    assert_eq!(say_area("salon"), "J'ai allumé la lumière dans le salon.");
    assert_eq!(say_area("cuisine"), "J'ai allumé la lumière dans la cuisine.");
}

#[test]
fn french_light_name_is_not_suffixed_twice() {
    let out = say("fr", "HassTurnOn", "light.bureau", "Lumière bureau", "light");
    assert_eq!(out, "J'ai allumé Lumière bureau.");
}
