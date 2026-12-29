use super::keys::WordKey;
use super::words::WordSet;
use super::Catalog;
use crate::lang::groups::GroupClarify;
use crate::lang::groups::LanguagePack as Pack;
use crate::lang::morphology::Morphology;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

type WordPick = fn(&Pack) -> &'static [&'static str];

const WORD_SOURCES: &[(WordKey, WordPick)] = &[
    (WordKey::Fillers, |p: &Pack| p.talk.fillers),
    (WordKey::ActionKeep, |p: &Pack| p.talk.action_keep),
    (WordKey::Conjunctions, |p: &Pack| p.talk.conjunctions),
    (WordKey::Particles, |p: &Pack| p.talk.particles),
    (WordKey::Affirm, |p: &Pack| p.talk.affirm),
    (WordKey::OrWords, |p: &Pack| p.talk.or_words),
    (WordKey::AllWords, |p: &Pack| p.talk.all_words),
    (WordKey::QueryHint, |p: &Pack| p.talk.query_hint),
    (WordKey::QuestionStarts, |p: &Pack| p.talk.question_starts),
    (WordKey::QuestionWords, |p: &Pack| p.talk.question_words),
    (WordKey::Correction, |p: &Pack| p.talk.correction),
    (WordKey::CorrectionPhrases, |p: &Pack| p.talk.correction_phrases),
    (WordKey::ClarifyPick, |p: &Pack| p.talk.clarify_pick),
    (WordKey::LightNouns, |p: &Pack| p.nouns.light_nouns),
    (WordKey::LightSingular, |p: &Pack| p.nouns.light_singular),
    (WordKey::LightPlural, |p: &Pack| p.nouns.light_plural),
    (WordKey::CoverNouns, |p: &Pack| p.nouns.cover_nouns),
    (WordKey::CurtainNouns, |p: &Pack| p.nouns.curtain_nouns),
    (WordKey::FanNouns, |p: &Pack| p.nouns.fan_nouns),
    (WordKey::ClimateNouns, |p: &Pack| p.nouns.climate_nouns),
    (WordKey::MediaNouns, |p: &Pack| p.nouns.media_nouns),
    (WordKey::LockNouns, |p: &Pack| p.nouns.lock_nouns),
    (WordKey::DoorNouns, |p: &Pack| p.nouns.door_nouns),
    (WordKey::GarageWords, |p: &Pack| p.nouns.garage_words),
    (WordKey::GarageCover, |p: &Pack| p.nouns.garage_cover),
    (WordKey::TimerNouns, |p: &Pack| p.nouns.timer_nouns),
    (WordKey::ListNouns, |p: &Pack| p.nouns.list_nouns),
    (WordKey::CalendarNouns, |p: &Pack| p.nouns.calendar_nouns),
    (WordKey::VacuumNouns, |p: &Pack| p.nouns.vacuum_nouns),
    (WordKey::SceneNouns, |p: &Pack| p.nouns.scene_nouns),
    (WordKey::ScriptWords, |p: &Pack| p.nouns.script_words),
    (WordKey::SwitchPlural, |p: &Pack| p.nouns.switch_plural),
    (WordKey::DeviceSide, |p: &Pack| p.nouns.device_side),
    (WordKey::NamedDevice, |p: &Pack| p.nouns.named_device),
    (WordKey::Island, |p: &Pack| p.fixtures.island),
    (WordKey::Ceiling, |p: &Pack| p.fixtures.ceiling),
    (WordKey::LampFixture, |p: &Pack| p.fixtures.lamp_fixture),
    (WordKey::Pendant, |p: &Pack| p.fixtures.pendant),
    (WordKey::Bedside, |p: &Pack| p.fixtures.bedside),
    (WordKey::Left, |p: &Pack| p.fixtures.left),
    (WordKey::Right, |p: &Pack| p.fixtures.right),
    (WordKey::Sides, |p: &Pack| p.fixtures.sides),
    (WordKey::SingularLamp, |p: &Pack| p.fixtures.singular_lamp),
    (WordKey::SingularLampBlock, |p: &Pack| p.fixtures.singular_lamp_block),
    (WordKey::PowerWords, |p: &Pack| p.cues.power_words),
    (WordKey::CommandHedges, |p: &Pack| p.cues.command_hedges),
    (WordKey::SkipLight, |p: &Pack| p.cues.skip_light),
    (WordKey::LaundryArea, |p: &Pack| p.cues.laundry_area),
    (WordKey::LaundryMachines, |p: &Pack| p.cues.laundry_machines),
    (WordKey::Kitchen, |p: &Pack| p.cues.kitchen),
    (WordKey::OpenWords, |p: &Pack| p.cues.open_words),
    (WordKey::CloseWords, |p: &Pack| p.cues.close_words),
    (WordKey::RollClose, |p: &Pack| p.cues.roll_close),
    (WordKey::UnlockFollow, |p: &Pack| p.cues.unlock_follow),
    (WordKey::CoverOpenFollow, |p: &Pack| p.cues.cover_open_follow),
    (WordKey::GarageLockBlock, |p: &Pack| p.cues.garage_lock_block),
    (WordKey::OnWords, |p: &Pack| p.cues.on_words),
    (WordKey::OffWords, |p: &Pack| p.cues.off_words),
    (WordKey::SceneNamed, |p: &Pack| p.cues.scene_named),
    (WordKey::TempQuery, |p: &Pack| p.cues.temp_query),
    (WordKey::TimerQuery, |p: &Pack| p.cues.timer_query),
    (WordKey::Brightness, |p: &Pack| p.cues.brightness),
    (WordKey::StartWords, |p: &Pack| p.cues.start_words),
    (WordKey::ReplayOnOff, |p: &Pack| p.cues.replay_on_off),
    (WordKey::ReplayOff, |p: &Pack| p.cues.replay_off),
    (WordKey::SensorWords, |p: &Pack| p.cues.sensor_words),
    (WordKey::LockVerbs, |p: &Pack| p.cues.lock_verbs),
    (WordKey::EntryWords, |p: &Pack| p.cues.entry_words),
    (WordKey::Oven, |p: &Pack| p.cues.oven),
    (WordKey::LaundryTimer, |p: &Pack| p.cues.laundry_timer),
    (WordKey::Illuminate, |p: &Pack| p.cues.illuminate),
    (WordKey::ListDown, |p: &Pack| p.cues.list_down),
    (WordKey::Chores, |p: &Pack| p.cues.chores),
    (WordKey::WeakScene, |p: &Pack| p.cues.weak_scene),
    (WordKey::TimerCancel, |p: &Pack| p.cues.timer_cancel),
    (WordKey::TimerPause, |p: &Pack| p.cues.timer_pause),
    (WordKey::TimerAdd, |p: &Pack| p.cues.timer_add),
    (WordKey::TimerRemove, |p: &Pack| p.cues.timer_remove),
    (WordKey::ListComplete, |p: &Pack| p.cues.list_complete),
    (WordKey::PlaybackResume, |p: &Pack| p.cues.playback_resume),
    (WordKey::CalendarQuery, |p: &Pack| p.cues.calendar_query),
    (WordKey::CalendarCreate, |p: &Pack| p.cues.calendar_create),
    (WordKey::CalendarToday, |p: &Pack| p.cues.calendar_today),
    (WordKey::CalendarTomorrow, |p: &Pack| p.cues.calendar_tomorrow),
    (WordKey::CalendarWhen, |p: &Pack| p.cues.calendar_when),
    (WordKey::CalendarDelete, |p: &Pack| p.cues.calendar_delete),
    (WordKey::CalendarMove, |p: &Pack| p.cues.calendar_move),
    (WordKey::VacuumStart, |p: &Pack| p.cues.vacuum_start),
    (WordKey::Hours, |p: &Pack| p.cues.hours),
    (WordKey::Minutes, |p: &Pack| p.cues.minutes),
    (WordKey::Seconds, |p: &Pack| p.cues.seconds),
    (WordKey::ListSkip, |p: &Pack| p.cues.list_skip),
    (WordKey::ShoppingNames, |p: &Pack| p.cues.shopping_names),
    (WordKey::StatusWords, |p: &Pack| p.cues.status_words),
    (WordKey::WindowWords, |p: &Pack| p.cues.window_words),
    (WordKey::OpenClose, |p: &Pack| p.cues.open_close),
    (WordKey::LaundryHint, |p: &Pack| p.cues.laundry_hint),
    (WordKey::BareSwitch, |p: &Pack| p.cues.bare_switch),
    (WordKey::OutletWords, |p: &Pack| p.cues.outlet_words),
    (WordKey::TvWords, |p: &Pack| p.cues.tv_words),
    (WordKey::ClimateCool, |p: &Pack| p.cues.climate_cool),
    (WordKey::ClimateHeat, |p: &Pack| p.cues.climate_heat),
    (WordKey::RoleLight, |p: &Pack| p.cues.role_light),
    (WordKey::RoleClimate, |p: &Pack| p.cues.role_climate),
    (WordKey::RoleMedia, |p: &Pack| p.cues.role_media),
    (WordKey::RoleFan, |p: &Pack| p.cues.role_fan),
    (WordKey::Generic, |p: &Pack| p.cues.generic),
    (WordKey::RoomLevel, |p: &Pack| p.cues.room_level),
    (WordKey::ExtraDeviceNouns, |p: &Pack| p.cues.extra_device_nouns),
    (WordKey::ArticleOne, |p: &Pack| p.cues.article_one),
    (WordKey::RoomIndexNouns, |p: &Pack| p.maps.room_index_nouns),
    (WordKey::ChatGreet, |p: &Pack| p.chat.greet),
    (WordKey::ChatThanks, |p: &Pack| p.chat.thanks),
    (WordKey::ChatFeeling, |p: &Pack| p.chat.feeling),
    (WordKey::ChatIdentity, |p: &Pack| p.chat.identity),
    (WordKey::ChatTell, |p: &Pack| p.chat.tell),
    (WordKey::ChatYarn, |p: &Pack| p.chat.yarn),
    (WordKey::ChatWorld, |p: &Pack| p.chat.world),
    (WordKey::ChatAdvice, |p: &Pack| p.chat.advice),
    (WordKey::ChatOpen, |p: &Pack| p.chat.open),
    (WordKey::ChatNews, |p: &Pack| p.chat.news.words),
    (WordKey::ChatNewsDismiss, |p: &Pack| p.chat.news.dismiss),
    (WordKey::ChatNewsFollow, |p: &Pack| p.chat.news.follow),
    (WordKey::ChatNewsStory, |p: &Pack| p.chat.news.story),
    (WordKey::ChatNewsAbout, |p: &Pack| p.chat.news.about),
    (WordKey::ChatNewsAboutAfter, |p: &Pack| p.chat.news.about_after),
    (WordKey::ChatNewsGlue, |p: &Pack| p.chat.news.glue),
];

