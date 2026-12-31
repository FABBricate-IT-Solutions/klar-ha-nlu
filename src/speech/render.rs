//! Factual post-execute lines from a sanitized snapshot.

use crate::lang::{LangId, Speech};
use crate::types::{SpeechEntity, SpeechRenderOut, SpeechSnapshot};
use crate::units::{speak_temp, TempScale};

use super::calendar_when::spoken_start;
use super::render_climate::{climate_query, floor_temps};
use super::render_media::{media_action, media_status};
use super::render_place::{color_word, empty_place, slot};
use super::render_weather::weather_query;

pub fn render_snapshot(snap: &SpeechSnapshot) -> SpeechRenderOut {
    let speech = pack_for(&snap.language);
    let spoken = if snap.outcome == "error" { speech.unknown.to_string() } else { interpolate(snap, speech) };
    SpeechRenderOut { speech: spoken, quiet_ack: false, source: "post_execute", matched_rule: None }
}

pub(super) fn pretty_where_phrase(snap: &SpeechSnapshot, speech: Speech) -> String {
    pretty_where(snap, speech).phrase
}

fn interpolate(snap: &SpeechSnapshot, speech: Speech) -> String {
    let target = pretty_where(snap, speech);
    let line = interpolate_line(snap, speech, &target.phrase);
    let line = match plural_verbs(&snap.language) {
        Some(verbs) if target.plural => pluralize(&line, &target.phrase, verbs),
        _ => line,
    };
    if line.starts_with(&target.phrase) {
        cap_first(&line)
    } else {
        line
    }
}

struct Target {
    phrase: String,
    plural: bool,
}
impl Target {
    fn one(phrase: String) -> Self {
        Self { phrase, plural: false }
    }
}

fn plural_verbs(language: &str) -> Option<(&'static str, &'static str)> {
    let code = language.to_ascii_lowercase().replace('-', "_");
    match code.as_str() {
        "de_at" => return Some(("is", "san")),
        "de_ch" => return Some(("isch", "sind")),
        _ => {}
    }
    match code.split('_').next()? {
        "en" => Some(("is", "are")),
        "de" => Some(("ist", "sind")),
        "nl" => Some(("staat", "staan")),
        _ => None,
    }
}

fn pluralize(line: &str, target: &str, (one, many): (&str, &str)) -> String {
    line.replacen(&format!("{target} {one} "), &format!("{target} {many} "), 1)
}

fn interpolate_line(snap: &SpeechSnapshot, speech: Speech, where_: &str) -> String {
    let name = snap.intent.name.as_str();
    if is_query(name) {
        return query_speech(snap, speech);
    }
    if let Some(line) = media_action(name, where_, snap, speech) {
        return line;
    }
    if let Some(line) = timer_action(name, speech) {
        return line;
    }
    if let Some(line) = speech.list_reply(name, slot(snap, "item")) {
        return line;
    }
    match name {
        "HassTurnOn" if domain_of(snap) == "scene" => fill(speech.turn_on_scene, where_, "", ""),
        "HassTurnOn" if domain_of(snap) == "cover" => fill(speech.cover_open, where_, "", ""),
        "HassTurnOff" if domain_of(snap) == "cover" => fill(speech.cover_close, where_, "", ""),
        "HassTurnOn" if domain_of(snap) == "lock" => fill(speech.lock, where_, "", ""),
        "HassTurnOff" if domain_of(snap) == "lock" => fill(speech.unlock, where_, "", ""),
        "HassTurnOn" => fill(speech.turn_on, where_, "", ""),
        "HassTurnOff" => fill(speech.turn_off, where_, "", ""),
        "HassToggle" => fill(speech.toggle, where_, "", ""),
        "HassLightSet" => light_set(snap, speech, where_),
        "HassSetPosition" => match slot(snap, "position") {
            Some(n) => fill(speech.set_position, where_, n, ""),
            None => speech.unknown.to_string(),
        },
        "HassStopMoving" => fill(speech.done, where_, "", ""),
        "HassClimateSetTemperature" => climate_set(snap, speech, where_),
        "HassVacuumStart" => fill(speech.vacuum_start, where_, "", ""),
        "HassVacuumReturnToBase" => fill(speech.vacuum_dock, where_, "", ""),
        "HassFanSetSpeed" | "HassFanSetPercentage" => match slot(snap, "percentage") {
            Some(n) => fill(speech.fan_set, where_, n, ""),
            None => speech.unknown.to_string(),
        },
        "KlarGetCalendarEvents" | "KlarCreateCalendarEvent" | "KlarDeleteCalendarEvent" | "KlarMoveCalendarEvent" | "KlarNoMusicPlayer" => {
            calendar_speech(snap, speech)
        }
        _ => {
            if !where_.is_empty() {
                fill(speech.done, where_, "", "")
            } else {
                speech.unknown.to_string()
            }
        }
    }
}

