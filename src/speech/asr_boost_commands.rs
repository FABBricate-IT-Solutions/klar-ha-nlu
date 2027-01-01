//! Multi-tier Klar command vocabulary & noise filtering for ASR prompt boosting.
//! Covers every intent domain Klar supports without leaking HA technical suffixes.

use crate::lang::Catalog;
use crate::parse::normalize::fold_umlaut;
use crate::types::HomeGraph;
use std::collections::HashSet;

/// Technical HA entity name fragments that poison STT prompts (e.g. `LDS-Status`, `Media`, `Player`, `Room`).
pub fn is_technical_noise_token(text: &str) -> bool {
    let folded = fold_umlaut(text);
    if matches!(
        folded.as_str(),
        "all"
            | "alle"
            | "ac"
            | "pc"
            | "tv"
            | "led"
            | "amp"
            | "usb"
            | "rgb"
            | "og"
            | "eg"
            | "kg"
            | "ml"
            | "front"
            | "door"
            | "night"
            | "movie"
            | "decke"
            | "termin"
            | "room"
            | "motion"
            | "detection"
            | "media"
            | "player"
            | "status"
            | "presence"
            | "belegung"
            | "satellite"
            | "sensor"
            | "switch"
            | "binary"
            | "button"
            | "battery"
            | "firmware"
            | "update"
            | "diagnostic"
            | "rssi"
            | "signal"
            | "uptime"
            | "wifi"
            | "zigbee"
            | "zwave"
            | "mqtt"
            | "entity"
            | "device"
            | "state"
            | "default"
            | "assist"
            | "unknown"
            | "unavailable"
            | "online"
            | "offline"
            | "enabled"
            | "disabled"
            | "identify"
            | "restart"
            | "reboot"
            | "power"
            | "voltage"
            | "current"
            | "energy"
            | "linkquality"
    ) {
        return true;
    }
    // Reject hyphen/underscore compounds ending in technical suffixes like `LDS-Status`, `ESP-Sensor`.
    if let Some((_, suffix)) = folded.rsplit_once(['-', '_']) {
        if matches!(
            suffix,
            "status"
                | "sensor"
                | "player"
                | "motion"
                | "button"
                | "switch"
                | "presence"
                | "detection"
                | "battery"
                | "firmware"
                | "update"
                | "signal"
                | "rssi"
                | "state"
                | "entity"
                | "device"
        ) {
            return true;
        }
    }
    false
}

/// Curated, ASR-confusable command vocabulary extracted dynamically from `Catalog` covering
/// every major Klar intent domain (covers, climate, media/MA, fan, vacuum, timer, list,
/// calendar, reminders, locks, brightness/scenes, weather).
///
/// Everyday trivial words (`an`, `aus`, `Licht`, `ein`) are excluded so they never distort
/// short commands; only distinctive multi-syllable or homophone-prone command anchors appear.
pub fn command_vocabulary_for_catalog(catalog: &Catalog, language: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    // Priority buckets ordered by ASR confusion impact across all 43 Klar intents.
    let sets = [
        catalog.cover_nouns(),
        catalog.curtain_nouns(),
        catalog.garage_cover(),
        catalog.vacuum_nouns(),
        catalog.climate_nouns(),
        catalog.fan_nouns(),
        catalog.timer_nouns(),
        catalog.shopping_names(),
        catalog.list_nouns(),
        catalog.calendar_nouns(),
        catalog.lock_nouns(),
        catalog.lock_verbs(),
        catalog.brightness(),
        catalog.scene_nouns(),
        catalog.media_nouns(),
        catalog.laundry_machines(),
        catalog.outlet_words(),
        catalog.temp_query(),
    ];

    for set in sets {
        let mut bucket: Vec<&str> = set
            .iter()
            .copied()
            .filter(|w| !w.contains(char::is_whitespace))
            .filter(|w| {
                let chars = w.chars().count();
                (5..=22).contains(&chars) && !is_technical_noise_token(w) && !catalog.is_filler(w)
            })
            .collect();
        // Prefer longer / umlaut / distinctive domain words first, deterministic order.
        bucket.sort_by(|a, b| {
            let a_uml = !a.is_ascii();
            let b_uml = !b.is_ascii();
            b_uml.cmp(&a_uml).then_with(|| a.len().cmp(&b.len())).then_with(|| a.cmp(b))
        });
        // Take top 3 most distinctive anchors per intent domain so every domain fits inside the 223-token budget.
        let mut taken = 0usize;
        for w in bucket {
            if taken >= 3 {
                break;
            }
            let folded = fold_umlaut(w);
            if seen.insert(folded) {
                out.push(capitalize_command_word(w, language));
                taken += 1;
            }
        }
    }

    // Add high-value Klar intent anchors not directly in single-word noun tables (reminders, Music Assistant, weather).
    let lang = language.split(['-', '_']).next().unwrap_or("en").to_ascii_lowercase();
    let extras: &[&str] = match lang.as_str() {
        "de" => &[
            "Rollladen",
            "Jalousie",
            "Vorhang",
            "Saugroboter",
            "Thermostat",
            "Ventilator",
            "Einkaufsliste",
            "Erinnerung",
            "Kalender",
            "Warteschlange",
            "Favoriten",
            "Helligkeit",
            "Garagentor",
            "Temperatur",
            "Wecker",
            "pausieren",
            "fortsetzen",
            "abschließen",
            "aufschließen",
            "stummschalten",
        ],
        "en" => &[
            "blinds",
            "curtains",
            "thermostat",
            "vacuum",
            "reminder",
            "calendar",
            "shopping",
            "brightness",
            "favorites",
            "playlist",
            "garage",
            "temperature",
            "timer",
            "unmute",
            "transfer",
        ],
        _ => &[],
    };
    for &word in extras {
        if seen.insert(fold_umlaut(word)) {
            out.push(word.to_string());
        }
    }
    out
}

/// Extract distinctive area & floor names from the home graph (filtering generic noise).
pub fn household_place_terms(home: &HomeGraph) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for area in &home.areas {
        for raw in std::iter::once(area.name.as_str()).chain(area.aliases.iter().map(String::as_str)) {
            let trimmed = raw.trim();
            let chars = trimmed.chars().count();
            if (4..=28).contains(&chars) && !is_technical_noise_token(trimmed) && seen.insert(fold_umlaut(trimmed)) {
                out.push(trimmed.to_string());
            }
        }
    }
    for floor in &home.floors {
        for raw in std::iter::once(floor.name.as_str()).chain(floor.aliases.iter().map(String::as_str)) {
            let trimmed = raw.trim();
            let chars = trimmed.chars().count();
            if (4..=28).contains(&chars) && !is_technical_noise_token(trimmed) && seen.insert(fold_umlaut(trimmed)) {
                out.push(trimmed.to_string());
            }
        }
    }
    out
}

fn capitalize_command_word(word: &str, language: &str) -> String {
    if !language.to_ascii_lowercase().starts_with("de") {
        return word.to_string();
    }
    // German nouns capitalize nicely in Whisper prompts; keep verbs lowercase if ending in -en/-ern/-eln unless obvious noun.
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if word.ends_with("ieren") || word.ends_with("schalten") || word.ends_with("setzen") || word.ends_with("schließen") {
        word.to_string()
    } else {
        first.to_uppercase().collect::<String>() + chars.as_str()
    }
}
