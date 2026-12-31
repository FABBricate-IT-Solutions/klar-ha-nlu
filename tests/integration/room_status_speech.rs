//! What Klar says about the state of a room, across packs.

use klar_nlu::lang::LangId;
use klar_nlu::speech::render_snapshot;
use klar_nlu::types::SpeechSnapshot;
use serde_json::{json, Value};

fn spoken(language: &str, area: &str, entities: &[Value]) -> String {
    let rows: Vec<Value> = entities
        .iter()
        .map(|row| {
            let mut row = row.clone();
            row["area_name"] = json!(area);
            row["domain"] = json!(row["entity_id"].as_str().and_then(|id| id.split('.').next()).unwrap_or(""));
            row
        })
        .collect();
    let snapshot: SpeechSnapshot = serde_json::from_value(json!({
        "language": language,
        "intent": {"name": "HassGetState", "slots": [{"name": "area", "value": area}]},
        "outcome": "success",
        "entities": rows,
    }))
    .unwrap_or_else(|error| panic!("snapshot: {error}"));
    render_snapshot(&snapshot).speech
}

fn entity(id: &str, name: &str, state: &str) -> Value {
    json!({"entity_id": id, "name": name, "state": state, "attributes": {}})
}

fn classed(id: &str, name: &str, state: &str, class: &str) -> Value {
    json!({"entity_id": id, "name": name, "state": state, "device_class": class, "attributes": {}})
}

#[test]
fn unreachable_devices_are_not_reported_as_off() {
    let line = spoken("de", "Flur", &[entity("light.flur", "Flur Licht", "unavailable"), entity("fan.flur", "Lüfter", "on")]);
    assert_eq!(line, "Im Flur Lüfter an.");
}

#[test]
fn device_states_use_the_words_of_the_pack() {
    let rows =
        [entity("vacuum.bot", "Bot", "docked"), entity("cover.rollo", "Rollo", "opening"), entity("climate.ac", "Klima", "fan_only")];
    assert_eq!(spoken("de", "Flur", &rows), "Im Flur Bot an der Station, Rollo öffnet, Klima nur Lüfter.");
    for language in ["fr", "ca", "sv", "ta", "fa", "sr-Latn", "zh-TW"] {
        let line = spoken(language, "Flur", &rows);
        for raw in ["docked", "opening", "fan_only", "fan only"] {
            assert!(!line.contains(raw), "{language}: {line}");
        }
    }
}

#[test]
fn neighbouring_languages_keep_their_own_words() {
    let rows = [entity("light.flur", "Flur Licht", "on"), classed("binary_sensor.p", "Melder", "on", "occupancy")];
    assert_eq!(spoken("ca", "Flur", &rows), "Flur: llum encesa, hi ha algú.");
    assert!(spoken("fr", "Flur", &rows).ends_with("lumière allumée, quelqu'un est là."));
    assert!(spoken("ta", "Flur", &rows).contains("யாரோ இருக்கிறார்கள்"));
}

#[test]
fn device_names_keep_their_case_without_the_room() {
    let rows = [entity("media_player.tv", "Schlafzimmer TV", "on")];
    assert_eq!(spoken("de", "Schlafzimmer", &rows), "Im Schlafzimmer TV an.");
}

#[test]
fn a_translated_room_name_is_still_removed_from_devices() {
    let rows = [entity("light.kuche", "Küche", "off")];
    assert_eq!(spoken("en", "Küche", &rows), "In the kitchen light off.");
}

#[test]
fn the_room_sensor_beats_the_thermostat() {
    let mut thermostat = entity("climate.wz", "Heizung", "heat");
    thermostat["attributes"] = json!({"current_temperature": 25.5});
    let sensor = classed("sensor.wz", "Temperatur", "21", "temperature");
    let line = spoken("de", "Flur", &[thermostat, sensor]);
    assert!(line.contains("21 Grad") && !line.contains("25"), "{line}");
}

#[test]
fn brightness_and_plain_readings_are_spoken_as_numbers() {
    let rows = [classed("sensor.lux", "Helligkeit", "40.0", "illuminance"), entity("sensor.co2", "CO2", "612.0")];
    assert_eq!(spoken("de", "Flur", &rows), "Im Flur 40 Lux, CO2 612.");
}

#[test]
fn facts_follow_a_fixed_order() {
    let mut heating = entity("climate.wz", "Heizung", "heat");
    heating["attributes"] = json!({"current_temperature": 22.0});
    let rows = [
        entity("vacuum.r2d2", "R2D2", "paused"),
        classed("sensor.lux", "Helligkeit", "40", "illuminance"),
        heating,
        classed("binary_sensor.occ", "Präsenz", "on", "occupancy"),
        classed("switch.plug", "Stecker", "off", "outlet"),
        entity("light.wohnzimmer", "Wohnzimmer Licht", "on"),
    ];
    assert_eq!(
        spoken("de", "Wohnzimmer", &rows),
        "Im Wohnzimmer Licht an, Stecker aus, jemand da, 22 Grad Celsius, 40 Lux, R2D2 pausiert, Heizung heizt."
    );
}

