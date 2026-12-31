//! Post-execute reply templates driven by `PolicyEffect::FormatReply` rules.
//! Matches on the executed intent + live HA snapshot and interpolates deterministic
//! placeholders (`{target}`, `{name}`, `{area}`, `{setpoint}`, `{current_temp}`, `{unit}`, …).

use crate::lang::Speech;
use crate::parse::normalize::{fold_umlaut, tokenize};
use crate::types::{
    when_is_empty, Intent, PolicyEffect, PolicyMatch, PolicyRule, SpeechEntity, SpeechRenderOut, SpeechSnapshot, UnitSystem,
};
use crate::units::{entity_temp_scale, entity_temperature, speak_converted, speak_temp, TempScale};
use std::collections::BTreeMap;

use super::render::{pack_for, pretty_where_phrase, render_snapshot, roomish};
use super::render_place::{color_word, slot};
use super::weather_i18n::locale_temp;

/// Render post-execute speech, applying the first matching enabled `FormatReply` policy rule.
pub fn render_snapshot_with_policies(snap: &SpeechSnapshot, policies: &[PolicyRule]) -> SpeechRenderOut {
    let base = render_snapshot(snap);
    if snap.outcome == "error" {
        return base;
    }
    let Some(rule) = first_format_reply_rule(policies, snap) else {
        return base;
    };
    let Some(template) = rule.payload.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return base;
    };
    let rendered = apply_template(template, snap, &base.speech);
    if rendered.is_empty() {
        return base;
    }
    SpeechRenderOut { speech: rendered, quiet_ack: base.quiet_ack, source: base.source, matched_rule: Some(rule.id.clone()) }
}

/// Preview an arbitrary reply template against a snapshot, returning `(rendered, default, placeholders)`.
pub fn render_snapshot_with_template(snap: &SpeechSnapshot, template: &str) -> (String, String, BTreeMap<String, String>) {
    let base = render_snapshot(snap);
    let placeholders = template_placeholders(snap, &base.speech);
    let trimmed = template.trim();
    let rendered = if trimmed.is_empty() {
        base.speech.clone()
    } else {
        let out = interpolate_map(trimmed, &placeholders);
        if out.is_empty() {
            base.speech.clone()
        } else {
            out
        }
    };
    (rendered, base.speech, placeholders)
}

/// Match a `FormatReply` rule's `when` clause against a parsed `Intent` (used by journal preview).
pub fn intent_matches_format_rule(when: &PolicyMatch, intent: &Intent, utterance: Option<&str>) -> bool {
    if when_is_empty(when) {
        return false;
    }
    if let Some(phrase) = when.phrase.as_deref() {
        if !utterance.is_some_and(|text| phrase_matches(phrase, text)) {
            return false;
        }
    }
    let domain = intent.slot("domain").or_else(|| intent.slot("entity_id").and_then(domain_of));
    let area_vals: Vec<&str> = [intent.slot("area"), intent.slot("area_name")].into_iter().flatten().collect();
    field_ci(when.intent.as_deref(), Some(intent.name.as_str()))
        && field_ci(when.domain.as_deref(), domain)
        && area_matches(when.area.as_deref(), &area_vals)
        && field_ci(when.entity_id.as_deref(), intent.slot("entity_id"))
        && field_ci(when.floor.as_deref(), intent.slot("floor"))
        && (!when.area_wide || intent.slot("area").is_some() || intent.slot("floor").is_some())
        && when.name.as_deref().is_none_or(|needle| {
            let hay = format!("{} {}", intent.slot("name").unwrap_or(""), intent.slot("entity_id").unwrap_or(""));
            fold_umlaut(&hay).contains(&fold_umlaut(needle))
        })
}

pub fn first_format_reply_rule<'a>(policies: &'a [PolicyRule], snap: &SpeechSnapshot) -> Option<&'a PolicyRule> {
    policies
        .iter()
        .filter(|rule| rule.enabled && rule.effect == PolicyEffect::FormatReply)
        .find(|rule| snapshot_matches_when(&rule.when, snap))
}

