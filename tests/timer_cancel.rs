//! Every language can cancel a timer. Most packs once knew only their word for "switch off",
//! so "cancela el temporizador" was answered with "how long?".

use klar_nlu::nlu::parse;
use klar_nlu::session::Session;
use klar_nlu::types::{HomeGraph, Settings};

fn intents(lang: &str, text: &str) -> Vec<String> {
    let outcome = parse(text, &HomeGraph::default(), &mut Session::new(), &[], &Settings::pinned(lang));
    outcome.plan.map(|plan| plan.intents().iter().map(|intent| intent.name.clone()).collect()).unwrap_or_default()
}

#[test]
fn a_timer_can_be_cancelled_in_every_language() {
    for (lang, text) in [
        ("de", "brich den Timer ab"),
        ("en", "cancel the timer"),
        ("af", "kanselleer die tydhouer"),
        ("ar", "ألغ المؤقت"),
        ("bg", "отмени таймера"),
        ("bn", "টাইমার বাতিল করো"),
        ("ca", "cancel·la el temporitzador"),
        ("cs", "zruš časovač"),
        ("cy", "canslo'r amserydd"),
        ("da", "annuller timeren"),
        ("el", "ακύρωσε το χρονόμετρο"),
        ("es", "cancela el temporizador"),
        ("et", "tühista taimer"),
        ("eu", "ezeztatu tenporizadorea"),
        ("fa", "تایمر را لغو کن"),
        ("fi", "peruuta ajastin"),
        ("fr", "annule le minuteur"),
        ("ga", "cealaigh an t-amadóir"),
        ("gl", "cancela o temporizador"),
        ("gu", "ટાઈમર રદ કરો"),
        ("he", "בטל את הטיימר"),
        ("hi", "टाइमर रद्द करो"),
        ("hr", "otkaži timer"),
        ("hu", "töröld az időzítőt"),
        ("hy", "չեղարկիր ժամաչափը"),
        ("id", "batalkan timer"),
        ("is", "hættu við tímamælinn"),
        ("it", "annulla il timer"),
        ("ja", "タイマーをキャンセルして"),
        ("ka", "გააუქმე ტაიმერი"),
        ("kn", "ಟೈಮರ್ ರದ್ದು ಮಾಡಿ"),
        ("ko", "타이머 취소해줘"),
        ("lb", "annuléier den Timer"),
        ("lt", "atšauk laikmatį"),
        ("lv", "atcel taimeri"),
        ("ml", "ടൈമർ റദ്ദാക്കുക"),
        ("mn", "таймерыг цуцал"),
        ("mr", "टाइमर रद्द करा"),
        ("ms", "batalkan pemasa"),
        ("nb", "avbryt timeren"),
        ("ne", "टाइमर रद्द गर"),
        ("nl", "annuleer de timer"),
        ("pa", "ਟਾਈਮਰ ਰੱਦ ਕਰੋ"),
        ("pl", "anuluj minutnik"),
        ("pt", "cancela o temporizador"),
        ("pt-BR", "cancele o timer"),
        ("ro", "anulează cronometrul"),
        ("sk", "zruš časovač"),
        ("sl", "prekliči časovnik"),
        ("sr", "откажи тајмер"),
        ("sr-Latn", "otkaži tajmer"),
        ("sv", "avbryt timern"),
        ("sw", "ghairi kipima muda"),
        ("ta", "டைமரை ரத்து செய்"),
        ("te", "టైమర్ రద్దు చేయి"),
        ("th", "ยกเลิกตัวจับเวลา"),
        ("tr", "zamanlayıcıyı iptal et"),
        ("uk", "скасуй таймер"),
        ("ur", "ٹائمر منسوخ کرو"),
        ("vi", "hủy hẹn giờ"),
        ("zh-CN", "取消定时器"),
        ("zh-HK", "取消計時器"),
        ("zh-TW", "取消計時器"),
        ("kw", "dileu an termynell"),
    ] {
        assert_eq!(intents(lang, text), ["HassCancelTimer"], "{lang}: {text}");
    }
}

#[test]
fn a_duration_still_starts_a_timer() {
    for (lang, text) in
        [("de", "stell den Timer auf 5 Minuten"), ("es", "pon un temporizador para 10 minutos"), ("pt", "temporizador para 10 minutos")]
    {
        assert_eq!(intents(lang, text), ["HassStartTimer"], "{lang}: {text}");
    }
}
