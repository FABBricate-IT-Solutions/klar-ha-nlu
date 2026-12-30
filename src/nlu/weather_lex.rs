//! Shared weather ask lexicon. Packs stay untouched; rain and umbrella match alone.

use crate::parse::normalize::fold_umlaut;
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::OnceLock;

use super::weather_words::{
    AFTERNOON, AMBIG_UMBRELLA, DAYS, EVENING, FORECAST, FUTURE, GREET_STRIP, MORNING, NEED, NIGHT, OUTDOOR, OUTDOOR_TEMP, RAIN, SNOW,
    TODAY, TOMORROW, UMBRELLA, WEATHER, WEEKEND,
};

struct WordIndex {
    ascii_words: HashSet<String>,
    ascii_phrases: Vec<String>,
    non_ascii_phrases: Vec<String>,
    non_ascii_words: Vec<String>,
}

impl WordIndex {
    fn from_words(words: &[&str]) -> Self {
        let mut index =
            Self { ascii_words: HashSet::new(), ascii_phrases: Vec::new(), non_ascii_phrases: Vec::new(), non_ascii_words: Vec::new() };
        for &word in words {
            let needle = folded(word);
            if needle.is_empty() {
                continue;
            }
            let has_sep = needle.contains(|ch: char| ch.is_whitespace() || ch == '-');
            if needle.is_ascii() {
                if has_sep {
                    index.ascii_phrases.push(needle.into_owned());
                } else {
                    index.ascii_words.insert(needle.into_owned());
                }
            } else if has_sep {
                index.non_ascii_phrases.push(needle.into_owned());
            } else {
                index.non_ascii_words.push(needle.into_owned());
            }
        }
        index
    }

    fn hits(&self, fold: &str, toks: &[&str], is_ascii: bool) -> bool {
        if toks.iter().any(|token| self.ascii_words.contains(*token)) {
            return true;
        }
        if self.ascii_phrases.iter().any(|phrase| bounded_contains(fold, phrase)) {
            return true;
        }
        if !is_ascii {
            if self.non_ascii_phrases.iter().any(|phrase| bounded_contains(fold, phrase)) {
                return true;
            }
            if self.non_ascii_words.iter().any(|word| non_ascii_word_hit(fold, toks, word)) {
                return true;
            }
        }
        false
    }

    fn distinctive_hits(&self, fold: &str, is_ascii: bool) -> bool {
        if self.ascii_phrases.iter().any(|phrase| bounded_contains(fold, phrase)) {
            return true;
        }
        if !is_ascii {
            if self.non_ascii_phrases.iter().any(|phrase| bounded_contains(fold, phrase)) {
                return true;
            }
            let toks: Vec<&str> = tokens(fold).collect();
            if self.non_ascii_words.iter().any(|word| non_ascii_word_hit(fold, &toks, word)) {
                return true;
            }
        }
        false
    }

    fn contains_ascii_word(&self, token: &str) -> bool {
        self.ascii_words.contains(token)
    }
}

struct WeatherIndexes {
    snow: WordIndex,
    rain: WordIndex,
    umbrella: WordIndex,
    ambig_umbrella: WordIndex,
    need: WordIndex,
    weather: WordIndex,
    forecast: WordIndex,
    outdoor: WordIndex,
    outdoor_temp: WordIndex,
    today: WordIndex,
    tomorrow: WordIndex,
    future: WordIndex,
    weekend: WordIndex,
    morning: WordIndex,
    afternoon: WordIndex,
    evening: WordIndex,
    night: WordIndex,
    query_stop: WordIndex,
    now_words: WordIndex,
    temp_question: WordIndex,
    days_words: HashSet<String>,
}

