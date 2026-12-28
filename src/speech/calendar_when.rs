//! When a calendar event starts, said the way a person would.
//!
//! Home Assistant sends the start as ISO in local time: a bare date is an all-day event. An older
//! integration sends finished words instead; any text that is not ISO is spoken as it is.

use crate::lang::Speech;

use super::dates::{add_one_day, weekday_mon0, ymd};
use super::weather_i18n::weekday_label;

const DAY_KEYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
/// Languages that write weekday names in lower case inside a sentence.
const LOWER_WEEKDAYS: &[&str] = &[
    "bg", "ca", "cs", "da", "es", "et", "eu", "fi", "fr", "gl", "hr", "hu", "is", "it", "lt", "lv", "nb", "nl", "pl", "pt", "ro", "sk",
    "sl", "sr", "sv", "uk", "vi",
];

pub(super) fn spoken_start(raw: &str, now: &str, language: &str, speech: Speech) -> String {
    iso_start(raw.trim(), now, language, speech).unwrap_or_else(|| raw.to_string())
}

fn iso_start(raw: &str, now: &str, language: &str, speech: Speech) -> Option<String> {
    let date = raw.get(..10).filter(|date| is_iso_date(date))?;
    let day = day_word(ymd(date)?, now, language, speech)?;
    let time = match raw.get(10..)? {
        "" => speech.calendar_all_day.to_string(),
        rest => clock(rest.strip_prefix(['T', ' '])?, speech)?,
    };
    let base = language.split(['-', '_']).next().unwrap_or(language);
    let gap = if matches!(base, "zh" | "ja" | "th") { "" } else { " " };
    Some(format!("{day}{gap}{time}"))
}

fn is_iso_date(date: &str) -> bool {
    date.bytes().enumerate().all(|(at, byte)| if at == 4 || at == 7 { byte == b'-' } else { byte.is_ascii_digit() })
}

fn day_word(day: (i32, u32, u32), now: &str, language: &str, speech: Speech) -> Option<String> {
    if let Some(today) = ymd(now) {
        if day == today {
            return Some(speech.calendar_today.to_string());
        }
        if day == add_one_day(today.0, today.1, today.2) {
            return Some(speech.calendar_tomorrow.to_string());
        }
    }
    let key = DAY_KEYS[usize::from(weekday_mon0(day.0, day.1, day.2)?)];
    let name = weekday_label(language, key)?;
    let base = language.split(['-', '_']).next().unwrap_or(language);
    Some(if LOWER_WEEKDAYS.contains(&base) { name.to_lowercase() } else { name })
}

/// One o'clock takes the singular article: "a la 1", not "a las 1"; French drops the plural s.
const AT_ONE: [(&str, &str); 6] =
    [("à {h} heures", "à {h} heure"), ("a las ", "a la "), ("a les ", "a la "), ("às ", "à "), ("ás ", "á "), ("alle ", "all'")];

fn at_one(template: &str) -> String {
    AT_ONE
        .iter()
        .find_map(|(many, one)| template.strip_prefix(many).map(|rest| format!("{one}{rest}")))
        .unwrap_or_else(|| template.to_string())
}

fn clock(time: &str, speech: Speech) -> Option<String> {
    let hour: u32 = two_digits(time.get(..2)?)?;
    let minute: u32 = two_digits(time.get(2..5)?.strip_prefix(':')?)?;
    if hour > 23 || minute > 59 {
        return None;
    }
    let template = if minute == 0 { speech.calendar_at_hour } else { speech.calendar_at_minute };
    let template = if hour == 1 { at_one(template) } else { template.to_string() };
    let half_day = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    Some(
        template
            .replace("{h12}", &half_day.to_string())
            .replace("{ampm}", if hour < 12 { "AM" } else { "PM" })
            .replace("{h}", &hour.to_string())
            .replace("{mm}", &format!("{minute:02}"))
            .replace("{m}", &minute.to_string()),
    )
}

fn two_digits(text: &str) -> Option<u32> {
    text.bytes().all(|byte| byte.is_ascii_digit()).then(|| text.parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::LangId;

    const NOW: &str = "2026-12-28T09:00:00+01:00"; // a Monday

    fn say(language: &str, raw: &str) -> String {
        let id = LangId::all().iter().find(|id| id.code() == language).copied().unwrap();
        spoken_start(raw, NOW, language, id.pack().speech)
    }

    #[test]
    fn iso_starts_become_words() {
        assert_eq!(say("de", "2026-12-28T15:00:00+01:00"), "heute um 15 Uhr");
        assert_eq!(say("de", "2026-12-29 08:05"), "morgen um 8:05 Uhr");
        assert_eq!(say("de", "2027-01-01"), "Freitag den ganzen Tag");
        assert_eq!(say("en", "2026-12-28T00:30:00"), "today at 12:30 AM");
        assert_eq!(say("en", "2026-12-29T12:00:00"), "tomorrow at 12 PM");
        assert_eq!(say("fr", "2026-12-31T18:00:00"), "jeudi à 18 heures");
        assert_eq!(say("es", "2026-12-30T18:15:00"), "miércoles a las 18:15");
        assert_eq!(say("ja", "2026-12-29T15:05:00"), "明日15時5分");
        assert_eq!(say("zh-TW", "2026-12-28"), "今天整天");
    }

    #[test]
    fn one_o_clock_is_singular() {
        for (language, hour, minute) in
            [("es", "mañana a la 1", "mañana a la 1:05"), ("it", "domani all'1", "domani all'1:05"), ("pt", "amanhã à 1", "amanhã à 1:05")]
        {
            assert_eq!(say(language, "2026-12-29T01:00:00"), hour);
            assert_eq!(say(language, "2026-12-29T01:05:00"), minute);
        }
        assert_eq!(say("fr", "2026-12-29T01:00:00"), "demain à 1 heure");
        assert_eq!(say("es", "2026-12-29T13:00:00"), "mañana a las 13");
    }

    #[test]
    fn words_from_an_older_integration_stay_as_they_are() {
        for raw in ["", "morgen um 15 Uhr", "tomorrow 3pm", "明天 15点", "2026-13-40", "2026-12-28T99:00", "2026-12-28 soon"] {
            assert_eq!(say("de", raw), raw);
        }
    }

    #[test]
    fn every_pack_says_the_start_in_its_own_words() {
        let english = LangId::En.pack().speech;
        for id in LangId::all().iter().filter(|id| !id.code().starts_with("en")) {
            let speech = id.pack().speech;
            for (own, theirs) in [
                (speech.calendar_today, english.calendar_today),
                (speech.calendar_tomorrow, english.calendar_tomorrow),
                (speech.calendar_all_day, english.calendar_all_day),
                (speech.calendar_at_hour, english.calendar_at_hour),
            ] {
                assert_ne!(own, theirs, "{}", id.code());
            }
            for raw in ["2026-12-28T15:00", "2026-12-30T15:05", "2026-12-30"] {
                let spoken = say(id.code(), raw);
                assert!(!spoken.contains(['{', '}']) && spoken != raw, "{}: {spoken}", id.code());
            }
        }
    }
}
