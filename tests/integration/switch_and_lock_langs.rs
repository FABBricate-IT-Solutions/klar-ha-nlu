//! "Switch on", "switch off", "lock" and "unlock" do what they say in every language.
//!
//! Most packs once had no word for "unlock": the sentence only read the state, or, where the
//! word holds "lock" ("lås opp", "解锁"), locked the door instead. Closing a door locks it and
//! must never open it, also where "close" and "switch off" are one word ("बंद करो").

use klar_nlu::home::load_home_config;
use klar_nlu::nlu::parse;
use klar_nlu::session::Session;
use klar_nlu::types::{HomeGraph, Intent, ParseDecision, ParseOutcome, Settings};

/// The light goes on.
const ON: &[(&str, &str)] = &[
    ("af", "sit Küche Decke aan"),
    ("af", "skakel Küche Decke aan"),
    ("af", "skakel aan Küche Decke"),
    ("ar", "شغل Küche Decke"),
    ("bg", "включи Küche Decke"),
    ("bn", "Küche Decke চালু করো"),
    ("ca", "encén Küche Decke"),
    ("cs", "zapni Küche Decke"),
    ("cy", "tro Küche Decke ymlaen"),
    ("da", "slå Küche Decke til"),
    ("da", "tænd Küche Decke"),
    ("de", "mach Küche Decke an"),
    ("de-CH", "mach Küche Decke aa"),
    ("el", "άναψε Küche Decke"),
    ("el", "άναψε το φως Küche Decke"),
    ("en", "turn on Küche Decke"),
    ("en-GB", "switch on Küche Decke"),
    ("es", "encender Küche Decke"),
    ("es", "enciende Küche Decke"),
    ("et", "lülita Küche Decke sisse"),
    ("eu", "piztu Küche Decke"),
    ("fa", "Küche Decke را روشن کن"),
    ("fi", "kytke Küche Decke päälle"),
    ("fi", "laita Küche Decke päälle"),
    ("fr", "allume Küche Decke"),
    ("ga", "las Küche Decke"),
    ("gl", "acende Küche Decke"),
    ("gu", "Küche Decke ચાલુ કરો"),
    ("he", "הדלק את Küche Decke"),
    ("he", "תדליק את Küche Decke"),
    ("hi", "Küche Decke चालू करो"),
    ("hr", "uključi Küche Decke"),
    ("hu", "kapcsold be Küche Decke"),
    ("hu", "kapcsold fel Küche Decke"),
    ("hy", "միացրու Küche Decke"),
    ("id", "hidupkan Küche Decke"),
    ("id", "nyalakan Küche Decke"),
    ("is", "kveiktu á Küche Decke"),
    ("it", "accendi Küche Decke"),
    ("ja", "Küche Deckeをつけて"),
    ("ka", "ჩართე Küche Decke"),
    ("kn", "Küche Decke ಆನ್ ಮಾಡಿ"),
    ("ko", "Küche Decke 켜줘"),
    ("kw", "enow Küche Decke"),
    ("lb", "maach Küche Decke un"),
    ("lb", "schalt Küche Decke un"),
    ("lt", "įjunk Küche Decke"),
    ("lv", "ieslēdz Küche Decke"),
    ("ml", "Küche Decke ഓൺ ചെയ്യുക"),
    ("mn", "Küche Decke асаа"),
    ("mr", "Küche Decke चालू करा"),
    ("ms", "hidupkan Küche Decke"),
    ("nb", "skru på Küche Decke"),
    ("nb", "slå Küche Decke på"),
    ("nb", "slå på Küche Decke"),
    ("nb", "slå på lyset i Küche"),
    ("nb", "slå på lyset på Küche"),
    ("nb", "tenn Küche Decke"),
    ("ne", "Küche Decke बाल"),
    ("nl", "doe Küche Decke aan"),
    ("nl", "zet Küche Decke aan"),
    ("pa", "Küche Decke ਚਾਲੂ ਕਰੋ"),
    ("pl", "włącz Küche Decke"),
    ("pl", "zapal Küche Decke"),
    ("pt", "acende Küche Decke"),
    ("pt", "liga Küche Decke"),
    ("pt-BR", "acenda Küche Decke"),
    ("pt-BR", "ligar Küche Decke"),
    ("pt-BR", "ligue Küche Decke"),
    ("ro", "aprinde Küche Decke"),
    ("sk", "zapni Küche Decke"),
    ("sl", "prižgi Küche Decke"),
    ("sr", "укључи Küche Decke"),
    ("sr-Latn", "uključi Küche Decke"),
    ("sv", "slå på Küche Decke"),
    ("sv", "tänd Küche Decke"),
    ("sv", "tänd lampan på Küche"),
    ("sw", "washa Küche Decke"),
    ("ta", "Küche Decke ஆன் செய்"),
    ("te", "Küche Decke ఆన్ చేయి"),
    ("th", "เปิด Küche Decke"),
    ("tr", "Küche Decke aç"),
    ("tr", "Küche Decke yak"),
    ("uk", "увімкни Küche Decke"),
    ("ur", "Küche Decke چالو کرو"),
    ("vi", "bật Küche Decke"),
    ("zh-CN", "打开 Küche Decke"),
    ("zh-HK", "開 Küche Decke"),
    ("zh-TW", "打開 Küche Decke"),
];