fn indexes() -> &'static WeatherIndexes {
    static IDX: OnceLock<WeatherIndexes> = OnceLock::new();
    IDX.get_or_init(|| WeatherIndexes {
        snow: WordIndex::from_words(SNOW),
        rain: WordIndex::from_words(RAIN),
        umbrella: WordIndex::from_words(UMBRELLA),
        ambig_umbrella: WordIndex::from_words(AMBIG_UMBRELLA),
        need: WordIndex::from_words(NEED),
        weather: WordIndex::from_words(WEATHER),
        forecast: WordIndex::from_words(FORECAST),
        outdoor: WordIndex::from_words(OUTDOOR),
        outdoor_temp: WordIndex::from_words(OUTDOOR_TEMP),
        today: WordIndex::from_words(TODAY),
        tomorrow: WordIndex::from_words(TOMORROW),
        future: WordIndex::from_words(FUTURE),
        weekend: WordIndex::from_words(WEEKEND),
        morning: WordIndex::from_words(MORNING),
        afternoon: WordIndex::from_words(AFTERNOON),
        evening: WordIndex::from_words(EVENING),
        night: WordIndex::from_words(NIGHT),
        query_stop: WordIndex::from_words(QUERY_STOP),
        now_words: WordIndex::from_words(NOW_WORDS),
        temp_question: WordIndex::from_words(TEMP_QUESTION),
        days_words: DAYS.iter().map(|(word, _)| folded(word).into_owned()).collect(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WeatherAsk {
    Now,
    Today,
    Tomorrow,
    Rain,
    Snow,
    Umbrella,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DayHint {
    Current,
    Today,
    Tomorrow,
    Weekend,
    Weekday(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DayPart {
    Morning,
    Afternoon,
    Evening,
    Night,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct WeatherClass {
    pub ask: WeatherAsk,
    pub day: DayHint,
    pub part: Option<DayPart>,
}

impl WeatherAsk {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Now => "now",
            Self::Today => "today",
            Self::Tomorrow => "tomorrow",
            Self::Rain => "rain",
            Self::Snow => "snow",
            Self::Umbrella => "umbrella",
        }
    }

    pub(super) fn skips_climate(self) -> bool {
        matches!(self, Self::Rain | Self::Snow | Self::Umbrella)
    }
}

impl DayHint {
    pub(super) fn as_str(self) -> Option<&'static str> {
        Some(match self {
            Self::Current => return None,
            Self::Today => "today",
            Self::Tomorrow => "tomorrow",
            Self::Weekend => "weekend",
            Self::Weekday(0) => "mon",
            Self::Weekday(1) => "tue",
            Self::Weekday(2) => "wed",
            Self::Weekday(3) => "thu",
            Self::Weekday(4) => "fri",
            Self::Weekday(5) => "sat",
            Self::Weekday(6) => "sun",
            Self::Weekday(_) => return None,
        })
    }
}

impl DayPart {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Morning => "morning",
            Self::Afternoon => "afternoon",
            Self::Evening => "evening",
            Self::Night => "night",
        }
    }
}

const QUERY_STOP: &[&str] = &[
    "what", "whats", "which", "how", "about", "the", "a", "an", "is", "it", "please", "wie", "was", "ist", "das", "der", "die", "den",
    "dem", "ein", "eine", "hoe", "wat", "het", "een", "quel", "quelle", "comment", "le", "la", "les", "un", "une", "est", "el", "lo",
    "que", "cual", "como", "che", "quale", "come", "il", "o", "os", "as", "qual", "und", "et", "y", "en", "in", "im", "am", "of", "my",
    "me", "i", "ich", "je", "ik", "fuer", "for", "to", "too", "auf", "um", "mit", "like", "going", "gonna", "will", "be", "look", "looks",
];

pub(super) fn classify(blob: &str, pack_weather: bool) -> Option<WeatherClass> {
    let fold: Cow<'_, str> = if blob.bytes().all(|b| b.is_ascii() && !b.is_ascii_uppercase() && b != b'\'' && b != b'`') {
        Cow::Borrowed(blob)
    } else {
        Cow::Owned(fold_umlaut(blob).replace(['\'', '’', '`'], ""))
    };
    let idx = indexes();
    let is_ascii = fold.is_ascii();
    let toks: Vec<&str> = tokens(&fold).collect();
    // Vietnamese "mua sắm" (shopping) folds identically to "mưa" (rain).
    let vi_shopping = bounded_contains(&fold, "mua sam") || bounded_contains(&fold, "danh sach");
    let rain = idx.rain.hits(&fold, &toks, is_ascii)
        && !(vi_shopping && !toks.iter().any(|t| *t != "mua" && idx.rain.hits(t, &[*t], t.is_ascii())));
    let snow = idx.snow.hits(&fold, &toks, is_ascii);
    let umbrella = umbrella_hit(&fold, &toks, is_ascii, rain || snow, pack_weather);
    let outdoor_temp = idx.outdoor.hits(&fold, &toks, is_ascii) && idx.outdoor_temp.hits(&fold, &toks, is_ascii);
    let weather = outdoor_temp || weather_topic(&fold, &toks, is_ascii, pack_weather);
    if !umbrella && !snow && !rain && !weather {
        return None;
    }
    let part = part_hint(&fold, &toks, is_ascii);
    let day = day_hint(&fold, &toks, is_ascii);
    if umbrella {
        return Some(WeatherClass { ask: WeatherAsk::Umbrella, day, part });
    }
    if snow {
        return Some(WeatherClass { ask: WeatherAsk::Snow, day, part });
    }
    if rain {
        return Some(WeatherClass { ask: WeatherAsk::Rain, day, part });
    }
    let ask = match day {
        DayHint::Tomorrow => WeatherAsk::Tomorrow,
        DayHint::Today | DayHint::Weekend | DayHint::Weekday(_) => WeatherAsk::Today,
        DayHint::Current if idx.future.hits(&fold, &toks, is_ascii) || idx.forecast.hits(&fold, &toks, is_ascii) => WeatherAsk::Today,
        DayHint::Current => WeatherAsk::Now,
    };
    Some(WeatherClass { ask, day, part })
}

fn weather_topic(fold: &str, toks: &[&str], is_ascii: bool, pack_weather: bool) -> bool {
    if pack_weather {
        return true;
    }
    let idx = indexes();
    if bare_temperature_ask_with(fold, toks, is_ascii) {
        return true;
    }
    if idx.weather.distinctive_hits(fold, is_ascii) || idx.forecast.distinctive_hits(fold, is_ascii) {
        return true;
    }
    (idx.weather.hits(fold, toks, is_ascii) || idx.forecast.hits(fold, toks, is_ascii)) && leftover_is_weather_ask(fold)
}

/// False when the ask names a remote place ("in paris", "weather france") — not home forecast (P-31).
pub(super) fn leftover_is_home_forecast(fold: &str, own_words: &[&str]) -> bool {
    let idx = indexes();
    let stripped = strip_morning_words(fold);
    let toks: Vec<&str> = tokens(&stripped).collect();
    for (index, token) in toks.iter().enumerate() {
        if matches!(*token, "in" | "im" | "at" | "near" | "bei" | "pour" | "fuer" | "for") {
            if let Some(next) = toks.get(index + 1) {
                // Skip articles: "in the morning" / "in paris".
                let place = if matches!(*next, "the" | "a" | "an" | "dem" | "der" | "die" | "het" | "le" | "la" | "el") {
                    toks.get(index + 2)
                } else {
                    Some(next)
                };
                if let Some(place) = place {
                    if !weather_function_token(place) {
                        return false;
                    }
                }
            }
        }
    }
    // "weather france" / "wetter berlin": weather stem then a non-grammar leftover.
    let mut saw_weather = false;
    for token in &toks {
        if idx.weather.contains_ascii_word(token)
            || idx.forecast.contains_ascii_word(token)
            || (!token.is_ascii() && WEATHER.iter().any(|w| folded(w) == *token))
        {
            saw_weather = true;
            continue;
        }
        if saw_weather && !weather_function_token(token) && !own_words.contains(token) {
            return false;
        }
    }
    true
}

/// "What's the temperature outside?" — outdoor weather, not a thermostat.
pub(super) fn outdoor_temp_ask(fold: &str) -> bool {
    let idx = indexes();
    let is_ascii = fold.is_ascii();
    let toks: Vec<&str> = tokens(fold).collect();
    idx.outdoor.hits(fold, &toks, is_ascii) && idx.outdoor_temp.hits(fold, &toks, is_ascii)
}

const NOW_WORDS: &[&str] = &["now", "right", "currently", "current", "jetzt", "gerade", "aktuell", "nun", "moment"];

const TEMP_QUESTION: &[&str] = &["what", "whats", "how", "is", "are", "wie", "ist", "quel", "quelle", "como", "que"];

/// "What is the temperature right now?" — outside, unless a room or device name is left over.
pub(super) fn bare_temperature_ask(fold: &str) -> bool {
    let toks: Vec<&str> = tokens(fold).collect();
    bare_temperature_ask_with(fold, &toks, fold.is_ascii())
}

fn bare_temperature_ask_with(fold: &str, toks: &[&str], is_ascii: bool) -> bool {
    let idx = indexes();
    if !idx.outdoor_temp.hits(fold, toks, is_ascii) {
        return false;
    }
    let specific =
        toks.iter().any(|token| matches!(*token, "temperature" | "temperatures" | "temp" | "temps" | "temperatur" | "temperaturen"));
    let question = idx.temp_question.hits(fold, toks, is_ascii);
    if !specific && !question {
        return false;
    }
    toks.iter().all(|token| {
        weather_function_token(token)
            || idx.now_words.contains_ascii_word(token)
            || idx.outdoor_temp.contains_ascii_word(token)
            || idx.temp_question.contains_ascii_word(token)
    })
}

fn leftover_is_weather_ask(fold: &str) -> bool {
    let stripped = strip_morning_words(fold);
    let mut any = false;
    for token in tokens(&stripped) {
        any = true;
        if !weather_function_token(token) {
            return false;
        }
    }
    any
}

fn weather_function_token(token: &str) -> bool {
    let idx = indexes();
    idx.query_stop.contains_ascii_word(token)
        || idx.weather.contains_ascii_word(token)
        || idx.forecast.contains_ascii_word(token)
        || idx.outdoor.contains_ascii_word(token)
        || idx.outdoor_temp.contains_ascii_word(token)
        || idx.today.contains_ascii_word(token)
        || idx.tomorrow.contains_ascii_word(token)
        || idx.future.contains_ascii_word(token)
        || idx.weekend.contains_ascii_word(token)
        || idx.morning.contains_ascii_word(token)
        || idx.afternoon.contains_ascii_word(token)
        || idx.evening.contains_ascii_word(token)
        || idx.night.contains_ascii_word(token)
        || idx.snow.contains_ascii_word(token)
        || idx.days_words.contains(token)
}

/// A listed word as [`fold_umlaut`] writes it. Most are plain already and need no copy.
fn folded(word: &str) -> Cow<'_, str> {
    if word.bytes().all(|byte| byte.is_ascii() && !byte.is_ascii_uppercase() && byte != b'`') {
        Cow::Borrowed(word)
    } else {
        Cow::Owned(fold_umlaut(word))
    }
}

