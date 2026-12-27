//! #436: French the way it is spoken, with articles, accents, plurals and hyphens, on a home
//! whose devices carry French names.
mod common;

use common::home::{area, describe, effects, ent, home, run, Talk};
use klar_nlu::types::HomeGraph;

fn french_home() -> HomeGraph {
    home(
        vec![
            area("salon", "Salon"),
            area("cuisine", "Cuisine"),
            area("chambre_1", "Chambre 1"),
            area("chambre_2", "Chambre 2"),
            area("buanderie", "Buanderie"),
        ],
        vec![
            ent("light.salon", "Lumière du salon", "salon"),
            ent("light.cuisine", "Lumière de la cuisine", "cuisine"),
            ent("light.chambre_1", "Lumière chambre 1", "chambre_1"),
            ent("light.chambre_2", "Lumière chambre 2", "chambre_2"),
            ent("cover.chambre_2", "Volet chambre 2", "chambre_2"),
            ent("switch.lave_vaisselle", "Lave-vaisselle", "cuisine"),
            ent("switch.lave_linge", "Lave-linge", "buanderie"),
            ent("switch.seche_linge", "Sèche-linge", "buanderie"),
        ],
        &[],
    )
}

/// The same machines under English names, as an integration delivers them.
fn english_names() -> HomeGraph {
    home(
        vec![area("cuisine", "Cuisine"), area("buanderie", "Buanderie")],
        vec![
            ent("switch.dishwasher", "Dishwasher", "cuisine"),
            ent("switch.washing_machine", "Washing machine", "buanderie"),
            ent("switch.dryer", "Dryer", "buanderie"),
        ],
        &[],
    )
}

fn assert_effects(home: &HomeGraph, text: &str, wanted: &[&str]) {
    let out = run("fr", home, text);
    let seen: Vec<String> = effects(&out, home).into_iter().collect();
    assert_eq!(seen, wanted, "{text}: {}", describe(&out));
}

#[test]
fn a_room_number_is_not_a_level() {
    let home = french_home();
    assert_effects(&home, "allume la lumière de la chambre 2", &["HassTurnOn light.chambre_2"]);
    assert_effects(&home, "éteins la lumière de la chambre 1", &["HassTurnOff light.chambre_1"]);
    assert_effects(&home, "mets la lumière de la chambre 2 à 65 %", &["HassLightSet light.chambre_2 brightness=65"]);
    assert_effects(&home, "mets le volet de la chambre 2 à 40 %", &["HassSetPosition cover.chambre_2 position=40"]);
}

#[test]
fn hyphenated_machines_reach_the_right_machine() {
    for (home, dishwasher, washer, dryer) in [
        (french_home(), "switch.lave_vaisselle", "switch.lave_linge", "switch.seche_linge"),
        (english_names(), "switch.dishwasher", "switch.washing_machine", "switch.dryer"),
    ] {
        assert_effects(&home, "éteins le lave-vaisselle", &[&format!("HassTurnOff {dishwasher}")]);
        assert_effects(&home, "éteins le lave vaisselle", &[&format!("HassTurnOff {dishwasher}")]);
        assert_effects(&home, "allume le lave-linge", &[&format!("HassTurnOn {washer}")]);
        assert_effects(&home, "éteins le sèche-linge", &[&format!("HassTurnOff {dryer}")]);
    }
}

#[test]
fn all_lights_in_the_plural_needs_no_question() {
    let home = french_home();
    let all = ["HassTurnOff light.chambre_1", "HassTurnOff light.chambre_2", "HassTurnOff light.cuisine", "HassTurnOff light.salon"];
    assert_effects(&home, "éteins toutes les lumières", &all);
    assert_effects(&home, "éteins toutes les lumières sauf le salon", &all[..3]);
}

#[test]
fn a_question_after_a_command_switches_nothing() {
    let home = french_home();
    for text in [
        "éteins la lumière du salon puis est-ce que la lumière de la cuisine est allumée",
        "éteins la lumière du salon et est-ce que la lumière de la cuisine est allumée",
    ] {
        let out = run("fr", &home, text);
        let seen = effects(&out, &home);
        assert!(seen.contains("HassTurnOff light.salon"), "{text}: {}", describe(&out));
        assert!(!seen.iter().any(|step| step.starts_with("HassTurn") && step.contains("light.cuisine")), "{text}: {}", describe(&out));
        assert!(seen.contains("HassGetState light.cuisine"), "{text}: {}", describe(&out));
    }
}

#[test]
fn list_items_lose_the_preposition() {
    let mut home = french_home();
    home.entities.push(ent("todo.courses", "Courses", ""));
    home.assist.as_mut().expect("exposed set").insert("todo.courses".into());
    for (text, item) in [("ajoute lait à la liste", "lait"), ("ajoute du lait à la liste de courses", "lait")] {
        let out = Talk::new("fr", &home).say(text);
        let intents = out.plan.as_ref().map(|plan| plan.intents()).unwrap_or_default();
        assert_eq!(intents.first().and_then(|intent| intent.slot("item")), Some(item), "{text}: {}", describe(&out));
    }
}

#[test]
fn the_named_room_picks_the_tv_to_pause() {
    let home = home(
        vec![area("salon", "Salon"), area("salle_familiale", "Salle familiale"), area("salle_a_manger", "Salle à manger")],
        vec![ent("media_player.salon", "Télé salon", "salon"), ent("media_player.famille", "Télé", "salle_familiale")],
        &[],
    );
    assert_effects(&home, "mets la télé de la salle familiale en pause", &["HassMediaPause media_player.famille"]);
    assert_effects(&home, "mets la télé du salon en pause", &["HassMediaPause media_player.salon"]);
}

#[test]
fn short_follow_ups_keep_the_command() {
    let home = french_home();
    for (turn, wanted) in [
        ("et la cuisine aussi", "HassTurnOn light.cuisine"),
        ("la cuisine aussi", "HassTurnOn light.cuisine"),
        ("blanc chaud", "HassLightSet light.salon color=warmwhite"),
    ] {
        let mut talk = Talk::new("fr", &home);
        talk.say("allume la lumière du salon");
        let out = talk.say(turn);
        let seen: Vec<String> = effects(&out, &home).into_iter().collect();
        assert_eq!(seen, [wanted], "{turn}: {}", describe(&out));
    }
}
