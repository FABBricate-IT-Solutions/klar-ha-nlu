//! Multi-tier Klar language lexicon & noise filtering for ASR prompt boosting.
//! Extracts real command words (verbs, domain nouns, colors, climate/media/timer/calendar/lock
//! anchors) dynamically from `Catalog` for all 67 compiled languages, while filtering HA technical
//! noise and foreign-language default room aliases.

use crate::lang::{Catalog, VerbKind};
use crate::parse::normalize::fold_umlaut;
use crate::types::HomeGraph;
use std::collections::{HashMap, HashSet};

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

/// Common Home Assistant English auto-aliases attached to non-English rooms (e.g. `living room` on `Wohnzimmer`).
fn is_english_default_room_alias(folded: &str) -> bool {
    matches!(
        folded,
        "living room"
            | "livingroom"
            | "living"
            | "lounge"
            | "dining room"
            | "diningroom"
            | "dining"
            | "bedroom"
            | "master"
            | "master bedroom"
            | "bathroom"
            | "bath"
            | "kitchen"
            | "hallway"
            | "hall"
            | "corridor"
            | "entryway"
            | "foyer"
            | "office"
            | "study"
            | "balcony"
            | "terrace"
            | "patio"
            | "porch"
            | "garden"
            | "backyard"
            | "apartment"
            | "house"
            | "home"
            | "groundfloor"
            | "ground floor"
            | "ground"
            | "downstairs"
            | "upstairs"
            | "first floor"
            | "second floor"
            | "basement"
            | "attic"
            | "laundry"
            | "pantry"
            | "utility"
            | "nursery"
            | "guest room"
            | "system"
    )
}

/// Extract clean canonical household area & floor names for `language`.
/// Primary names (`area.name` / `floor.name`) always come first; foreign-language HA default
/// aliases (such as English `living room`, `bathroom`, `groundfloor` on a German home) and
/// ASCII-folded duplicates (`kuche` vs `Küche`, `buero` vs `Büro`) are filtered out.
pub fn household_place_terms(home: &HomeGraph, language: &str) -> Vec<String> {
    let is_en = language.to_ascii_lowercase().starts_with("en");
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    // Pass 1: Primary area & floor names first (preserves true native orthography like `Küche`, `Büro`).
    let is_de = is_german_lang(language);
    let mut primary_areas: Vec<String> = Vec::new();
    for raw in home.areas.iter().map(|a| a.name.as_str()) {
        let trimmed = raw.trim();
        let chars = trimmed.chars().count();
        let folded = fold_umlaut(trimmed);
        if (3..=28).contains(&chars) && !is_technical_noise_token(trimmed) && seen.insert(folded) {
            out.push(trimmed.to_string());
            primary_areas.push(trimmed.to_string());
        }
    }
    for raw in home.floors.iter().map(|f| f.name.as_str()) {
        let trimmed = raw.trim();
        let chars = trimmed.chars().count();
        let folded = fold_umlaut(trimmed);
        if (3..=28).contains(&chars) && !is_technical_noise_token(trimmed) && seen.insert(folded) {
            out.push(trimmed.to_string());
        }
    }

    // German spoken smart-home commands heavily use room+device compounds (e.g. `Wohnzimmerlicht`,
    // `Esszimmerlicht`, `Wohnzimmerheizung`). Boost them directly for every area that has lights/climate!
    if is_de {
        let mut light_areas: HashSet<&str> = HashSet::new();
        let mut climate_areas: HashSet<&str> = HashSet::new();
        for e in &home.entities {
            if let Some(ref aid) = e.area {
                match e.domain.as_str() {
                    "light" => {
                        light_areas.insert(aid.as_str());
                    }
                    "climate" => {
                        climate_areas.insert(aid.as_str());
                    }
                    _ => {}
                }
            }
        }
        for area in &home.areas {
            let name = area.name.trim();
            if name.contains(char::is_whitespace) || !(4..=18).contains(&name.chars().count()) || is_technical_noise_token(name) {
                continue;
            }
            let stem = if name.ends_with("Küche") || name.ends_with("küche") {
                format!("{}n", &name[..name.len() - 1])
            } else {
                name.to_string()
            };
            if light_areas.contains(area.area_id.as_str()) {
                let comp = format!("{stem}licht");
                if seen.insert(fold_umlaut(&comp)) {
                    out.push(comp);
                }
            }
            if climate_areas.contains(area.area_id.as_str()) {
                let comp = format!("{stem}heizung");
                if seen.insert(fold_umlaut(&comp)) {
                    out.push(comp);
                }
            }
        }
    }
    let _ = primary_areas;

    // Pass 2: High-signal native aliases only (max 1 extra alias per area/floor, skipping English defaults on non-EN locales).
    for aliases in home.areas.iter().map(|a| &a.aliases).chain(home.floors.iter().map(|f| &f.aliases)) {
        for raw in aliases {
            let trimmed = raw.trim();
            let chars = trimmed.chars().count();
            let folded = fold_umlaut(trimmed);
            if !(4..=24).contains(&chars) || is_technical_noise_token(trimmed) {
                continue;
            }
            if !is_en && is_english_default_room_alias(&folded) {
                continue;
            }
            if is_german_lang(language) && is_folded_german_ascii(trimmed) {
                continue;
            }
            if seen.insert(folded) {
                out.push(trimmed.to_string());
                break;
            }
        }
    }
    out
}

