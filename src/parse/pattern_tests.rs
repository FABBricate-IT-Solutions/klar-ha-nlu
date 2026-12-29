use super::*;
use crate::lang::catalog_for;
use crate::session::Session;
use crate::types::{AreaRec, EntityRec, ParseDecision, Settings};
use std::collections::HashMap;

fn sample_home() -> HomeGraph {
    HomeGraph {
        areas: vec![
            AreaRec {
                area_id: "living_room".into(),
                name: "Wohnzimmer".into(),
                aliases: vec!["living room".into(), "salon".into()],
                floor_id: None,
            },
            AreaRec { area_id: "kitchen".into(), name: "Küche".into(), aliases: vec!["kitchen".into(), "cuisine".into()], floor_id: None },
        ],
        entities: vec![EntityRec {
            entity_id: "light.tv_strip".into(),
            name: "TV Streifen".into(),
            domain: "light".into(),
            platform: None,
            area: Some("living_room".into()),
            aliases: vec!["tv strip".into()],
            tags: Vec::new(),
        }],
        ..HomeGraph::default()
    }
}

fn rule(phrase: &str, intent: &str) -> CustomSentence {
    CustomSentence { phrase: phrase.into(), intent: intent.into(), slots: HashMap::new() }
}

#[test]
fn validates_known_and_rejects_malformed_pattern_blocks() {
    assert!(validate_pattern_phrase("kino {area} {verb:on}").is_ok());
    assert!(validate_pattern_phrase("{verb:set} {domain} {area} {number:brightness}").is_ok());
    assert!(validate_pattern_phrase("plain phrase without blocks").is_ok());
    assert!(validate_pattern_phrase("kino {area").is_err());
    assert!(validate_pattern_phrase("kino {verb:fly}").is_err());
    assert!(validate_pattern_phrase("{any}").is_err());
}

#[test]
fn matches_single_pattern_across_german_english_and_french() {
    let home = sample_home();
    let rules = vec![rule("{verb:on} {domain} {area}", "HassTurnOn")];

    let de = catalog_for(&["de".into()]);
    let de_tokens: Vec<String> = ["licht", "im", "wohnzimmer", "einschalten"].iter().map(|s| (*s).into()).collect();
    let hit_de = match_patterns(&de_tokens, &rules, &home, &de).expect("German match");
    assert_eq!(hit_de.name, "HassTurnOn");
    assert_eq!(hit_de.slot("domain"), Some("light"));
    assert_eq!(hit_de.slot("area"), Some("living_room"));

    let en = catalog_for(&["en".into()]);
    let en_tokens: Vec<String> = ["turn", "on", "the", "light", "in", "living", "room"].iter().map(|s| (*s).into()).collect();
    let hit_en = match_patterns(&en_tokens, &rules, &home, &en).expect("English match");
    assert_eq!(hit_en.slot("domain"), Some("light"));
    assert_eq!(hit_en.slot("area"), Some("living_room"));

    let fr = catalog_for(&["fr".into()]);
    let fr_tokens: Vec<String> = ["allume", "la", "lumiere", "dans", "le", "salon"].iter().map(|s| (*s).into()).collect();
    let hit_fr = match_patterns(&fr_tokens, &rules, &home, &fr).expect("French match");
    assert_eq!(hit_fr.slot("domain"), Some("light"));
    assert_eq!(hit_fr.slot("area"), Some("living_room"));
}

#[test]
fn extracts_number_color_and_entity_slots_with_synonym_literals() {
    let home = sample_home();
    let de = catalog_for(&["de".into()]);
    let rules = vec![rule("kino|filmabend {area} {number:brightness} {color}", "HassLightSet"), rule("{verb:off} {entity}", "HassTurnOff")];

    let tokens: Vec<String> = ["filmabend", "im", "wohnzimmer", "25", "prozent", "blau"].iter().map(|s| (*s).into()).collect();
    let hit = match_patterns(&tokens, &rules, &home, &de).expect("kino hit");
    assert_eq!(hit.name, "HassLightSet");
    assert_eq!(hit.slot("area"), Some("living_room"));
    assert_eq!(hit.slot("brightness"), Some("25"));
    assert_eq!(hit.slot("color"), Some("blue"));

    let entity_tokens: Vec<String> = ["tv", "streifen", "ausschalten"].iter().map(|s| (*s).into()).collect();
    let hit_ent = match_patterns(&entity_tokens, &rules, &home, &de).expect("entity hit");
    assert_eq!(hit_ent.slot("entity_id"), Some("light.tv_strip"));
    assert_eq!(hit_ent.slot("domain"), Some("light"));
}

#[test]
fn rejects_unexplained_extra_content_words_to_avoid_false_positives() {
    let home = sample_home();
    let de = catalog_for(&["de".into()]);
    let rules = vec![rule("{verb:on} {domain} {area}", "HassTurnOn")];
    let noisy: Vec<String> = ["licht", "im", "wohnzimmer", "einschalten", "morgen", "frueh"].iter().map(|s| (*s).into()).collect();
    assert!(match_patterns(&noisy, &rules, &home, &de).is_none());
}

#[test]
fn strips_placeholders_for_asr_boost() {
    assert_eq!(strip_pattern_placeholders("kino {area} {verb:on} {number:brightness}").trim(), "kino");
}

#[test]
fn end_to_end_nlu_parse_routes_visual_pattern_and_sets_trace() {
    let home = sample_home();
    let mut session = Session::default();
    let settings = Settings { languages: vec!["de".into()], ..Settings::default() };
    let rules = vec![rule("kino|filmabend {area} {number:brightness}", "HassLightSet")];

    let out = crate::nlu::parse("Filmabend im Wohnzimmer 30 Prozent", &home, &mut session, &rules, &settings);
    assert!(matches!(out.decision, ParseDecision::Execute), "got decision={:?} speech={:?}", out.decision, out.speech);
    let step = &out.plan.expect("plan").steps[0].intent;
    assert_eq!(step.name, "HassLightSet");
    assert_eq!(step.slot("area"), Some("living_room"));
    assert_eq!(step.slot("brightness"), Some("30"));
    let trace_match = out.policy_trace.and_then(|t| t.match_node).expect("match trace");
    assert_eq!(trace_match.id, "custom_pattern");
}
