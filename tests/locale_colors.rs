//! Locale color words that share an English spelling must still set a light.

use klar_nlu::home::load_home_config;
use klar_nlu::nlu::parse;
use klar_nlu::session::Session;
use klar_nlu::types::{ParseDecision, Settings};

fn color_of(lang: &str, text: &str) -> Option<String> {
    let home = load_home_config(std::path::Path::new("tests/datasets/familienhaus_de/home_config.yaml")).expect("house");
    let settings = Settings { languages: vec![lang.into()], ..Settings::default() };
    let mut session = Session::default();
    let outcome = parse(text, &home, &mut session, &[], &settings);
    assert!(matches!(outcome.decision, ParseDecision::Execute), "{lang} {text} {:?}", outcome.decision);
    outcome.plan.and_then(|plan| plan.intents().into_iter().next().and_then(|intent| intent.slot("color").map(str::to_string)))
}

#[test]
fn french_orange_sets_the_kitchen_ceiling() {
    assert_eq!(color_of("fr", "mets plafond cuisine orange").as_deref(), Some("orange"));
    assert_eq!(color_of("fr", "mets tout lumiere couloir orange").as_deref(), Some("orange"));
}

#[test]
fn swedish_orange_sets_a_ceiling_light() {
    assert_eq!(color_of("sv", "sätt tak kök orange").as_deref(), Some("orange"));
}