fn day_hint(fold: &str, toks: &[&str], is_ascii: bool) -> DayHint {
    let idx = indexes();
    let day_fold = strip_morning_words(fold);
    let day_is_ascii = day_fold.is_ascii();
    let day_toks: Vec<&str> = tokens(&day_fold).collect();
    if let Some(wd) = weekday(&day_fold) {
        return DayHint::Weekday(wd);
    }
    if idx.weekend.hits(&day_fold, &day_toks, day_is_ascii) {
        return DayHint::Weekend;
    }
    if idx.tomorrow.hits(&day_fold, &day_toks, day_is_ascii) {
        return DayHint::Tomorrow;
    }
    if idx.today.hits(fold, toks, is_ascii) {
        return DayHint::Today;
    }
    DayHint::Current
}

fn part_hint(fold: &str, toks: &[&str], is_ascii: bool) -> Option<DayPart> {
    let idx = indexes();
    if fold.contains("heute morgen") || fold.contains("this morning") || idx.morning.hits(fold, toks, is_ascii) {
        return Some(DayPart::Morning);
    }
    if idx.afternoon.hits(fold, toks, is_ascii) {
        return Some(DayPart::Afternoon);
    }
    if idx.evening.hits(fold, toks, is_ascii) {
        return Some(DayPart::Evening);
    }
    if idx.night.hits(fold, toks, is_ascii) {
        return Some(DayPart::Night);
    }
    None
}