pub fn snapshot_matches_when(when: &PolicyMatch, snap: &SpeechSnapshot) -> bool {
    if when_is_empty(when) {
        return false;
    }
    if let Some(phrase) = when.phrase.as_deref() {
        if !snap.utterance.as_deref().is_some_and(|text| phrase_matches(phrase, text)) {
            return false;
        }
    }
    let primary = primary_entity(snap);
    let entity_id = slot(snap, "entity_id").or_else(|| primary.map(|e| e.entity_id.as_str()));
    let domain = slot(snap, "domain").or_else(|| primary.map(|e| e.domain.as_str())).or_else(|| entity_id.and_then(domain_of));
    let mut area_vals: Vec<&str> = Vec::new();
    for cand in
        [slot(snap, "area"), slot(snap, "area_name"), primary.and_then(|e| e.area.as_deref()), primary.and_then(|e| e.area_name.as_deref())]
            .into_iter()
            .flatten()
    {
        if !cand.is_empty() {
            area_vals.push(cand);
        }
    }
    let floor = slot(snap, "floor");
    let area_wide = slot(snap, "area").is_some() || slot(snap, "floor").is_some();

    field_ci(when.intent.as_deref(), Some(snap.intent.name.as_str()))
        && field_ci(when.domain.as_deref(), domain)
        && area_matches(when.area.as_deref(), &area_vals)
        && field_ci(when.entity_id.as_deref(), entity_id)
        && field_ci(when.floor.as_deref(), floor)
        && (!when.area_wide || area_wide)
        && when.name.as_deref().is_none_or(|needle| {
            let hay = format!(
                "{} {} {}",
                slot(snap, "name").unwrap_or(""),
                primary.map(|e| e.name.as_str()).unwrap_or(""),
                entity_id.unwrap_or("")
            );
            fold_umlaut(&hay).contains(&fold_umlaut(needle))
        })
}

pub fn template_placeholders(snap: &SpeechSnapshot, default_speech: &str) -> BTreeMap<String, String> {
    let speech = pack_for(&snap.language);
    let primary = primary_entity(snap);
    let domain = slot(snap, "domain")
        .or_else(|| primary.map(|e| e.domain.as_str()))
        .or_else(|| slot(snap, "entity_id").and_then(domain_of))
        .unwrap_or("")
        .to_string();

    let area = resolve_area(snap, primary, speech);
    let name = resolve_name(snap, primary);
    let target = resolve_target(snap, primary, &area, speech);
    let floor = slot(snap, "floor").unwrap_or("").to_string();

    let raw_state = primary.map(|e| e.state.clone()).unwrap_or_default();
    let state = if raw_state.is_empty() { String::new() } else { speech.state_word(&raw_state).to_string() };

    let (setpoint, current_temp, is_temp) = resolve_temperatures(snap, primary);
    let brightness = slot(snap, "brightness").or_else(|| slot(snap, "percentage")).unwrap_or("").to_string();
    let position = slot(snap, "position").unwrap_or("").to_string();
    let color = color_word(slot(snap, "color"), &snap.language).unwrap_or_default();

    let value = resolve_primary_value(snap, primary, &setpoint, &current_temp, &brightness, &position);
    let (unit, unit_short) = resolve_units(snap, primary, speech, is_temp, !brightness.is_empty() || !position.is_empty());
    let speaker = snap.speaker.as_deref().map(str::trim).unwrap_or("").to_string();

    let mut map = BTreeMap::new();
    map.insert("target".into(), target);
    map.insert("name".into(), name);
    map.insert("area".into(), area);
    map.insert("floor".into(), floor);
    map.insert("domain".into(), domain);
    map.insert("state".into(), state);
    map.insert("raw_state".into(), raw_state);
    map.insert("value".into(), value);
    map.insert("setpoint".into(), setpoint);
    map.insert("current_temp".into(), current_temp);
    map.insert("unit".into(), unit);
    map.insert("unit_short".into(), unit_short);
    map.insert("brightness".into(), brightness);
    map.insert("color".into(), color);
    map.insert("speaker".into(), speaker);
    map.insert("default".into(), default_speech.to_string());
    map
}

fn apply_template(template: &str, snap: &SpeechSnapshot, default_speech: &str) -> String {
    let placeholders = template_placeholders(snap, default_speech);
    interpolate_map(template, &placeholders)
}

fn interpolate_map(template: &str, placeholders: &BTreeMap<String, String>) -> String {
    let mut out = template.to_string();
    for (key, value) in placeholders {
        let token = format!("{{{key}}}");
        if out.contains(&token) {
            out = out.replace(&token, value);
        }
    }
    clean_spacing(&out)
}

