//! Native vocabulary resolver for the all-language Rust benchmark.
//!
//! Reads directly from each locale's compiled `LanguagePack` (and its parent pack
//! for regional overlays like `de-AT`, `de-CH`, `en-GB`, `pt-BR`). Never silently
//! substitutes English words when a pack lacks a required word class: missing words
//! remain `None` so the benchmark fails honestly on real pack gaps.

use crate::lang::{LangId, LanguagePack, VerbKind};
use crate::parse::normalize::fold_umlaut;

use super::rooms::{rooms_for, LocaleRooms};

#[derive(Clone)]
pub struct LocaleLex {
    pub code: &'static str,
    pub native_name: &'static str,
    pub script: &'static str,
    pub parent: Option<LangId>,
    pub rooms: LocaleRooms,
    pack: &'static LanguagePack,
    parent_pack: Option<&'static LanguagePack>,
}

impl LocaleLex {
    pub fn for_lang(id: LangId) -> Self {
        let meta = id.meta().expect("compiled LangId has metadata");
        let parent = id.parent();
        Self {
            code: id.code(),
            native_name: meta.native_name,
            script: meta.script,
            parent,
            rooms: rooms_for(id.code()),
            pack: id.pack(),
            parent_pack: parent.map(LangId::pack),
        }
    }

    pub fn is_non_latin(&self) -> bool {
        self.script != "Latn"
    }

