//! Light color, color-temperature, and brightness status rendering for `HassGetState` queries.

use crate::lang::Speech;
use crate::types::{SpeechEntity, SpeechSnapshot};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LightAsk {
    Color,
    Brightness,
    Settings,
}

fn light_ask_kind(utterance: Option<&str>) -> Option<LightAsk> {
    let low = utterance?.to_lowercase();
    if low.contains("farbe") || low.contains("color") || low.contains("colour") || low.contains("farbtemperatur") {
        return Some(LightAsk::Color);
    }
    if low.contains("helligkeit")
        || low.contains("wie hell")
        || low.contains("how bright")
        || low.contains("brightness")
        || low.contains("prozent")
        || low.contains("percent")
    {
        return Some(LightAsk::Brightness);
    }
    if low.contains("eingestellt") || low.contains("gesetzt") || low.contains("how is the light set") {
        return Some(LightAsk::Settings);
    }
    None
}

pub(super) fn light_detail_query(snap: &SpeechSnapshot, entities: &[&SpeechEntity], speech: Speech) -> Option<String> {
    let ask = light_ask_kind(snap.utterance.as_deref())?;
    let lights: Vec<&SpeechEntity> =
        entities.iter().copied().filter(|e| e.domain == "light" && !matches!(e.state.as_str(), "unavailable" | "unknown")).collect();
    if lights.is_empty() {
        return None;
    }
    let de = snap.language.to_ascii_lowercase().starts_with("de");
    let on_lights: Vec<&SpeechEntity> = lights.iter().copied().filter(|e| e.state == "on").collect();
    let target = on_lights.first().copied().unwrap_or(lights[0]);
    let label = if !target.name.trim().is_empty() { target.name.trim().to_string() } else { speech.light_noun.to_string() };

    if on_lights.is_empty() {
        return Some(speech.entity_line(&label, "off"));
    }

    let pct = brightness_pct(target);
    let color = describe_light_color(target, de);
    if pct.is_none() && color.is_none() {
        return None;
    }

    let line = match (ask, color, pct) {
        (LightAsk::Color, Some(col), Some(p)) => {
            if de {
                format!("{label} ist auf {col} eingestellt, bei {p} Prozent Helligkeit.")
            } else {
                format!("{label} is set to {col} at {p} percent brightness.")
            }
        }
        (LightAsk::Color, Some(col), None) => {
            if de {
                format!("{label} ist auf {col} eingestellt.")
            } else {
                format!("{label} is set to {col}.")
            }
        }
        (LightAsk::Brightness, _, Some(p)) => {
            if de {
                format!("{label} ist auf {p} Prozent Helligkeit.")
            } else {
                format!("{label} is at {p} percent brightness.")
            }
        }
        (_, Some(col), Some(p)) => {
            if de {
                format!("{label} ist an, Farbe {col}, {p} Prozent Helligkeit.")
            } else {
                format!("{label} is on, {col}, at {p} percent brightness.")
            }
        }
        (_, Some(col), None) => {
            if de {
                format!("{label} ist an, Farbe {col}.")
            } else {
                format!("{label} is on, {col}.")
            }
        }
        (_, None, Some(p)) => {
            if de {
                format!("{label} ist an bei {p} Prozent Helligkeit.")
            } else {
                format!("{label} is on at {p} percent brightness.")
            }
        }
        (_, None, None) => return None,
    };
    Some(line)
}

fn brightness_pct(entity: &SpeechEntity) -> Option<u32> {
    let raw = entity.attributes.get("brightness")?.as_f64()?;
    if !(0.0..=255.0).contains(&raw) {
        return None;
    }
    Some(((raw * 100.0) / 255.0).round().clamp(1.0, 100.0) as u32)
}

fn describe_light_color(entity: &SpeechEntity, de: bool) -> Option<String> {
    let mode = entity.attributes.get("color_mode").and_then(|v| v.as_str()).unwrap_or("");
    let kelvin = entity.attributes.get("color_temp_kelvin").and_then(|v| v.as_f64()).map(|k| k.round() as u32);

    if mode == "color_temp" {
        if let Some(k) = kelvin {
            return Some(kelvin_label(k, de));
        }
    }

    if let Some((h, s)) = hs_from_attrs(entity) {
        if s < 15.0 {
            if let Some(k) = kelvin {
                return Some(kelvin_label(k, de));
            }
            return Some(if de { "Weiß" } else { "white" }.to_string());
        }
        return Some(hue_to_name(h, de).to_string());
    }

    kelvin.map(|k| kelvin_label(k, de))
}

fn kelvin_label(k: u32, de: bool) -> String {
    if de {
        let tone = if k <= 3000 {
            "Warmweiß"
        } else if k <= 4500 {
            "Neutralweiß"
        } else {
            "Kaltweiß"
        };
        format!("{tone} ({k} Kelvin)")
    } else {
        let tone = if k <= 3000 {
            "warm white"
        } else if k <= 4500 {
            "neutral white"
        } else {
            "cool white"
        };
        format!("{tone} ({k} Kelvin)")
    }
}

