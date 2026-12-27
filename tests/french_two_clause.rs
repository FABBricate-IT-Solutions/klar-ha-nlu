//! #523: a French sentence with two commands must keep each clause on its own target.

use klar_nlu::nlu::parse;
use klar_nlu::session::Session;
use klar_nlu::types::{AreaRec, EntityRec, HomeGraph, Intent, ParseDecision, Settings};

fn area(id: &str, name: &str) -> AreaRec {
    AreaRec { area_id: id.into(), name: name.into(), aliases: vec![], floor_id: None }
}

fn entity(id: &str, name: &str, area: &str) -> EntityRec {
    EntityRec {
        entity_id: id.into(),
        name: name.into(),
        domain: id.split_once('.').map(|(domain, _)| domain).unwrap_or("").into(),
        platform: None,
        area: Some(area.into()),
        aliases: vec![],
        tags: vec![],
    }
}

fn home() -> HomeGraph {
    HomeGraph {
        areas: vec![area("bureau", "Bureau Edouard"), area("salon", "Salon")],
        entities: vec![
            entity("light.bureau", "Lumière bureau Edouard", "bureau"),
            entity("light.salon", "Lampadaire Réunion Salon", "salon"),
            entity("climate.vtherm_salon", "Thermostat Salon", "salon"),
        ],
        ..HomeGraph::default()
    }
}

fn intents(text: &str, preferred_area: Option<&str>) -> Vec<Intent> {
    let home = home();
    let mut session = Session::new();
    session.preferred_area = preferred_area.map(str::to_string);
    let out = parse(text, &home, &mut session, &[], &Settings::pinned("fr"));
    assert_eq!(out.decision, ParseDecision::Execute, "{text}: {out:?}");
    out.plan.expect("plan").intents()
}

fn slot<'a>(intent: &'a Intent, name: &str) -> Option<&'a str> {
    intent.slot(name)
}

#[test]
fn office_light_off_then_living_temperature_keeps_both_clauses() {
    let parsed = intents("éteins la lumière du bureau Édouard et donne-moi la température du salon", None);
    assert_eq!(parsed.len(), 2, "{parsed:?}");
    assert_eq!(parsed[0].name, "HassTurnOff", "{parsed:?}");
    assert_eq!(slot(&parsed[0], "entity_id"), Some("light.bureau"), "{parsed:?}");
    assert_ne!(slot(&parsed[0], "entity_id"), Some("light.salon"), "{parsed:?}");
    assert_eq!(parsed[1].name, "HassClimateGetTemperature", "{parsed:?}");
    assert_eq!(slot(&parsed[1], "entity_id"), Some("climate.vtherm_salon"), "{parsed:?}");
}

#[test]
fn satellite_light_on_then_living_temperature_uses_the_office() {
    let parsed = intents("allume la lumière et donne-moi la température du salon", Some("bureau"));
    assert_eq!(parsed.len(), 2, "{parsed:?}");
    assert_eq!(parsed[0].name, "HassTurnOn", "{parsed:?}");
    assert!(slot(&parsed[0], "entity_id") == Some("light.bureau") || slot(&parsed[0], "area") == Some("bureau"), "{parsed:?}");
    assert_ne!(slot(&parsed[0], "area"), Some("salon"), "{parsed:?}");
    assert_ne!(slot(&parsed[0], "entity_id"), Some("light.salon"), "{parsed:?}");
    assert_eq!(parsed[1].name, "HassClimateGetTemperature", "{parsed:?}");
    assert_eq!(slot(&parsed[1], "entity_id"), Some("climate.vtherm_salon"), "{parsed:?}");
}