    fn layers(&self) -> Vec<&'static LanguagePack> {
        let mut out = vec![self.pack];
        if let Some(parent) = self.parent_pack {
            out.push(parent);
        }
        out
    }

    /// Pick the best native word from slices across child -> parent layers.
    /// For non-Latin scripts, strongly prefers words containing non-ASCII characters.
    pub fn pick_slice(&self, get: impl Fn(&'static LanguagePack) -> &'static [&'static str]) -> Option<&'static str> {
        let prefer_non_ascii = self.is_non_latin();
        if prefer_non_ascii {
            for layer in self.layers() {
                if let Some(word) = get(layer).iter().copied().find(|word| is_clean_word(word) && has_non_ascii(word)) {
                    return Some(word);
                }
            }
        }
        for layer in self.layers() {
            if let Some(word) = get(layer).iter().copied().find(|word| is_clean_word(word)) {
                return Some(word);
            }
        }
        None
    }

    /// Pick a phrase (may contain spaces) across child -> parent layers.
    pub fn pick_phrase(&self, get: impl Fn(&'static LanguagePack) -> &'static [&'static str]) -> Option<&'static str> {
        let prefer_non_ascii = self.is_non_latin();
        if prefer_non_ascii {
            for layer in self.layers() {
                if let Some(phrase) = get(layer).iter().copied().find(|phrase| !phrase.trim().is_empty() && has_non_ascii(phrase)) {
                    return Some(phrase);
                }
            }
        }
        for layer in self.layers() {
            if let Some(phrase) = get(layer).iter().copied().find(|phrase| !phrase.trim().is_empty()) {
                return Some(phrase);
            }
        }
        None
    }

    /// Pick a verb of a specific `VerbKind` from the compiled pack (+ parent).
    pub fn verb(&self, kind: VerbKind) -> Option<&'static str> {
        let prefer_non_ascii = self.is_non_latin();
        if prefer_non_ascii {
            for layer in self.layers() {
                if let Some((word, _)) = layer.verbs.iter().find(|(word, k)| *k == kind && is_clean_word(word) && has_non_ascii(word)) {
                    return Some(word);
                }
            }
        }
        for layer in self.layers() {
            if let Some((word, _)) = layer.verbs.iter().find(|(word, k)| *k == kind && is_clean_word(word)) {
                return Some(word);
            }
        }
        None
    }

    /// Pick a native color word mapped to `canonical` ("red", "blue", "green", "white", ...).
    pub fn color(&self, canonical: &str) -> Option<&'static str> {
        let prefer_non_ascii = self.is_non_latin();
        if prefer_non_ascii {
            for layer in self.layers() {
                if let Some((word, _)) =
                    layer.maps.colors.iter().find(|(word, c)| *c == canonical && is_clean_word(word) && has_non_ascii(word))
                {
                    return Some(word);
                }
            }
        }
        for layer in self.layers() {
            if let Some((word, _)) = layer.maps.colors.iter().find(|(word, c)| *c == canonical && is_clean_word(word)) {
                return Some(word);
            }
        }
        None
    }

    /// Pick a native spoken number word for an exact integer value (e.g. 5, 20, 50).
    pub fn number_word(&self, value: i32) -> Option<&'static str> {
        let prefer_non_ascii = self.is_non_latin();
        if prefer_non_ascii {
            for layer in self.layers() {
                if let Some((word, _)) = layer
                    .maps
                    .numbers
                    .iter()
                    .find(|(word, n)| *n == value && !word.chars().all(|c| c.is_ascii_digit()) && has_non_ascii(word))
                {
                    return Some(word);
                }
            }
        }
        for layer in self.layers() {
            if let Some((word, _)) = layer.maps.numbers.iter().find(|(word, n)| *n == value && !word.chars().all(|c| c.is_ascii_digit())) {
                return Some(word);
            }
        }
        None
    }

    // --- Core verbs ---
    pub fn on(&self) -> Option<&'static str> {
        self.verb(VerbKind::On)
    }
    pub fn off(&self) -> Option<&'static str> {
        self.verb(VerbKind::Off)
    }
    pub fn toggle(&self) -> Option<&'static str> {
        self.verb(VerbKind::Toggle)
    }
    pub fn open(&self) -> Option<&'static str> {
        self.verb(VerbKind::Open).or_else(|| self.pick_slice(|p| p.cues.open_words))
    }
    pub fn close(&self) -> Option<&'static str> {
        self.verb(VerbKind::Close).or_else(|| self.pick_slice(|p| p.cues.close_words))
    }
    pub fn stop(&self) -> Option<&'static str> {
        self.verb(VerbKind::Stop)
    }
    pub fn set(&self) -> Option<&'static str> {
        self.verb(VerbKind::Set)
    }
    pub fn query(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.status_words)
            .or_else(|| self.verb(VerbKind::Query))
            .or_else(|| self.pick_slice(|p| p.talk.question_words))
    }
    pub fn lock_verb(&self) -> Option<&'static str> {
        self.verb(VerbKind::Lock).or_else(|| self.pick_slice(|p| p.cues.lock_verbs))
    }
    pub fn unlock_verb(&self) -> Option<&'static str> {
        self.verb(VerbKind::Unlock)
    }
    pub fn play(&self) -> Option<&'static str> {
        self.verb(VerbKind::Play)
    }
    pub fn pause(&self) -> Option<&'static str> {
        self.verb(VerbKind::Pause)
    }
    pub fn resume(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.playback_resume)
    }
    pub fn next_track(&self) -> Option<&'static str> {
        self.verb(VerbKind::Next)
    }
    pub fn mute(&self) -> Option<&'static str> {
        self.verb(VerbKind::Mute)
    }
    pub fn dock(&self) -> Option<&'static str> {
        self.verb(VerbKind::Dock)
    }
    pub fn add(&self) -> Option<&'static str> {
        self.verb(VerbKind::Add)
    }
    pub fn list_complete(&self) -> Option<&'static str> {
        self.verb(VerbKind::ListComplete).or_else(|| self.pick_slice(|p| p.cues.list_complete))
    }
    pub fn list_remove(&self) -> Option<&'static str> {
        self.verb(VerbKind::ListRemove)
    }
    pub fn percent(&self) -> Option<&'static str> {
        self.verb(VerbKind::Percent)
    }

    // --- Core nouns & fixtures ---
    /// Prefer a generic light domain noun (not a specific lamp/chandelier fixture word)
    /// so floor-level and area-level commands target the light domain cleanly.
    pub fn light(&self) -> Option<&'static str> {
        let is_fixture = |word: &str| {
            let f = fold_umlaut(word);
            f == "lamp"
                || self.layers().iter().any(|l| {
                    l.fixtures.lamp_fixture.iter().any(|w| fold_umlaut(w) == f)
                        || l.fixtures.ceiling.iter().any(|w| fold_umlaut(w) == f)
                        || l.fixtures.pendant.iter().any(|w| fold_umlaut(w) == f)
                        || l.fixtures.bedside.iter().any(|w| fold_umlaut(w) == f)
                })
        };
        if self.is_non_latin() {
            for layer in self.layers() {
                if let Some(w) = layer.nouns.light_nouns.iter().copied().find(|w| is_clean_word(w) && has_non_ascii(w) && !is_fixture(w)) {
                    return Some(w);
                }
            }
        }
        for layer in self.layers() {
            if let Some(w) = layer.nouns.light_nouns.iter().copied().find(|w| is_clean_word(w) && !is_fixture(w)) {
                return Some(w);
            }
        }
        self.pick_slice(|p| p.nouns.light_nouns)
    }
    pub fn cover(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.cover_nouns)
    }
    pub fn climate(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.climate_nouns)
    }
    pub fn fan(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.fan_nouns)
    }
    pub fn lock_noun(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.lock_nouns)
    }
    pub fn door(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.door_nouns)
    }
    pub fn garage_word(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.garage_words)
    }
    pub fn media(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.media_nouns)
    }
    /// A non-TV media noun (music/audio) so music player tests do not target the TV
    /// and do not pick a verb token like "playback".
    pub fn music_noun(&self) -> Option<&'static str> {
        let is_bad = |word: &str| {
            let f = fold_umlaut(word);
            f == "tv"
                || f == "tele"
                || f == "fernseher"
                || f == "电视"
                || f == "電視"
                || f == "テレビ"
                || f == "ทีวี"
                || f == "playback"
                || f == "wiedergabe"
                || self.layers().iter().any(|l| {
                    l.cues.tv_words.iter().any(|tv| fold_umlaut(tv) == f)
                        || l.verbs.iter().any(|(vw, k)| *k == VerbKind::Playback && fold_umlaut(vw) == f)
                })
        };
        let prefer_non_ascii = self.is_non_latin();
        if prefer_non_ascii {
            for layer in self.layers() {
                if let Some(w) = layer.nouns.media_nouns.iter().copied().find(|w| is_clean_word(w) && has_non_ascii(w) && !is_bad(w)) {
                    return Some(w);
                }
            }
        }
        for layer in self.layers() {
            if let Some(w) = layer.nouns.media_nouns.iter().copied().find(|w| is_clean_word(w) && !is_bad(w)) {
                return Some(w);
            }
        }
        self.media()
    }
    pub fn tv(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.tv_words).or_else(|| self.media())
    }
    pub fn vacuum(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.vacuum_nouns)
    }
    pub fn scene(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.scene_nouns)
    }
    pub fn timer(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.timer_nouns)
    }
    pub fn list(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.nouns.list_nouns)
    }
    pub fn shopping(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.shopping_names).or_else(|| self.list())
    }
    pub fn calendar(&self) -> Option<&'static str> {
        let is_action_word = |word: &str| {
            let f = fold_umlaut(word);
            self.layers().iter().any(|l| {
                l.cues.calendar_create.iter().any(|w| fold_umlaut(w) == f)
                    || l.cues.calendar_delete.iter().any(|w| fold_umlaut(w) == f)
                    || l.cues.calendar_move.iter().any(|w| fold_umlaut(w) == f)
            })
        };
        if self.is_non_latin() {
            for layer in self.layers() {
                if let Some(w) =
                    layer.nouns.calendar_nouns.iter().copied().find(|w| is_clean_word(w) && has_non_ascii(w) && !is_action_word(w))
                {
                    return Some(w);
                }
            }
        }
        for layer in self.layers() {
            if let Some(w) = layer.nouns.calendar_nouns.iter().copied().find(|w| is_clean_word(w) && !is_action_word(w)) {
                return Some(w);
            }
        }
        self.pick_slice(|p| p.nouns.calendar_nouns)
    }
    pub fn window(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.window_words)
    }
    pub fn sensor(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.sensor_words)
    }
    pub fn ceiling(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.fixtures.ceiling)
    }
    pub fn island(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.fixtures.island)
    }
    pub fn lamp(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.fixtures.lamp_fixture)
    }
    pub fn bedside(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.fixtures.bedside)
    }
    pub fn left(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.fixtures.left)
    }
    pub fn right(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.fixtures.right)
    }

    // --- Talk, operators & cues ---
    pub fn and_word(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.talk.conjunctions)
    }
    pub fn all_word(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.talk.all_words)
    }
    pub fn except_word(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.talk.except_words)
    }
    pub fn minutes(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.minutes)
    }
    pub fn timer_add(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.timer_add)
    }
    pub fn timer_remove(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.timer_remove)
    }
    pub fn timer_pause(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.timer_pause)
    }
    pub fn timer_cancel(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.timer_cancel)
    }
    pub fn calendar_query(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.cues.calendar_query)
    }
    pub fn calendar_create(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.cues.calendar_create)
    }
    pub fn calendar_delete(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.cues.calendar_delete)
    }
    pub fn calendar_move(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.cues.calendar_move)
    }
    pub fn calendar_tomorrow(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.calendar_tomorrow)
    }
    pub fn calendar_when(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.calendar_when)
    }
    pub fn correction(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.talk.correction_phrases).or_else(|| self.pick_slice(|p| p.talk.correction))
    }

    // --- Answers, household, chat, news, mood ---
    pub fn yes(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.answers.yes)
    }
    pub fn no(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.answers.no)
    }
    pub fn clock_ask(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.household.clock)
    }
    pub fn weekday_ask(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.household.weekday)
    }
    pub fn date_ask(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.household.date)
    }
    pub fn weather_ask(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.household.weather)
    }
    pub fn explain_ask(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.household.explain)
    }
    pub fn undo_ask(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.household.undo)
    }
    pub fn teach_prefix(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.household.teach)
    }
    pub fn greet(&self) -> Option<&'static str> {
        // Avoid single-word greetings that are also stripped as fillers (e.g. bare "hallo" in de).
        let is_filler = |phrase: &str| {
            let f = fold_umlaut(phrase);
            self.layers().iter().any(|l| l.talk.fillers.iter().any(|fl| fold_umlaut(fl) == f))
        };
        let prefer_non_ascii = self.is_non_latin();
        if prefer_non_ascii {
            for layer in self.layers() {
                if let Some(p) = layer.chat.greet.iter().copied().find(|p| !p.trim().is_empty() && has_non_ascii(p) && !is_filler(p)) {
                    return Some(p);
                }
            }
        }
        for layer in self.layers() {
            if let Some(p) = layer.chat.greet.iter().copied().find(|p| !p.trim().is_empty() && !is_filler(p)) {
                return Some(p);
            }
        }
        self.pick_phrase(|p| p.chat.greet)
    }
    pub fn thanks(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.chat.thanks)
    }
    pub fn world(&self) -> Option<&'static str> {
        // Avoid chat.world words that collide with home domain nouns (e.g. climate/weather).
        let collides_home = |phrase: &str| {
            let f = fold_umlaut(phrase);
            self.layers().iter().any(|l| {
                l.nouns.climate_nouns.iter().any(|n| fold_umlaut(n) == f)
                    || l.nouns.light_nouns.iter().any(|n| fold_umlaut(n) == f)
                    || l.nouns.media_nouns.iter().any(|n| fold_umlaut(n) == f)
                    || l.nouns.timer_nouns.iter().any(|n| fold_umlaut(n) == f)
                    || l.nouns.list_nouns.iter().any(|n| fold_umlaut(n) == f)
                    || l.nouns.calendar_nouns.iter().any(|n| fold_umlaut(n) == f)
                    || l.household.weather.iter().any(|n| fold_umlaut(n) == f)
            })
        };
        let prefer_non_ascii = self.is_non_latin();
        if prefer_non_ascii {
            for layer in self.layers() {
                if let Some(p) = layer.chat.world.iter().copied().find(|p| !p.trim().is_empty() && has_non_ascii(p) && !collides_home(p)) {
                    return Some(p);
                }
            }
        }
        for layer in self.layers() {
            if let Some(p) = layer.chat.world.iter().copied().find(|p| !p.trim().is_empty() && !collides_home(p)) {
                return Some(p);
            }
        }
        self.pick_phrase(|p| p.chat.world)
    }
    pub fn news_word(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.chat.news.words)
    }
    pub fn news_follow(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.chat.news.follow)
    }
    pub fn news_dismiss(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.chat.news.dismiss)
    }
    pub fn negation(&self) -> Option<&'static str> {
        self.pick_phrase(|p| p.mood.negation)
    }
    pub fn refers(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.mood.refers)
    }
    pub fn oven(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.oven)
    }
    pub fn laundry_machine(&self) -> Option<&'static str> {
        self.pick_slice(|p| p.cues.laundry_machines)
    }
}

fn is_clean_word(word: &str) -> bool {
    let trimmed = word.trim();
    !trimmed.is_empty() && !trimmed.contains(' ')
}

fn has_non_ascii(text: &str) -> bool {
    !text.is_ascii()
}