#[test]
fn a_reading_replaces_its_sensor_and_an_idle_thermostat() {
    let mut idle = entity("climate.ac", "Schlafzimmer Klima", "off");
    idle["attributes"] = json!({"current_temperature": 25.5});
    let rows = [entity("light.kugel", "Kugel", "on"), entity("light.decke", "Schlafzimmer Licht", "on"), idle];
    let sensor = classed("sensor.temp", "Heizung Temperatur", "23", "temperature");
    let rows: Vec<Value> = rows.into_iter().chain([sensor]).collect();
    assert_eq!(spoken("de", "Schlafzimmer", &rows), "Im Schlafzimmer Kugel an, Licht an, 23 Grad Celsius.");
}

#[test]
fn internal_devices_are_not_spoken() {
    let rows = [entity("sensor.satellite1_temperature", "Satellite1 Temperature", "40"), entity("fan.flur", "Lüfter", "on")];
    assert_eq!(spoken("de", "Flur", &rows), "Im Flur Lüfter an.");
}

#[test]
fn every_device_of_a_full_room_is_spoken() {
    let rows: Vec<Value> = (0..6).map(|index| entity(&format!("vacuum.bot{index}"), &format!("Bot{index}"), "docked")).collect();
    let line = spoken("de", "Flur", &rows);
    for index in 0..6 {
        assert!(line.contains(&format!("Bot{index} an der Station")), "{line}");
    }
}

#[test]
fn every_pack_speaks_a_room_status() {
    let rows = [entity("vacuum.bot", "Bot", "fan_only"), entity("cover.rollo", "Rollo", "opening")];
    for id in LangId::all() {
        let line = spoken(id.code(), "Flur", &rows);
        assert!(line.contains("Bot ") && line.contains("Rollo "), "{}: {line}", id.code());
        assert!(!line.contains("fan_only"), "{}: {line}", id.code());
        let english = matches!(id.code(), "en" | "en-GB");
        assert_eq!(line.contains("opening"), english, "{}: {line}", id.code());
    }
}

#[test]
fn decimals_follow_the_language() {
    let rows = [classed("sensor.t", "Temperatur", "22.8", "temperature")];
    for (language, wanted) in [("de", "22,8"), ("fr", "22,8"), ("uk", "22,8"), ("en", "22.8"), ("ja", "22.8")] {
        let line = spoken(language, "Flur", &rows);
        assert!(line.contains(wanted), "{language}: {line}");
    }
}

/// Media, list, reminder and state sentences once fell back to English in 51 packs.
#[test]
fn no_pack_borrows_english_sentences() {
    let english = LangId::En.pack().speech;
    for id in LangId::all().iter().filter(|id| !id.code().starts_with("en")) {
        let speech = id.pack().speech;
        for (own, borrowed) in [
            (speech.media_volume_set, english.media_volume_set),
            (speech.media_volume_up, english.media_volume_up),
            (speech.media_volume_down, english.media_volume_down),
            (speech.media_volume_query, english.media_volume_query),
            (speech.media_playing, english.media_playing),
            (speech.media_playing_by, english.media_playing_by),
            (speech.queue_empty, english.queue_empty),
            (speech.reminder, english.reminder),
            (speech.lights_on, english.lights_on),
            (speech.lights_off, english.lights_off),
            (speech.list_none_found, english.list_none_found),
            (speech.list_none_state, english.list_none_state),
            (speech.list_state, english.list_state),
            (speech.kind_window, english.kind_window),
        ] {
            assert_ne!(own, borrowed, "{}", id.code());
        }
        for state in ["unlocked", "unavailable", "unknown"] {
            assert_ne!(speech.state_word(state), state, "{}", id.code());
        }
    }
}

#[test]
fn every_sentence_keeps_its_slots() {
    for id in LangId::all() {
        let speech = id.pack().speech;
        for (line, slots) in [
            (speech.media_volume_set, &["{target}", "{n}"][..]),
            (speech.media_volume_query, &["{n}"]),
            (speech.media_playing_by, &["{title}", "{artist}"]),
            (speech.reminder, &["{task}"]),
            (speech.entity_state, &["{target}", "{state}"]),
            (speech.climate_at, &["{target}", "{n}", "{unit}"]),
            (speech.list_state, &["{state}", "{names}"]),
            (speech.lights_on, &["{n}"]),
        ] {
            for slot in slots {
                assert!(line.contains(slot), "{}: {line}", id.code());
            }
        }
    }
}
