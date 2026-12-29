use super::keys::WordKey;
use super::Catalog;
use std::collections::HashSet;
use std::ops::Deref;
use std::sync::OnceLock;

/// Word lookup table with pre-split multi-word phrases so `Catalog::any` never
/// allocates or scans single-word entries when checking phrases.
#[derive(Debug, Default, Clone)]
pub struct WordSet {
    words: HashSet<&'static str>,
    phrases: Vec<Box<[&'static str]>>,
}

impl PartialEq for WordSet {
    fn eq(&self, other: &Self) -> bool {
        self.words == other.words
    }
}

impl Eq for WordSet {}

impl WordSet {
    pub fn insert(&mut self, word: &'static str) -> bool {
        let inserted = self.words.insert(word);
        if inserted && word.chars().any(char::is_whitespace) {
            let parts: Box<[&'static str]> = word.split_whitespace().collect();
            if parts.len() > 1 {
                self.phrases.push(parts);
            }
        }
        inserted
    }

    pub fn extend_words(&mut self, iter: impl IntoIterator<Item = &'static str>) {
        for word in iter {
            self.insert(word);
        }
    }

    pub fn retain<F>(&mut self, f: F)
    where
        F: FnMut(&&'static str) -> bool,
    {
        self.words.retain(f);
        self.phrases.clear();
        for &word in &self.words {
            if word.chars().any(char::is_whitespace) {
                let parts: Box<[&'static str]> = word.split_whitespace().collect();
                if parts.len() > 1 {
                    self.phrases.push(parts);
                }
            }
        }
    }

    #[inline]
    pub fn phrases(&self) -> &[Box<[&'static str]>] {
        &self.phrases
    }

    #[inline]
    pub fn matches_any(&self, tokens: &[String]) -> bool {
        if tokens.iter().any(|t| self.words.contains(t.as_str())) {
            return true;
        }
        if self.phrases.is_empty() || tokens.len() < 2 {
            return false;
        }
        self.phrases
            .iter()
            .any(|parts| tokens.windows(parts.len()).any(|window| window.iter().map(String::as_str).eq(parts.iter().copied())))
    }
}

impl Deref for WordSet {
    type Target = HashSet<&'static str>;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.words
    }
}

impl<'a> IntoIterator for &'a WordSet {
    type Item = &'a &'static str;
    type IntoIter = std::collections::hash_set::Iter<'a, &'static str>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.words.iter()
    }
}

fn empty_set() -> &'static WordSet {
    static EMPTY: OnceLock<WordSet> = OnceLock::new();
    EMPTY.get_or_init(WordSet::default)
}

impl Catalog {
    #[inline]
    pub fn words(&self, key: WordKey) -> &WordSet {
        self.sets.get(key.index()).unwrap_or_else(|| empty_set())
    }

    pub fn words_mut(&mut self, key: WordKey) -> &mut WordSet {
        let index = key.index();
        if self.sets.len() <= index {
            self.sets.resize_with(index + 1, WordSet::default);
        }
        &mut self.sets[index]
    }

