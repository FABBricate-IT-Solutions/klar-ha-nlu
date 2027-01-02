//! Dual-Engine Lotse Conversational Onboarding (`POST /api/v2/onboarding/interview`).
//!
//! Provides a zero-LLM, sub-millisecond deterministic Rust interview state machine that inspects
//! the live Home Graph + Settings, understands natural German & English setup replies (even
//! multi-preference sentences like "deutsch, hell und jarvis"), and returns structured patches +
//! clickable quick-reply chips. When an LLM is configured, reports `dual_ready` so the UI can
//! layer Lotse AI conversation on top while keeping instant deterministic actions.

use crate::home::gaps::open_leftover;
use crate::home::overlay::load_overlay;
use crate::io::auth::{reads_allowed, writes_allowed};
use crate::io::state::AppState;
use crate::lang::catalog_for;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::net::SocketAddr;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v2/onboarding/interview", post(interview))
        .route("/api/v2/onboarding/auto-configure", post(auto_configure_endpoint))
}

#[derive(Debug, Default, Deserialize)]
pub struct InterviewIn {
    #[serde(default)]
    pub step: u8,
    #[serde(default)]
    pub locale: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct HomeSummary {
    pub areas: usize,
    pub entities: usize,
    pub leftover: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct InterviewChoice {
    pub id: String,
    pub label: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct InterviewPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm_risky_actions: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub personality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiet_ack: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refine_speech: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub llm_preset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stt_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_stt_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stt_accelerator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_llm_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apply_turbo: Option<bool>,
}

impl InterviewPatch {
    pub fn is_empty(&self) -> bool {
        self.locale.is_none()
            && self.theme.is_none()
            && self.unit_system.is_none()
            && self.confirm_risky_actions.is_none()
            && self.personality.is_none()
            && self.quiet_ack.is_none()
            && self.refine_speech.is_none()
            && self.mode.is_none()
            && self.llm_preset.is_none()
            && self.stt_mode.is_none()
            && self.local_stt_model.is_none()
            && self.stt_accelerator.is_none()
            && self.local_llm_model.is_none()
            && self.auto_profile.is_none()
            && self.apply_turbo.is_none()
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct InterviewOut {
    pub engine: &'static str,
    pub llm_configured: bool,
    pub home_summary: HomeSummary,
    pub reply: String,
    pub next_step: u8,
    pub complete: bool,
    pub choices: Vec<InterviewChoice>,
    pub patch: InterviewPatch,
}

async fn interview(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<InterviewIn>,
) -> Result<Json<InterviewOut>, StatusCode> {
    if !reads_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.message.chars().count() > 512 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let home_summary = {
        let graph = state.home.snapshot().await;
        let lang = if body.locale.trim().is_empty() { "en".to_string() } else { body.locale.trim().to_string() };
        let catalog = catalog_for(std::slice::from_ref(&lang));
        let dismissed = load_overlay(&state.data_dir).ui.dismissed;
        let open = open_leftover(&graph, &catalog, &dismissed).len();
        HomeSummary { areas: graph.areas.len(), entities: graph.entities.len(), leftover: open }
    };
    let llm_configured = state.llm.lock().await.is_some();
    Ok(Json(evaluate_interview(&body, home_summary, llm_configured)))
}

async fn auto_configure_endpoint(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let out = crate::io::trainer::auto_config::apply_auto_configure(&state, &body).await.map_err(|_| StatusCode::BAD_REQUEST)?;
    Ok(Json(out))
}

pub(crate) fn evaluate_interview(input: &InterviewIn, home: HomeSummary, llm_configured: bool) -> InterviewOut {
    let step = input.step.min(6);
    let raw = input.message.trim();
    let patch = extract_patch(raw, step);
    let is_de = resolve_german(&input.locale, patch.locale.as_deref());
    let engine = if llm_configured { "dual_ready" } else { "rust_deterministic" };

    if raw.is_empty() {
        return InterviewOut {
            engine,
            llm_configured,
            reply: step_prompt(step, is_de, &home, llm_configured),
            next_step: step,
            complete: false,
            choices: step_choices(step, is_de),
            home_summary: home,
            patch,
        };
    }

    let low = raw.to_ascii_lowercase();
    let wants_done = contains_any(&low, &["fertig", "done", "finish", "abschließen", "starten", "los geht", "ready"]);
    let wants_next = contains_any(&low, &["weiter", "next", "skip", "überspringen", "passt", "behalten", "keep"]);
    let wants_back = contains_any(&low, &["zurück", "back", "vorherige"]);

    if wants_done && (step >= 5 || patch.is_empty()) {
        let reply = if is_de {
            "Perfekt — deine Klar!-Konfiguration ist startklar! Ich übernehme deine Einstellungen und schließe das Onboarding ab."
        } else {
            "All set — your Klar! setup is ready to go! Applying your preferences and launching the console."
        };
        return InterviewOut {
            engine,
            llm_configured,
            home_summary: home,
            reply: reply.to_string(),
            next_step: 6,
            complete: true,
            choices: Vec::new(),
            patch,
        };
    }

    let next_step = if wants_back {
        step.saturating_sub(1)
    } else if !patch.is_empty() || wants_next {
        advance_step(step, &patch)
    } else {
        step
    };

    let reply = build_reply(is_de, step, next_step, &patch, &home, llm_configured, wants_next || wants_back);
    InterviewOut {
        engine,
        llm_configured,
        home_summary: home,
        reply,
        next_step,
        complete: false,
        choices: step_choices(next_step, is_de),
        patch,
    }
}

fn resolve_german(locale: &str, patched_locale: Option<&str>) -> bool {
    let tag = patched_locale.unwrap_or(locale).trim().to_ascii_lowercase();
    tag.starts_with("de")
}

fn advance_step(current: u8, patch: &InterviewPatch) -> u8 {
    if patch.llm_preset.as_deref() == Some("nlu_only") && current <= 2 {
        return 3;
    }
    (current + 1).min(6)
}

fn extract_patch(raw: &str, step: u8) -> InterviewPatch {
    let mut patch = InterviewPatch::default();
    if raw.is_empty() {
        return patch;
    }
    let low = raw.to_ascii_lowercase();

    // Locale
    if contains_any(&low, &["deutsch", "german", "auf deutsch"]) || low == "de" {
        patch.locale = Some("de".into());
    } else if contains_any(&low, &["english", "englisch", "in english"]) || low == "en" {
        patch.locale = Some("en".into());
    }

    // Automatic Lotse setup & Turbo profile triggers (parsed before theme so "auto-setup light" doesn't flip theme!)
    let is_auto_setup =
        contains_any(&low, &["auto-setup", "auto setup", "automatisch einrichten", "automatische einstellungen", "lotse auto"]);
    if is_auto_setup {
        patch.auto_profile = Some(if contains_any(&low, &["turbo", "schnell"]) {
            "turbo".into()
        } else if contains_any(&low, &["offline", "privat", "privacy", "lokal"]) {
            "privacy_local".into()
        } else if contains_word_any(&low, &["pi", "light", "sparsam"]) || contains_any(&low, &["low ram", "raspberry"]) {
            "low_ram".into()
        } else {
            "balanced".into()
        });
    }
    if contains_any(&low, &["turbo preset", "turbo-preset", "turbo aktivieren"]) {
        patch.apply_turbo = Some(true);
    }

    // Theme (whole-word matching for "hell"/"light" so "hello" or "auto-setup light" never flip theme!)
    if contains_word_any(&low, &["dark", "dunkel", "nachtmodus"]) {
        patch.theme = Some("dark".into());
    } else if !is_auto_setup && contains_word_any(&low, &["light", "hell", "tagmodus", "sand"]) {
        patch.theme = Some("light".into());
    }

    // Units
    if contains_any(&low, &["imperial", "fahrenheit", "°f"]) {
        patch.unit_system = Some("imperial".into());
    } else if contains_any(&low, &["metric", "metrisch", "celsius", "°c"]) {
        patch.unit_system = Some("metric".into());
    }

    // Risky confirmation
    if contains_any(&low, &["bestätigen aus", "ohne bestätigung", "no confirm", "confirm off", "skip confirm"]) {
        patch.confirm_risky_actions = Some(false);
    } else if contains_any(&low, &["bestätigen ein", "confirm on", "confirm risky"]) || contains_word_any(&low, &["sicher"]) {
        patch.confirm_risky_actions = Some(true);
    }

    // LLM preset / Built-in Rust LLM / NLU-only
    if contains_any(&low, &["nlu only", "nur nlu", "ohne llm", "no llm", "kein llm", "offline only", "nlu-only"]) {
        patch.llm_preset = Some("nlu_only".into());
    } else if contains_any(
        &low,
        &[
            "klar rust llm",
            "rust llm",
            "eingebautes llm",
            "built-in llm",
            "builtin llm",
            "smollm",
            "qwen3 0.6",
            "qwen3-0.6b",
            "qwen3 1.7",
            "qwen3-1.7b",
            "qwen2.5 0.5",
            "qwen2.5-0.5b",
            "qwen2.5 1.5",
            "qwen2.5-1.5b",
            "gemma4 e2b",
            "gemma 4 e2b",
            "gemma4-e2b",
            "gemma4 e4b",
            "gemma 4 e4b",
            "gemma4-e4b",
            "gemma e2b",
            "gemma e4b",
        ],
    ) {
        patch.llm_preset = Some("local".into());
        patch.local_llm_model = Some(if contains_any(&low, &["smollm", "360m"]) {
            "smollm2-360m-q4".into()
        } else if contains_any(&low, &["e4b"]) {
            "gemma4-e4b-q4".into()
        } else if contains_any(&low, &["e2b"]) {
            "gemma4-e2b-q4".into()
        } else if contains_any(&low, &["qwen2.5 0.5", "qwen2.5-0.5b", "0.5b"]) {
            "qwen2.5-0.5b-q4".into()
        } else if contains_any(&low, &["1.7b"]) {
            "qwen3-1.7b-q4".into()
        } else if contains_any(&low, &["1.5b"]) {
            "qwen2.5-1.5b-q4".into()
        } else {
            "qwen3-0.6b-q4".into()
        });
    } else if contains_any(&low, &["ollama", "gemma", "qwen"]) {
        patch.llm_preset = Some("ollama".into());
    } else if contains_any(&low, &["openai", "gpt-4o", "gpt-5"]) {
        patch.llm_preset = Some("openai".into());
    } else if contains_any(&low, &["gemini", "google"]) {
        patch.llm_preset = Some("google".into());
    } else if contains_any(&low, &["claude", "anthropic", "haiku"]) {
        patch.llm_preset = Some("anthropic".into());
    }

    // Personality
    for (needle, id) in [
        ("jarvis", "jarvis"),
        ("butler", "butler"),
        ("locker", "locker"),
        ("casual", "locker"),
        ("pirat", "pirat"),
        ("pirate", "pirat"),
        ("sarkast", "sarkastisch"),
        ("sarcas", "sarkastisch"),
        ("grantig", "grantig"),
        ("grumpy", "grantig"),
        ("party", "party"),
        ("hippie", "hippie"),
        ("gollum", "gollum"),
        ("fürsorg", "fuersorglich"),
        ("caring", "fuersorglich"),
        ("neutral", "default"),
        ("standard", "default"),
    ] {
        if low.contains(needle) {
            patch.personality = Some(id.into());
            break;
        }
    }
    if step == 4 && patch.personality.is_none() && low == "default" {
        patch.personality = Some("default".into());
    }

    // Klar Voice STT model & mode
    if contains_any(&low, &["extern", "external stt", "openai http", "wyoming stt"]) {
        patch.stt_mode = Some("openai_http".into());
    } else if contains_any(&low, &["parakeet"]) {
        patch.stt_mode = Some("local_onnx".into());
        patch.local_stt_model = Some("parakeet-tdt-0.6b-v3".into());
    } else if contains_any(&low, &["cohere"]) {
        patch.stt_mode = Some("local_onnx".into());
        patch.local_stt_model = Some("cohere-transcribe-03-2026".into());
    } else if contains_any(&low, &["whisper large", "whisper turbo", "large-v3", "v3 turbo"]) {
        patch.stt_mode = Some("local_onnx".into());
        patch.local_stt_model = Some("whisper-large-v3-turbo".into());
    } else if contains_any(&low, &["whisper base"]) {
        patch.stt_mode = Some("local_onnx".into());
        patch.local_stt_model = Some("whisper-base".into());
    } else if contains_any(&low, &["whisper small", "whisper", "lokales stt", "local stt", "local onnx"]) {
        patch.stt_mode = Some("local_onnx".into());
        patch.local_stt_model = Some("whisper-small".into());
    }

    // Klar Voice STT hardware accelerator
    if contains_any(&low, &["hybrid"]) {
        patch.stt_accelerator = Some("hybrid".into());
    } else if contains_any(&low, &["npu", "xdna", "openvino", "vitis"]) {
        patch.stt_accelerator = Some("npu".into());
    } else if contains_any(&low, &["gpu", "rocm", "migraphx", "cuda", "vulkan", "metal"]) {
        patch.stt_accelerator = Some("gpu".into());
    } else if contains_any(&low, &["cpu"]) {
        patch.stt_accelerator = Some("cpu".into());
    } else if step == 3 && contains_any(&low, &["auto"]) {
        patch.stt_accelerator = Some("auto".into());
    }

    // Quiet ack & Refine & Mode (whole-word match for "ton" so "button"/"monitor" never trigger quiet_ack!)
    if contains_word_any(&low, &["ton", "chime", "leise"]) || contains_any(&low, &["quiet ack", "kurzer ton"]) {
        patch.quiet_ack = Some(true);
    } else if contains_any(&low, &["immer sprechen", "always speak", "voice reply"]) {
        patch.quiet_ack = Some(false);
    }
    if contains_any(&low, &["veredeln ein", "refine on", "rewrite status"]) {
        patch.refine_speech = Some(true);
    } else if contains_any(&low, &["veredeln aus", "refine off", "no refine"]) {
        patch.refine_speech = Some(false);
    }
    if contains_any(&low, &["context only", "nur kontext", "kontext-modus"]) {
        patch.mode = Some("context_only".into());
    } else if contains_any(&low, &["full mode", "vollmodus", "vollbetrieb"]) {
        patch.mode = Some("full".into());
    }

    patch
}

fn contains_word_any(haystack: &str, words: &[&str]) -> bool {
    haystack.split(|c: char| !c.is_alphanumeric()).any(|tok| !tok.is_empty() && words.contains(&tok))
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

fn build_reply(
    is_de: bool,
    prev_step: u8,
    next_step: u8,
    patch: &InterviewPatch,
    home: &HomeSummary,
    llm_configured: bool,
    navigated: bool,
) -> String {
    let mut notes = Vec::new();
    if let Some(loc) = &patch.locale {
        notes.push(if loc == "de" { "Deutsch" } else { "English" }.to_string());
    }
    if let Some(theme) = &patch.theme {
        notes.push(
            match (theme.as_str(), is_de) {
                ("light", true) => "Helles Design",
                ("light", false) => "Light theme",
                (_, true) => "Dunkles Design",
                (_, false) => "Dark theme",
            }
            .to_string(),
        );
    }
    if let Some(unit) = &patch.unit_system {
        notes.push(if unit == "imperial" { "°F Imperial" } else { "°C Metric" }.to_string());
    }
    if let Some(preset) = &patch.llm_preset {
        notes.push(
            match (preset.as_str(), is_de) {
                ("local", true) => "Klar Rust LLM (Eingebaut · 0 Cloud · No-Think)",
                ("local", false) => "Klar Rust LLM (Built-in · 0 Cloud · No-Think)",
                ("nlu_only", true) => "NLU-Only (0 ms, komplett offline)",
                ("nlu_only", false) => "NLU-Only (0 ms, fully offline)",
                ("ollama", _) => "Ollama Fast Voice Preset (No-Thinking)",
                ("openai", _) => "OpenAI Fast Voice Preset (No-Thinking)",
                ("google", _) => "Google Gemini Flash Preset (No-Thinking)",
                ("anthropic", _) => "Anthropic Haiku Preset (No-Thinking)",
                _ => "LLM Preset",
            }
            .to_string(),
        );
    }
    if let Some(ref prof) = patch.auto_profile {
        notes.push(format!("Lotse Auto-Setup: {prof}"));
    }
    if patch.apply_turbo == Some(true) {
        notes.push("Turbo-Preset".into());
    }
    if let Some(p) = &patch.personality {
        notes.push(format!("{}: {p}", if is_de { "Persönlichkeit" } else { "Personality" }));
    }
    if let Some(m) = &patch.local_stt_model {
        notes.push(format!("Klar Voice STT: {m}"));
    } else if let Some(mode) = &patch.stt_mode {
        notes.push(
            if mode == "local_onnx" {
                if is_de {
                    "Klar Voice: Lokales ONNX STT"
                } else {
                    "Klar Voice: Local ONNX STT"
                }
            } else if is_de {
                "Klar Voice: Externer STT-Server"
            } else {
                "Klar Voice: External STT server"
            }
            .to_string(),
        );
    }
    if let Some(acc) = &patch.stt_accelerator {
        notes.push(format!("Hardware: {}", acc.to_uppercase()));
    }
    if let Some(q) = patch.quiet_ack {
        notes.push(
            if q {
                if is_de {
                    "Kurzer Bestätigungston"
                } else {
                    "Quiet chime ack"
                }
            } else if is_de {
                "Gesprochene Bestätigung"
            } else {
                "Spoken confirmation"
            }
            .to_string(),
        );
    }
    if let Some(r) = patch.refine_speech {
        notes.push(if r { "Speech Refine ON" } else { "Speech Refine OFF" }.to_string());
    }

    let next_q = step_prompt(next_step, is_de, home, llm_configured);
    if !notes.is_empty() {
        let ack = if is_de { format!("Übernommen: {}.", notes.join(" · ")) } else { format!("Applied: {}.", notes.join(" · ")) };
        if next_step != prev_step {
            format!("{ack}\n\n{next_q}")
        } else {
            ack
        }
    } else if navigated {
        next_q
    } else if is_de {
        format!("Verstanden — wähle eine Schnell-Option oder sag mir direkt z. B. „Deutsch, dunkel, °C, Butler“.\n\n{next_q}")
    } else {
        format!("Got it — tap a quick option or tell me directly e.g. \"English, dark, °C, Jarvis\".\n\n{next_q}")
    }
}

fn step_prompt(step: u8, is_de: bool, home: &HomeSummary, llm_configured: bool) -> String {
    match step {
        0 => {
            if is_de {
                format!(
                    "Hi, ich bin Lotse! Ich sehe {} Geräte in {} Räumen ({} noch offen). In welcher Sprache und welchem Design soll Klar! laufen?",
                    home.entities, home.areas, home.leftover
                )
            } else {
                format!(
                    "Hi, I’m Lotse! I see {} devices across {} rooms ({} still open). Which language and theme would you like?",
                    home.entities, home.areas, home.leftover
                )
            }
        }
        1 => {
            if is_de {
                "Welche Temperatureinheit nutzt dein Zuhause (°C oder °F) — und sollen sicherheitskritische Aktionen wie Schlösser bestätigt werden?"
                    .into()
            } else {
                "Which temperature unit does your home use (°C or °F) — and should risky actions like locks ask for confirmation?".into()
            }
        }
        2 => {
            if llm_configured {
                if is_de {
                    "Dein Fast Voice-LLM ist bereits verbunden (Dual-Engine aktiv). Du kannst es rechts testen oder direkt zur Stimme weitergehen."
                        .into()
                } else {
                    "Your Fast Voice-LLM is already connected (Dual-Engine active). You can probe it on the right or continue to Voice."
                        .into()
                }
            } else if is_de {
                "Smart-Home-Befehle laufen immer zuerst offline in der Rust-NLU (< 2 ms). Möchtest du komplett NLU-Only bleiben oder ein schnelles No-Thinking Voice-LLM für Smalltalk & Lotse verbinden?"
                    .into()
            } else {
                "Smart-home commands always run offline in the Rust NLU first (< 2 ms). Stay 100% NLU-Only, or attach a fast No-Thinking Voice-LLM for chat & Lotse?"
                    .into()
            }
        }
        3 => {
            if is_de {
                "Jetzt zu Klar Voice (Spracherkennung & Stimmerkennung): Soll Klar Sprache direkt lokal erkennen (Whisper, Parakeet TDT v3 oder Cohere) — und auf welcher Hardware (Auto, GPU, NPU, Hybrid, CPU)?"
                    .into()
            } else {
                "Now for Klar Voice (speech & speaker recognition): should Klar transcribe locally right here (Whisper, Parakeet TDT v3, or Cohere) — and on which hardware (Auto, GPU, NPU, Hybrid, CPU)?"
                    .into()
            }
        }
        4 => {
            if is_de {
                "Wie soll Klar! in Antworten klingen? Wähle eine Persönlichkeit (z. B. Neutral, Butler, Jarvis oder Locker).".into()
            } else {
                "How should Klar! sound in replies? Pick a personality (e.g. Neutral, Butler, Jarvis, or Casual).".into()
            }
        }
        5 => {
            if is_de {
                "Letzter Feinschliff: Lieber ein kurzer Bestätigungston bei einfachem Licht an/aus, oder soll Klar! immer sprechen?".into()
            } else {
                "Final polish: prefer a quiet chime for simple light on/off, or should Klar! always speak a reply?".into()
            }
        }
        _ => {
            if is_de {
                format!(
                    "Alles eingerichtet! Du hast {} offene Geräte, die du danach in House → Calibrate zuordnen kannst. Bereit zum Starten?",
                    home.leftover
                )
            } else {
                format!(
                    "Everything is configured! You have {} open devices ready to review in House → Calibrate. Ready to launch?",
                    home.leftover
                )
            }
        }
    }
}

fn choice(id: &str, label: &str, message: &str) -> InterviewChoice {
    InterviewChoice { id: id.into(), label: label.into(), message: message.into() }
}

fn step_choices(step: u8, is_de: bool) -> Vec<InterviewChoice> {
    match step {
        0 => {
            if is_de {
                vec![
                    choice("auto-setup", "✨ Lotse Auto-Setup (Empfohlen)", "Lotse Auto-Setup starten"),
                    choice("de-dark", "🇩🇪 Deutsch · Dunkel", "Deutsch und dunkel"),
                    choice("de-light", "🇩🇪 Deutsch · Hell", "Deutsch und hell"),
                    choice("en-dark", "🇺🇸 English · Dark", "English and dark"),
                ]
            } else {
                vec![
                    choice("auto-setup", "✨ Lotse Auto-Setup (Recommended)", "Start Lotse auto setup"),
                    choice("en-dark", "🇺🇸 English · Dark", "English and dark"),
                    choice("en-light", "🇺🇸 English · Light", "English and light"),
                    choice("de-dark", "🇩🇪 Deutsch · Dark", "Deutsch and dark"),
                ]
            }
        }
        1 => {
            if is_de {
                vec![
                    choice("metric-safe", "°C Metrisch + Sicherheits-Rückfrage", "°C metrisch und sicher"),
                    choice("imperial-safe", "°F Imperial + Sicherheits-Rückfrage", "°F imperial und sicher"),
                    choice("keep", "So belassen →", "weiter"),
                ]
            } else {
                vec![
                    choice("metric-safe", "°C Metric + Confirm risky", "metric and confirm risky"),
                    choice("imperial-safe", "°F Imperial + Confirm risky", "imperial and confirm risky"),
                    choice("keep", "Keep defaults →", "next"),
                ]
            }
        }
        2 => {
            if is_de {
                vec![
                    choice("klar-rust-llm", "🦀 Klar Rust LLM (Qwen3 0.6B · Lokal)", "Klar Rust LLM mit Qwen3 0.6B"),
                    choice("nlu-only", "⚡ NLU-Only (0 ms, offline)", "Nur NLU, kein LLM"),
                    choice("ollama", "🦙 Ollama lokal (Gemma 3 4B)", "Ollama einrichten"),
                    choice("google", "✨ Gemini 2.5 Flash (No-Think)", "Google Gemini"),
                ]
            } else {
                vec![
                    choice("klar-rust-llm", "🦀 Klar Rust LLM (Qwen3 0.6B · Built-in)", "Klar Rust LLM with Qwen3 0.6B"),
                    choice("nlu-only", "⚡ NLU-Only (0 ms, offline)", "NLU only, no LLM"),
                    choice("ollama", "🦙 Local Ollama (Gemma 3 4B)", "Setup Ollama"),
                    choice("google", "✨ Gemini 2.5 Flash (No-Think)", "Google Gemini"),
                ]
            }
        }
        3 => {
            if is_de {
                vec![
                    choice("voice-turbo", "⚡ Turbo-Preset aktivieren", "Turbo-Preset aktivieren"),
                    choice("stt-whisper-auto", "🎙️ Whisper Small (Auto)", "Whisper Small lokal auf Auto"),
                    choice("stt-parakeet-gpu", "🚀 Parakeet TDT v3 (GPU)", "Parakeet auf GPU"),
                    choice("stt-external", "🌐 Externer STT-Server", "Externer STT Server"),
                ]
            } else {
                vec![
                    choice("voice-turbo", "⚡ Activate Turbo Preset", "Activate Turbo Preset"),
                    choice("stt-whisper-auto", "🎙️ Whisper Small (Auto)", "Whisper Small local on Auto"),
                    choice("stt-parakeet-gpu", "🚀 Parakeet TDT v3 (GPU)", "Parakeet on GPU"),
                    choice("stt-external", "🌐 External STT Server", "External STT server"),
                ]
            }
        }
        4 => {
            if is_de {
                vec![
                    choice("default", "Neutral (Standard)", "Standard Stimme"),
                    choice("butler", "🎩 Butler", "Butler"),
                    choice("jarvis", "🤖 Jarvis", "Jarvis"),
                    choice("locker", "😎 Locker", "Locker"),
                ]
            } else {
                vec![
                    choice("default", "Neutral (Default)", "default"),
                    choice("butler", "🎩 Butler", "Butler"),
                    choice("jarvis", "🤖 Jarvis", "Jarvis"),
                    choice("locker", "😎 Casual", "Casual"),
                ]
            }
        }
        5 => {
            if is_de {
                vec![
                    choice("quiet-on", "🔔 Kurzer Ton bei Licht an/aus", "Kurzer Ton"),
                    choice("quiet-off", "🗣️ Immer sprechen", "Immer sprechen"),
                    choice("skip", "Weiter →", "weiter"),
                ]
            } else {
                vec![
                    choice("quiet-on", "🔔 Quiet chime for lights", "Quiet ack"),
                    choice("quiet-off", "🗣️ Always speak reply", "Always speak"),
                    choice("skip", "Continue →", "next"),
                ]
            }
        }
        _ => {
            if is_de {
                vec![choice("done", "🚀 Fertig & Klar! starten", "Fertig"), choice("back", "← Zurück", "Zurück")]
            } else {
                vec![choice("done", "🚀 Finish & Launch Klar!", "Done"), choice("back", "← Back", "Back")]
            }
        }
    }
}

#[cfg(test)]
#[path = "onboarding_tests.rs"]
mod tests;
