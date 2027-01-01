mod keys;
mod merge;
mod roles;
mod words;

use super::groups::{GroupClarify, LanguagePack as Pack, NumberStyle};
use super::morphology::Morphology;
use super::speech::Speech;
use super::verbs::{extra_verb, VerbKind};
use super::LangId;
use crate::types::CustomSentence;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub use keys::WordKey;
pub(super) use merge::Layer;
pub use words::WordSet;

pub(crate) struct HouseholdPhrases {
    pub explain: Vec<Vec<String>>,
    pub undo: Vec<Vec<String>>,
    pub teach: Vec<Vec<String>>,
    pub weekday: Vec<Vec<String>>,
    pub date: Vec<Vec<String>>,
    pub today: Vec<Vec<String>>,
    pub clock: Vec<Vec<String>>,
    pub weather: Vec<(&'static str, Vec<String>)>,
    pub clock_skip: WordSet,
}

pub struct Catalog {
    packs: Vec<&'static Pack>,
    pub langs: Vec<LangId>,
    pub(super) verbs: HashMap<&'static str, VerbKind>,
    pub domain_map: HashMap<&'static str, &'static str>,
    pub(super) colors: HashMap<&'static str, &'static str>,
    pub(super) numbers: HashMap<&'static str, i32>,
    /// First-wins reverse map so digit↔word probes stay O(1) as number tables grow (R-09).
    pub(super) numbers_by_value: HashMap<i32, &'static str>,
    /// Single-token color/number surfaces (len ≥ 6) for gated protected-typo probes (R-08).
    pub(super) typo_surfaces: Vec<&'static str>,
    pub number_styles: Vec<NumberStyle>,
    fixture_aliases: HashMap<&'static str, &'static [&'static str]>,
    group_clarify: Vec<GroupClarify>,
    pub strip_pairs: Vec<(&'static str, &'static str)>,
    pub keep_after: Vec<(&'static [&'static str], &'static str)>,
    pub synonym_pairs: Vec<(&'static str, &'static str)>,
    pub(super) synonym_map: HashMap<&'static str, Vec<&'static str>>,
    pub scene_synonyms: Vec<(&'static str, &'static str)>,
    pub speech: Vec<&'static Speech>,
    pub(super) sets: Vec<WordSet>,
    pub news_intro: &'static str,
    pub news_nudge: &'static str,
    pub news_done: &'static str,
    pub news_topics: HashMap<&'static str, &'static str>,
    pub news_open: bool,
    pub morphology: Morphology,
    pub pack_intents: Vec<CustomSentence>,
    /// Longest CJK/Thai surface in this catalog; caps script tokenization lookahead (R-07).
    pub max_script_surface: usize,
    /// Every surface of the bound packs, for the CJK/Thai segmenter (L-13).
    surfaces: HashSet<&'static str>,
    ask: Option<&'static crate::lang::Answers>,
    pub(crate) household_phrases_cache: OnceLock<HouseholdPhrases>,
}

impl Catalog {
    pub fn verb(&self, t: &str) -> Option<VerbKind> {
        self.verbs.get(t).copied().or_else(|| extra_verb(t))
    }

