//! Household specials: teach a name, explain, undo, clock, date, weather, routines.

use crate::home::expose::assist_visible;
use crate::lang::{Catalog, Household, HouseholdPhrases, WordSet};
use crate::parse::normalize::{fold_umlaut, is_script_unit, tokenize, umlaut_eq};
use crate::session::LastHeard;
use crate::types::{Intent, RejectReason};

use super::context::ParseContext;
use super::draft::{chat, clock_chat, execute, reject, Draft};
use super::phrase::{after_tokenized_prefix, has_tokenized_words, is_any_tokenized, is_phrase, words, Slack};
use super::risk::risky_step;
pub(crate) use super::undo::invert_intent;

fn household_phrases(cat: &Catalog) -> &HouseholdPhrases {
    cat.household_phrases_cache.get_or_init(|| {
        let mut clock_skip = WordSet::default();
        clock_skip.extend_words(cat.household_phrases(|pack| pack.household.clock_skip));
        HouseholdPhrases {
            explain: cat.household_phrases(|pack| pack.household.explain).map(words).collect(),
            undo: cat.household_phrases(|pack| pack.household.undo).map(words).collect(),
            teach: cat.household_phrases(|pack| pack.household.teach).map(words).collect(),
            weekday: cat.household_phrases(|pack| pack.household.weekday).map(words).collect(),
            date: cat.household_phrases(|pack| pack.household.date).map(words).collect(),
            today: cat.household_phrases(|pack| pack.household.today).map(words).collect(),
            clock: cat.household_phrases(|pack| pack.household.clock).map(words).collect(),
            weather: cat.household_phrases(|pack| pack.household.weather).map(|p| (p, words(p))).collect(),
            clock_skip,
        }
    })
}

pub(super) fn route(context: &ParseContext<'_>, tokens: &[String]) -> Option<Draft> {
    if tokens.is_empty() {
        return None;
    }
    let cat = context.catalog.as_ref();
    let blob = fold_umlaut(context.text.trim()).replace(['\'', '’', '`'], "");
    let said = tokenize(&blob);
    if let Some(draft) = match_routine(context, &said) {
        return Some(draft);
    }
    if is_speaker_identity_query(&said) {
        return Some(speaker_identity(context));
    }
    let phrases = household_phrases(cat);
    if is_any_tokenized(&said, &phrases.explain, cat, Slack::Question) {
        return Some(explain(context));
    }
    if is_any_tokenized(&said, &phrases.undo, cat, Slack::Filler) {
        return Some(undo(context));
    }
    if let Some(alias) = taught_name(cat, &phrases.teach, &said) {
        return Some(teach(context, &alias));
    }
    if !phrases.clock_skip.matches_any(tokens) {
        if is_any_tokenized(&said, &phrases.weekday, cat, Slack::Question) {
            return Some(weekday(context));
        }
        if is_any_tokenized(&said, &phrases.date, cat, Slack::Question) {
            return Some(date(context));
        }
        if is_any_tokenized(&said, &phrases.today, cat, Slack::Question) {
            return Some(today(context));
        }
        if is_any_tokenized(&said, &phrases.clock, cat, Slack::Question) {
            return Some(clock(context));
        }
    }
    let pack_weather = phrases.weather.iter().any(|(_, toks)| has_tokenized_words(&said, toks));
    if let Some(class) = super::weather_lex::classify(&blob, pack_weather) {
        if calendar_overrides_weather(context, tokens) {
            return None;
        }
        if !class.ask.skips_climate() && climate_overrides_weather(context, &blob, tokens) {
            return None;
        }
        // No forecast entity: a bare "what is the temperature" can still read a thermostat.
        if super::weather_lex::bare_temperature_ask(&blob) && !has_weather(context) {
            return None;
        }
        // A place leftover is not the home forecast (P-31).
        // The pack's own way to ask ("cuaca bagaimana") names no place.
        let own_words: Vec<&str> = phrases
            .weather
            .iter()
            .filter(|(_, toks)| has_tokenized_words(&said, toks))
            .flat_map(|(phrase, _)| phrase.split_whitespace())
            .collect();
        if !super::weather_lex::leftover_is_home_forecast(&blob, &own_words) {
            return None;
        }
        return Some(weather(context, class));
    }
    None
}