fn light_set(snap: &SpeechSnapshot, speech: Speech, where_: &str) -> String {
    if let Some(color) = color_word(slot(snap, "color"), &snap.language) {
        return fill(speech.light_color, where_, "", &color);
    }
    if let Some(level) = slot(snap, "brightness").or_else(|| slot(snap, "percentage")) {
        return fill(speech.light_set, where_, level, "");
    }
    match slot(snap, "brightness_step") {
        Some(step) if matches!(step.to_ascii_lowercase().as_str(), "down" | "decrease" | "dimmer" | "dunkler" | "-") => {
            fill(speech.light_step_down, where_, "", "")
        }
        Some(_) => fill(speech.light_step_up, where_, "", ""),
        None => speech.unknown.to_string(),
    }
}

fn climate_set(snap: &SpeechSnapshot, speech: Speech, where_: &str) -> String {
    let Some(raw) = slot(snap, "temperature") else {
        return speech.unknown.to_string();
    };
    // bind_set_temp stores the target in HA Celsius. Entity unit labels describe readings, not this slot.
    let temp = super::weather_i18n::locale_temp(speak_temp(raw, TempScale::Celsius, snap.unit_system), &snap.language);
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
    let folded = fold(target);
    let noun = fold(noun);
    !noun.is_empty() && (folded == noun || folded.contains(&noun) || noun.contains(&folded))
}

fn timer_action(name: &str, speech: Speech) -> Option<String> {
    Some(match name {
        "HassStartTimer" | "HassIncreaseTimer" | "HassDecreaseTimer" => speech.timer_start.to_string(),
        "HassCancelTimer" => speech.timer_cancel.to_string(),
        "HassPauseTimer" => speech.timer_pause.to_string(),
        _ => return None,
    })
}