fn hs_from_attrs(entity: &SpeechEntity) -> Option<(f64, f64)> {
    if let Some(arr) = entity.attributes.get("hs_color").and_then(|v| v.as_array()) {
        if arr.len() >= 2 {
            if let (Some(h), Some(s)) = (arr[0].as_f64(), arr[1].as_f64()) {
                return Some((h.rem_euclid(360.0), s.clamp(0.0, 100.0)));
            }
        }
    }
    let arr = entity.attributes.get("rgb_color").and_then(|v| v.as_array())?;
    if arr.len() < 3 {
        return None;
    }
    let (r, g, b) = (arr[0].as_f64()? / 255.0, arr[1].as_f64()? / 255.0, arr[2].as_f64()? / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let s = if max <= 0.0 { 0.0 } else { (delta / max) * 100.0 };
    if delta <= 1e-6 {
        return Some((0.0, 0.0));
    }
    let mut h = if (max - r).abs() <= 1e-6 {
        60.0 * (((g - b) / delta) % 6.0)
    } else if (max - g).abs() <= 1e-6 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    if h < 0.0 {
        h += 360.0;
    }
    Some((h, s))
}

fn hue_to_name(h: f64, de: bool) -> &'static str {
    let h = h.rem_euclid(360.0);
    if de {
        if !(15.0..345.0).contains(&h) {
            "Rot"
        } else if h < 45.0 {
            "Orange"
        } else if h < 72.0 {
            "Gelb"
        } else if h < 165.0 {
            "Grün"
        } else if h < 200.0 {
            "Türkis"
        } else if h < 255.0 {
            "Blau"
        } else if h < 305.0 {
            "Lila"
        } else {
            "Pink"
        }
    } else if !(15.0..345.0).contains(&h) {
        "red"
    } else if h < 45.0 {
        "orange"
    } else if h < 72.0 {
        "yellow"
    } else if h < 165.0 {
        "green"
    } else if h < 200.0 {
        "cyan"
    } else if h < 255.0 {
        "blue"
    } else if h < 305.0 {
        "purple"
    } else {
        "pink"
    }
}

#[cfg(test)]
mod tests {
    use crate::speech::render_snapshot;
    use crate::types::{SpeechEntity, SpeechIntent, SpeechSlot, SpeechSnapshot, UnitSystem};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn light_snap(utterance: &str, state: &str, attrs: BTreeMap<String, serde_json::Value>) -> SpeechSnapshot {
        SpeechSnapshot {
            schema_version: "1".into(),
            language: "de".into(),
            personality: "default".into(),
            unit_system: UnitSystem::Metric,
            now: "2027-01-02T14:00:00+01:00".into(),
            intent: SpeechIntent {
                name: "HassGetState".into(),
                slots: vec![
                    SpeechSlot { name: "area".into(), value: "wohnzimmer".into() },
                    SpeechSlot { name: "domain".into(), value: "light".into() },
                ],
            },
            outcome: "success".into(),
            entities: vec![SpeechEntity {
                entity_id: "light.wohnzimmer".into(),
                name: "Wohnzimmer Licht".into(),
                domain: "light".into(),
                state: state.into(),
                area: Some("wohnzimmer".into()),
                area_name: Some("Wohnzimmer".into()),
                device_class: None,
                attributes: attrs,
            }],
            calendar_events: vec![],
            media_queue: vec![],
            forecast: vec![],
            hourly: vec![],
            speaker: None,
            utterance: Some(utterance.into()),
        }
    }

    #[test]
    fn color_and_brightness_queries_speak_real_light_attributes() {
        let mut rgb_attrs = BTreeMap::new();
        rgb_attrs.insert("color_mode".into(), json!("xy"));
        rgb_attrs.insert("rgb_color".into(), json!([255, 165, 0]));
        rgb_attrs.insert("brightness".into(), json!(76));
        let snap = light_snap("Welche Farbe ist im Wohnzimmer eingestellt?", "on", rgb_attrs.clone()).sanitize().unwrap();
        let out = render_snapshot(&snap);
        assert_eq!(out.speech, "Wohnzimmer Licht ist auf Orange eingestellt, bei 30 Prozent Helligkeit.");

        let bright = light_snap("Wie hell ist das Licht im Wohnzimmer?", "on", rgb_attrs).sanitize().unwrap();
        assert_eq!(render_snapshot(&bright).speech, "Wohnzimmer Licht ist auf 30 Prozent Helligkeit.");

        let mut ct_attrs = BTreeMap::new();
        ct_attrs.insert("color_mode".into(), json!("color_temp"));
        ct_attrs.insert("color_temp_kelvin".into(), json!(2000));
        ct_attrs.insert("brightness".into(), json!(76));
        let ct = light_snap("Welche Farbe ist im Wohnzimmer eingestellt?", "on", ct_attrs).sanitize().unwrap();
        assert_eq!(render_snapshot(&ct).speech, "Wohnzimmer Licht ist auf Warmweiß (2000 Kelvin) eingestellt, bei 30 Prozent Helligkeit.");
    }
}