fn clean_spacing(raw: &str) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = collapsed
        .replace(" ,", ",")
        .replace(" .", ".")
        .replace(" !", "!")
        .replace(" ?", "?")
        .replace(" :", ":")
        .replace(" ;", ";")
        .replace("( ", "(")
        .replace(" )", ")");
    while out.contains("  ") {
        out = out.replace("  ", " ");
    }
    let trimmed = out.trim().trim_start_matches([',', ';', ':']).trim();
    if trimmed.is_empty() {
        return String::new();
    }
    cap_first(trimmed)
}

fn cap_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn primary_entity(snap: &SpeechSnapshot) -> Option<&SpeechEntity> {
    if let Some(wanted) = slot(snap, "entity_id") {
        if let Some(found) = snap.entities.iter().find(|e| e.entity_id.eq_ignore_ascii_case(wanted)) {
            return Some(found);
        }
    }
    snap.entities.first()
}

fn resolve_area(snap: &SpeechSnapshot, primary: Option<&SpeechEntity>, speech: Speech) -> String {
    if let Some(name) = slot(snap, "area_name").or_else(|| primary.and_then(|e| e.area_name.as_deref())) {
        if !name.trim().is_empty() {
            return name.trim().to_string();
        }
    }
    if let Some(raw) = slot(snap, "area").or_else(|| primary.and_then(|e| e.area.as_deref())) {
        if !raw.trim().is_empty() {
            return roomish(raw.trim(), speech);
        }
    }
    String::new()
}

fn resolve_name(snap: &SpeechSnapshot, primary: Option<&SpeechEntity>) -> String {
    if let Some(name) = primary.map(|e| e.name.trim()).filter(|n| !n.is_empty() && !n.contains('.')) {
        return name.to_string();
    }
    if let Some(name) = slot(snap, "name").map(str::trim).filter(|n| !n.is_empty() && !n.contains('.')) {
        return name.to_string();
    }
    if let Some(id) = slot(snap, "entity_id").or_else(|| primary.map(|e| e.entity_id.as_str())) {
        return id.split_once('.').map(|(_, tail)| tail.replace('_', " ")).unwrap_or_else(|| id.replace('_', " "));
    }
    String::new()
}

fn resolve_target(snap: &SpeechSnapshot, primary: Option<&SpeechEntity>, area: &str, speech: Speech) -> String {
    if snap.intent.name == "HassClimateGetTemperature" && !area.is_empty() {
        return area.to_string();
    }
    let phrase = pretty_where_phrase(snap, speech);
    if !phrase.is_empty() {
        return phrase;
    }
    if !area.is_empty() {
        return area.to_string();
    }
    primary.map(|e| e.name.clone()).unwrap_or_default()
}

fn resolve_temperatures(snap: &SpeechSnapshot, primary: Option<&SpeechEntity>) -> (String, String, bool) {
    let mut setpoint = String::new();
    let mut current_temp = String::new();
    let mut is_temp = matches!(snap.intent.name.as_str(), "HassClimateGetTemperature" | "HassClimateSetTemperature");

    if let Some(raw_slot) = slot(snap, "temperature") {
        let formatted = locale_temp(speak_temp(raw_slot, TempScale::Celsius, snap.unit_system), &snap.language);
        setpoint = formatted;
        is_temp = true;
    }
    if let Some(entity) = primary {
        let scale = entity_temp_scale(Some(entity), snap.unit_system);
        if setpoint.is_empty() {
            if let Some(target_num) = attr_f64(entity, "temperature") {
                setpoint = locale_temp(speak_converted(target_num, scale, snap.unit_system), &snap.language);
                is_temp = true;
            }
        }
        if let Some((curr_num, curr_scale)) = entity_temperature(entity, snap.unit_system) {
            current_temp = locale_temp(speak_converted(curr_num, curr_scale, snap.unit_system), &snap.language);
            is_temp = true;
        }
    }
    (setpoint, current_temp, is_temp)
}