    /// Lexicon verb tokens for ASR boost (read-only).
    pub fn verb_entries(&self) -> impl Iterator<Item = (&'static str, VerbKind)> + '_ {
        self.verbs.iter().map(|(word, kind)| (*word, *kind))
    }

    /// Lexicon color tokens for ASR boost (read-only).
    pub fn color_words(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.colors.keys().copied()
    }

    pub fn is_filler(&self, t: &str) -> bool {
        self.fillers().contains(t)
    }

    pub fn is_action_keep(&self, t: &str) -> bool {
        self.action_keep().contains(t)
    }

    pub fn is_conj(&self, t: &str) -> bool {
        self.conjunctions().contains(t)
    }

    pub fn is_particle(&self, t: &str) -> bool {
        self.particles().contains(t)
    }

    pub fn is_affirm(&self, t: &str) -> bool {
        self.affirm().contains(t)
    }

    pub fn is_or(&self, t: &str) -> bool {
        self.or_words().contains(t)
    }

    pub fn is_all(&self, t: &str) -> bool {
        self.all_words().contains(t)
    }

    pub fn is_except(&self, t: &str) -> bool {
        self.pack_has(t, |pack| pack.talk.except_words)
    }

    /// Exception words and phrases of every bound pack: "except", "apart from", "bis auf".
    pub fn excepts(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.packs.iter().flat_map(|pack| pack.talk.except_words.iter().copied())
    }

    pub fn is_query_hint(&self, t: &str) -> bool {
        self.query_hint().contains(t)
    }

    #[inline]
    pub fn any(&self, tokens: &[String], set: &WordSet) -> bool {
        set.matches_any(tokens)
    }

    /// Query language packs directly. New word lists belong on `LanguagePack`; the HashSets are a cache.
    pub fn pack_has(&self, token: &str, pick: fn(&Pack) -> &[&str]) -> bool {
        self.packs.iter().any(|pack| pick(pack).contains(&token))
    }

    pub fn pack_any(&self, tokens: &[String], pick: fn(&Pack) -> &[&str]) -> bool {
        tokens.iter().any(|token| self.pack_has(token, pick))
    }

    /// The mood word classes of every bound pack. A sentence is read once per pack.
    pub fn moods(&self) -> impl Iterator<Item = &'static crate::lang::mood::MoodWords> + '_ {
        self.packs.iter().map(|pack| &pack.mood)
    }

    pub fn household(&self) -> Option<&'static crate::lang::groups::Household> {
        if let Some(wanted) = super::speech_override() {
            if let Some(index) = self.langs.iter().position(|lang| *lang == wanted) {
                if let Some(pack) = self.packs.get(index) {
                    return Some(&pack.household);
                }
            }
            return Some(&wanted.pack().household);
        }
        self.packs.first().map(|pack| &pack.household)
    }

    /// One household phrase list across the active packs. Matching is the caller's job
    /// and happens on whole words, never on substrings.
    pub fn household_phrases(&self, pick: fn(&Pack) -> &[&str]) -> impl Iterator<Item = &'static str> + '_ {
        self.packs.iter().flat_map(move |pack| pick(pack).iter().copied())
    }

    /// Answer phrases of every active pack. Matching is the caller's job, on whole utterances.
    pub fn answers(&self) -> impl Iterator<Item = &'static crate::lang::Answers> + '_ {
        self.packs.iter().map(|pack| &pack.answers)
    }

    /// Wording of the confirmation question in the language that speaks the reply. A regional
    /// pack without a wording of its own asks with its parent's, which names the action.
    pub fn ask_wording(&self) -> Option<&'static crate::lang::Answers> {
        self.ask
    }

    pub fn color(&self, t: &str) -> Option<&'static str> {
        self.colors.get(t).copied().or_else(|| {
            self.morphology
                .effective_color_suffixes()
                .iter()
                .find_map(|suffix| t.strip_suffix(suffix).and_then(|stem| self.colors.get(stem)).copied())
        })
    }

    pub fn color_spoken(&self, canonical: &str) -> String {
        self.packs.iter().find_map(|pack| pack.speech.color_name(canonical)).unwrap_or(canonical).to_string()
    }

    pub fn number(&self, t: &str) -> Option<i32> {
        self.numbers.get(t).copied()
    }