/// Round-robin balanced command vocabulary extracted dynamically from `Catalog` for ANY of Klar's 67 languages:
/// covers domain nouns, Klar command verbs (`VerbKind`), colors, climate, media, timers, lists, calendar,
/// locks, windows, brightness, and scenes — in natural native orthography without folded ASCII artifacts.
pub fn command_vocabulary_for_catalog(catalog: &Catalog, language: &str) -> Vec<String> {
    let is_de = is_german_lang(language);
    let mut buckets: Vec<Vec<String>> = Vec::new();

    // 1. Domain & intent noun buckets directly from the active language's compiled `Catalog`.
    let noun_sets = [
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
        catalog.window_words(),
        catalog.brightness(),
        catalog.scene_nouns(),
        catalog.media_nouns(),
        catalog.laundry_machines(),
        catalog.outlet_words(),
        catalog.temp_query(),
        catalog.climate_heat(),
        catalog.climate_cool(),
        catalog.timer_cancel(),
        catalog.timer_pause(),
        catalog.playback_resume(),
        catalog.lock_verbs(),
        catalog.calendar_create(),
        catalog.calendar_delete(),
        catalog.calendar_move(),
    ];

    for set in noun_sets {
        let words = pick_clean_words(set.iter().copied(), catalog, language, 4, true);
        if !words.is_empty() {
            buckets.push(words);
        }
    }

    // 2. Klar command verbs across every major `VerbKind` known in this language pack!
    let mut by_kind: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
    for (word, kind) in catalog.verb_entries() {
        if matches!(
            kind,
            VerbKind::Dim
                | VerbKind::OpenDoor
                | VerbKind::Close
                | VerbKind::Stop
                | VerbKind::Toggle
                | VerbKind::Pause
                | VerbKind::Playback
                | VerbKind::Play
                | VerbKind::Next
                | VerbKind::Mute
                | VerbKind::Vacuum
                | VerbKind::Dock
                | VerbKind::Lock
                | VerbKind::CloseLock
                | VerbKind::Unlock
                | VerbKind::Timer
                | VerbKind::ListComplete
                | VerbKind::ListRemove
                | VerbKind::Climate
                | VerbKind::Temperature
                | VerbKind::Brightness
                | VerbKind::Speed
                | VerbKind::On
                | VerbKind::Off
                | VerbKind::Open
                | VerbKind::Up
                | VerbKind::Down
                | VerbKind::Lower
        ) {
            by_kind.entry(kind.as_str()).or_default().push(word);
        }
    }
    let priority_kinds = [
        "Dim",
        "Pause",
        "Play",
        "Next",
        "Mute",
        "Lock",
        "Unlock",
        "Vacuum",
        "Dock",
        "Climate",
        "Brightness",
        "Timer",
        "ListComplete",
        "ListRemove",
        "OpenDoor",
        "Close",
        "Stop",
        "Toggle",
        "Speed",
        "On",
        "Off",
    ];
    for kind in priority_kinds {
        if let Some(raw) = by_kind.get(kind) {
            let words = pick_clean_words(raw.iter().copied(), catalog, language, 2, false);
            if !words.is_empty() {
                buckets.push(words);
            }
        }
    }

    // 3. Distinctive color words known by Klar in this language (e.g. warmweiß, türkis, violett / magenta, turquoise, amber).
    let colors = pick_clean_words(catalog.color_words(), catalog, language, 8, false);
    if !colors.is_empty() {
        buckets.push(colors);
    }

    // 4. Language-specific high-value native orthography anchors (especially for German umlauts / reminders / Music Assistant).
    let lang = language.split(['-', '_']).next().unwrap_or("en").to_ascii_lowercase();
    let native_anchors: &[&str] = match lang.as_str() {
        "de" => &[
            "Vorhang",
            "Rollladen",
            "Jalousie",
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
            "Wiedergabe",
            "pausieren",
            "fortsetzen",
            "abschließen",
            "aufschließen",
            "stummschalten",
            "einschalten",
            "ausschalten",
            "dimmen",
            "wärmer",
            "kälter",
            "lauter",
            "leiser",
            "öffnen",
            "schließen",
            "hochfahren",
            "runterfahren",
            "warmweiß",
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
            "pause",
            "resume",
            "unlock",
            "dim",
            "louder",
            "quieter",
        ],
        _ => &[],
    };
    if !native_anchors.is_empty() {
        buckets.insert(0, native_anchors.iter().map(|s| (*s).to_string()).collect());
    }

    // Round-robin interleave across all buckets so every Klar command category fits inside the token budget!
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let max_depth = buckets.iter().map(Vec::len).max().unwrap_or(0);
    for depth in 0..max_depth {
        for bucket in &buckets {
            if let Some(word) = bucket.get(depth) {
                let clean = if is_de { restore_german_orthography(word) } else { word.clone() };
                if is_de && is_folded_german_ascii(&clean) {
                    continue;
                }
                let key = fold_umlaut(&clean);
                if seen.insert(key) {
                    out.push(clean);
                }
            }
        }
    }
    out
}