fn has_weather(context: &ParseContext<'_>) -> bool {
    context.home.entities.iter().any(|entity| entity.domain == "weather" && assist_visible(entity, context.home))
}

fn calendar_overrides_weather(context: &ParseContext<'_>, tokens: &[String]) -> bool {
    context.catalog.any(tokens, context.catalog.calendar_nouns())
}

/// Generated packs store `{query} {climate}` as a weather phrase. A room or
/// extra tokens means indoor climate, not the forecast entity.
fn climate_overrides_weather(context: &ParseContext<'_>, blob: &str, tokens: &[String]) -> bool {
    if super::weather_lex::outdoor_temp_ask(blob) || super::weather_lex::bare_temperature_ask(blob) {
        return false;
    }
    let cat = context.catalog.as_ref();
    if !cat.any(tokens, cat.climate_nouns()) {
        return false;
    }
    let has_area = context.home.areas.iter().any(|area| {
        tokens.iter().any(|token| {
            fold_umlaut(&area.area_id) == *token
                || fold_umlaut(&area.name) == *token
                || umlaut_eq(&fold_umlaut(&area.area_id), token)
                || umlaut_eq(&fold_umlaut(&area.name), token)
                || area.aliases.iter().any(|alias| fold_umlaut(alias) == *token || umlaut_eq(&fold_umlaut(alias), token))
        })
    });
    has_area || tokens.len() > 2
}

/// "call it reading lamp" names the last device. "call it a day" names nothing: a name
/// does not open with an indefinite article.
fn taught_name(cat: &Catalog, teach_phrases: &[Vec<String>], said: &[String]) -> Option<String> {
    let rest = teach_phrases.iter().find_map(|prefix| after_tokenized_prefix(said, prefix, cat))?;
    let named = rest.first().is_some_and(|word| !cat.article_one().contains(word.as_str()));
    named.then(|| join_name(rest))
}

/// The name as it was written: Chinese, Japanese and Thai have no spaces between the
/// characters the tokenizer splits, "客厅灯" must not come back as "客 厅 灯".
fn join_name(words: &[String]) -> String {
    let unspaced = |c: char| is_script_unit(c) && !('\u{AC00}'..='\u{D7AF}').contains(&c);
    let mut name = String::new();
    for word in words {
        let glued = name.chars().last().is_some_and(unspaced) && word.chars().next().is_some_and(unspaced);
        if !name.is_empty() && !glued {
            name.push(' ');
        }
        name.push_str(word);
    }
    name
}

fn match_routine(context: &ParseContext<'_>, said: &[String]) -> Option<Draft> {
    for row in context.custom {
        let Some(script) = row.slots.get("entity_id") else {
            continue;
        };
        if row.intent != "HassTurnOn" || !script.starts_with("script.") {
            continue;
        }
        if !is_phrase(said, &row.phrase, &context.catalog, Slack::Filler) {
            continue;
        }
        return Some(execute(
            context,
            vec![Intent::new("HassTurnOn").with("entity_id", script).with("domain", "script")],
            "household_routine",
            1.0,
            1.0,
            false,
            false,
        ));
    }
    None
}

fn explain(context: &ParseContext<'_>) -> Draft {
    let house = templates(context);
    let Some(heard) = context.session.last_heard.as_ref() else {
        return chat(house.heard_nothing.into(), false, false);
    };
    chat(format_explain(heard, house), false, false)
}

