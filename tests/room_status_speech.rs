//! What Klar says about the state of a room, across packs.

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
    assert_eq!(spoken("ca", "Flur", &rows), "Flur: llum encesa, ocupat.");
    assert!(spoken("fr", "Flur", &rows).ends_with("lumière allumée, occupé."));
    assert!(spoken("ta", "Flur", &rows).contains("யாரோ உள்ளனர்"));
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