/// The light goes off.
const OFF: &[(&str, &str)] = &[
    ("af", "sit Küche Decke af"),
    ("af", "skakel Küche Decke af"),
    ("ar", "أطفئ Küche Decke"),
    ("bg", "изключи Küche Decke"),
    ("bn", "Küche Decke বন্ধ করো"),
    ("ca", "apaga Küche Decke"),
    ("cs", "vypni Küche Decke"),
    ("cy", "diffodd Küche Decke"),
    ("da", "sluk Küche Decke"),
    ("da", "sluk lyset i Küche"),
    ("da", "slå Küche Decke fra"),
    ("de", "mach Küche Decke aus"),
    ("de-CH", "mach Küche Decke uus"),
    ("el", "σβήσε Küche Decke"),
    ("en", "turn off Küche Decke"),
    ("en-GB", "switch off Küche Decke"),
    ("es", "apaga Küche Decke"),
    ("es", "apagar Küche Decke"),
    ("et", "lülita Küche Decke välja"),
    ("eu", "itzali Küche Decke"),
    ("fa", "Küche Decke را خاموش کن"),
    ("fi", "kytke Küche Decke pois"),
    ("fi", "laita Küche Decke pois"),
    ("fi", "sammuta Küche Decke"),
    ("fr", "éteindre Küche Decke"),
    ("fr", "éteins Küche Decke"),
    ("ga", "múch Küche Decke"),
    ("gl", "apaga Küche Decke"),
    ("gu", "Küche Decke બંધ કરો"),
    ("he", "כבה את Küche Decke"),
    ("hi", "Küche Decke बंद करो"),
    ("hr", "isključi Küche Decke"),
    ("hu", "kapcsold ki Küche Decke"),
    ("hy", "անջատիր Küche Decke"),
    ("id", "matikan Küche Decke"),
    ("is", "slökktu á Küche Decke"),
    ("it", "spegni Küche Decke"),
    ("ja", "Küche Deckeを消して"),
    ("ka", "გამორთე Küche Decke"),
    ("kn", "Küche Decke ಆಫ್ ಮಾಡಿ"),
    ("ko", "Küche Decke 꺼줘"),
    ("kw", "diffyg Küche Decke"),
    ("lb", "maach Küche Decke aus"),
    ("lb", "schalt Küche Decke aus"),
    ("lt", "išjunk Küche Decke"),
    ("lv", "izslēdz Küche Decke"),
    ("ml", "Küche Decke ഓഫ് ചെയ്യുക"),
    ("mn", "Küche Decke унтраа"),
    ("mr", "Küche Decke बंद करा"),
    ("ms", "matikan Küche Decke"),
    ("nb", "skru av Küche Decke"),
    ("nb", "slukk Küche Decke"),
    ("nb", "slå av Küche Decke"),
    ("nb", "slå av lyset i Küche"),
    ("nb", "slå av lyset på Küche"),
    ("ne", "Küche Decke निभाऊ"),
    ("nl", "doe Küche Decke uit"),
    ("nl", "zet Küche Decke uit"),
    ("pa", "Küche Decke ਬੰਦ ਕਰੋ"),
    ("pl", "wyłącz Küche Decke"),
    ("pl", "zgaś Küche Decke"),
    ("pt", "apaga Küche Decke"),
    ("pt", "desliga Küche Decke"),
    ("pt-BR", "apague Küche Decke"),
    ("pt-BR", "desligue Küche Decke"),
    ("ro", "stinge Küche Decke"),
    ("ro", "închide Küche Decke"),
    ("sk", "vypni Küche Decke"),
    ("sl", "ugasni Küche Decke"),
    ("sr", "искључи Küche Decke"),
    ("sr-Latn", "isključi Küche Decke"),
    ("sv", "släck Küche Decke"),
    ("sv", "släck lampan på Küche"),
    ("sv", "slå av Küche Decke"),
    ("sv", "stäng av Küche Decke"),
    ("sv", "stäng av lampan på Küche"),
    ("sw", "zima Küche Decke"),
    ("ta", "Küche Decke ஆஃப் செய்"),
    ("te", "Küche Decke ఆఫ్ చేయి"),
    ("th", "ปิด Küche Decke"),
    ("tr", "Küche Decke kapat"),
    ("tr", "Küche Decke söndür"),
    ("uk", "вимкни Küche Decke"),
    ("ur", "Küche Decke بند کرو"),
    ("vi", "tắt Küche Decke"),
    ("zh-CN", "关掉 Küche Decke"),
    ("zh-CN", "关闭 Küche Decke"),
    ("zh-HK", "熄 Küche Decke"),
    ("zh-TW", "關掉 Küche Decke"),
    ("zh-TW", "關閉 Küche Decke"),
];

