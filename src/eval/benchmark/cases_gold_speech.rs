//! Hand-authored natural gold sentence evaluation (ZERO soft waivers!) and
//! post-execute speech rendering quality verification across all 67 locales.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;

use crate::speech::render_snapshot;
use crate::types::{AreaRec, EntityRec, HomeGraph, SpeechEntity, SpeechIntent, SpeechSlot, SpeechSnapshot, UnitSystem};

use super::lexicon::LocaleLex;
use super::oracle::{find_raw_placeholder, BenchCase, Expect, StepExpect};
use super::Category;

const GOLD_ROOM_IDS: [&str; 4] = ["living", "kitchen", "bedroom", "hall"];
const GOLD_DEVICES: [(&str, &str, &str); 7] = [
    ("light_living", "light.living", "living"),
    ("light_kitchen", "light.kitchen", "kitchen"),
    ("light_bedroom", "light.bedroom", "bedroom"),
    ("cover_bedroom", "cover.bedroom", "bedroom"),
    ("climate_living", "climate.living", "living"),
    ("lock_front", "lock.front", "hall"),
    ("shopping_list", "todo.shopping", ""),
];

#[derive(Deserialize)]
struct GoldFile {
    rooms: BTreeMap<String, String>,
    devices: BTreeMap<String, String>,
    cases: Vec<GoldCase>,
}

#[derive(Deserialize)]
struct GoldCase {
    text: String,
    expect: String,
    #[serde(default)]
    #[allow(dead_code)]
    kind: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    soft: Option<String>,
}

pub fn build_gold_cases(lex: &LocaleLex) -> Vec<BenchCase> {
    let gold_code = match lex.code {
        "de-AT" | "de-CH" => "de",
        "en-GB" => "en",
        other => other,
    };
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/datasets/gold").join(format!("{gold_code}.yaml"));
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return vec![BenchCase::missing(
            format!("gold_missing_{gold_code}"),
            Category::NaturalGold,
            format!("tests/datasets/gold/{gold_code}.yaml"),
        )];
    };
    let file: GoldFile = match serde_yaml::from_str(&raw) {
        Ok(file) => file,
        Err(err) => {
            return vec![BenchCase::missing(format!("gold_parse_{gold_code}"), Category::NaturalGold, format!("invalid gold yaml: {err}"))];
        }
    };
    let home = build_gold_home(&file);
    file.cases
        .into_iter()
        .enumerate()
        .map(|(idx, gc)| {
            let expect = parse_gold_expect(&gc.expect);
            BenchCase::single(
                format!("gold_{:02}_{}", idx + 1, gc.expect.replace([':', '@', '+', '='], "_")),
                Category::NaturalGold,
                gc.text,
                expect,
            )
            .with_home(home.clone())
        })
        .collect()
}

fn build_gold_home(file: &GoldFile) -> HomeGraph {
    let areas = GOLD_ROOM_IDS
        .iter()
        .filter_map(|id| {
            file.rooms.get(*id).map(|name| AreaRec { area_id: (*id).into(), name: name.clone(), aliases: vec![], floor_id: None })
        })
        .collect();
    let mut entities: Vec<EntityRec> = GOLD_DEVICES
        .iter()
        .filter_map(|(key, eid, area)| {
            file.devices.get(*key).map(|name| EntityRec {
                entity_id: (*eid).into(),
                name: name.clone(),
                domain: eid.split_once('.').map_or("", |(d, _)| d).into(),
                platform: None,
                area: (!area.is_empty()).then(|| (*area).into()),
                aliases: vec![],
                tags: vec![],
            })
        })
        .collect();
    if let Some(name) = file.devices.get("light_hall") {
        entities.push(EntityRec {
            entity_id: "light.hall".into(),
            name: name.clone(),
            domain: "light".into(),
            platform: None,
            area: Some("hall".into()),
            aliases: vec![],
            tags: vec![],
        });
    }
    entities.push(EntityRec {
        entity_id: "media_player.living".into(),
        name: "Sonos".into(),
        domain: "media_player".into(),
        platform: None,
        area: Some("living".into()),
        aliases: vec![],
        tags: vec!["music".into()],
    });
    HomeGraph { areas, entities, ..HomeGraph::default() }
}

fn parse_gold_expect(spec: &str) -> Expect {
    match spec {
        "CHAT" => Expect::Chat { briefing: None, speech_contains: None, require_non_empty_speech: false, expect_teach: false },
        "CONFIRM" => Expect::Confirm,
        "CLARIFY" => Expect::Clarify,
        _ => {
            let steps = spec.split('+').map(parse_gold_part).collect();
            Expect::Execute { steps, forbid_entities: vec![], forbid_areas: vec![], require_speech: true }
        }
    }
}

