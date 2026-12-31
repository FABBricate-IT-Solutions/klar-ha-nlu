//! Temperature only. Operator `unit_system` vs HA climate/weather unit.
//! Integer pairing keeps `70°F → 21°C → 70°F` from drifting.

use crate::types::{Intent, SpeechEntity, UnitSystem};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempScale {
    Celsius,
    Fahrenheit,
}

impl TempScale {
    pub fn from_unit_system(system: UnitSystem) -> Self {
        match system {
            UnitSystem::Metric => Self::Celsius,
            UnitSystem::Imperial => Self::Fahrenheit,
        }
    }

    pub fn from_label(raw: &str) -> Self {
        let compact: String = raw.chars().filter(|ch| !ch.is_whitespace()).collect::<String>().to_ascii_lowercase();
        let letters: String = compact.chars().filter(|ch| ch.is_ascii_alphabetic()).collect();
        // "°F", "ºF", and "℉" are Fahrenheit. A missing label stays Celsius.
        if letters == "f" || letters.contains("fahrenheit") || compact.contains('℉') {
            return Self::Fahrenheit;
        }
        Self::Celsius
    }
}

/// Stable integer map used for spoken whole degrees. Uses `i64` so large inputs do not
/// overflow the intermediate multiply (R-12).
pub fn fahrenheit_to_celsius(f: i32) -> i32 {
    let f = i64::from(f);
    let c = ((f - 32) * 5 + 4) / 9;
    c.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn celsius_to_fahrenheit(c: i32) -> i32 {
    let c = i64::from(c);
    let f = (c * 9 + 2) / 5 + 32;
    f.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn fahrenheit_to_celsius_f(f: f64) -> f64 {
    (f - 32.0) * 5.0 / 9.0
}

pub fn celsius_to_fahrenheit_f(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}

/// Explicit `celsius` / `fahrenheit` / `°C` / `°F` on the utterance.
pub fn uttered_scale(tokens: &[String]) -> Option<TempScale> {
    tokens.iter().find_map(|token| token_scale(token))
}

fn token_scale(token: &str) -> Option<TempScale> {
    let raw = token.to_ascii_lowercase();
    if raw.contains("fahrenheit") || raw.contains("°f") {
        return Some(TempScale::Fahrenheit);
    }
    // "Grad" / "degrees" name the unit of the operator scale — they do not force Celsius (P-20).
    if raw.contains("celsius") || raw.contains("zelsius") || raw.contains("centigrade") || raw.contains("°c") {
        return Some(TempScale::Celsius);
    }
    None
}

/// Spoken number → HA Celsius (parse treats HA as metric).
pub fn to_ha_celsius(spoken: i32, tokens: &[String], operator: UnitSystem) -> i32 {
    let scale = uttered_scale(tokens).unwrap_or_else(|| TempScale::from_unit_system(operator));
    match scale {
        TempScale::Celsius => spoken,
        TempScale::Fahrenheit => fahrenheit_to_celsius(spoken),
    }
}

/// Rewrite a bound set-temp slot into the HA Celsius value.
pub fn bind_set_temp(intent: &mut Intent, tokens: &[String], operator: UnitSystem) {
    if intent.name != "HassClimateSetTemperature" {
        return;
    }
    if intent.slot("temperature_step").is_some() {
        return;
    }
    let Some(raw) = intent.slot("temperature") else {
        return;
    };
    let Ok(spoken) = raw.parse::<f64>() else {
        return;
    };
    let scale = uttered_scale(tokens).unwrap_or_else(|| TempScale::from_unit_system(operator));
    let ha = match scale {
        TempScale::Celsius => spoken,
        TempScale::Fahrenheit if nearly_int(spoken) => f64::from(fahrenheit_to_celsius(spoken.round() as i32)),
        TempScale::Fahrenheit => fahrenheit_to_celsius_f(spoken),
    };
    let text = if nearly_int(ha) { format!("{}", ha.round() as i32) } else { format_temp(ha) };
    if text == raw {
        return;
    }
    *intent = intent.clone().with_set("temperature", text);
}

pub fn convert_value(value: f64, from: TempScale, to: UnitSystem) -> f64 {
    let dest = TempScale::from_unit_system(to);
    if from == dest {
        return value;
    }
    match (from, dest) {
        (TempScale::Celsius, TempScale::Fahrenheit) => {
            if nearly_int(value) {
                f64::from(celsius_to_fahrenheit(value.round() as i32))
            } else {
                celsius_to_fahrenheit_f(value)
            }
        }
        (TempScale::Fahrenheit, TempScale::Celsius) => {
            if nearly_int(value) {
                f64::from(fahrenheit_to_celsius(value.round() as i32))
            } else {
                fahrenheit_to_celsius_f(value)
            }
        }
        (TempScale::Celsius, TempScale::Celsius) | (TempScale::Fahrenheit, TempScale::Fahrenheit) => value,
    }
}

pub fn format_temp(value: f64) -> String {
    if nearly_int(value) {
        return format!("{}", value.round() as i32);
    }
    let text = format!("{value:.1}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn spoken_unit_word(system: UnitSystem, de: bool) -> &'static str {
    match system {
        UnitSystem::Metric if de => "Grad Celsius",
        UnitSystem::Metric => "degrees Celsius",
        UnitSystem::Imperial if de => "Grad Fahrenheit",
        UnitSystem::Imperial => "degrees Fahrenheit",
    }
}

pub fn entity_setpoint(entity: &SpeechEntity, operator: UnitSystem) -> Option<(f64, TempScale)> {
    let raw = attr_num(entity, "temperature")?;
    Some((raw, entity_temp_scale(Some(entity), operator)))
}

pub fn entity_temperature(entity: &SpeechEntity, operator: UnitSystem) -> Option<(f64, TempScale)> {
    let raw = attr_num(entity, "current_temperature").or_else(|| attr_num(entity, "temperature")).or_else(|| sensor_state_temp(entity))?;
    Some((raw, entity_temp_scale(Some(entity), operator)))
}

fn sensor_state_temp(entity: &SpeechEntity) -> Option<f64> {
    if entity.device_class.as_deref() != Some("temperature") {
        return None;
    }
    entity.state.parse().ok()
}

pub fn entity_temp_scale(entity: Option<&SpeechEntity>, operator: UnitSystem) -> TempScale {
    let Some(entity) = entity else {
        return TempScale::from_unit_system(operator);
    };
    if let Some(label) = attr_str(entity, "temperature_unit").or_else(|| attr_str(entity, "unit_of_measurement")) {
        return TempScale::from_label(&label);
    }
    // HA climate and weather states often omit the unit once values are already in
    // the home unit system (H-05). A missing label follows the operator scale.
    TempScale::from_unit_system(operator)
}

pub fn speak_temp(raw: &str, ha: TempScale, operator: UnitSystem) -> String {
    let Ok(value) = raw.parse::<f64>() else {
        return raw.to_string();
    };
    format_temp(convert_value(value, ha, operator))
}

pub fn speak_converted(value: f64, ha: TempScale, operator: UnitSystem) -> String {
    format_temp(convert_value(value, ha, operator))
}

fn attr_str(entity: &SpeechEntity, key: &str) -> Option<String> {
    match entity.attributes.get(key)? {
        serde_json::Value::String(text) if !text.is_empty() => Some(text.clone()),
        serde_json::Value::Number(num) => Some(num.to_string()),
        _ => None,
    }
}

fn attr_num(entity: &SpeechEntity, key: &str) -> Option<f64> {
    match entity.attributes.get(key)? {
        serde_json::Value::Number(num) => num.as_f64(),
        serde_json::Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn nearly_int(value: f64) -> bool {
    (value - value.round()).abs() < 1e-6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::SpeechEntity;

    #[test]
    fn seventy_fahrenheit_round_trips() {
        assert_eq!(fahrenheit_to_celsius(70), 21);
        assert_eq!(celsius_to_fahrenheit(21), 70);
        assert_eq!(fahrenheit_to_celsius(32), 0);
        assert_eq!(celsius_to_fahrenheit(0), 32);
        assert_eq!(fahrenheit_to_celsius(212), 100);
        assert_eq!(celsius_to_fahrenheit(100), 212);
    }

    #[test]
    fn parse_uses_setting_unless_word_overrides() {
        let bare = ["set".into(), "to".into(), "70".into()];
        assert_eq!(to_ha_celsius(70, &bare, UnitSystem::Imperial), 21);
        // "Grad" follows the operator scale (P-20); only explicit celsius/fahrenheit override.
        assert_eq!(to_ha_celsius(21, &["21".into(), "grad".into()], UnitSystem::Metric), 21);
        assert_eq!(to_ha_celsius(70, &["70".into(), "grad".into()], UnitSystem::Imperial), 21);
        let explicit = ["70".into(), "fahrenheit".into()];
        assert_eq!(to_ha_celsius(70, &explicit, UnitSystem::Metric), 21);
        let celsius = ["21".into(), "celsius".into()];
        assert_eq!(to_ha_celsius(21, &celsius, UnitSystem::Imperial), 21);
    }

    #[test]
    fn integer_conversion_does_not_overflow() {
        let _ = fahrenheit_to_celsius(i32::MAX);
        let _ = fahrenheit_to_celsius(i32::MIN);
        let _ = celsius_to_fahrenheit(i32::MAX);
        let _ = celsius_to_fahrenheit(i32::MIN);
    }

    #[test]
    fn fahrenheit_labels_stay_fahrenheit() {
        for label in ["°F", "ºF", "℉", "F", "fahrenheit"] {
            assert_eq!(TempScale::from_label(label), TempScale::Fahrenheit, "{label}");
            assert_eq!(format_temp(convert_value(97.0, TempScale::from_label(label), UnitSystem::Imperial)), "97", "{label}");
        }
        assert_eq!(TempScale::from_label("°C"), TempScale::Celsius);
        assert_eq!(format_temp(convert_value(97.0, TempScale::Celsius, UnitSystem::Imperial)), "207");
    }

    #[test]
    fn speech_converts_celsius_snapshot_to_fahrenheit() {
        assert_eq!(format_temp(convert_value(21.0, TempScale::Celsius, UnitSystem::Imperial)), "70");
        assert_eq!(format_temp(convert_value(21.5, TempScale::Celsius, UnitSystem::Imperial)), "70.7");
        assert_eq!(format_temp(convert_value(21.5, TempScale::Celsius, UnitSystem::Metric)), "21.5");
        assert_eq!(spoken_unit_word(UnitSystem::Imperial, true), "Grad Fahrenheit");
        assert_eq!(spoken_unit_word(UnitSystem::Metric, true), "Grad Celsius");
        assert_eq!(spoken_unit_word(UnitSystem::Imperial, false), "degrees Fahrenheit");
        assert_eq!(spoken_unit_word(UnitSystem::Metric, false), "degrees Celsius");
    }

    #[test]
    fn sensor_state_counts_as_temperature() {
        let sensor = SpeechEntity {
            entity_id: "sensor.heizung_wohnzimmer_air_temperature_2".into(),
            name: "Heizung Wohnzimmer Temperatur".into(),
            domain: "sensor".into(),
            state: "21.5".into(),
            area: Some("wohnzimmer".into()),
            area_name: Some("Wohnzimmer".into()),
            device_class: Some("temperature".into()),
            attributes: std::collections::BTreeMap::from([("unit_of_measurement".into(), serde_json::json!("°C"))]),
        };
        let (raw, scale) = entity_temperature(&sensor, UnitSystem::Metric).expect("sensor temp");
        assert_eq!(raw, 21.5);
        assert_eq!(scale, TempScale::Celsius);
    }

    #[test]
    fn missing_unit_follows_operator_scale() {
        let tub = SpeechEntity {
            entity_id: "climate.hot_tub".into(),
            name: "Hot Tub".into(),
            domain: "climate".into(),
            state: "heat".into(),
            area: None,
            area_name: None,
            device_class: None,
            attributes: std::collections::BTreeMap::from([("current_temperature".into(), serde_json::json!(97.0))]),
        };
        let (raw, scale) = entity_temperature(&tub, UnitSystem::Imperial).expect("tub temp");
        assert_eq!(raw, 97.0);
        assert_eq!(scale, TempScale::Fahrenheit);
        assert_eq!(format_temp(convert_value(raw, scale, UnitSystem::Imperial)), "97");
    }

    #[test]
    fn humidity_sensor_is_not_temperature() {
        let sensor = SpeechEntity {
            entity_id: "sensor.wohnzimmer_humidity".into(),
            name: "Luftfeuchte".into(),
            domain: "sensor".into(),
            state: "45".into(),
            area: Some("wohnzimmer".into()),
            area_name: Some("Wohnzimmer".into()),
            device_class: Some("humidity".into()),
            attributes: std::collections::BTreeMap::new(),
        };
        assert!(entity_temperature(&sensor, UnitSystem::Metric).is_none());
    }
}