/// One bound language. A regional pack names the parent pack it inherits from.
#[derive(Clone, Copy)]
pub(in crate::lang) struct Layer {
    pub pack: &'static Pack,
    pub base: Option<&'static Pack>,
}

impl Catalog {
    pub(in crate::lang) fn merge(packs: &[&'static Pack]) -> Self {
        let layers: Vec<Layer> = packs.iter().map(|&pack| Layer { pack, base: None }).collect();
        Self::merge_layers(&layers)
    }

    /// A regional pack only adds or replaces words. Its parent's words are read first, so the
    /// regional entry wins a shared key; replies and household texts stay the regional pack's own.
    pub(in crate::lang) fn merge_layers(layers: &[Layer]) -> Self {
        let mut c = Self::empty();
        for layer in layers {
            let p = layer.pack;
            if c.packs.is_empty() {
                c.ask = [Some(p), layer.base].into_iter().flatten().map(|pack| &pack.answers).find(|answers| !answers.ask.is_empty());
            }
            c.langs.push(p.id);
            c.packs.push(p);
            c.speech.push(&p.speech);
            c.absorb_lists(p);
            if let Some(base) = layer.base {
                c.packs.push(base);
                c.speech.push(&base.speech);
                c.absorb_lists(base);
                c.absorb_maps(base);
            }
            c.absorb_maps(p);
            // The parent's glue list is part of a regional catalog, so its verdict counts.
            c.news_open &= layer.base.unwrap_or(p).chat.news.open;
        }
        for extra in ["aufgabenliste", "liste"] {
            c.words_mut(WordKey::ListNouns).insert(extra);
        }
        c.typo_surfaces.sort_unstable();
        c.typo_surfaces.dedup();
        for &(left, right) in &c.synonym_pairs {
            c.synonym_map.entry(left).or_default().push(right);
            c.synonym_map.entry(right).or_default().push(left);
        }
        c.max_script_surface = c.measure_script_surfaces();
        c.surfaces = c.all_surfaces();
        c
    }

    /// Every pack set plus keyed maps, so CJK/Thai segmentation sees the full catalog (L-13).
    fn all_surfaces(&self) -> HashSet<&'static str> {
        let pairs = self.synonym_pairs.iter().chain(&self.scene_synonyms).flat_map(|(alias, canonical)| [*alias, *canonical]);
        let mut all: HashSet<&'static str> = pairs.chain(self.excepts()).collect();
        all.extend(self.verbs.keys());
        all.extend(self.domain_map.keys());
        all.extend(self.colors.keys());
        all.extend(self.numbers.keys());
        all.extend(self.fixture_aliases.keys());
        all.extend(self.sets.iter().flat_map(|set| set.iter().copied()));
        all.extend(self.news_topics.keys());
        all
    }

