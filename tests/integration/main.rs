//! Consolidated integration test crate.
//!
//! Keeping these modules in a single Cargo integration-test binary avoids compiling and linking
//! ~80 standalone static binaries (and recompiling `common` / `state_support` dozens of times).
//! Every `#[test]` still runs individually and in parallel under `cargo nextest`.

#[path = "../common/mod.rs"]
mod common;
#[path = "../state_support/mod.rs"]
mod state_support;
#[path = "../voice_suite_support/mod.rs"]
mod voice_suite_support;

mod asr_boost_eval;
mod asr_robustness;
mod assist_context;
mod assist_pack_data;
mod bilingual;
mod calendar;
mod clauses_lists_followups;
mod climate_beside_lights;
mod command_mood;
mod compound_commands;
mod confirm_state;
mod contract;
mod datetime_calendar;
mod dutch;
mod entity_linking;
mod eval;
mod everyday_commands;
mod exceptions;
mod explain_trace;
mod false_status_session;
mod floors;
mod french_everyday;
mod french_two_clause;
mod german;
mod german_except;
mod german_tags;
mod german_timer;
mod govern_seed;
mod household_phrases;
mod lang_overlay_api;
mod language;
mod language_gold;
mod language_tiers;
mod lifecycle;
mod lists;
mod llm_key_host;
mod locale_capabilities;
mod locale_colors;
mod match_overlay;
mod media_commands;
mod migrate;
mod missing_commands_coverage;
mod multiword_areas;
mod music_assistant;
mod must_not_act;
mod named_devices;
mod no_guessing;
mod normalize_roundtrip;
mod number_roundtrip;
mod number_words;
mod overlay;
mod overlay_store;
mod passthrough_heldout;
mod policy;
mod policy_rules;
mod privacy;
mod quantity_lexer;
mod reach_and_risk;
mod real_undo;
mod regional_overlays;
mod reminders;
mod repeated_verb_clauses;
mod replies;
mod restore_safety;
mod room_status_speech;
mod safety_and_followups;
mod safety_gate;
mod script_utterances;
mod semantic;
mod sensor_queries;
mod shared_room_floors;
mod switch_and_lock_langs;
mod timer_cancel;
mod umlaut_areas;
mod window_routing;
mod windows;
mod wohnung_combos;
mod wohnung_en;
mod wohnung_live;