fn umbrella_hit(fold: &str, toks: &[&str], is_ascii: bool, rain: bool, pack_weather: bool) -> bool {
    let idx = indexes();
    if idx.umbrella.hits(fold, toks, is_ascii) {
        return true;
    }
    if !idx.ambig_umbrella.hits(fold, toks, is_ascii) {
        return false;
    }
    if rain
        || pack_weather
        || idx.weather.hits(fold, toks, is_ascii)
        || idx.need.hits(fold, toks, is_ascii)
        || idx.today.hits(fold, toks, is_ascii)
    {
        return true;
    }
    let stripped = strip_morning_words(fold);
    let stripped_toks: Vec<&str> = tokens(&stripped).collect();
    idx.tomorrow.hits(&stripped, &stripped_toks, stripped.is_ascii())
}

fn weekday(fold: &str) -> Option<u8> {
    DAYS.iter().find(|(word, _)| hit(fold, &[word])).map(|(_, day)| *day)
}

fn hit(fold: &str, words: &[&str]) -> bool {
    words.iter().any(|word| {
        let needle = folded(word);
        if needle.is_empty() {
            return false;
        }
        if needle.contains(|ch: char| ch.is_whitespace() || ch == '-') {
            return bounded_contains(fold, &needle);
        }
        if needle.is_ascii() {
            // Splitting the sentence is the dear part, and most words are not in it at all.
            fold.contains(needle.as_ref()) && tokens(fold).any(|token| token == needle)
        } else if is_spaced_script(&needle) {
            // Match whole tokens or Arabic/Semitic prefixed forms (e.g. س+تمطر), while
            // blocking short roots like Malayalam "കുട" inside "കുടുംബമുറി".
            fold.contains(needle.as_ref())
                && tokens(fold).any(|token| token == needle || (needle.chars().count() >= 4 && token.ends_with(needle.as_ref())))
        } else {
            fold.contains(needle.as_ref())
        }
    })
}