fn resolve_primary_value(
    snap: &SpeechSnapshot,
    primary: Option<&SpeechEntity>,
    setpoint: &str,
    current_temp: &str,
    brightness: &str,
    position: &str,
) -> String {
    match snap.intent.name.as_str() {
        "HassClimateGetTemperature" => {
            if !current_temp.is_empty() {
                current_temp.to_string()
            } else {
                setpoint.to_string()
            }
        }
        "HassClimateSetTemperature" => setpoint.to_string(),
        "HassGetState" if primary.is_some_and(|e| e.domain == "climate") => {
            if !setpoint.is_empty() {
                setpoint.to_string()
            } else {
                current_temp.to_string()
            }
        }
        "HassLightSet" | "HassFanSetSpeed" | "HassFanSetPercentage" if !brightness.is_empty() => brightness.to_string(),
        "HassSetPosition" if !position.is_empty() => position.to_string(),
        _ => {
            if !current_temp.is_empty() {
                current_temp.to_string()
            } else if !setpoint.is_empty() {
                setpoint.to_string()
            } else if !brightness.is_empty() {
                brightness.to_string()
            } else if !position.is_empty() {
                position.to_string()
            } else {
                primary.map(|e| e.state.clone()).unwrap_or_default()
            }
        }
    }
}

fn resolve_units(
    snap: &SpeechSnapshot,
    primary: Option<&SpeechEntity>,
    speech: Speech,
    is_temp: bool,
    is_percent: bool,
) -> (String, String) {
    if is_temp {
        let explicit = explicit_temp_unit(&snap.language, snap.unit_system);
        let short = short_temp_unit(&snap.language, speech);
        return (explicit.to_string(), short.to_string());
    }
    if is_percent {
        return ("%".into(), "%".into());
    }
    if let Some(unit) = primary.and_then(|e| e.attributes.get("unit_of_measurement")).and_then(|v| v.as_str()) {
        let clean = unit.trim();
        if !clean.is_empty() {
            return (clean.to_string(), clean.to_string());
        }
    }
    (String::new(), String::new())
}

fn explicit_temp_unit(language: &str, system: UnitSystem) -> &'static str {
    let base = language.to_ascii_lowercase();
    let code = base.split(['-', '_']).next().unwrap_or("en");
    match (code, system) {
        ("de" | "lb", UnitSystem::Metric) => "Grad Celsius",
        ("de" | "lb", UnitSystem::Imperial) => "Grad Fahrenheit",
        ("fr", UnitSystem::Metric) => "degrés Celsius",
        ("fr", UnitSystem::Imperial) => "degrés Fahrenheit",
        ("nl", UnitSystem::Metric) => "graden Celsius",
        ("nl", UnitSystem::Imperial) => "graden Fahrenheit",
        ("es", UnitSystem::Metric) => "grados Celsius",
        ("es", UnitSystem::Imperial) => "grados Fahrenheit",
        ("it", UnitSystem::Metric) => "gradi Celsius",
        ("it", UnitSystem::Imperial) => "gradi Fahrenheit",
        ("pt", UnitSystem::Metric) => "graus Celsius",
        ("pt", UnitSystem::Imperial) => "graus Fahrenheit",
        (_, UnitSystem::Metric) => "degrees Celsius",
        (_, UnitSystem::Imperial) => "degrees Fahrenheit",
    }
}

fn short_temp_unit(language: &str, speech: Speech) -> &'static str {
    let base = language.to_ascii_lowercase();
    let code = base.split(['-', '_']).next().unwrap_or("en");
    match code {
        "de" | "lb" => "Grad",
        "fr" => "degrés",
        "nl" => "graden",
        "es" => "grados",
        "it" => "gradi",
        "pt" => "graus",
        "en" => "degrees",
        _ => speech.unit_c,
    }
}

