//! A word inside a device name still counts when the device is of that kind: "oven timer"
//! is a timer, "Entryway Light" is a light. Runs on the family-home fixtures.
mod common;

use common::home::{describe, Talk};
use klar_nlu::home::load_home_config;
use klar_nlu::types::HomeGraph;
use std::path::Path;

fn fixture(name: &str) -> HomeGraph {
    load_home_config(&Path::new("tests/datasets").join(name).join("home_config.yaml")).expect("home config")
}

/// Says every turn and checks that the answer to the last one holds all of `wanted`.
fn assert_last(lang: &str, home: &HomeGraph, turns: &[&str], wanted: &[&str]) {
    let mut talk = Talk::new(lang, home);
    let seen = turns.iter().map(|text| describe(&talk.say(text))).last().expect("a turn");
    for part in wanted {
        assert!(seen.contains(part), "{turns:?}: no {part} in {seen}");
    }
}

#[test]
fn a_named_timer_takes_timer_commands() {
    let en = fixture("family_home_en");
    assert_last("en", &en, &["Hold the oven timer"], &["HassPauseTimer", "timer.oven"]);
    assert_last("en", &en, &["Continue the oven timer"], &["HassStartTimer", "timer.oven"]);
    assert_last("en", &en, &["Subtract 30 seconds from the oven timer"], &["HassDecreaseTimer", "timer.oven", "seconds=30"]);
    assert_last("en", &en, &["Set oven timer to 2 minutes 30 seconds"], &["HassStartTimer", "minutes=2", "seconds=30"]);
    let de = fixture("familienhaus_de");
    assert_last("de", &de, &["Setze Ofen-Timer auf 2 Minuten"], &["HassStartTimer", "timer.oven", "minutes=2"]);
    assert_last("de", &de, &["Setze den Ofen-Timer fort"], &["HassStartTimer", "timer.oven"]);
}

#[test]
fn a_question_about_a_named_light_leaves_it_for_the_next_turn() {
    let en = fixture("family_home_en");
    assert_last("en", &en, &["Is the entryway light on?", "Turn it off."], &["HassTurnOff", "area=entryway", "domain=light"]);
    assert_last("en", &en, &["Entryway light status?", "Flip it on."], &["HassTurnOn", "area=entryway", "domain=light"]);
}

#[test]
fn right_away_is_not_the_right_lamp() {
    let en = fixture("family_home_en");
    let turns = ["Are the living room curtains open or closed?", "Set them to 86 right away."];
    assert_last("en", &en, &turns, &["Living Room Blinds", "86"]);
}

#[test]
fn putting_an_item_on_the_done_list_completes_it() {
    let en = fixture("family_home_en");
    assert_last("en", &en, &["put bread on the done list"], &["HassListCompleteItem", "item=bread"]);
    assert_last("en", &en, &["place bread as finished on the shopping list"], &["HassListCompleteItem", "item=bread"]);
    assert_last("en", &en, &["put bread on the shopping list"], &["HassListAddItem", "item=bread"]);
}

#[test]
fn a_door_word_next_to_locks_means_the_lock() {
    let en = fixture("family_home_en");
    assert_last("en", &en, &["Check garage door locks please"], &["HassGetState", "lock.garage_entry"]);
}

#[test]
fn a_short_door_command_asks_before_it_moves_the_lock() {
    let de = fixture("familienhaus_de");
    assert_last("de", &de, &["Tür Eingang zu"], &["Confirm", "Haustür abschließen"]);
    assert_last("de", &de, &["Tür Eingang auf"], &["Confirm", "Haustür aufschließen"]);
    assert_last("de", &de, &["Ist die Tür im Eingang auf?"], &["HassGetState"]);
}

/// The Malay pack asks "cuaca bagaimana"; "bagaimana" is not a town.
#[test]
fn a_pack_weather_phrase_is_not_a_place() {
    let home = fixture("family_home_en");
    let seen = describe(&Talk::new("ms", &home).say("cuaca bagaimana"));
    let bare = describe(&Talk::new("ms", &home).say("cuaca"));
    assert_eq!(seen, bare);
}
