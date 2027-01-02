//! Post-execute Assist speech. Interpolates pack templates from an HA snapshot.
//! Never called from `nlu::parse`. Personality prefix stays in Assist finish.
//! ASR boost prompts for external Whisper live here too (no STT engine in Klar).

mod asr_boost;
mod asr_boost_commands;
mod calendar_when;
mod dates;
mod generated;
mod render;
mod render_climate;
mod render_light;
mod render_media;
mod render_place;
mod render_status;
mod render_template;
mod render_weather;
mod render_window;
mod weather_i18n;

#[cfg(test)]
#[path = "frames_tests.rs"]
mod frames_tests;
#[cfg(test)]
#[path = "response_speech_tests.rs"]
mod response_speech_tests;

pub use asr_boost::{
    build_asr_boost, build_asr_boost_with_options, estimate_tokens, AsrBoostOptions, AsrBoostOut, AsrBoostTerm, ASR_BOOST_SCHEMA,
    DEFAULT_MAX_TOKENS, MAX_MAX_TOKENS,
};
pub use asr_boost_commands::{command_vocabulary_for_catalog, is_technical_noise_token};
pub use generated::ACTION_TEMPLATES;
pub use render::render_snapshot;
pub use render_template::{
    first_format_reply_rule, intent_matches_format_rule, render_snapshot_with_policies, render_snapshot_with_template,
    template_placeholders,
};