const SPEAKER_IDENTITY_PHRASES: &[&[&str]] = &[
    &["wer", "bin", "ich"],
    &["wer", "bin", "ich", "eigentlich"],
    &["wer", "bin", "ich", "denn"],
    &["wer", "spricht"],
    &["wer", "spricht", "hier"],
    &["wer", "spricht", "gerade"],
    &["wer", "redet"],
    &["wer", "redet", "hier"],
    &["wer", "redet", "gerade"],
    &["wie", "heisse", "ich"],
    &["erkennst", "du", "mich"],
    &["erkennst", "du", "meine", "stimme"],
    &["kennst", "du", "mich"],
    &["kennst", "du", "meinen", "namen"],
    &["weisst", "du", "wer", "ich", "bin"],
    &["sag", "mir", "wer", "ich", "bin"],
    &["who", "am", "i"],
    &["who", "is", "speaking"],
    &["whos", "speaking"],
    &["who", "is", "talking"],
    &["whos", "talking"],
    &["what", "is", "my", "name"],
    &["whats", "my", "name"],
    &["do", "you", "recognize", "me"],
    &["do", "you", "recognize", "my", "voice"],
    &["do", "you", "know", "me"],
    &["do", "you", "know", "who", "i", "am"],
    &["do", "you", "know", "my", "name"],
    &["tell", "me", "who", "i", "am"],
];

fn is_speaker_identity_query(said: &[String]) -> bool {
    let stripped: Vec<&str> = said
        .iter()
        .map(String::as_str)
        .filter(|w| !matches!(*w, "bitte" | "mal" | "please" | "hey" | "hallo" | "hello" | "klar"))
        .collect();
    SPEAKER_IDENTITY_PHRASES.contains(&stripped.as_slice())
}

fn speaker_identity(context: &ParseContext<'_>) -> Draft {
    let pack = crate::lang::speech_lang().code().to_ascii_lowercase();
    let de = pack == "de" || pack.starts_with("de-") || pack.starts_with("de_");
    let reply = match context.session.active_speaker.as_ref() {
        Some(spk) if de => format!("Du bist {}.", spk.name),
        Some(spk) => format!("You are {}.", spk.name),
        None if de => "Ich habe gerade keine bekannte Stimme erkannt.".to_string(),
        None => "I didn't recognize a known voice just now.".to_string(),
    };
    chat(reply, false, false)
}

fn format_explain(heard: &LastHeard, house: &Household) -> String {
    let area = heard.area.as_deref().filter(|area| !area.is_empty());
    let where_ = area.map(|area| house.in_area.replace("{area}", area)).unwrap_or_default();
    let heard_line = house.heard.replace("{text}", &heard.text);
    let why = match heard.decision.as_str() {
        "execute" => house.executed.replace("{names}", &heard.names.join(", ")),
        "confirm" => house.asked_risky.to_string(),
        "clarify" => house.unclear_device.to_string(),
        "reject" => house.stopped.replace("{reason}", heard.reason.as_deref().unwrap_or(house.no_match)),
        "chat" => house.was_chat.to_string(),
        _ => house.decision.replace("{decision}", &heard.decision),
    };
    let trigger = heard.trigger_word.as_deref().filter(|word| !word.is_empty()).map(|word| format!(" ({word})")).unwrap_or_default();
    format!("{heard_line}{why}{trigger}{where_}")
}

fn undo(context: &ParseContext<'_>) -> Draft {
    let house = templates(context);
    let inverted: Vec<Intent> = context.session.last_execute.iter().filter_map(invert_intent).collect();
    if inverted.is_empty() {
        return reject(RejectReason::NoAction, house.nothing_undo.into());
    }
    // Undo is a new action: it is validated, meets the user's rules and asks like any other.
    // Reversing something that needed a yes needs a yes again, whichever way it moves.
    let mut draft = execute(context, inverted, "household_undo", 1.0, 1.0, true, false);
    draft.inherits_risk = context.session.last_execute.iter().any(|intent| risky_step(intent, context.home));
    draft
}

