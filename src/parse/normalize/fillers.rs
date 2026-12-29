//! Filler stripping and area-name collapse after tokenization.

use crate::lang::{catalog, Catalog};
use crate::parse::memo::Memo;
use crate::parse::normalize::fold::fold_latin;
use crate::parse::normalize::token::{is_word_char, tokenize};
use crate::types::{AreaRec, HomeGraph};
use std::borrow::Cow;

/// Like [`strip_fillers`], but a multi-word area name that contains a filler ("living room",
/// "tv room") is first collapsed to one compact `area_id` token ("livingroom"), the form area
/// matching already compares against. Otherwise "room" is stripped and the name is lost, and
/// its other words ("tv", "play", "front") read as commands or devices.
pub fn strip_fillers_for_areas(tokens: &[String], areas: &[AreaRec]) -> Vec<String> {
    // Only names of two words and more are collapsed.
    if tokens.len() < 2 {
        return strip_fillers(tokens);
    }
    AreaNames::read(areas).strip_fillers(tokens)
}

pub(crate) fn strip_fillers_for_home(tokens: &[String], home: &HomeGraph) -> Vec<String> {
    if tokens.len() < 2 {
        return strip_fillers(tokens);
    }
    if let Some(index) = home.label_index.as_ref().filter(|idx| !idx.has_script_area && idx.areas_fresh(&home.areas)) {
        if index.area_multiword.is_empty() {
            return strip_fillers(tokens);
        }
        let cat = &catalog();
        let active: Vec<&(Vec<String>, String)> = index
            .area_multiword
            .iter()
            .filter(|(words, _)| words.iter().any(|w| cat.is_filler(w)) && !words.iter().all(|w| cat.is_filler(w)))
            .collect();
        if active.is_empty() {
            return strip_fillers(tokens);
        }
        return strip_fillers(&collapse_area_refs(tokens, &active));
    }
    AreaNames::read(&home.areas).strip_fillers(tokens)
}

fn collapse_area_refs(tokens: &[String], names: &[&(Vec<String>, String)]) -> Vec<String> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        match names.iter().find(|(words, _)| tokens[i..].starts_with(words)) {
            Some((words, token)) => {
                out.push(token.clone());
                i += words.len();
            }
            None => {
                out.push(tokens[i].clone());
                i += 1;
            }
        }
    }
    out
}

/// The room names [`strip_fillers_for_areas`] collapses, to clean many word lists for one home.
struct AreaNames(Vec<(Vec<String>, String)>);

impl AreaNames {
    fn read(areas: &[AreaRec]) -> Self {
        Self(collapsible_names(areas))
    }

    fn strip_fillers(&self, tokens: &[String]) -> Vec<String> {
        strip_fillers(&collapse_area_names(tokens, &self.0))
    }
}

fn collapsible_names(areas: &[AreaRec]) -> Vec<(Vec<String>, String)> {
    let cat = &catalog();
    let mut names: Vec<(Vec<String>, String)> = areas
        .iter()
        .flat_map(|area| {
            let labels = std::iter::once(area.name.as_str()).chain(area.aliases.iter().map(String::as_str));
            let token = compact(&area.area_id);
            labels.map(move |label| (tokenize(label), token.clone()))
        })
        .filter(|(words, _)| words.len() > 1 && words.iter().any(|w| cat.is_filler(w)) && !words.iter().all(|w| cat.is_filler(w)))
        .collect();
    // Longest names first, so "guest bed room" wins over "bed room".
    names.sort_by_key(|(words, _)| std::cmp::Reverse(words.len()));
    names
}

fn collapse_area_names(tokens: &[String], names: &[(Vec<String>, String)]) -> Vec<String> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        match names.iter().find(|(words, _)| tokens[i..].starts_with(words)) {
            Some((words, token)) => {
                out.push(token.clone());
                i += words.len();
            }
            None => {
                out.push(tokens[i].clone());
                i += 1;
            }
        }
    }
    out
}