    fn measure_script_surfaces(&self) -> usize {
        let mut best = 1usize;
        let mut note = |word: &str| {
            if !word.is_empty() && word.chars().all(is_script_surface_char) {
                best = best.max(word.chars().count());
            }
        };
        for word in self.verbs.keys() {
            note(word);
        }
        for word in self.domain_map.keys() {
            note(word);
        }
        for word in self.colors.keys() {
            note(word);
        }
        for word in self.numbers.keys() {
            note(word);
        }
        for set in &self.sets {
            for word in set.iter() {
                note(word);
            }
        }
        for (left, right) in &self.synonym_pairs {
            note(left);
            note(right);
        }
        for (left, right) in &self.scene_synonyms {
            note(left);
            note(right);
        }
        for (left, _) in &self.strip_pairs {
            note(left);
        }
        best
    }

    /// Ordered lists and first-wins texts: the earlier pack is found first.
    fn absorb_lists(&mut self, p: &'static Pack) {
        if let Some(g) = &p.fixtures.group_clarify {
            self.group_clarify.push(GroupClarify { trigger: g.trigger, pairs: g.pairs, triples: g.triples });
        }
        self.strip_pairs.extend(p.cues.strip_pairs.iter().copied());
        self.keep_after.extend(p.cues.keep_after.iter().copied());
        self.synonym_pairs.extend(p.cues.synonym_pairs.iter().copied());
        self.scene_synonyms.extend(p.cues.scene_synonyms.iter().copied());
        if self.news_intro.is_empty() {
            self.news_intro = p.chat.news.intro;
            self.news_nudge = p.chat.news.nudge;
            self.news_done = p.chat.news.done;
        }
        self.number_styles.push(p.maps.number_style);
        self.morphology.room_suffixes.extend(p.morphology.room_suffixes.iter().copied());
        self.morphology.room_prefixes.extend(p.morphology.room_prefixes.iter().copied());
        self.morphology.color_suffixes.extend(p.morphology.color_suffixes.iter().copied());
        self.morphology.linking.extend(p.morphology.linking.iter().copied());
    }