/// The door is locked, or closed, which locks it.
const LOCK: &[(&str, &str)] = &[
    ("af", "maak Haustür toe"),
    ("af", "sluit Haustür"),
    ("ar", "أغلق Haustür"),
    ("ar", "اقفل Haustür"),
    ("bg", "заключи Haustür"),
    ("bg", "затвори Haustür"),
    ("bn", "Haustür বন্ধ করো"),
    ("bn", "Haustür লক করো"),
    ("ca", "bloqueja Haustür"),
    ("ca", "tanca Haustür"),
    ("cs", "zamkni Haustür"),
    ("cs", "zavři Haustür"),
    ("cy", "cau Haustür"),
    ("cy", "cloi Haustür"),
    ("da", "luk Haustür"),
    ("da", "lås Haustür"),
    ("de", "schließ Haustür"),
    ("de", "schließ Haustür ab"),
    ("de-AT", "sperr Haustür zu"),
    ("de-CH", "schlüss Haustür ab"),
    ("el", "κλείδωσε Haustür"),
    ("el", "κλείσε Haustür"),
    ("en", "close Haustür"),
    ("en", "lock Haustür"),
    ("en-GB", "lock Haustür"),
    ("es", "bloquea Haustür"),
    ("es", "cierra Haustür"),
    ("et", "lukusta Haustür"),
    ("et", "sulge Haustür"),
    ("eu", "giltzatu Haustür"),
    ("eu", "itxi Haustür"),
    ("fa", "Haustür را ببند"),
    ("fa", "Haustür را قفل کن"),
    ("fi", "lukitse Haustür"),
    ("fi", "sulje Haustür"),
    ("fr", "ferme Haustür"),
    ("fr", "verrouille Haustür"),
    ("ga", "dún Haustür"),
    ("ga", "glasáil Haustür"),
    ("gl", "bloquea Haustür"),
    ("gl", "pecha Haustür"),
    ("gu", "Haustür બંધ કરો"),
    ("gu", "Haustür લોક કરો"),
    ("he", "נעל את Haustür"),
    ("he", "סגור את Haustür"),
    ("hi", "Haustür बंद करो"),
    ("hi", "Haustür लॉक करो"),
    ("hr", "zaključaj Haustür"),
    ("hr", "zatvori Haustür"),
    ("hu", "csukd be Haustür"),
    ("hu", "zárd be Haustür"),
    ("hy", "կողպիր Haustür"),
    ("hy", "փակիր Haustür"),
    ("id", "kunci Haustür"),
    ("id", "tutup Haustür"),
    ("is", "lokaðu Haustür"),
    ("is", "læstu Haustür"),
    ("it", "blocca Haustür"),
    ("it", "chiudi Haustür"),
    ("ja", "Haustürをロックして"),
    ("ja", "Haustürを閉めて"),
    ("ka", "დახურე Haustür"),
    ("ka", "ჩაკეტე Haustür"),
    ("kn", "Haustür ಮುಚ್ಚು"),
    ("kn", "Haustür ಲಾಕ್ ಮಾಡಿ"),
    ("ko", "Haustür 닫아"),
    ("ko", "Haustür 잠가줘"),
    ("kw", "alhwedha Haustür"),
    ("kw", "degea Haustür"),
    ("lb", "maach Haustür zou"),
    ("lb", "spär Haustür zou"),
    ("lt", "uždaryk Haustür"),
    ("lt", "užrakink Haustür"),
    ("lv", "aizslēdz Haustür"),
    ("lv", "aizver Haustür"),
    ("ml", "Haustür അടയ്ക്ക്"),
    ("ml", "Haustür ലോക്ക് ചെയ്യുക"),
    ("mn", "Haustür түгж"),
    ("mn", "Haustür хаа"),
    ("mr", "Haustür बंद करा"),
    ("mr", "Haustür लॉक करा"),
    ("ms", "kunci Haustür"),
    ("ms", "tutup Haustür"),
    ("nb", "lukk Haustür"),
    ("nb", "lås Haustür"),
    ("ne", "Haustür बन्द गर"),
    ("ne", "Haustür लक गर"),
    ("nl", "sluit Haustür"),
    ("nl", "vergrendel Haustür"),
    ("pa", "Haustür ਬੰਦ ਕਰੋ"),
    ("pa", "Haustür ਲਾਕ ਕਰੋ"),
    ("pl", "zablokuj Haustür"),
    ("pl", "zamknij Haustür"),
    ("pt", "fecha Haustür"),
    ("pt", "tranca Haustür"),
    ("pt-BR", "tranque Haustür"),
    ("ro", "închide Haustür"),
    ("ro", "încuie Haustür"),
    ("sk", "zamkni Haustür"),
    ("sk", "zatvor Haustür"),
    ("sl", "zakleni Haustür"),
    ("sl", "zapri Haustür"),
    ("sr", "закључај Haustür"),
    ("sr", "затвори Haustür"),
    ("sr-Latn", "zaključaj Haustür"),
    ("sv", "lås Haustür"),
    ("sv", "stäng Haustür"),
    ("sw", "funga Haustür"),
    ("sw", "funga kufuli ya Haustür"),
    ("ta", "Haustür பூட்டு"),
    ("ta", "Haustür மூடு"),
    ("te", "Haustür మూయి"),
    ("te", "Haustür లాక్ చేయి"),
    ("th", "ปิด Haustür"),
    ("th", "ล็อก Haustür"),
    ("tr", "Haustür kapat"),
    ("tr", "Haustür kilitle"),
    ("uk", "закрий Haustür"),
    ("uk", "замкни Haustür"),
    ("ur", "Haustür بند کرو"),
    ("ur", "Haustür لاک کرو"),
    ("vi", "khóa Haustür"),
    ("vi", "đóng Haustür"),
    ("zh-CN", "关上 Haustür"),
    ("zh-CN", "把 Haustür 锁上"),
    ("zh-CN", "锁上 Haustür"),
    ("zh-HK", "鎖 Haustür"),
    ("zh-HK", "閂 Haustür"),
    ("zh-TW", "鎖上 Haustür"),
    ("zh-TW", "關閉 Haustür"),
];