fn parse_gold_part(part: &str) -> StepExpect {
    let (rest, slot) = match part.split_once(':') {
        Some((rest, kv)) => (rest, kv.split_once('=')),
        None => (part, None),
    };
    let (head, area) = match rest.split_once('@') {
        Some((head, area)) => (head, Some(area)),
        None => (rest, None),
    };
    let mut step = match head {
        "TurnOn" => StepExpect::intent("HassTurnOn"),
        "TurnOff" => StepExpect::intent("HassTurnOff"),
        "LightSet" => StepExpect::intent("HassLightSet"),
        "ClimateSetTemperature" => StepExpect::intent("HassClimateSetTemperature"),
        "GetState" => StepExpect::intent("HassGetState"),
        "GetTemp" => StepExpect::any_intent(&["HassClimateGetTemperature", "HassGetState"]),
        "StartTimer" => StepExpect::intent("HassStartTimer"),
        "ListAdd" => StepExpect::any_intent(&["HassListAddItem", "HassShoppingListAddItem"]),
        "MediaPause" => StepExpect::any_intent(&["HassMediaPause", "KlarNoMusicPlayer"]),
        other => panic!("unknown gold expect head: {other}"),
    };
    if let Some(area) = area {
        step = step.area(area);
    }
    if let Some((key, value)) = slot {
        // Note: gold `item` slots may carry folded/native text; store canonical static key.
        let static_key: &'static str = match key {
            "brightness" => "brightness",
            "temperature" => "temperature",
            "minutes" => "minutes",
            "item" => "item",
            "color" => "color",
            other => panic!("unknown gold slot key: {other}"),
        };
        step = step.slot(static_key, value);
    }
    step
}

/// Evaluate post-execute speech snapshot rendering quality for one locale.
/// Returns a list of `(check_name, Result<(), String>)`.
pub fn eval_speech_checks(lex: &LocaleLex) -> Vec<(String, Result<(), String>)> {
    let r = &lex.rooms;
    let light_n = lex.light().unwrap_or("Light");
    let snaps: Vec<(&str, SpeechSnapshot)> = vec![
        (
            "speech_turn_on_light",
            snapshot(
                lex.code,
                "HassTurnOn",
                vec![("area", "living"), ("domain", "light")],
                vec![speech_ent("light.living_ceiling", format!("{} {light_n}", r.living), "light", "on", Some("living"), Some(r.living))],
            ),
        ),
        (
            "speech_light_brightness",
            snapshot(
                lex.code,
                "HassLightSet",
                vec![("area", "living"), ("brightness", "50")],
                vec![speech_ent("light.living_ceiling", format!("{} {light_n}", r.living), "light", "on", Some("living"), Some(r.living))],
            ),
        ),
        (
            "speech_climate_set",
            snapshot(
                lex.code,
                "HassClimateSetTemperature",
                vec![("entity_id", "climate.ground_thermostat"), ("temperature", "21")],
                vec![speech_ent("climate.ground_thermostat", r.living.into(), "climate", "heat", Some("living"), Some(r.living))],
            ),
        ),
        (
            "speech_get_state_light",
            snapshot(
                lex.code,
                "HassGetState",
                vec![("entity_id", "light.kitchen_ceiling")],
                vec![speech_ent(
                    "light.kitchen_ceiling",
                    format!("{} {light_n}", r.kitchen),
                    "light",
                    "on",
                    Some("kitchen"),
                    Some(r.kitchen),
                )],
            ),
        ),
        ("speech_start_timer", snapshot(lex.code, "HassStartTimer", vec![("minutes", "5")], vec![])),
        ("speech_list_add", snapshot(lex.code, "HassShoppingListAddItem", vec![("item", "Milk")], vec![])),
    ];

    snaps
        .into_iter()
        .map(|(name, snap)| {
            let out = render_snapshot(&snap);
            let res = if out.speech.trim().is_empty() {
                Err("render_snapshot produced empty speech".into())
            } else if let Some(bad) = find_raw_placeholder(&out.speech) {
                Err(format!("render_snapshot leaked placeholder `{bad}` in {:?}", out.speech))
            } else {
                Ok(())
            };
            (name.to_string(), res)
        })
        .collect()
}

fn snapshot(lang: &str, intent: &str, slots: Vec<(&str, &str)>, entities: Vec<SpeechEntity>) -> SpeechSnapshot {
    SpeechSnapshot {
        schema_version: "1".into(),
        language: lang.into(),
        personality: String::new(),
        unit_system: UnitSystem::Metric,
        now: "2026-12-29T14:35:00Z".into(),
        intent: SpeechIntent {
            name: intent.into(),
            slots: slots.into_iter().map(|(k, v)| SpeechSlot { name: k.into(), value: v.into() }).collect(),
        },
        outcome: "ok".into(),
        entities,
        calendar_events: vec![],
        media_queue: vec![],
        forecast: vec![],
        hourly: vec![],
        speaker: None,
        utterance: None,
    }
}

fn speech_ent(entity_id: &str, name: String, domain: &str, state: &str, area: Option<&str>, area_name: Option<&str>) -> SpeechEntity {
    SpeechEntity {
        entity_id: entity_id.into(),
        name,
        domain: domain.into(),
        state: state.into(),
        area: area.map(str::to_string),
        area_name: area_name.map(str::to_string),
        device_class: None,
        attributes: BTreeMap::new(),
    }
}