pub fn strip_fillers(tokens: &[String]) -> Vec<String> {
    let cat = &catalog();
    tokens
        .iter()
        .enumerate()
        .filter(|(i, t)| {
            if cat.strip_pairs.iter().any(|(w, nxt)| t.as_str() == *w && tokens.get(i + 1).is_some_and(|n| n == nxt)) {
                return false;
            }
            if article_one(t) && tokens.get(i + 1).is_some_and(|n| is_time_unit(n)) {
                return true;
            }
            if cat.is_action_keep(t) {
                return true;
            }
            if cat
                .keep_after
                .iter()
                .any(|(prev, keep)| t.as_str() == *keep && tokens.get(i.saturating_sub(1)).is_some_and(|p| prev.contains(&p.as_str())))
            {
                return true;
            }
            !cat.is_filler(t)
        })
        .map(|(_, t)| t.clone())
        .collect()
}

pub fn join_tokens(tokens: &[String]) -> String {
    tokens.join(" ")
}

pub fn compact(s: &str) -> String {
    compact_cow(s).into_owned()
}

pub(crate) fn compact_cow(s: &str) -> Cow<'_, str> {
    if s.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit()) {
        return Cow::Borrowed(s);
    }
    if s.is_ascii() {
        return Cow::Owned(s.bytes().filter(u8::is_ascii_alphanumeric).map(|byte| char::from(byte.to_ascii_lowercase())).collect());
    }
    static COMPACT: Memo<String> = Memo::new();
    Cow::Owned(COMPACT.get(s, || fold_latin(s).chars().filter(|c| is_word_char(*c) && *c != '\'').collect()))
}

/// "Schlafzimmern" / "Wohnzimmers" / "stuen" / "nappaliban" / "בסלון" / "الصالون" match the room stem.
pub fn inflected_eq(token: &str, label: &str) -> bool {
    inflected_eq_with(&catalog(), token, label)
}

pub(crate) fn inflected_eq_with(cat: &Catalog, token: &str, label: &str) -> bool {
    let prefixes = cat.morphology.effective_room_prefixes();
    let suffixes = cat.morphology.effective_room_suffixes();
    if prefixes.is_empty() && suffixes.is_empty() {
        return false;
    }
    if label.chars().count() < 3 || token.chars().count() < 3 {
        return false;
    }
    if !prefixes.is_empty()
        && prefixes.iter().any(|prefix| {
            token.strip_prefix(prefix).is_some_and(|stem| stem == label) || label.strip_prefix(prefix).is_some_and(|stem| stem == token)
        })
    {
        return true;
    }
    if suffixes.is_empty() {
        return false;
    }
    let trimmed_stem = drop_final_vowel(label);
    suffixes
        .iter()
        .any(|suffix| token.strip_suffix(suffix).is_some_and(|stem| stem == label || trimmed_stem.is_some_and(|short| stem == short)))
}

/// Drop a single final vowel from stems of 4+ chars (e.g. `stue` → `stu` for `stua`,
/// `stofa` → `stof` for `stofunni`, `მისაღები` → `მისაღებ` for `მისაღებში`).
fn drop_final_vowel(label: &str) -> Option<&str> {
    if label.chars().count() < 4 {
        return None;
    }
    let last = label.chars().last()?;
    if matches!(last, 'a' | 'e' | 'i' | 'o' | 'u' | 'y' | 'я' | 'а' | 'е' | 'и' | 'о' | 'у' | 'ი' | 'ა' | 'ე' | 'ო' | 'უ') {
        Some(&label[..label.len() - last.len_utf8()])
    } else {
        None
    }
}

pub(crate) fn is_time_unit(token: &str) -> bool {
    let cat = &catalog();
    cat.hours().contains(token)
        || cat.minutes().contains(token)
        || cat.seconds().contains(token)
        || matches!(token, "hour" | "hours" | "hrs" | "minute" | "minutes" | "min" | "mins" | "second" | "seconds" | "sec" | "secs")
}

pub(crate) fn article_one(token: &str) -> bool {
    catalog().article_one().contains(token)
}

#[cfg(test)]
mod tests {
    use super::compact;

    #[test]
    fn compact_keeps_letters_outside_ascii() {
        assert_eq!(compact("Wohnzimmer!"), "wohnzimmer");
        assert_eq!(compact("филм"), "филм");
        assert_ne!(compact("филм"), compact("антре"));
        assert_eq!(compact("فيلم"), "فيلم");
        assert_eq!(compact("סרט"), "סרט");
    }

    #[test]
    fn indic_compact_keeps_virama() {
        assert_eq!(compact("জ্বালাও"), "জ্বালাও");
        assert_eq!(compact("बत्ती"), "बत्ती");
    }
}