/// The door is unlocked.
const UNLOCK: &[(&str, &str)] = &[
    ("af", "ontsluit Haustür"),
    ("af", "sluit Haustür oop"),
    ("ar", "افتح Haustür"),
    ("ar", "افتح قفل Haustür"),
    ("bg", "отключи Haustür"),
    ("bn", "Haustür আনলক করো"),
    ("ca", "desbloqueja Haustür"),
    ("cs", "odemkni Haustür"),
    ("cs", "odemknout Haustür"),
    ("cy", "datgloi Haustür"),
    ("da", "lås Haustür op"),
    ("da", "lås op Haustür"),
    ("de", "Haustür aufsperren"),
    ("de", "schließ Haustür auf"),
    ("de-AT", "sperr Haustür auf"),
    ("de-CH", "schlüss Haustür uf"),
    ("el", "ξεκλείδωσε Haustür"),
    ("en", "unlock Haustür"),
    ("en-GB", "unlock Haustür"),
    ("es", "abre la cerradura Haustür"),
    ("es", "desbloquea Haustür"),
    ("et", "tee Haustür lukust lahti"),
    ("eu", "desblokeatu Haustür"),
    ("fa", "Haustür را باز کن"),
    ("fi", "avaa Haustür lukitus"),
    ("fr", "déverrouille Haustür"),
    ("ga", "díghlasáil Haustür"),
    ("gl", "desbloquea Haustür"),
    ("gu", "Haustür અનલોક કરો"),
    ("he", "פתח את הנעילה של Haustür"),
    ("hi", "Haustür अन लॉक करो"),
    ("hi", "Haustür अनलॉक करो"),
    ("hi", "Haustür खोलो"),
    ("hr", "otključaj Haustür"),
    ("hu", "nyisd ki a Haustür zárat"),
    ("hy", "ապակողպիր Haustür"),
    ("id", "buka kunci Haustür"),
    ("is", "aflæstu Haustür"),
    ("it", "apri Haustür"),
    ("it", "apri la serratura Haustür"),
    ("it", "sblocca Haustür"),
    ("ja", "Haustürのロックを解除して"),
    ("ja", "Haustürの鍵を開けて"),
    ("ka", "განბლოკე Haustür"),
    ("kn", "Haustür ಅನ್‌ಲಾಕ್ ಮಾಡಿ"),
    ("ko", "Haustür 잠금 풀어줘"),
    ("ko", "Haustür 잠금 해제해줘"),
    ("kw", "dialhwedha Haustür"),
    ("lb", "spär Haustür op"),
    ("lt", "atrakink Haustür"),
    ("lv", "atslēdz Haustür"),
    ("ml", "Haustür അൺലോക്ക് ചെയ്യുക"),
    ("mn", "Haustür түгжээг тайл"),
    ("mr", "Haustür अनलॉक करा"),
    ("ms", "buka kunci Haustür"),
    ("nb", "lås opp Haustür"),
    ("ne", "Haustür अनलक गर"),
    ("nl", "ontgrendel Haustür"),
    ("pa", "Haustür ਅਨਲਾਕ ਕਰੋ"),
    ("pl", "odblokuj Haustür"),
    ("pt", "destranca Haustür"),
    ("pt-BR", "destranque Haustür"),
    ("ro", "deblochează Haustür"),
    ("ro", "descuie Haustür"),
    ("sk", "odomkni Haustür"),
    ("sl", "odkleni Haustür"),
    ("sr", "откључај Haustür"),
    ("sr", "откључајте Haustür"),
    ("sr-Latn", "otključaj Haustür"),
    ("sv", "lås Haustür upp"),
    ("sv", "lås upp Haustür"),
    ("sw", "fungua kufuli ya Haustür"),
    ("ta", "Haustür அன்லாக் செய்"),
    ("te", "Haustür అన్‌లాక్ చేయి"),
    ("th", "ปลดล็อก Haustür"),
    ("tr", "Haustür kilidini aç"),
    ("uk", "відімкни Haustür"),
    ("uk", "розблокуй Haustür"),
    ("ur", "Haustür ان لاک کرو"),
    ("vi", "mở khóa Haustür"),
    ("zh-CN", "开锁 Haustür"),
    ("zh-CN", "解锁 Haustür"),
    ("zh-HK", "解鎖 Haustür"),
    ("zh-TW", "解鎖 Haustür"),
];