/// Scripts that separate words with spaces (unlike CJK, Kana, Thai, Lao, Khmer, Myanmar).
/// Matching whole tokens (or >=4-char suffix for Semitic prefixes like Arabic س+تمطر)
/// prevents short native words like Malayalam "കുട" from matching inside "കുടുംബമുറി".
fn non_ascii_word_hit(fold: &str, toks: &[&str], word: &str) -> bool {
    if !fold.contains(word) {
        return false;
    }
    if is_spaced_script(word) {
        toks.iter().any(|token| *token == word || (word.chars().count() >= 4 && token.ends_with(word)))
    } else {
        true
    }
}

fn is_spaced_script(word: &str) -> bool {
    !word.chars().any(|ch| {
        matches!(
            ch as u32,
            0x0E00..=0x0EFF // Thai & Lao
                | 0x1000..=0x109F // Myanmar
                | 0x1780..=0x17FF // Khmer
                | 0x3040..=0x30FF // Hiragana & Katakana
                | 0x3400..=0x9FFF // CJK Unified Ideographs
                | 0xF900..=0xFAFF // CJK Compatibility Ideographs
        )
    })
}

fn bounded_contains(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(rel) = hay[from..].find(needle) {
        let start = from + rel;
        let end = start + needle.len();
        let before = start == 0 || !hay[..start].chars().next_back().is_some_and(char::is_alphanumeric);
        let after = end == hay.len() || !hay[end..].chars().next().is_some_and(char::is_alphanumeric);
        if before && after {
            return true;
        }
        from = end;
    }
    false
}

fn tokens(fold: &str) -> impl Iterator<Item = &str> {
    fold.split(|ch: char| !ch.is_alphanumeric()).filter(|part| !part.is_empty())
}