fn pick_clean_words<'a>(
    iter: impl IntoIterator<Item = &'a str>,
    catalog: &Catalog,
    language: &str,
    limit: usize,
    is_noun: bool,
) -> Vec<String> {
    let is_de = is_german_lang(language);
    let mut bucket: Vec<&'a str> = iter
        .into_iter()
        .filter(|w| !w.contains(char::is_whitespace))
        .filter(|w| {
            let chars = w.chars().count();
            // Non-Latin scripts (CJK, Arabic, Hindi, Thai, Korean, Japanese) have meaningful 2-char words!
            let min_chars = if w.is_ascii() { 4 } else { 2 };
            (min_chars..=22).contains(&chars) && !is_technical_noise_token(w) && !catalog.is_filler(w)
        })
        .collect();
    bucket.sort_by(|a, b| {
        let a_non_ascii = !a.is_ascii();
        let b_non_ascii = !b.is_ascii();
        let a_folded = is_de && is_folded_german_ascii(a);
        let b_folded = is_de && is_folded_german_ascii(b);
        // Prefer genuine native diacritics/scripts first, push ASCII-folded forms to the back, prefer concise distinctive words.
        a_folded
            .cmp(&b_folded)
            .then_with(|| b_non_ascii.cmp(&a_non_ascii))
            .then_with(|| a.chars().count().cmp(&b.chars().count()))
            .then_with(|| a.cmp(b))
    });
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for w in bucket {
        if out.len() >= limit {
            break;
        }
        let candidate = if is_de { restore_german_orthography(w) } else { w.to_string() };
        if is_de && is_folded_german_ascii(&candidate) {
            continue;
        }
        let folded = fold_umlaut(&candidate);
        if seen.insert(folded) {
            out.push(if is_noun { capitalize_command_word(&candidate, language) } else { candidate });
        }
    }
    out
}