    pub fn fillers(&self) -> &WordSet {
        self.words(WordKey::Fillers)
    }
    pub fn action_keep(&self) -> &WordSet {
        self.words(WordKey::ActionKeep)
    }
    pub fn conjunctions(&self) -> &WordSet {
        self.words(WordKey::Conjunctions)
    }
    pub fn particles(&self) -> &WordSet {
        self.words(WordKey::Particles)
    }
    pub fn affirm(&self) -> &WordSet {
        self.words(WordKey::Affirm)
    }
    pub fn or_words(&self) -> &WordSet {
        self.words(WordKey::OrWords)
    }
    pub fn all_words(&self) -> &WordSet {
        self.words(WordKey::AllWords)
    }
    pub fn query_hint(&self) -> &WordSet {
        self.words(WordKey::QueryHint)
    }
    pub fn question_starts(&self) -> &WordSet {
        self.words(WordKey::QuestionStarts)
    }
    pub fn question_words(&self) -> &WordSet {
        self.words(WordKey::QuestionWords)
    }
    pub fn correction(&self) -> &WordSet {
        self.words(WordKey::Correction)
    }
    pub fn correction_phrases(&self) -> &WordSet {
        self.words(WordKey::CorrectionPhrases)
    }
    pub fn clarify_pick(&self) -> &WordSet {
        self.words(WordKey::ClarifyPick)
    }
    pub fn light_nouns(&self) -> &WordSet {
        self.words(WordKey::LightNouns)
    }
    pub fn light_singular(&self) -> &WordSet {
        self.words(WordKey::LightSingular)
    }
    pub fn light_plural(&self) -> &WordSet {
        self.words(WordKey::LightPlural)
    }
    pub fn cover_nouns(&self) -> &WordSet {
        self.words(WordKey::CoverNouns)
    }
    pub fn curtain_nouns(&self) -> &WordSet {
        self.words(WordKey::CurtainNouns)
    }
    pub fn fan_nouns(&self) -> &WordSet {
        self.words(WordKey::FanNouns)
    }
    pub fn climate_nouns(&self) -> &WordSet {
        self.words(WordKey::ClimateNouns)
    }
    pub fn media_nouns(&self) -> &WordSet {
        self.words(WordKey::MediaNouns)
    }
    pub fn lock_nouns(&self) -> &WordSet {
        self.words(WordKey::LockNouns)
    }
    pub fn door_nouns(&self) -> &WordSet {
        self.words(WordKey::DoorNouns)
    }
    pub fn garage_words(&self) -> &WordSet {
        self.words(WordKey::GarageWords)
    }
    pub fn garage_cover(&self) -> &WordSet {
        self.words(WordKey::GarageCover)
    }
    pub fn timer_nouns(&self) -> &WordSet {
        self.words(WordKey::TimerNouns)
    }
    pub fn list_nouns(&self) -> &WordSet {
        self.words(WordKey::ListNouns)
    }
    pub fn calendar_nouns(&self) -> &WordSet {
        self.words(WordKey::CalendarNouns)
    }
    pub fn calendar_query(&self) -> &WordSet {
        self.words(WordKey::CalendarQuery)
    }
    pub fn calendar_create(&self) -> &WordSet {
        self.words(WordKey::CalendarCreate)
    }
    pub fn calendar_today(&self) -> &WordSet {
        self.words(WordKey::CalendarToday)
    }
    pub fn calendar_tomorrow(&self) -> &WordSet {
        self.words(WordKey::CalendarTomorrow)
    }
    pub fn calendar_when(&self) -> &WordSet {
        self.words(WordKey::CalendarWhen)
    }
    pub fn calendar_delete(&self) -> &WordSet {
        self.words(WordKey::CalendarDelete)
    }
    pub fn calendar_move(&self) -> &WordSet {
        self.words(WordKey::CalendarMove)
    }
    pub fn vacuum_nouns(&self) -> &WordSet {
        self.words(WordKey::VacuumNouns)
    }
    pub fn scene_nouns(&self) -> &WordSet {
        self.words(WordKey::SceneNouns)
    }
    pub fn script_words(&self) -> &WordSet {
        self.words(WordKey::ScriptWords)
    }
    pub fn switch_plural(&self) -> &WordSet {
        self.words(WordKey::SwitchPlural)
    }
    pub fn device_side(&self) -> &WordSet {
        self.words(WordKey::DeviceSide)
    }
    pub fn named_device(&self) -> &WordSet {
        self.words(WordKey::NamedDevice)
    }
    pub fn island(&self) -> &WordSet {
        self.words(WordKey::Island)
    }
    pub fn ceiling(&self) -> &WordSet {
        self.words(WordKey::Ceiling)
    }
    pub fn lamp_fixture(&self) -> &WordSet {
        self.words(WordKey::LampFixture)
    }
    pub fn pendant(&self) -> &WordSet {
        self.words(WordKey::Pendant)
    }
    pub fn bedside(&self) -> &WordSet {
        self.words(WordKey::Bedside)
    }
    pub fn left(&self) -> &WordSet {
        self.words(WordKey::Left)
    }
    pub fn right(&self) -> &WordSet {
        self.words(WordKey::Right)
    }
    pub fn sides(&self) -> &WordSet {
        self.words(WordKey::Sides)
    }
    pub fn singular_lamp(&self) -> &WordSet {
        self.words(WordKey::SingularLamp)
    }
    pub fn singular_lamp_block(&self) -> &WordSet {
        self.words(WordKey::SingularLampBlock)
    }
    pub fn power_words(&self) -> &WordSet {
        self.words(WordKey::PowerWords)
    }
    pub fn command_hedges(&self) -> &WordSet {
        self.words(WordKey::CommandHedges)
    }
    pub fn skip_light(&self) -> &WordSet {
        self.words(WordKey::SkipLight)
    }
    pub fn laundry_area(&self) -> &WordSet {
        self.words(WordKey::LaundryArea)
    }
    pub fn laundry_machines(&self) -> &WordSet {
        self.words(WordKey::LaundryMachines)
    }
    pub fn kitchen(&self) -> &WordSet {
        self.words(WordKey::Kitchen)
    }
    pub fn open_words(&self) -> &WordSet {
        self.words(WordKey::OpenWords)
    }
    pub fn close_words(&self) -> &WordSet {
        self.words(WordKey::CloseWords)
    }
    pub fn roll_close(&self) -> &WordSet {
        self.words(WordKey::RollClose)
    }
    pub fn unlock_follow(&self) -> &WordSet {
        self.words(WordKey::UnlockFollow)
    }
    pub fn cover_open_follow(&self) -> &WordSet {
        self.words(WordKey::CoverOpenFollow)
    }
    pub fn garage_lock_block(&self) -> &WordSet {
        self.words(WordKey::GarageLockBlock)
    }
    pub fn on_words(&self) -> &WordSet {
        self.words(WordKey::OnWords)
    }
    pub fn off_words(&self) -> &WordSet {
        self.words(WordKey::OffWords)
    }
    pub fn scene_named(&self) -> &WordSet {
        self.words(WordKey::SceneNamed)
    }
    pub fn temp_query(&self) -> &WordSet {
        self.words(WordKey::TempQuery)
    }
    pub fn timer_query(&self) -> &WordSet {
        self.words(WordKey::TimerQuery)
    }
    pub fn brightness(&self) -> &WordSet {
        self.words(WordKey::Brightness)
    }
    pub fn start_words(&self) -> &WordSet {
        self.words(WordKey::StartWords)
    }
    pub fn replay_on_off(&self) -> &WordSet {
        self.words(WordKey::ReplayOnOff)
    }
    pub fn replay_off(&self) -> &WordSet {
        self.words(WordKey::ReplayOff)
    }
    pub fn sensor_words(&self) -> &WordSet {
        self.words(WordKey::SensorWords)
    }
    pub fn lock_verbs(&self) -> &WordSet {
        self.words(WordKey::LockVerbs)
    }
    pub fn entry_words(&self) -> &WordSet {
        self.words(WordKey::EntryWords)
    }
    pub fn oven(&self) -> &WordSet {
        self.words(WordKey::Oven)
    }
    pub fn laundry_timer(&self) -> &WordSet {
        self.words(WordKey::LaundryTimer)
    }
    pub fn illuminate(&self) -> &WordSet {
        self.words(WordKey::Illuminate)
    }
    pub fn list_down(&self) -> &WordSet {
        self.words(WordKey::ListDown)
    }
    pub fn chores(&self) -> &WordSet {
        self.words(WordKey::Chores)
    }
    pub fn weak_scene(&self) -> &WordSet {
        self.words(WordKey::WeakScene)
    }
    pub fn timer_cancel(&self) -> &WordSet {
        self.words(WordKey::TimerCancel)
    }
    pub fn timer_pause(&self) -> &WordSet {
        self.words(WordKey::TimerPause)
    }
    pub fn timer_add(&self) -> &WordSet {
        self.words(WordKey::TimerAdd)
    }
    pub fn timer_remove(&self) -> &WordSet {
        self.words(WordKey::TimerRemove)
    }
    pub fn list_complete(&self) -> &WordSet {
        self.words(WordKey::ListComplete)
    }
    pub fn playback_resume(&self) -> &WordSet {
        self.words(WordKey::PlaybackResume)
    }
    pub fn vacuum_start(&self) -> &WordSet {
        self.words(WordKey::VacuumStart)
    }
    pub fn hours(&self) -> &WordSet {
        self.words(WordKey::Hours)
    }
    pub fn minutes(&self) -> &WordSet {
        self.words(WordKey::Minutes)
    }
    pub fn seconds(&self) -> &WordSet {
        self.words(WordKey::Seconds)
    }
    pub fn list_skip(&self) -> &WordSet {
        self.words(WordKey::ListSkip)
    }
    pub fn shopping_names(&self) -> &WordSet {
        self.words(WordKey::ShoppingNames)
    }
    pub fn status_words(&self) -> &WordSet {
        self.words(WordKey::StatusWords)
    }
    pub fn window_words(&self) -> &WordSet {
        self.words(WordKey::WindowWords)
    }
    pub fn open_close(&self) -> &WordSet {
        self.words(WordKey::OpenClose)
    }
    pub fn laundry_hint(&self) -> &WordSet {
        self.words(WordKey::LaundryHint)
    }
    pub fn bare_switch(&self) -> &WordSet {
        self.words(WordKey::BareSwitch)
    }
    pub fn outlet_words(&self) -> &WordSet {
        self.words(WordKey::OutletWords)
    }
    pub fn tv_words(&self) -> &WordSet {
        self.words(WordKey::TvWords)
    }
    pub fn climate_cool(&self) -> &WordSet {
        self.words(WordKey::ClimateCool)
    }
    pub fn climate_heat(&self) -> &WordSet {
        self.words(WordKey::ClimateHeat)
    }
    pub fn role_light(&self) -> &WordSet {
        self.words(WordKey::RoleLight)
    }
    pub fn role_climate(&self) -> &WordSet {
        self.words(WordKey::RoleClimate)
    }
    pub fn role_media(&self) -> &WordSet {
        self.words(WordKey::RoleMedia)
    }
    pub fn role_fan(&self) -> &WordSet {
        self.words(WordKey::RoleFan)
    }
    pub fn generic(&self) -> &WordSet {
        self.words(WordKey::Generic)
    }
    pub fn room_level(&self) -> &WordSet {
        self.words(WordKey::RoomLevel)
    }
    pub fn extra_device_nouns(&self) -> &WordSet {
        self.words(WordKey::ExtraDeviceNouns)
    }
    pub fn article_one(&self) -> &WordSet {
        self.words(WordKey::ArticleOne)
    }
    pub fn room_index_nouns(&self) -> &WordSet {
        self.words(WordKey::RoomIndexNouns)
    }
    pub fn chat_greet(&self) -> &WordSet {
        self.words(WordKey::ChatGreet)
    }
    pub fn chat_thanks(&self) -> &WordSet {
        self.words(WordKey::ChatThanks)
    }
    pub fn chat_feeling(&self) -> &WordSet {
        self.words(WordKey::ChatFeeling)
    }
    pub fn chat_identity(&self) -> &WordSet {
        self.words(WordKey::ChatIdentity)
    }
    pub fn chat_tell(&self) -> &WordSet {
        self.words(WordKey::ChatTell)
    }
    pub fn chat_yarn(&self) -> &WordSet {
        self.words(WordKey::ChatYarn)
    }
    pub fn chat_world(&self) -> &WordSet {
        self.words(WordKey::ChatWorld)
    }
    pub fn chat_advice(&self) -> &WordSet {
        self.words(WordKey::ChatAdvice)
    }
    pub fn chat_open(&self) -> &WordSet {
        self.words(WordKey::ChatOpen)
    }
    pub fn chat_news(&self) -> &WordSet {
        self.words(WordKey::ChatNews)
    }
    pub fn chat_news_dismiss(&self) -> &WordSet {
        self.words(WordKey::ChatNewsDismiss)
    }
    pub fn chat_news_follow(&self) -> &WordSet {
        self.words(WordKey::ChatNewsFollow)
    }
    pub fn chat_news_story(&self) -> &WordSet {
        self.words(WordKey::ChatNewsStory)
    }
    pub fn chat_news_about(&self) -> &WordSet {
        self.words(WordKey::ChatNewsAbout)
    }
    pub fn chat_news_about_after(&self) -> &WordSet {
        self.words(WordKey::ChatNewsAboutAfter)
    }
    pub fn chat_news_glue(&self) -> &WordSet {
        self.words(WordKey::ChatNewsGlue)
    }
}