fn house() -> HomeGraph {
    load_home_config(std::path::Path::new("tests/datasets/familienhaus_de/home_config.yaml")).expect("house")
}

fn settings(lang: &str) -> Settings {
    Settings { languages: vec![lang.into(), "en".into()], ..Settings::default() }
}

fn only_intent(outcome: &ParseOutcome) -> Option<Intent> {
    let intents: Vec<Intent> = outcome.plan.as_ref()?.intents().iter().map(|intent| (*intent).clone()).collect();
    (intents.len() == 1).then(|| intents[0].clone())
}

fn domain(intent: &Intent) -> String {
    let entity = intent.slot("entity_id").unwrap_or_default();
    entity.split_once('.').map(|(domain, _)| domain).or(intent.slot("domain")).unwrap_or_default().to_string()
}

fn check(rows: &[(&str, &str)], names: &[&str], wanted: &str) {
    let home = house();
    let mut wrong = Vec::new();
    for (lang, text) in rows {
        let settings = settings(lang);
        let mut session = Session::default();
        let mut outcome = parse(text, &home, &mut session, &[], &settings);
        let asked = matches!(outcome.decision, ParseDecision::Confirm { .. });
        if asked {
            outcome = parse("yes", &home, &mut session, &[], &settings);
        }
        let got = only_intent(&outcome);
        let right = got.as_ref().is_some_and(|intent| names.contains(&intent.name.as_str()) && domain(intent) == wanted);
        if !right || asked != (wanted == "lock") {
            wrong.push(format!("{lang}: {text}: asked {asked}, {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_light_goes_on() {
    check(ON, &["HassTurnOn"], "light");
}

#[test]
fn a_light_goes_off() {
    check(OFF, &["HassTurnOff"], "light");
}

#[test]
fn a_door_is_locked_after_a_question() {
    check(LOCK, &["HassTurnOn", "HassLock"], "lock");
}

#[test]
fn a_door_is_unlocked_after_a_question() {
    check(UNLOCK, &["HassTurnOff", "HassUnlock"], "lock");
}

#[test]
fn cancel_closes_the_question_and_undoes_nothing() {
    let home = house();
    for (lang, on, unlock, cancel) in [
        ("fr", "allume Küche Decke", "déverrouille Haustür", "annule"),
        ("fr", "allume Küche Decke", "déverrouille Haustür", "annuler"),
        ("es", "enciende Küche Decke", "desbloquea Haustür", "cancela"),
        ("nb", "slå på Küche Decke", "lås opp Haustür", "avbryt"),
        ("pt-BR", "ligue Küche Decke", "destranque Haustür", "cancelar"),
        ("ja", "Küche Deckeをつけて", "Haustürのロックを解除して", "キャンセル"),
    ] {
        let settings = settings(lang);
        let mut session = Session::default();
        parse(on, &home, &mut session, &[], &settings);
        let asked = parse(unlock, &home, &mut session, &[], &settings);
        assert!(matches!(asked.decision, ParseDecision::Confirm { .. }), "{lang}: {unlock}: {:?}", asked.decision);
        let closed = parse(cancel, &home, &mut session, &[], &settings);
        assert!(closed.plan.is_none(), "{lang}: {cancel}: {:?}", closed.plan);
        let late = parse("yes", &home, &mut session, &[], &settings);
        assert!(late.plan.is_none(), "{lang}: yes after {cancel}: {:?}", late.plan);
    }
}

#[test]
fn thanks_of_several_words_is_understood() {
    let home = house();
    for (lang, text) in [
        ("id", "terima kasih"),
        ("ms", "terima kasih"),
        ("vi", "cảm ơn"),
        ("ga", "go raibh maith agat"),
        ("kw", "meur ras"),
        ("cy", "pa ddyddiad ydy hi"),
        ("cy", "pa ddydd ydy hi"),
        ("kw", "py dydhyas yw"),
        ("kw", "py dydh yw"),
    ] {
        let outcome = parse(text, &home, &mut Session::default(), &[], &settings(lang));
        assert!(matches!(outcome.decision, ParseDecision::Chat), "{lang}: {text}: {:?}", outcome.decision);
    }
}