fn is_german_lang(language: &str) -> bool {
    language.to_ascii_lowercase().starts_with("de")
}

/// Detect German catalog keys stored in ASCII-folded form (`garagentuer`, `tuerschloss`, `waermer`, `oeffnen`, `kuehlen`, `loeschen`).
fn is_folded_german_ascii(word: &str) -> bool {
    if !word.is_ascii() {
        return false;
    }
    let l = word.to_ascii_lowercase();
    const PATTERNS: &[&str] = &[
        "tuer", "kuech", "kuehl", "waerm", "kaelt", "oeffn", "loesch", "zurueck", "naechst", "laeden", "buer", "schluess", "staerk",
        "daempf", "groess", "hoeher", "spuel", "lueft", "gruen", "tuerk", "weiss", "schliess", "groes", "muell", "geraet", "hoer", "ueber",
        "koenn", "moecht", "aend", "oeff", "fuer", "tuer",
    ];
    PATTERNS.iter().any(|p| l.contains(p))
}

fn restore_german_orthography(word: &str) -> String {
    let l = word.to_ascii_lowercase();
    match l.as_str() {
        "garagentuer" => "Garagentür".to_string(),
        "tuerschloss" => "Türschloss".to_string(),
        "oeffnen" => "öffnen".to_string(),
        "schliessen" => "schließen".to_string(),
        "abschliessen" => "abschließen".to_string(),
        "aufschliessen" => "aufschließen".to_string(),
        "loeschen" => "löschen".to_string(),
        "kuehlen" => "kühlen".to_string(),
        "waermer" => "wärmer".to_string(),
        "kaelter" => "kälter".to_string(),
        "zurueck" => "zurück".to_string(),
        "naechster" => "nächster".to_string(),
        "naechste" => "nächste".to_string(),
        "rolllaeden" => "Rollläden".to_string(),
        "luefter" => "Lüfter".to_string(),
        "spuelmaschine" => "Spülmaschine".to_string(),
        "gruen" => "grün".to_string(),
        "tuerkis" => "türkis".to_string(),
        "warmweiss" => "warmweiß".to_string(),
        "kaltweiss" => "kaltweiß".to_string(),
        "ueberspringen" => "überspringen".to_string(),
        "hinzufuegen" => "hinzufügen".to_string(),
        "muelltonne" => "Mülltonne".to_string(),
        "kuche" | "kueche" => "Küche".to_string(),
        "buero" => "Büro".to_string(),
        _ => word.to_string(),
    }
}

fn capitalize_command_word(word: &str, language: &str) -> String {
    if !is_german_lang(language) {
        return word.to_string();
    }
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if word.ends_with("ieren")
        || word.ends_with("schalten")
        || word.ends_with("setzen")
        || word.ends_with("schließen")
        || word.ends_with("fahren")
        || word.ends_with("brechen")
        || word.ends_with("fügen")
        || word.ends_with("springen")
        || word.ends_with("löschen")
        || word.ends_with("öffnen")
        || word.ends_with("kühlen")
        || word.ends_with("heizen")
    {
        word.to_string()
    } else {
        first.to_uppercase().collect::<String>() + chars.as_str()
    }
}