fn query_speech(snap: &SpeechSnapshot, speech: Speech) -> String {
    if let Some(line) = super::render_window::window_list(snap) {
        return line;
    }
    let status = slot(snap, "media_status").unwrap_or("");
    if !status.is_empty() {
        return media_status(snap, status, speech);
    }
    let entities: Vec<&SpeechEntity> = snap.entities.iter().filter(|entity| !is_infra(entity)).collect();
    if snap.intent.name == "HassClimateGetTemperature" {
        if slot(snap, "floor").is_some() {
            let line = floor_temps(snap, speech, &entities);
            return if line.is_empty() { empty_place(&snap.language) } else { line };
        }
        if entities.is_empty() {
            return String::new();
        }
        let line = climate_query(snap, &entities, speech);
        if !line.is_empty() {
            return line;
        }
    }
    if is_place_query(snap, &entities) {
        return crate::speech::render_status::place_status(snap, &entities, speech, &snap.language);
    }
    if let Some(line) = weather_query(snap) {
        return line;
    }
    if entities.iter().any(|entity| entity.domain == "climate") {
        let line = climate_query(snap, &entities, speech);
        if !line.is_empty() {
            return line;
        }
    }
    if entities.is_empty() {
        return String::new();
    }
    let lights: Vec<_> = entities.iter().filter(|entity| entity.domain == "light").copied().collect();
    if lights.len() >= 2 {
        return light_counts(&lights, speech);
    }
    entities
        .iter()
        .take(4)
        .filter_map(|entity| {
            let line = speech.entity_line(&entity.name, &entity.state);
            if entity.name.trim().is_empty() && line.trim().is_empty() {
                return None;
            }
            Some(line.trim().to_string())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn cap_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn light_counts(lights: &[&SpeechEntity], speech: Speech) -> String {
    let on = lights.iter().filter(|entity| entity.state == "on").count();
    let off = lights.iter().filter(|entity| entity.state == "off").count();
    let mut bits = Vec::new();
    if on > 0 {
        bits.push(speech.lights_on.replace("{n}", &on.to_string()));
    }
    if off > 0 {
        bits.push(speech.lights_off.replace("{n}", &off.to_string()));
    }
    bits.join(", ") + "."
}

fn calendar_speech(snap: &SpeechSnapshot, speech: Speech) -> String {
    let need = slot(snap, "need").unwrap_or("");
    let cue = slot(snap, "cue").unwrap_or("");
    if matches!(need, "title") || cue == "need_title" {
        return speech.calendar_need_title.to_string();
    }
    if matches!(need, "when") || cue == "need_when" {
        return speech.calendar_need_when.to_string();
    }
    if matches!(need, "which") || cue == "which" {
        return speech.calendar_which.to_string();
    }
    if matches!(cue, "none") {
        return speech.calendar_none.to_string();
    }
    if matches!(cue, "readonly") {
        return speech.calendar_readonly.to_string();
    }
    if matches!(cue, "no_uid") {
        return speech.calendar_no_uid.to_string();
    }
    match snap.intent.name.as_str() {
        "KlarNoMusicPlayer" => speech.no_music_player.to_string(),
        "KlarGetCalendarEvents" => calendar_line(snap, speech),
        "KlarCreateCalendarEvent" => fill_named(speech.calendar_created, snap, speech),
        "KlarDeleteCalendarEvent" => fill_named(speech.calendar_deleted, snap, speech),
        "KlarMoveCalendarEvent" => fill_named(speech.calendar_moved, snap, speech),
        _ => calendar_line(snap, speech),
    }
}

fn calendar_line(snap: &SpeechSnapshot, speech: Speech) -> String {
    if snap.calendar_events.is_empty() {
        return speech.calendar_empty.to_string();
    }
    let items = snap
        .calendar_events
        .iter()
        .map(|event| {
            if event.start.is_empty() {
                event.summary.clone()
            } else {
                format!("{} {}", event.summary, spoken_start(&event.start, &snap.now, &snap.language, speech))
            }
        })
        .collect::<Vec<_>>()
        .join(". ");
    speech.calendar_list.replace("{items}", &items)
}

fn fill_named(template: &str, snap: &SpeechSnapshot, speech: Speech) -> String {
    let when = spoken_start(slot(snap, "when").unwrap_or(""), &snap.now, &snap.language, speech);
    template.replace("{when}", &when).replace("{summary}", slot(snap, "summary").unwrap_or(""))
}

fn pretty_where(snap: &SpeechSnapshot, speech: Speech) -> Target {
    let media = is_media(snap);
    let name_slot = named_device(snap);
    if let Some(name) = name_slot.filter(|name| !generic_light(name) || media) {
        return Target::one(spoken_device(name, slot(snap, "entity_id").unwrap_or(""), speech));
    }
    let room = room_from_id(slot(snap, "entity_id").or_else(|| snap.entities.first().map(|entity| entity.entity_id.as_str())), speech)
        .or_else(|| slot(snap, "area_name").or_else(|| slot(snap, "area")).map(|area| roomish(area, speech)));
    let entity_name = snap.entities.iter().map(|entity| entity.name.as_str()).find(|name| !name.is_empty() && !name.contains('.'));
    if let (Some(room), true) = (room.as_deref(), !media) {
        if entity_name.is_some_and(generic_light)
            || name_slot.is_some_and(generic_light)
            || (entity_name.is_none() && domain_of(snap) == "light")
        {
            return Target::one(area_light_phrase(room, speech));
        }
    }
    if let Some(name) = name_slot {
        return Target::one(spoken_device(name, slot(snap, "entity_id").unwrap_or(""), speech));
    }
    let names = spoken_targets(snap, speech);
    if names.len() > MAX_SPOKEN_TARGETS && domain_of(snap) == "light" {
        if let Some(room) = room.as_deref() {
            return Target { phrase: room_phrase(speech.area_lights, room, speech), plural: speech.area_lights != speech.area_light };
        }
    }
    if names.len() > 1 {
        return Target { phrase: join_list(&names, speech.and_join), plural: true };
    }
    if let Some(name) = entity_name {
        return Target::one(spoken_device(name, slot(snap, "entity_id").unwrap_or(""), speech));
    }
    if let Some(room) = room.filter(|_| !media) {
        return Target::one(area_light_phrase(&room, speech));
    }
    if let Some(entity_id) = slot(snap, "entity_id") {
        return Target::one(spoken_device("", entity_id, speech));
    }
    Target::one(speech.or_home.to_string())
}

const MAX_SPOKEN_TARGETS: usize = 4;

fn named_device(snap: &SpeechSnapshot) -> Option<&str> {
    slot(snap, "name").filter(|name| !name.is_empty() && !name.contains('.'))
}

fn spoken_targets(snap: &SpeechSnapshot, speech: Speech) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for entity in snap.entities.iter().filter(|entity| !is_infra(entity)) {
        let name = entity.name.trim();
        if name.is_empty() || name.contains('.') {
            continue;
        }
        let spoken = spoken_device(name, &entity.entity_id, speech);
        let folded = spoken.to_lowercase();
        if !spoken.is_empty() && !names.iter().any(|seen| seen.to_lowercase() == folded) {
            names.push(spoken);
        }
    }
    names
}

fn join_list(names: &[String], and: &str) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{}{and}{last}", rest.join(", ")),
    }
}