fn teach(context: &ParseContext<'_>, alias: &str) -> Draft {
    let house = templates(context);
    let Some(entity_id) = context.session.last.iter().find_map(|turn| turn.entity.clone()) else {
        return reject(RejectReason::NoTarget, house.teach_which.into());
    };
    if !valid_alias(alias) {
        return reject(RejectReason::InvalidInput, house.teach_invalid.into());
    }
    let mut draft = chat(house.teach_ok.replace("{alias}", alias), false, false);
    draft.commit.teach = Some((entity_id, alias.to_string()));
    draft
}

fn clock(context: &ParseContext<'_>) -> Draft {
    clock_chat(spoken_clock(context))
}

fn weekday(context: &ParseContext<'_>) -> Draft {
    clock_chat(spoken_weekday(context))
}

fn date(context: &ParseContext<'_>) -> Draft {
    clock_chat(spoken_date(context))
}

fn today(context: &ParseContext<'_>) -> Draft {
    clock_chat(spoken_today(context))
}

fn weather(context: &ParseContext<'_>, class: super::weather_lex::WeatherClass) -> Draft {
    let house = templates(context);
    let entity = context.home.entities.iter().find(|entity| entity.domain == "weather" && assist_visible(entity, context.home));
    match entity {
        Some(entity) => {
            let mut intent = Intent::new("HassGetState")
                .with("entity_id", &entity.entity_id)
                .with("domain", "weather")
                .with("weather_ask", class.ask.as_str());
            if let Some(day) = class.day.as_str() {
                intent = intent.with("weather_day", day);
            }
            if let Some(part) = class.part {
                intent = intent.with("weather_part", part.as_str());
            }
            execute(context, vec![intent], "household_weather", 1.0, 1.0, false, false)
        }
        None => chat(house.no_weather.into(), false, false),
    }
}

fn spoken_clock(context: &ParseContext<'_>) -> String {
    let house = templates(context);
    match super::clock_time::stamp_for(context) {
        Some(stamp) => house.clock_ok.replace("{time}", &stamp.hhmm),
        None => house.clock_missing.to_string(),
    }
}

fn spoken_weekday(context: &ParseContext<'_>) -> String {
    let house = templates(context);
    match super::clock_time::stamp_for(context) {
        Some(stamp) => house.weekday_ok.replace("{weekday}", &stamp.weekday),
        None => house.clock_missing.to_string(),
    }
}

fn spoken_date(context: &ParseContext<'_>) -> String {
    let house = templates(context);
    match super::clock_time::stamp_for(context) {
        Some(stamp) => house.date_ok.replace("{weekday}", &stamp.weekday).replace("{date}", &stamp.date),
        None => house.clock_missing.to_string(),
    }
}

fn spoken_today(context: &ParseContext<'_>) -> String {
    let house = templates(context);
    match super::clock_time::stamp_for(context) {
        Some(stamp) => house.today_ok.replace("{weekday}", &stamp.weekday).replace("{date}", &stamp.date),
        None => house.clock_missing.to_string(),
    }
}

const FALLBACK: Household = Household {
    teach: &[],
    explain: &[],
    undo: &[],
    clock: &[],
    date: &[],
    weekday: &[],
    today: &[],
    weather: &[],
    clock_skip: &[],
    heard_nothing: "",
    heard: "{text}",
    executed: "{names}",
    asked_risky: "",
    unclear_device: "",
    stopped: "{reason}",
    no_match: "",
    was_chat: "",
    decision: "{decision}",
    in_area: "{area}",
    nothing_undo: "",
    teach_which: "",
    teach_invalid: "",
    teach_ok: "{alias}",
    clock_ok: "{time}",
    clock_missing: "",
    date_ok: "{weekday}, {date}",
    weekday_ok: "{weekday}",
    today_ok: "{weekday}, {date}",
    no_weather: "",
};

fn templates(context: &ParseContext<'_>) -> &'static Household {
    context.catalog.household().unwrap_or(&FALLBACK)
}

fn valid_alias(alias: &str) -> bool {
    let chars = alias.chars().count();
    (2..=40).contains(&chars) && !alias.chars().any(|ch| ch.is_control())
}

#[cfg(test)]
#[path = "household_tests.rs"]
mod tests;