    pub fn number_word(&self, n: i32) -> Option<&'static str> {
        self.numbers_by_value.get(&n).copied()
    }

    pub fn fixture_alias(&self, t: &str) -> &'static [&'static str] {
        self.fixture_aliases.get(t).copied().unwrap_or(&[])
    }

    pub fn wants_group_clarify(&self, raw: &[String]) -> bool {
        self.group_clarify.iter().any(|g| g.matches(raw))
    }

    pub fn wants_singular_lamp(&self, tokens: &[String]) -> bool {
        self.any(tokens, self.singular_lamp()) && !self.any(tokens, self.singular_lamp_block())
    }

    pub fn is_question_start(&self, t: &str) -> bool {
        self.question_starts().contains(t)
    }

    pub fn is_question_word(&self, t: &str) -> bool {
        self.question_words().contains(t)
    }

    pub fn knows_surface(&self, token: &str) -> bool {
        self.surfaces.contains(token)
    }

    /// Cap for joining consecutive CJK/Thai units into one token (R-07).
    pub fn max_script_surface_chars(&self) -> usize {
        self.max_script_surface.max(1)
    }

    pub fn codes(&self) -> Vec<&'static str> {
        self.langs.iter().map(|l| l.code()).collect()
    }

    pub fn has_german_und(&self) -> bool {
        self.number_styles.contains(&NumberStyle::GermanUnd)
    }

    pub fn has_english_tens(&self) -> bool {
        self.number_styles.contains(&NumberStyle::EnglishTens)
    }

    pub fn has_tens_and_ones(&self) -> bool {
        self.number_styles.contains(&NumberStyle::TensAndOnes)
    }

    pub fn has_ones_and_tens(&self) -> bool {
        self.number_styles.contains(&NumberStyle::OnesAndTens)
    }

    pub fn speech(&self) -> &'static Speech {
        if let Some(wanted) = super::speech_override() {
            if let Some(index) = self.langs.iter().position(|lang| *lang == wanted) {
                if let Some(speech) = self.speech.get(index).copied() {
                    return speech;
                }
            }
            return &wanted.pack().speech;
        }
        self.speech.first().copied().unwrap_or(&super::packs::en::PACK.speech)
    }

    pub fn synonyms<'a>(&'a self, token: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.synonym_map.get(token).into_iter().flat_map(|rows| rows.iter().copied())
    }

    pub fn scene_token(&self, token: &str) -> String {
        self.scene_synonyms.iter().find(|(from, _)| *from == token).map(|(_, to)| (*to).to_string()).unwrap_or_else(|| token.to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::lang::catalog;

    #[test]
    fn pack_query_matches_flattened_cache() {
        let _bind = crate::lang::bind(&["de".into()]);
        let cat = &catalog();
        let licht = vec!["licht".into()];
        assert!(cat.pack_any(&licht, |p| p.nouns.light_nouns));
        assert_eq!(cat.pack_any(&licht, |p| p.nouns.light_nouns), cat.any(&licht, cat.light_nouns()));
        assert!(!cat.pack_has("licht", |p| p.nouns.cover_nouns));
    }

    #[test]
    fn color_accepts_german_endings() {
        let _bind = crate::lang::bind(&["de".into()]);
        let cat = &catalog();
        assert_eq!(cat.color("rot"), Some("red"));
        assert_eq!(cat.color("rote"), Some("red"));
        assert_eq!(cat.color("rotes"), Some("red"));
        assert_eq!(cat.color_spoken("red"), "rot");
    }

    #[test]
    fn every_language_understands_and_speaks_its_own_colors() {
        for id in crate::lang::LangId::all() {
            let _bind = crate::lang::bind(&[id.code().into()]);
            let cat = &catalog();
            for canon in ["red", "blue", "green", "yellow", "white"] {
                let name = cat.color_spoken(canon);
                assert!(id.code().starts_with("en") || name != canon, "{} says {canon} in English", id.code());
                assert!(!name.is_empty() && cat.packs[0].speech.color_name("warmwhite").is_some(), "{}", id.code());
                // Without its accents Vietnamese "đỏ" (red) is also "độ" (degrees), so only "màu đỏ" is a command.
                if (id.code(), canon) == ("vi", "red") {
                    assert_eq!(cat.color("do"), None, "vi bare do must stay degrees, not red");
                    assert_eq!(cat.color("maudo"), Some("red"), "vi understands màu đỏ");
                    continue;
                }
                // "xanh dương" and the like are found by one of their words.
                let words = crate::parse::normalize::fold_latin(&name);
                let known = std::iter::once(words.as_str()).chain(words.split(' ')).any(|word| cat.color(word) == Some(canon));
                assert!(known, "{} does not understand {name}", id.code());
            }
        }
    }

    #[test]
    fn empty_catalog_speech_is_english() {
        let _bind = crate::lang::bind(&[]);
        let speech = catalog().speech();
        assert_eq!(speech.clarify, "Do you mean {names}?");
        assert_eq!(speech.clarify_or, " or ");
        assert_eq!(speech.confirm, "Should I really do that?");
        assert!(!speech.clarify.contains("Meinst du"));
    }
}