fn is_media(snap: &SpeechSnapshot) -> bool {
    snap.intent.name.starts_with("HassMedia")
        || snap.intent.name.starts_with("Mass")
        || domain_of(snap) == "media_player"
        || slot(snap, "entity_id").is_some_and(|id| id.starts_with("media_player."))
}

fn generic_light(name: &str) -> bool {
    matches!(name.trim().to_lowercase().as_str(), "licht" | "light" | "lampe" | "lamp" | "leuchte")
}

fn light_word(name: &str, speech: Speech) -> bool {
    // Fold the name and the pack noun the same way, so "lumière" and Turkish "ışık" both count as light words.
    let folded = crate::parse::normalize::fold_latin(name);
    let noun = crate::parse::normalize::fold_latin(speech.light_noun);
    (!noun.is_empty() && (folded == noun || folded.contains(&noun)))
        || ["licht", "light", "lampe", "lamp", "leuchte", "lumiere"].iter().any(|token| folded.contains(token))
}

fn area_light_phrase(room: &str, speech: Speech) -> String {
    room_phrase(speech.area_light, room, speech)
}

fn room_phrase(template: &str, room: &str, speech: Speech) -> String {
    let loc = if speech.feminine_article(room) { speech.loc_in_der.replace("{room}", room) } else { speech.loc_in.replace("{room}", room) };
    template.replace("{loc}", &loc)
}

fn spoken_device(name: &str, entity_id: &str, speech: Speech) -> String {
    let domain = entity_id.split_once('.').map(|(head, _)| head).unwrap_or("");
    let mut pretty = name.trim().to_string();
    if pretty.is_empty() || pretty.contains('.') {
        pretty = entity_id.split_once('.').map(|(_, tail)| tail.replace('_', " ")).unwrap_or_else(|| entity_id.replace('_', " "));
    }
    if pretty.is_empty() {
        return String::new();
    }
    // Keep HA / pack casing; do not Title-Case every word (L-20).
    if domain == "light" && !light_word(&pretty, speech) {
        return speech.light_name(&pretty);
    }
    pretty
}

fn room_from_id(entity_id: Option<&str>, speech: Speech) -> Option<String> {
    let id = entity_id?;
    let folded = fold(id);
    speech.room_names.iter().find(|(key, _)| folded.contains(key)).map(|(_, name)| (*name).to_string())
}

pub(super) fn roomish(raw: &str, speech: Speech) -> String {
    let folded = fold(raw);
    if let Some(name) = speech.room_name(&folded) {
        return name.to_string();
    }
    for (key, name) in speech.room_names {
        if folded.contains(key) {
            return (*name).to_string();
        }
    }
    raw.to_string()
}

fn fill(template: &str, target: &str, n: &str, color: &str) -> String {
    template.replace("{target}", target).replace("{n}", n).replace("{color}", color).replace("{name}", target).replace("{loc}", target)
}

fn domain_of(snap: &SpeechSnapshot) -> &str {
    snap.entities
        .first()
        .map(|entity| entity.domain.as_str())
        .unwrap_or_else(|| slot(snap, "entity_id").and_then(|id| id.split_once('.')).map(|(domain, _)| domain).unwrap_or(""))
}

fn is_query(name: &str) -> bool {
    matches!(name, "HassGetState" | "HassClimateGetTemperature")
}

fn is_place_query(snap: &SpeechSnapshot, entities: &[&SpeechEntity]) -> bool {
    if slot(snap, "entity_id").is_some() {
        return false;
    }
    slot(snap, "floor").is_some()
        || slot(snap, "area").is_some()
        || slot(snap, "area_name").is_some()
        || entities.iter().any(|entity| entity.area_name.as_ref().is_some_and(|name| !name.is_empty()))
}

pub(super) fn pack_for(language: &str) -> Speech {
    LangId::from_tag(language).or_else(|| LangId::from_code(language)).unwrap_or(LangId::En).pack().speech
}

fn fold(text: &str) -> String {
    text.to_lowercase().replace('ü', "u").replace('ä', "a").replace('ö', "o").replace('ß', "ss").replace(' ', "")
}

fn is_infra(entity: &SpeechEntity) -> bool {
    let blob = format!("{} {}", entity.entity_id, entity.name).to_lowercase();
    [
        "satellite",
        "led_ring",
        "ledring",
        "cpu_temperature",
        "processor_temperature",
        "assist_satellite",
        "adaptive_lighting",
        "voice_led",
        "wake_sound",
        "child_lock",
    ]
    .iter()
    .any(|needle| blob.contains(needle))
}

#[cfg(test)]
#[path = "cover_lock_tests.rs"]
mod cover_lock_tests;
#[cfg(test)]
#[path = "multi_target_tests.rs"]
mod multi_target_tests;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
