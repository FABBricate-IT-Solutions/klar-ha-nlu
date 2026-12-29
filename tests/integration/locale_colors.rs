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

#[test]
fn a_light_turns_red_in_languages_that_had_no_color_words() {
    for (lang, text) in [
        ("tr", "mutfak ışığını kırmızı yap"),
        ("hu", "állítsd a konyha lámpát pirosra"),
        ("hr", "postavi svjetlo kuhinja na crveno"),
        ("sl", "nastavi luč kuhinja na rdeče"),
        ("id", "ubah lampu dapur jadi merah"),
        ("lt", "nustatyk virtuvė šviesą raudoną"),
        ("lv", "iestati virtuve gaismu sarkanu"),
        ("gl", "pon a luz da cociña vermella"),
        ("cs", "nastav světlo kuchyně na červenou"),
        ("da", "sæt lys køkken rød"),
        ("de", "mach das licht in der küche rot"),
        ("vi", "đặt đèn bếp màu đỏ"),
    ] {
        assert_eq!(color_of(lang, text).as_deref(), Some("red"), "{lang}: {text}");
    }
}

#[test]
fn vietnamese_bare_do_is_not_the_color_red() {
    let home = load_home_config(std::path::Path::new("tests/datasets/familienhaus_de/home_config.yaml")).expect("house");
    let settings = Settings { languages: vec!["vi".into()], ..Settings::default() };
    let mut session = Session::default();
    let outcome = parse("Nhiệt độ phòng khách là bao nhiêu?", &home, &mut session, &[], &settings);
    let color = outcome.plan.and_then(|plan| plan.intents().into_iter().next().and_then(|intent| intent.slot("color").map(str::to_string)));
    assert_ne!(color.as_deref(), Some("red"), "{:?}", outcome.decision);
}