fn attr_f64(entity: &SpeechEntity, key: &str) -> Option<f64> {
    match entity.attributes.get(key)? {
        serde_json::Value::Number(num) => num.as_f64(),
        serde_json::Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn field_ci(expected: Option<&str>, actual: Option<&str>) -> bool {
    expected.is_none_or(|want| actual.is_some_and(|got| got.eq_ignore_ascii_case(want)))
}

fn area_matches(expected: Option<&str>, actuals: &[&str]) -> bool {
    let Some(want) = expected else {
        return true;
    };
    let folded = fold_umlaut(want.trim());
    actuals.iter().any(|got| fold_umlaut(got.trim()) == folded)
}

fn domain_of(entity_id: &str) -> Option<&str> {
    entity_id.split_once('.').map(|(domain, _)| domain)
}

fn phrase_matches(phrase: &str, text: &str) -> bool {
    let observed = fold_umlaut(text.trim());
    let candidate = fold_umlaut(phrase.trim());
    if observed.is_empty() || candidate.is_empty() {
        return false;
    }
    if observed == candidate {
        return true;
    }
    let tokens = tokenize(&observed);
    let words: Vec<&str> = candidate.split_whitespace().filter(|w| !w.is_empty()).collect();
    words.len() >= 2 && words.iter().all(|word| tokens.iter().any(|tok| tok == word))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{SpeechIntent, SpeechSlot};
    use serde_json::json;

    fn climate_snap(intent: &str) -> SpeechSnapshot {
        SpeechSnapshot {
            schema_version: "1".into(),
            language: "de".into(),
            personality: "default".into(),
            unit_system: UnitSystem::Metric,
            now: "2026-12-31T12:00:00+01:00".into(),
            intent: SpeechIntent {
                name: intent.into(),
                slots: vec![
                    SpeechSlot { name: "entity_id".into(), value: "climate.wohnzimmer_heizung".into() },
                    SpeechSlot { name: "area".into(), value: "wohnzimmer".into() },
                    SpeechSlot { name: "area_name".into(), value: "Wohnzimmer".into() },
                ],
            },
            outcome: "success".into(),
            entities: vec![SpeechEntity {
                entity_id: "climate.wohnzimmer_heizung".into(),
                name: "Heizung Wohnzimmer".into(),
                domain: "climate".into(),
                state: "heat".into(),
                area: Some("wohnzimmer".into()),
                area_name: Some("Wohnzimmer".into()),
                device_class: None,
                attributes: BTreeMap::from([
                    ("current_temperature".into(), json!(21.6)),
                    ("temperature".into(), json!(24)),
                    ("temperature_unit".into(), json!("°C")),
                ]),
            }],
            calendar_events: vec![],
            media_queue: vec![],
            forecast: vec![],
            hourly: vec![],
            speaker: Some("Lars".into()),
            utterance: Some("Wie ist die Heizung im Wohnzimmer eingestellt?".into()),
        }
    }

    #[test]
    fn format_reply_rule_interpolates_climate_placeholders() {
        let snap = climate_snap("HassGetState");
        let rules = vec![PolicyRule {
            id: "fmt-climate".into(),
            enabled: true,
            label: "Heizung Status".into(),
            when: PolicyMatch { intent: Some("HassGetState".into()), domain: Some("climate".into()), ..PolicyMatch::default() },
            effect: PolicyEffect::FormatReply,
            prefer: None,
            payload: Some("Im {area} steht die {name} auf {setpoint} {unit} – aktuell sind es {current_temp} {unit}.".into()),
        }];
        let out = render_snapshot_with_policies(&snap, &rules);
        assert_eq!(out.matched_rule.as_deref(), Some("fmt-climate"));
        assert_eq!(out.speech, "Im Wohnzimmer steht die Heizung Wohnzimmer auf 24 Grad Celsius – aktuell sind es 21,6 Grad Celsius.");
    }

    #[test]
    fn short_unit_and_speaker_cleanup_when_empty() {
        let mut snap = climate_snap("HassClimateGetTemperature");
        snap.speaker = None;
        let (rendered, _default, map) =
            render_snapshot_with_template(&snap, "{speaker}, im {area} sind es gerade {current_temp} {unit_short}.");
        assert_eq!(rendered, "Im Wohnzimmer sind es gerade 21,6 Grad.");
        assert_eq!(map.get("unit").map(String::as_str), Some("Grad Celsius"));
        assert_eq!(map.get("unit_short").map(String::as_str), Some("Grad"));
    }

    #[test]
    fn error_outcome_ignores_format_reply_rules() {
        let mut snap = climate_snap("HassGetState");
        snap.outcome = "error".into();
        let rules = vec![PolicyRule {
            id: "fmt-climate".into(),
            enabled: true,
            label: "Heizung Status".into(),
            when: PolicyMatch { domain: Some("climate".into()), ..PolicyMatch::default() },
            effect: PolicyEffect::FormatReply,
            prefer: None,
            payload: Some("Sollte nicht kommen".into()),
        }];
        let out = render_snapshot_with_policies(&snap, &rules);
        assert!(out.matched_rule.is_none());
        assert_ne!(out.speech, "Sollte nicht kommen");
    }

    #[test]
    fn default_placeholder_wraps_builtin_speech() {
        let snap = climate_snap("HassClimateGetTemperature");
        let (rendered, default, _map) = render_snapshot_with_template(&snap, "Alles klar {speaker}: {default}");
        assert_eq!(rendered, format!("Alles klar Lars: {default}"));
    }
}