    /// Keyed words and word sets: the later pack wins a shared key.
    fn absorb_maps(&mut self, p: &'static Pack) {
        for &(w, k) in p.verbs {
            self.verbs.insert(w, k);
        }
        for &(w, d) in p.maps.domain_map {
            self.domain_map.insert(w, d);
        }
        for &(w, color) in p.maps.colors {
            self.colors.insert(w, color);
        }
        for &(w, n) in p.maps.numbers {
            self.numbers.insert(w, n);
            // Prefer a single-token surface when several forms share a value (R-09 probes).
            let replace = self.numbers_by_value.get(&n).is_none_or(|prev| prev.contains(' ') && !w.contains(' '));
            if replace {
                self.numbers_by_value.insert(n, w);
            }
            if w.chars().count() >= 6 && !w.contains(' ') {
                self.typo_surfaces.push(w);
            }
        }
        for &(w, _) in p.maps.colors {
            if w.chars().count() >= 6 && !w.contains(' ') {
                self.typo_surfaces.push(w);
            }
        }
        for &(w, aliases) in p.fixtures.fixture_aliases {
            self.fixture_aliases.insert(w, aliases);
        }
        for (key, pick) in WORD_SOURCES {
            self.words_mut(*key).extend_words(pick(p).iter().copied());
        }
        for &(word, query) in p.chat.news.topics {
            self.news_topics.insert(word, query);
        }
    }

    fn empty() -> Self {
        Self {
            packs: Vec::new(),
            langs: Vec::new(),
            verbs: HashMap::new(),
            domain_map: HashMap::new(),
            colors: HashMap::new(),
            numbers: HashMap::new(),
            numbers_by_value: HashMap::new(),
            typo_surfaces: Vec::new(),
            number_styles: Vec::new(),
            fixture_aliases: HashMap::new(),
            group_clarify: Vec::new(),
            strip_pairs: Vec::new(),
            keep_after: Vec::new(),
            synonym_pairs: Vec::new(),
            synonym_map: HashMap::new(),
            scene_synonyms: Vec::new(),
            speech: Vec::new(),
            sets: (0..WordKey::COUNT).map(|_| WordSet::default()).collect(),
            news_intro: "",
            news_nudge: "",
            news_done: "",
            news_topics: HashMap::new(),
            news_open: true,
            morphology: Morphology::default(),
            pack_intents: Vec::new(),
            max_script_surface: 1,
            surfaces: HashSet::new(),
            ask: None,
            household_phrases_cache: OnceLock::new(),
        }
    }
}

fn is_script_surface_char(c: char) -> bool {
    matches!(
        c,
        '\u{1100}'..='\u{11FF}'
            | '\u{2E80}'..='\u{2EFF}'
            | '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{A960}'..='\u{A97F}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF65}'..='\u{FF9F}'
            | '\u{0E00}'..='\u{0E7F}'
    )
}
