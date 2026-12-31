use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Personality {
    #[default]
    Default,
    Butler,
    Locker,
    Fuersorglich,
    Party,
    Grantig,
    Sarkastisch,
    Pirat,
    Hippie,
    Gollum,
    Jarvis,
    Custom,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Full,
    ContextOnly,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum UnitSystem {
    #[default]
    Metric,
    Imperial,
}

fn default_languages() -> Vec<String> {
    Vec::new()
}

const fn default_confirm_risky_actions() -> bool {
    true
}

const fn trait_mid() -> u8 {
    5
}

fn clamp_trait(value: u8) -> u8 {
    value.min(10)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RefineBand {
    Status,
    Command,
    Prompt,
    Reject,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VoiceTraits {
    #[serde(default = "trait_mid")]
    pub warmth: u8,
    #[serde(default = "trait_mid")]
    pub humor: u8,
    #[serde(default)]
    pub sarcasm: u8,
    #[serde(default = "trait_mid")]
    pub formality: u8,
    #[serde(default = "trait_mid")]
    pub verbosity: u8,
    #[serde(default = "trait_mid")]
    pub energy: u8,
}

impl Default for VoiceTraits {
    fn default() -> Self {
        Self { warmth: 5, humor: 4, sarcasm: 2, formality: 5, verbosity: 4, energy: 5 }
    }
}

impl VoiceTraits {
    pub fn clamp(self) -> Self {
        Self {
            warmth: clamp_trait(self.warmth),
            humor: clamp_trait(self.humor),
            sarcasm: clamp_trait(self.sarcasm),
            formality: clamp_trait(self.formality),
            verbosity: clamp_trait(self.verbosity),
            energy: clamp_trait(self.energy),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "SettingsJson")]
pub struct Settings {
    pub personality: Personality,
    pub mode: Mode,
    /// Enabled pack codes. Empty means every compiled locale is enabled;
    /// the catalog still binds per request (do not merge all lexicons).
    #[serde(default = "default_languages")]
    pub languages: Vec<String>,
    /// The pack a request binds when `languages` is empty and the request names no
    /// language. Empty means English, the last resort the replies already use.
    #[serde(default)]
    pub default_language: String,
    /// Offer experimental locales for a new selection. A locale that is configured
    /// already keeps working either way (`lang::Tier`).
    #[serde(default)]
    pub experimental_languages: bool,
    /// Persist Assist/API traffic under the data dir for a downloadable dataset.
    #[serde(default)]
    pub support_bundle: bool,
    /// Include raw utterance and speech in downloaded bundles. Off by default.
    #[serde(default)]
    pub support_bundle_raw_text: bool,
    /// Require an affirmative follow-up before safety-relevant controls execute.
    #[serde(default = "default_confirm_risky_actions")]
    pub confirm_risky_actions: bool,
    /// Consult local semantic adapters after a ranking reject. Off by default.
    #[serde(default)]
    pub semantic_adapters: bool,
    /// Opt-in NLU-as-RAG: matched-slice retrieval and Klar tools. Off by default.
    #[serde(default)]
    pub nlu_rag: bool,
    /// Opt-in Wikipedia/Wikidata lookup for out-of-domain chat. Off by default (A-12).
    #[serde(default)]
    pub web_lookup: bool,
    /// Opt-in news briefing fetches (RSS). Off by default (A-12).
    #[serde(default)]
    pub news_briefing: bool,
    /// Rewrite finished NLU speech with the engine LLM. Off by default.
    #[serde(default)]
    pub refine_speech: bool,
    /// Which spoken reply kinds the LLM may rewrite. Missing + refine on → status only.
    #[serde(default)]
    pub refine_bands: Vec<RefineBand>,
    /// Rewrite calendar list speech with the engine LLM. Off by default.
    #[serde(default)]
    pub calendar_llm: bool,
    /// Chime instead of TTS on simple on/off. Off by default.
    #[serde(default)]
    pub quiet_ack: bool,
    /// Keep the satellite microphone open after a finished reply. Off by default.
    #[serde(default)]
    pub satellite_followup: bool,
    /// Allow Assist tools on the chit-chat LLM. Off by default.
    #[serde(default)]
    pub allow_llm_tools: bool,
    /// A Home Assistant leftover conversation agent is configured.
    #[serde(default)]
    pub fallback_llm: bool,
    /// IANA timezone from Home Assistant. Empty uses the process timezone, then UTC.
    #[serde(default)]
    pub time_zone: String,
    /// Test-only fixed Unix seconds for clock and date speech. Never loaded from settings JSON.
    #[serde(skip)]
    pub clock_unix: Option<i64>,
    /// Extra line on the packed personality prompt. Empty uses the pack voice only.
    #[serde(default)]
    pub extra_prompt: String,
    /// Replaces voice, rules and language lock in Assist answers. Empty keeps the pack prompt.
    #[serde(default)]
    pub system_prompt: String,
    /// Operator temperatures for parse and speech. Default metric so old overlays stay Celsius.
    #[serde(default)]
    pub unit_system: UnitSystem,
    /// Packed-voice replacement when `personality` is `custom`. Empty falls back to default.
    #[serde(default)]
    pub custom_voice: String,
    /// Operator label for the custom voice.
    #[serde(default)]
    pub custom_voice_name: String,
    /// Character seed. Traits only refine how that seed speaks.
    #[serde(default)]
    pub custom_voice_seed: String,
    /// Delivery sliders 0–10. Independent of the seed identity.
    #[serde(default)]
    pub custom_voice_traits: VoiceTraits,
    /// Optional headline feeds, one http(s) URL per Assist pack. Empty uses the built-in feed.
    #[serde(default)]
    pub news_feeds: Vec<NewsFeed>,
    /// Hours to keep Klar conversation journal entries (`0` = keep until `journal_max_turns`).
    #[serde(default = "default_journal_retention_hours")]
    pub journal_retention_hours: u32,
    /// Maximum number of Klar conversation turns kept (`0` = disable recording).
    #[serde(default = "default_journal_max_turns")]
    pub journal_max_turns: u32,
    /// Minimum seconds between live-state Home-Graph sync pushes from Home Assistant (`0` = registry changes & periodic reconcile only).
    #[serde(default = "default_home_sync_interval_secs")]
    pub home_sync_interval_secs: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewsFeed {
    pub pack: String,
    pub url: String,
}

#[derive(Deserialize)]
struct SettingsJson {
    // Every field has a default, so a file that lacks one still loads with the rest intact.
    #[serde(default)]
    personality: Personality,
    #[serde(default)]
    mode: Mode,
    #[serde(default = "default_languages")]
    languages: Vec<String>,
    #[serde(default)]
    default_language: String,
    #[serde(default)]
    experimental_languages: bool,
    #[serde(default)]
    support_bundle: bool,
    #[serde(default)]
    support_bundle_raw_text: bool,
    #[serde(default = "default_confirm_risky_actions")]
    confirm_risky_actions: bool,
    #[serde(default)]
    semantic_adapters: bool,
    #[serde(default)]
    nlu_rag: bool,
    #[serde(default)]
    web_lookup: bool,
    #[serde(default)]
    news_briefing: bool,
    #[serde(default)]
    refine_speech: bool,
    #[serde(default)]
    refine_bands: Option<Vec<RefineBand>>,
    #[serde(default)]
    calendar_llm: bool,
    #[serde(default)]
    quiet_ack: bool,
    #[serde(default)]
    satellite_followup: bool,
    #[serde(default)]
    allow_llm_tools: bool,
    #[serde(default)]
    fallback_llm: bool,
    #[serde(default)]
    time_zone: String,
    #[serde(default)]
    extra_prompt: String,
    #[serde(default)]
    system_prompt: String,
    #[serde(default)]
    unit_system: UnitSystem,
    #[serde(default)]
    custom_voice: String,
    #[serde(default)]
    custom_voice_name: String,
    #[serde(default)]
    custom_voice_seed: String,
    #[serde(default)]
    custom_voice_traits: VoiceTraits,
    #[serde(default)]
    news_feeds: Vec<NewsFeed>,
    #[serde(default = "default_journal_retention_hours")]
    journal_retention_hours: u32,
    #[serde(default = "default_journal_max_turns")]
    journal_max_turns: u32,
    #[serde(default = "default_home_sync_interval_secs")]
    home_sync_interval_secs: u32,
}

impl From<SettingsJson> for Settings {
    fn from(raw: SettingsJson) -> Self {
        let refine_bands = match raw.refine_bands {
            Some(bands) => bands,
            None if raw.refine_speech => vec![RefineBand::Status],
            None => Vec::new(),
        };
        Self {
            personality: raw.personality,
            mode: raw.mode,
            languages: raw.languages,
            default_language: raw.default_language,
            experimental_languages: raw.experimental_languages,
            support_bundle: raw.support_bundle,
            support_bundle_raw_text: raw.support_bundle_raw_text,
            confirm_risky_actions: raw.confirm_risky_actions,
            semantic_adapters: raw.semantic_adapters,
            nlu_rag: raw.nlu_rag,
            web_lookup: raw.web_lookup,
            news_briefing: raw.news_briefing,
            refine_speech: raw.refine_speech,
            refine_bands,
            calendar_llm: raw.calendar_llm,
            quiet_ack: raw.quiet_ack,
            satellite_followup: raw.satellite_followup,
            allow_llm_tools: raw.allow_llm_tools,
            fallback_llm: raw.fallback_llm,
            time_zone: raw.time_zone,
            clock_unix: None,
            extra_prompt: raw.extra_prompt,
            system_prompt: raw.system_prompt,
            unit_system: raw.unit_system,
            custom_voice: raw.custom_voice,
            custom_voice_name: raw.custom_voice_name,
            custom_voice_seed: raw.custom_voice_seed,
            custom_voice_traits: raw.custom_voice_traits,
            news_feeds: kept_news_feeds(raw.news_feeds),
            journal_retention_hours: raw.journal_retention_hours.min(MAX_JOURNAL_RETENTION_HOURS),
            journal_max_turns: raw.journal_max_turns.min(MAX_JOURNAL_MAX_TURNS),
            home_sync_interval_secs: clamp_home_sync_interval(raw.home_sync_interval_secs),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            personality: Personality::Default,
            mode: Mode::Full,
            languages: default_languages(),
            default_language: String::new(),
            experimental_languages: false,
            support_bundle: false,
            support_bundle_raw_text: false,
            confirm_risky_actions: true,
            semantic_adapters: false,
            nlu_rag: false,
            web_lookup: false,
            news_briefing: false,
            refine_speech: false,
            refine_bands: Vec::new(),
            calendar_llm: false,
            quiet_ack: false,
            satellite_followup: false,
            allow_llm_tools: false,
            fallback_llm: false,
            time_zone: String::new(),
            clock_unix: None,
            extra_prompt: String::new(),
            system_prompt: String::new(),
            unit_system: UnitSystem::Metric,
            custom_voice: String::new(),
            custom_voice_name: String::new(),
            custom_voice_seed: String::new(),
            custom_voice_traits: VoiceTraits::default(),
            news_feeds: Vec::new(),
            journal_retention_hours: DEFAULT_JOURNAL_RETENTION_HOURS,
            journal_max_turns: DEFAULT_JOURNAL_MAX_TURNS,
            home_sync_interval_secs: DEFAULT_HOME_SYNC_INTERVAL_SECS,
        }
    }
}

pub const DEFAULT_JOURNAL_RETENTION_HOURS: u32 = 24;
pub const MAX_JOURNAL_RETENTION_HOURS: u32 = 8760;
pub const DEFAULT_JOURNAL_MAX_TURNS: u32 = 200;
pub const MAX_JOURNAL_MAX_TURNS: u32 = 5000;
pub const DEFAULT_HOME_SYNC_INTERVAL_SECS: u32 = 60;
pub const MIN_HOME_SYNC_INTERVAL_SECS: u32 = 5;
pub const MAX_HOME_SYNC_INTERVAL_SECS: u32 = 3600;

pub fn clamp_home_sync_interval(secs: u32) -> u32 {
    if secs == 0 {
        0
    } else {
        secs.clamp(MIN_HOME_SYNC_INTERVAL_SECS, MAX_HOME_SYNC_INTERVAL_SECS)
    }
}

fn default_home_sync_interval_secs() -> u32 {
    DEFAULT_HOME_SYNC_INTERVAL_SECS
}

fn default_journal_retention_hours() -> u32 {
    DEFAULT_JOURNAL_RETENTION_HOURS
}

fn default_journal_max_turns() -> u32 {
    DEFAULT_JOURNAL_MAX_TURNS
}

pub fn kept_news_feeds(feeds: Vec<NewsFeed>) -> Vec<NewsFeed> {
    feeds.into_iter().filter(news_feed_ok).take(8).collect()
}

pub fn checked_news_feeds(feeds: Vec<NewsFeed>) -> Result<Vec<NewsFeed>, String> {
    if feeds.len() > 8 {
        return Err("news_feeds too many".into());
    }
    if let Some(feed) = feeds.iter().find(|feed| !news_feed_ok(feed)) {
        return Err(format!("bad news feed {}", feed.pack));
    }
    Ok(feeds)
}

fn news_feed_ok(feed: &NewsFeed) -> bool {
    valid_pack(&feed.pack) && valid_feed_url(&feed.url)
}

fn valid_pack(pack: &str) -> bool {
    let count = pack.chars().count();
    (2..=16).contains(&count)
        && pack.chars().any(|c| c.is_ascii_alphabetic())
        && pack.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn valid_feed_url(url: &str) -> bool {
    if url.len() > 200 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty() && !host.contains('@') && host_ok(host)
}

fn host_ok(host: &str) -> bool {
    if let Some(name) = host.strip_prefix('[') {
        return name.contains(']');
    }
    let name = host.split(':').next().unwrap_or("");
    name.eq_ignore_ascii_case("localhost") || name.contains('.')
}

/// The pack an unpinned request falls back to when nothing else is configured.
pub const FALLBACK_LANGUAGE: &str = "en";

impl Settings {
    pub fn pinned(code: impl Into<String>) -> Self {
        Self { languages: vec![code.into()], ..Self::default() }
    }

    /// The configured default pack: `default_language` when a pack answers it, English otherwise.
    pub fn default_pack(&self) -> &str {
        let wanted = self.default_language.trim();
        if wanted.is_empty() || crate::lang::LangId::from_tag(wanted).is_none() {
            FALLBACK_LANGUAGE
        } else {
            wanted
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_support_bundle_defaults_off() {
        let raw = r#"{"personality":"default","mode":"full","languages":["de"]}"#;
        let set: Settings = serde_json::from_str(raw).unwrap();
        assert!(!set.support_bundle);
        assert!(!set.support_bundle_raw_text);
        assert!(set.confirm_risky_actions);
        assert!(!set.semantic_adapters);
        assert!(!set.nlu_rag);
        assert!(!set.web_lookup);
        assert!(!set.news_briefing);
        assert!(!set.refine_speech);
        assert!(!set.calendar_llm);
        assert!(!set.quiet_ack);
        assert!(!set.satellite_followup);
        assert!(!set.allow_llm_tools);
        assert!(!set.fallback_llm);
        assert!(set.time_zone.is_empty());
        assert!(set.extra_prompt.is_empty());
        assert!(set.system_prompt.is_empty());
        assert!(set.custom_voice.is_empty());
        assert!(set.custom_voice_name.is_empty());
        assert!(set.custom_voice_seed.is_empty());
        assert_eq!(set.custom_voice_traits, VoiceTraits::default());
        assert_eq!(set.unit_system, UnitSystem::Metric);
        assert_eq!(set.languages, vec!["de"]);
        assert!(set.news_feeds.is_empty());
    }

    #[test]
    fn news_feeds_drop_passwords_and_keep_plain_urls() {
        let raw = r#"{"personality":"default","mode":"full","news_feeds":[{"pack":"de","url":"https://example.com/rss"},{"pack":"en","url":"https://user:pass@example.com/rss"}]}"#;
        let set: Settings = serde_json::from_str(raw).unwrap();
        assert_eq!(set.news_feeds.len(), 1);
        assert_eq!(set.news_feeds[0].pack, "de");
        assert!(checked_news_feeds(vec![NewsFeed { pack: "nope".into(), url: "ftp://example.com".into() }]).is_err());
        assert!(checked_news_feeds(vec![NewsFeed { pack: "de".into(), url: "https://e".into() }]).is_err());
        assert!(checked_news_feeds(vec![NewsFeed { pack: "de".into(), url: "http://localhost/rss".into() }]).is_ok());
    }

    #[test]
    fn custom_personality_roundtrips() {
        let raw = r#"{"personality":"custom","mode":"full","custom_voice":"Voice: dry.","custom_voice_name":"Spock","custom_voice_seed":"You are Spock.","custom_voice_traits":{"sarcasm":3}}"#;
        let set: Settings = serde_json::from_str(raw).unwrap();
        assert_eq!(set.personality, Personality::Custom);
        assert_eq!(set.custom_voice, "Voice: dry.");
        assert_eq!(set.custom_voice_name, "Spock");
        assert_eq!(set.custom_voice_seed, "You are Spock.");
        assert_eq!(set.custom_voice_traits.sarcasm, 3);
        assert_eq!(set.custom_voice_traits.warmth, 5);
    }

    #[test]
    fn omitted_unit_system_stays_metric() {
        let raw = r#"{"personality":"default","mode":"full","languages":["de"]}"#;
        let set: Settings = serde_json::from_str(raw).unwrap();
        assert_eq!(set.unit_system, UnitSystem::Metric);
        assert_eq!(Settings::default().unit_system, UnitSystem::Metric);
    }

    #[test]
    fn omitted_languages_are_empty_not_de_en() {
        let raw = r#"{"personality":"default","mode":"full"}"#;
        let set: Settings = serde_json::from_str(raw).unwrap();
        assert!(set.languages.is_empty());
        assert!(Settings::default().languages.is_empty());
        assert!(set.refine_bands.is_empty());
    }

    #[test]
    fn missing_bands_with_refine_on_is_status_only() {
        let raw = r#"{"personality":"default","mode":"full","refine_speech":true}"#;
        let set: Settings = serde_json::from_str(raw).unwrap();
        assert!(set.refine_speech);
        assert_eq!(set.refine_bands, vec![RefineBand::Status]);
    }

    #[test]
    fn empty_bands_with_refine_on_stays_empty() {
        let raw = r#"{"personality":"default","mode":"full","refine_speech":true,"refine_bands":[]}"#;
        let set: Settings = serde_json::from_str(raw).unwrap();
        assert!(set.refine_speech);
        assert!(set.refine_bands.is_empty());
    }

    #[test]
    fn explicit_bands_roundtrip() {
        let raw = r#"{"personality":"default","mode":"full","refine_speech":true,"refine_bands":["status","command"]}"#;
        let set: Settings = serde_json::from_str(raw).unwrap();
        assert_eq!(set.refine_bands, vec![RefineBand::Status, RefineBand::Command]);
        let again: Settings = serde_json::from_str(&serde_json::to_string(&set).unwrap()).unwrap();
        assert_eq!(again.refine_bands, set.refine_bands);
    }
}