fn strip_morning_words(fold: &str) -> String {
    let mut out = fold.to_string();
    for phrase in GREET_STRIP {
        out = out.replace(folded(phrase).as_ref(), " ");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(text: &str, pack: bool) -> Option<WeatherAsk> {
        classify(text, pack).map(|row| row.ask)
    }

    #[test]
    fn rain_and_umbrella_alone() {
        assert_eq!(ask("wird es heute regnen", false), Some(WeatherAsk::Rain));
        assert_eq!(ask("brauche ich heute einen regenschirm", false), Some(WeatherAsk::Umbrella));
        assert_eq!(ask("brauche ich einen schirm", false), Some(WeatherAsk::Umbrella));
        assert_eq!(ask("will it rain today", false), Some(WeatherAsk::Rain));
        assert_eq!(ask("do i need an umbrella", false), Some(WeatherAsk::Umbrella));
        assert_eq!(ask("va t il pleuvoir", false), Some(WeatherAsk::Rain));
        assert_eq!(ask("llueve hoy", false), Some(WeatherAsk::Rain));
        assert_eq!(ask("下雨吗", false), Some(WeatherAsk::Rain));
        assert_eq!(ask("雨が降る", false), Some(WeatherAsk::Rain));
        assert_eq!(ask("сегодня будет дождь", false), Some(WeatherAsk::Rain));
    }

    #[test]
    fn pack_weather_keeps_day() {
        assert_eq!(ask("wie ist das wetter", true), Some(WeatherAsk::Now));
        assert_eq!(ask("wie wird das wetter", true), Some(WeatherAsk::Today));
        assert_eq!(ask("wie wird das wetter heute", true), Some(WeatherAsk::Today));
        assert_eq!(ask("wie wird das wetter morgen", true), Some(WeatherAsk::Tomorrow));
        assert_eq!(ask("what's the weather tomorrow", true), Some(WeatherAsk::Tomorrow));
        assert_eq!(ask("guten morgen wie ist das wetter", true), Some(WeatherAsk::Now));
        assert_eq!(ask("guten morgen wie wird das wetter morgen", true), Some(WeatherAsk::Tomorrow));
        let monday = classify("wie wird das wetter am montag", true).expect("monday");
        assert_eq!(monday.ask, WeatherAsk::Today);
        assert_eq!(monday.day, DayHint::Weekday(0));
        let rain_tmr = classify("wird es morgen regnen", false).expect("rain tomorrow");
        assert_eq!(rain_tmr.ask, WeatherAsk::Rain);
        assert_eq!(rain_tmr.day, DayHint::Tomorrow);
        let afternoon = classify("wird es heute nachmittag regnen", false).expect("afternoon");
        assert_eq!(afternoon.part, Some(DayPart::Afternoon));
        assert_eq!(afternoon.day, DayHint::Today);
    }

    #[test]
    fn outdoor_temperature_is_weather() {
        assert_eq!(ask("what's the temperature outside", false), Some(WeatherAsk::Now));
        assert_eq!(ask("how hot is it outside", false), Some(WeatherAsk::Now));
        assert_eq!(ask("wie warm ist es draussen", false), Some(WeatherAsk::Now));
        assert_eq!(ask("wie kalt ist es aussen", false), Some(WeatherAsk::Now));
        assert_eq!(ask("temperature outside", false), Some(WeatherAsk::Now));
        assert_eq!(ask("what's the temperature", false), Some(WeatherAsk::Now));
        assert_eq!(ask("what is the temperature right now", false), Some(WeatherAsk::Now));
        assert_eq!(ask("what is the hot tub temperature", false), None);
        assert_eq!(ask("what is the temperature in the kitchen", false), None);
        assert_eq!(ask("outside", false), None);
    }

    #[test]
    fn calendar_and_bare_day_are_not_weather() {
        assert_eq!(ask("was steht morgen im kalender", false), None);
        assert_eq!(ask("what's on my calendar tomorrow", false), None);
        assert_eq!(ask("heute", false), None);
        assert_eq!(ask("team training at 3", false), None);
        assert_eq!(ask("lampenschirm an", false), None);
        assert_eq!(ask("parasol an", false), None);
        assert_eq!(ask("het weer", false), Some(WeatherAsk::Now));
        assert_eq!(ask("weer", false), None);
        assert_eq!(ask("ma", false), None);
        assert_eq!(ask("weather france", false), None);
        assert_eq!(ask("weather france", true), Some(WeatherAsk::Now));
        assert_eq!(ask("add milk to the shopping list", false), None);
        assert_eq!(ask("weather", false), Some(WeatherAsk::Now));
        assert_eq!(ask("what's the weather", false), Some(WeatherAsk::Now));
        assert_eq!(ask("apaga todo temporizador", false), None);
        assert_eq!(ask("desliga tudo temporizador", false), None);
        assert_eq!(ask("como esta o tempo", false), Some(WeatherAsk::Now));
        assert_eq!(ask("lukk lukk esik", false), None);
        assert_eq!(ask("vali esik", false), None);
    }

    #[test]
    fn rain_and_umbrella_cover_pack_languages() {
        let rows = [
            ("regent het vandaag", WeatherAsk::Rain),
            ("llueve hoy", WeatherAsk::Rain),
            ("piove oggi", WeatherAsk::Rain),
            ("chove hoje", WeatherAsk::Rain),
            ("czy bedzie deszcz", WeatherAsk::Rain),
            ("будет дождь", WeatherAsk::Rain),
            ("下雨吗", WeatherAsk::Rain),
            ("雨が降る", WeatherAsk::Rain),
            ("비가 와", WeatherAsk::Rain),
            ("هل ستمطر", WeatherAsk::Rain),
            ("क्या बारिश होगी", WeatherAsk::Rain),
            ("yağmur yağacak mı", WeatherAsk::Rain),
            ("heb ik een paraplu nodig", WeatherAsk::Umbrella),
            ("necesito un paraguas", WeatherAsk::Umbrella),
            ("preciso de guarda chuva", WeatherAsk::Umbrella),
            ("傘がいる", WeatherAsk::Umbrella),
            ("우산 필요", WeatherAsk::Umbrella),
            ("छाता चाहिए", WeatherAsk::Umbrella),
        ];
        for (text, want) in rows {
            assert_eq!(ask(text, false), Some(want), "{text}");
        }
    }
}
