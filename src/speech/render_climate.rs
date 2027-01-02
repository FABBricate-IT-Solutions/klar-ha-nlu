//! Climate and floor-temperature lines after execute.

use crate::lang::Speech;
use crate::types::{SpeechEntity, SpeechSnapshot, UnitSystem};
use crate::units::{entity_setpoint, entity_temperature, speak_converted, speak_temp, TempScale};

use super::render_place::slot;
use super::weather_i18n::locale_temp;

pub(super) fn climate_set(snap: &SpeechSnapshot, speech: Speech, where_: &str) -> String {
    let entity_temp = snap
        .entities
        .iter()
        .find(|e| e.domain == "climate")
        .and_then(|e| e.attributes.get("temperature"))
        .and_then(|v| v.as_f64())
        .map(|v| format!("{v}"));
    let raw_owned: String;
    let raw = match slot(snap, "temperature") {
        Some(s) => s,
        None => match entity_temp {
            Some(v) => {
                raw_owned = v;
                raw_owned.as_str()
            }
            None if slot(snap, "temperature_step").is_some() => return speech.done.replace("{target}", where_),
            None => return speech.unknown.to_string(),
        },
    };
    let temp = locale_temp(speak_temp(raw, TempScale::Celsius, snap.unit_system), &snap.language);
    let unit = speech.unit_word(snap.unit_system);
    let noun = climate_noun(snap, speech);
    if noun.is_empty() || climate_named(where_, noun) {
        return speech.climate_at.replace("{target}", where_).replace("{n}", &temp).replace("{unit}", unit);
    }
    speech.climate_set.replace("{noun}", noun).replace("{target}", where_).replace("{n}", &temp).replace("{unit}", unit)
}

fn climate_noun(snap: &SpeechSnapshot, speech: Speech) -> &'static str {
    let id = slot(snap, "entity_id").unwrap_or("");
    if id.contains("cool") || id.contains("ac") || id.contains("klima") {
        speech.cool_noun
    } else {
        speech.heat_noun
    }
}

fn climate_named(target: &str, noun: &str) -> bool {
    let folded = crate::parse::normalize::fold_umlaut(target);
    let noun = crate::parse::normalize::fold_umlaut(noun);
    !noun.is_empty() && (folded == noun || folded.contains(&noun) || noun.contains(&folded))
}

pub(super) fn floor_temps(snap: &SpeechSnapshot, speech: Speech, entities: &[&SpeechEntity]) -> String {
    let mut groups: Vec<(String, Vec<&SpeechEntity>)> = Vec::new();
    for entity in entities {
        if entity.domain == "weather" {
            continue;
        }
        let key = entity
            .area_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .or(entity.area.as_deref().filter(|name| !name.is_empty()))
            .unwrap_or("")
            .to_string();
        if let Some((_, rows)) = groups.iter_mut().find(|(name, _)| *name == key) {
            rows.push(*entity);
        } else {
            groups.push((key, vec![*entity]));
        }
    }
    let mut parts = Vec::new();
    for (name, rows) in groups {
        let label = if name.is_empty() {
            slot(snap, "area_name").or_else(|| slot(snap, "area")).or_else(|| slot(snap, "floor")).unwrap_or("")
        } else {
            name.as_str()
        };
        let Some(temp) = area_temp_fact(&rows, snap.unit_system, speech, &snap.language) else {
            continue;
        };
        let pretty = speech.room_name(&fold(label)).map_or_else(|| preserve_name(label), str::to_string);
        parts.push(format!("{pretty} {temp}."));
    }
    parts.join(" ")
}

pub(super) fn climate_query(snap: &SpeechSnapshot, entities: &[&SpeechEntity], speech: Speech) -> String {
    let area = slot(snap, "area_name").or_else(|| slot(snap, "area")).unwrap_or("");
    let unit = speech.unit_word(snap.unit_system);
    let asking_setpoint = snap.intent.name == "HassGetState";
    for entity in entities {
        if asking_setpoint && entity.domain == "climate" {
            if entity.state.eq_ignore_ascii_case("off") {
                let line = speech.entity_line(&entity.name, &entity.state);
                if !line.trim().is_empty() {
                    return line.trim().to_string();
                }
            }
            if let Some((raw, ha)) = entity_setpoint(entity, snap.unit_system) {
                let temp = locale_temp(speak_converted(raw, ha, snap.unit_system), &snap.language);
                let target = if entity.name.trim().is_empty() { area } else { entity.name.as_str() };
                return speech.climate_at.replace("{target}", target).replace("{n}", &temp).replace("{unit}", unit).trim().to_string();
            }
        }
        if let Some((raw, ha)) = entity_temperature(entity, snap.unit_system) {
            let temp = locale_temp(speak_converted(raw, ha, snap.unit_system), &snap.language);
            let target = if !area.is_empty() {
                area
            } else if let Some(room) =
                entity.area_name.as_deref().filter(|s| !s.is_empty()).or_else(|| entity.area.as_deref().filter(|s| !s.is_empty()))
            {
                room
            } else {
                entity.name.as_str()
            };
            return speech.temp_reading.replace("{target}", target).replace("{n}", &temp).replace("{unit}", unit).trim().to_string();
        }
        if entity.domain != "climate" && entity.domain != "weather" {
            continue;
        }
        let line = speech.entity_line(&entity.name, &entity.state);
        if entity.name.trim().is_empty() && line.trim().is_empty() {
            continue;
        }
        return line.trim().to_string();
    }
    String::new()
}

pub(super) fn area_temp_fact(entities: &[&SpeechEntity], unit_system: UnitSystem, speech: Speech, pack: &str) -> Option<String> {
    // A room sensor reads the room; a thermostat often sits on the warm radiator.
    let (thermostats, sensors): (Vec<&SpeechEntity>, Vec<&SpeechEntity>) = entities.iter().partition(|entity| entity.domain == "climate");
    for entity in sensors.into_iter().chain(thermostats) {
        let Some((raw, ha)) = entity_temperature(entity, unit_system) else {
            continue;
        };
        let temp = locale_temp(speak_converted(raw, ha, unit_system), pack);
        let unit = speech.unit_word(unit_system);
        return Some(format!("{temp} {unit}"));
    }
    None
}

fn preserve_name(raw: &str) -> String {
    raw.replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fold(text: &str) -> String {
    text.to_lowercase().replace('ü', "u").replace('ä', "a").replace('ö', "o").replace('ß', "ss").replace(' ', "")
}
