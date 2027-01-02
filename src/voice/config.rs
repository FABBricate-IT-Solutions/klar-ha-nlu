//! Configuration and persistent runtime settings for Klar Voice inside Klar NLU.

use crate::voice::accel::SttAccelerator;
use crate::voice::tts::TtsEngineKind;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const SAMPLE_RATE: u32 = 16_000;
pub const FRAME_SAMPLES: usize = 512; // 32 ms at 16 kHz (Silero VAD native frame)
pub const VAD_FILENAME: &str = "silero_vad.onnx";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpeakerModelKey {
    Accurate,
    Light,
}

impl SpeakerModelKey {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accurate => "accurate",
            Self::Light => "light",
        }
    }

    pub fn spec(self) -> SpeakerModelSpec {
        match self {
            Self::Accurate => SpeakerModelSpec {
                key: Self::Accurate,
                label: "Accurate (ReDimNet2 B3 Multilingual)",
                filename: "redimnet2_b3_multi.onnx",
                license: "MIT",
                embedding_dim: 192,
                default_threshold: 0.50,
                default_other_threshold: 0.29,
                check_cadence_s: 0.20,
            },
            Self::Light => SpeakerModelSpec {
                key: Self::Light,
                label: "Light (ReDimNet2 B1)",
                filename: "redimnet2_b1.onnx",
                license: "MIT",
                embedding_dim: 192,
                default_threshold: 0.40,
                default_other_threshold: 0.26,
                check_cadence_s: 0.40,
            },
        }
    }
}

pub const SPEAKER_MODELS: &[SpeakerModelKey] = &[SpeakerModelKey::Accurate, SpeakerModelKey::Light];

#[derive(Debug, Clone, Copy)]
pub struct SpeakerModelSpec {
    pub key: SpeakerModelKey,
    pub label: &'static str,
    pub filename: &'static str,
    pub license: &'static str,
    pub embedding_dim: usize,
    pub default_threshold: f32,
    pub default_other_threshold: f32,
    pub check_cadence_s: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EosMode {
    Turbo,
    UltraFast,
    Fast,
    #[default]
    Default,
    Relaxed,
}

impl EosMode {
    pub fn silence_seconds(self) -> f32 {
        match self {
            Self::Turbo => 0.14,
            Self::UltraFast => 0.22,
            Self::Fast => 0.35,
            Self::Default => 0.55,
            Self::Relaxed => 1.15,
        }
    }

    pub fn min_speech_seconds(self) -> f32 {
        match self {
            Self::Turbo => 0.32,
            Self::UltraFast => 0.40,
            Self::Fast => 0.48,
            Self::Default => 0.55,
            Self::Relaxed => 0.60,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RejectFeedbackMode {
    #[default]
    Off,
    Sound,
    Speech,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UpstreamMode {
    LocalOnnx,
    #[default]
    OpenaiHttp,
    AudiocppLive,
    Wyoming,
    HaStt,
}

pub fn detect_default_model() -> SpeakerModelKey {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    if cfg!(target_arch = "x86_64") && cores > 4 {
        return SpeakerModelKey::Accurate;
    }
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) || cores >= 8 {
        return SpeakerModelKey::Accurate;
    }
    SpeakerModelKey::Light
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceSettings {
    pub speaker_model: String, // "auto" | "accurate" | "light"
    pub recognition_threshold_accurate: f32,
    pub recognition_threshold_light: f32,
    pub other_voice_threshold_accurate: f32,
    pub other_voice_threshold_light: f32,
    pub finished_speaking: EosMode,
    pub take_short_answers: bool,
    pub trailing_silence_s: f32,
    pub spectral_denoise: bool,
    pub voice_isolation: bool,
    pub max_session_s: f32,
    pub max_stored_sessions: usize,
    /// Days to keep recorded Voice sessions (`0` = keep until `max_stored_sessions`).
    pub session_retention_days: u32,
    pub publish_ha_sensors: bool,
    pub reject_feedback: RejectFeedbackMode,
    pub authz_reject_feedback: RejectFeedbackMode,
    pub reject_sound_url: String,
    pub auto_asr_boost: bool,
    pub ha_url: String,
    pub ha_token: String,
    pub stt_upstream_mode: UpstreamMode,
    pub local_stt_model: String,
    pub stt_accelerator: SttAccelerator,
    pub stt_upstream_url: String,
    pub stt_upstream_model: String,
    pub stt_upstream_api_key: String,
    pub stt_upstream_wyoming_host: String,
    pub stt_upstream_wyoming_port: u16,
    pub stt_upstream_ha_entity: String,
    pub stt_prompt: String,
    pub stt_prompt_file: String,
    pub default_language: String,
    pub auto_stt_repair: bool,
    pub asr_boost_full_commands: bool,
    pub tts_engine: TtsEngineKind,
    pub tts_accelerator: SttAccelerator,
    pub llm_accelerator: SttAccelerator,
    pub tts_upstream_url: String,
    pub tts_qwen_url: String,
    pub tts_qwen_model: String,
    pub tts_kokoro_dir: String,
    pub tts_model: String,
    pub tts_voice: String,
    pub tts_api_key: String,
    pub tts_speed: f32,
    pub tts_streaming: bool,
    pub tts_cache_enabled: bool,
    pub tts_cache_max_entries: usize,
    pub tts_cache_max_mb: usize,
    /// Seconds before cached TTS replies expire (`0` = keep until LRU eviction).
    pub tts_cache_ttl_s: u64,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            speaker_model: "auto".to_string(),
            recognition_threshold_accurate: 0.50,
            recognition_threshold_light: 0.40,
            other_voice_threshold_accurate: 0.29,
            other_voice_threshold_light: 0.26,
            finished_speaking: EosMode::Default,
            take_short_answers: true,
            trailing_silence_s: 0.15,
            spectral_denoise: true,
            voice_isolation: true,
            max_session_s: 30.0,
            max_stored_sessions: 200,
            session_retention_days: 14,
            publish_ha_sensors: true,
            reject_feedback: RejectFeedbackMode::Off,
            authz_reject_feedback: RejectFeedbackMode::Off,
            reject_sound_url: String::new(),
            auto_asr_boost: true,
            ha_url: String::new(),
            ha_token: String::new(),
            stt_upstream_mode: UpstreamMode::OpenaiHttp,
            local_stt_model: "whisper-small".to_string(),
            stt_accelerator: SttAccelerator::Auto,
            stt_upstream_url: "http://127.0.0.1:8092/v1".to_string(),
            stt_upstream_model: "cohere-transcribe-nano".to_string(),
            stt_upstream_api_key: String::new(),
            stt_upstream_wyoming_host: "127.0.0.1".to_string(),
            stt_upstream_wyoming_port: 10300,
            stt_upstream_ha_entity: String::new(),
            stt_prompt: String::new(),
            stt_prompt_file: String::new(),
            default_language: "de".to_string(),
            auto_stt_repair: true,
            asr_boost_full_commands: true,
            tts_engine: TtsEngineKind::Auto,
            tts_accelerator: SttAccelerator::Auto,
            llm_accelerator: SttAccelerator::Auto,
            tts_upstream_url: "http://127.0.0.1:8092/v1".to_string(),
            tts_qwen_url: String::new(),
            tts_qwen_model: "qwentts".to_string(),
            tts_kokoro_dir: String::new(),
            tts_model: "neutts-mini".to_string(),
            tts_voice: "felix".to_string(),
            tts_api_key: String::new(),
            tts_speed: 1.05,
            tts_streaming: true,
            tts_cache_enabled: true,
            tts_cache_max_entries: 128,
            tts_cache_max_mb: 32,
            tts_cache_ttl_s: 0,
        }
    }
}

impl VoiceSettings {
    pub fn from_env_defaults() -> Self {
        let mut s = Self::default();
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        if let Some(v) = env("KLAR_VOICE_SPEAKER_MODEL") {
            s.speaker_model = v;
        }
        if let Some(v) = env("HA_URL") {
            s.ha_url = v;
        }
        if let Some(v) = env("HA_TOKEN") {
            s.ha_token = v;
        }
        if let Some(v) = env("STT_UPSTREAM_MODE") {
            s.stt_upstream_mode = match v.to_lowercase().as_str() {
                "local_onnx" | "local" | "onnx" => UpstreamMode::LocalOnnx,
                "audiocpp_live" => UpstreamMode::AudiocppLive,
                "wyoming" => UpstreamMode::Wyoming,
                "ha_stt" | "ha" | "home_assistant" => UpstreamMode::HaStt,
                _ => UpstreamMode::OpenaiHttp,
            };
        }
        if let Some(v) = env("STT_UPSTREAM_HA_ENTITY") {
            s.stt_upstream_ha_entity = v;
        }
        if let Some(v) = env("KLAR_VOICE_LOCAL_STT_MODEL") {
            s.local_stt_model = v;
        }
        if let Some(v) = env("KLAR_VOICE_STT_ACCELERATOR") {
            if let Some(acc) = SttAccelerator::from_str_loose(&v) {
                s.stt_accelerator = acc;
            }
        }
        if let Some(v) = env("STT_UPSTREAM_URL") {
            s.stt_upstream_url = v;
        }
        if let Some(v) = env("STT_UPSTREAM_MODEL") {
            s.stt_upstream_model = v;
        }
        if let Some(v) = env("STT_UPSTREAM_API_KEY") {
            s.stt_upstream_api_key = v;
        }
        if let Some(v) = env("STT_UPSTREAM_PROMPT_FILE") {
            s.stt_prompt_file = v;
        }
        if let Some(v) = env("KLAR_VOICE_LANGUAGES") {
            if let Some(first) = v.split(',').map(str::trim).find(|x| !x.is_empty()) {
                s.default_language = first.to_string();
            }
        }
        if let Some(v) = env("KLAR_TTS_ENGINE").and_then(|raw| TtsEngineKind::from_str_loose(&raw)) {
            s.tts_engine = v;
        }
        if let Some(v) = env("KLAR_TTS_ACCELERATOR").and_then(|raw| SttAccelerator::from_str_loose(&raw)) {
            s.tts_accelerator = v;
        }
        if let Some(v) = env("KLAR_LLM_ACCELERATOR").and_then(|raw| SttAccelerator::from_str_loose(&raw)) {
            s.llm_accelerator = v;
        }
        if let Some(v) = env("TTS_UPSTREAM_URL") {
            s.tts_upstream_url = v;
        }
        if let Some(v) = env("TTS_QWEN_URL") {
            s.tts_qwen_url = v;
        }
        if let Some(v) = env("TTS_KOKORO_DIR") {
            s.tts_kokoro_dir = v;
        }
        if let Some(v) = env("TTS_VOICE") {
            s.tts_voice = v;
        }
        s
    }

    pub fn redacted(&self) -> VoiceSettingsPublic {
        let mut copy = self.clone();
        let ha_token_set = !copy.ha_token.trim().is_empty();
        let stt_upstream_api_key_set = !copy.stt_upstream_api_key.trim().is_empty();
        let tts_api_key_set = !copy.tts_api_key.trim().is_empty();
        copy.ha_token.clear();
        copy.stt_upstream_api_key.clear();
        copy.tts_api_key.clear();
        VoiceSettingsPublic { settings: copy, ha_token_set, stt_upstream_api_key_set, tts_api_key_set }
    }

    pub fn resolved_model_key(&self) -> SpeakerModelKey {
        match self.speaker_model.as_str() {
            "accurate" => SpeakerModelKey::Accurate,
            "light" => SpeakerModelKey::Light,
            _ => detect_default_model(),
        }
    }

    pub fn recognition_threshold(&self, key: SpeakerModelKey) -> f32 {
        match key {
            SpeakerModelKey::Accurate => self.recognition_threshold_accurate,
            SpeakerModelKey::Light => self.recognition_threshold_light,
        }
    }

    pub fn other_voice_threshold(&self, key: SpeakerModelKey) -> f32 {
        match key {
            SpeakerModelKey::Accurate => self.other_voice_threshold_accurate,
            SpeakerModelKey::Light => self.other_voice_threshold_light,
        }
    }

    pub fn eos_silence_s(&self) -> f32 {
        self.finished_speaking.silence_seconds()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceSettingsPublic {
    #[serde(flatten)]
    pub settings: VoiceSettings,
    pub ha_token_set: bool,
    pub stt_upstream_api_key_set: bool,
    pub tts_api_key_set: bool,
}

#[derive(Debug, Default, Deserialize)]
pub struct VoiceSettingsPatch {
    pub speaker_model: Option<String>,
    pub recognition_threshold_accurate: Option<f32>,
    pub recognition_threshold_light: Option<f32>,
    pub other_voice_threshold_accurate: Option<f32>,
    pub other_voice_threshold_light: Option<f32>,
    pub finished_speaking: Option<EosMode>,
    pub take_short_answers: Option<bool>,
    pub trailing_silence_s: Option<f32>,
    pub spectral_denoise: Option<bool>,
    pub voice_isolation: Option<bool>,
    pub max_session_s: Option<f32>,
    pub max_stored_sessions: Option<usize>,
    pub session_retention_days: Option<u32>,
    pub publish_ha_sensors: Option<bool>,
    pub reject_feedback: Option<RejectFeedbackMode>,
    pub authz_reject_feedback: Option<RejectFeedbackMode>,
    pub reject_sound_url: Option<String>,
    pub auto_asr_boost: Option<bool>,
    pub ha_url: Option<String>,
    pub ha_token: Option<String>,
    pub stt_upstream_mode: Option<UpstreamMode>,
    pub local_stt_model: Option<String>,
    pub stt_accelerator: Option<SttAccelerator>,
    pub stt_upstream_url: Option<String>,
    pub stt_upstream_model: Option<String>,
    pub stt_upstream_api_key: Option<String>,
    pub stt_upstream_wyoming_host: Option<String>,
    pub stt_upstream_wyoming_port: Option<u16>,
    pub stt_upstream_ha_entity: Option<String>,
    pub stt_prompt: Option<String>,
    pub stt_prompt_file: Option<String>,
    pub default_language: Option<String>,
    pub auto_stt_repair: Option<bool>,
    pub asr_boost_full_commands: Option<bool>,
    pub tts_engine: Option<TtsEngineKind>,
    pub tts_accelerator: Option<SttAccelerator>,
    pub llm_accelerator: Option<SttAccelerator>,
    pub tts_upstream_url: Option<String>,
    pub tts_qwen_url: Option<String>,
    pub tts_qwen_model: Option<String>,
    pub tts_kokoro_dir: Option<String>,
    pub tts_model: Option<String>,
    pub tts_voice: Option<String>,
    pub tts_api_key: Option<String>,
    pub tts_speed: Option<f32>,
    pub tts_streaming: Option<bool>,
    pub tts_cache_enabled: Option<bool>,
    pub tts_cache_max_entries: Option<usize>,
    pub tts_cache_max_mb: Option<usize>,
    pub tts_cache_ttl_s: Option<u64>,
}

const MAX_PROMPT_FILE_BYTES: usize = 16 * 1024;

fn valid_http_url(url: &str) -> bool {
    url.is_empty() || url.starts_with("http://") || url.starts_with("https://")
}

pub fn is_klar_voice_stt_entity(entity_id: &str, friendly_name: Option<&str>) -> bool {
    let lower = entity_id.trim().to_ascii_lowercase();
    if lower == "stt.klar_voice" || lower.starts_with("stt.klar_voice_") {
        return true;
    }
    if let Some(name) = friendly_name {
        let n = name.trim().to_ascii_lowercase();
        if n == "klar-voice" || n == "klar voice" {
            return true;
        }
    }
    false
}

pub fn validate_ha_stt_entity(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if !trimmed.starts_with("stt.") || trimmed.len() <= 4 {
        return Err("stt_upstream_ha_entity must be a Home Assistant stt.* entity_id".to_string());
    }
    if !trimmed.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-')) {
        return Err("stt_upstream_ha_entity contains invalid characters".to_string());
    }
    if is_klar_voice_stt_entity(trimmed, None) {
        return Err("cannot select Klar Voice's own STT entity (would create a loop)".to_string());
    }
    Ok(trimmed.to_string())
}

fn validate_prompt_file_patch(voice_dir: &Path, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let p = Path::new(trimmed);
    if p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err("stt_prompt_file must not contain '..'".to_string());
    }
    if p.is_absolute() {
        let canonical_dir = fs::canonicalize(voice_dir).unwrap_or_else(|_| voice_dir.to_path_buf());
        if !p.starts_with(&canonical_dir) && !p.starts_with(voice_dir) {
            return Err("stt_prompt_file must reside inside the Klar Voice data directory".to_string());
        }
    }
    Ok(trimmed.to_string())
}

#[cfg(unix)]
fn write_private_file(path: &Path, content: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path).map_err(|e| e.to_string())?;
    f.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
    let mut perms = f.metadata().map_err(|e| e.to_string())?.permissions();
    perms.set_mode(0o600);
    let _ = fs::set_permissions(path, perms);
    Ok(())
}

#[cfg(not(unix))]
fn write_private_file(path: &Path, content: &str) -> Result<(), String> {
    fs::write(path, content).map_err(|e| e.to_string())
}

#[cfg(unix)]
fn tighten_private_mode(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        if perms.mode() & 0o777 != 0o600 {
            perms.set_mode(0o600);
            let _ = fs::set_permissions(path, perms);
        }
    }
}

#[cfg(not(unix))]
fn tighten_private_mode(_path: &Path) {}

pub struct VoiceSettingsStore {
    voice_dir: PathBuf,
    path: PathBuf,
    inner: RwLock<VoiceSettings>,
}

impl VoiceSettingsStore {
    pub fn load(voice_dir: &Path) -> Self {
        let _ = fs::create_dir_all(voice_dir);
        let path = voice_dir.join("settings.json");
        if path.is_file() {
            tighten_private_mode(&path);
        }
        let defaults = VoiceSettings::from_env_defaults();
        let loaded = fs::read_to_string(&path).ok().and_then(|txt| serde_json::from_str::<VoiceSettings>(&txt).ok()).unwrap_or(defaults);
        Self { voice_dir: voice_dir.to_path_buf(), path, inner: RwLock::new(loaded) }
    }

    pub fn get(&self) -> VoiceSettings {
        self.inner.read().clone()
    }

    pub fn update(&self, patch: VoiceSettingsPatch) -> Result<VoiceSettings, String> {
        let mut guard = self.inner.write();
        if let Some(m) = patch.speaker_model {
            if !matches!(m.as_str(), "auto" | "accurate" | "light") {
                return Err("speaker_model must be auto, accurate, or light".to_string());
            }
            guard.speaker_model = m;
        }
        if let Some(v) = patch.recognition_threshold_accurate {
            if !v.is_finite() {
                return Err("recognition_threshold_accurate must be a finite number".to_string());
            }
            guard.recognition_threshold_accurate = v.clamp(0.10, 0.95);
        }
        if let Some(v) = patch.recognition_threshold_light {
            if !v.is_finite() {
                return Err("recognition_threshold_light must be a finite number".to_string());
            }
            guard.recognition_threshold_light = v.clamp(0.10, 0.95);
        }
        if let Some(v) = patch.other_voice_threshold_accurate {
            if !v.is_finite() {
                return Err("other_voice_threshold_accurate must be a finite number".to_string());
            }
            guard.other_voice_threshold_accurate = v.clamp(0.05, 0.85);
        }
        if let Some(v) = patch.other_voice_threshold_light {
            if !v.is_finite() {
                return Err("other_voice_threshold_light must be a finite number".to_string());
            }
            guard.other_voice_threshold_light = v.clamp(0.05, 0.85);
        }
        if let Some(v) = patch.finished_speaking {
            guard.finished_speaking = v;
        }
        if let Some(v) = patch.take_short_answers {
            guard.take_short_answers = v;
        }
        if let Some(v) = patch.trailing_silence_s {
            if !v.is_finite() {
                return Err("trailing_silence_s must be a finite number".to_string());
            }
            guard.trailing_silence_s = v.clamp(0.0, 1.5);
        }
        if let Some(v) = patch.spectral_denoise {
            guard.spectral_denoise = v;
        }
        if let Some(v) = patch.voice_isolation {
            guard.voice_isolation = v;
        }
        if let Some(v) = patch.max_session_s {
            if !v.is_finite() {
                return Err("max_session_s must be a finite number".to_string());
            }
            guard.max_session_s = v.clamp(5.0, 120.0);
        }
        if let Some(v) = patch.max_stored_sessions {
            guard.max_stored_sessions = v.clamp(0, 2000);
        }
        if let Some(v) = patch.session_retention_days {
            guard.session_retention_days = v.clamp(0, 3650);
        }
        if let Some(v) = patch.publish_ha_sensors {
            guard.publish_ha_sensors = v;
        }
        if let Some(v) = patch.reject_feedback {
            guard.reject_feedback = v;
        }
        if let Some(v) = patch.authz_reject_feedback {
            guard.authz_reject_feedback = v;
        }
        if let Some(v) = patch.reject_sound_url {
            let trimmed = v.trim();
            if !crate::voice::feedback::valid_sound_url(trimmed) {
                return Err("reject_sound_url must start with http://, https://, media-source://, or /".to_string());
            }
            guard.reject_sound_url = trimmed.to_string();
        }
        if let Some(v) = patch.auto_asr_boost {
            guard.auto_asr_boost = v;
        }
        if let Some(v) = patch.ha_url {
            let trimmed = v.trim();
            if !valid_http_url(trimmed) {
                return Err("ha_url must start with http:// or https://".to_string());
            }
            guard.ha_url = trimmed.to_string();
        }
        if let Some(v) = patch.ha_token {
            if !v.trim().is_empty() {
                guard.ha_token = v.trim().to_string();
            }
        }
        if let Some(v) = patch.stt_upstream_mode {
            guard.stt_upstream_mode = v;
        }
        if let Some(v) = patch.local_stt_model {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                guard.local_stt_model = trimmed.to_string();
            }
        }
        if let Some(v) = patch.stt_accelerator {
            guard.stt_accelerator = v;
        }
        if let Some(v) = patch.stt_upstream_url {
            let trimmed = v.trim();
            if !valid_http_url(trimmed) {
                return Err("stt_upstream_url must start with http:// or https://".to_string());
            }
            guard.stt_upstream_url = trimmed.to_string();
        }
        if let Some(v) = patch.stt_upstream_model {
            guard.stt_upstream_model = v.trim().to_string();
        }
        if let Some(v) = patch.stt_upstream_api_key {
            if !v.trim().is_empty() {
                guard.stt_upstream_api_key = v.trim().to_string();
            }
        }
        if let Some(v) = patch.stt_upstream_wyoming_host {
            guard.stt_upstream_wyoming_host = v.trim().to_string();
        }
        if let Some(v) = patch.stt_upstream_wyoming_port {
            if v == 0 {
                return Err("stt_upstream_wyoming_port must be 1..=65535".to_string());
            }
            guard.stt_upstream_wyoming_port = v;
        }
        if let Some(v) = patch.stt_upstream_ha_entity {
            guard.stt_upstream_ha_entity = validate_ha_stt_entity(&v)?;
        }
        if let Some(v) = patch.stt_prompt {
            guard.stt_prompt = v;
        }
        if let Some(v) = patch.stt_prompt_file {
            guard.stt_prompt_file = validate_prompt_file_patch(&self.voice_dir, &v)?;
        }
        if let Some(v) = patch.default_language {
            guard.default_language = v.trim().to_string();
        }
        if let Some(v) = patch.auto_stt_repair {
            guard.auto_stt_repair = v;
        }
        if let Some(v) = patch.asr_boost_full_commands {
            guard.asr_boost_full_commands = v;
        }
        if let Some(v) = patch.tts_engine {
            guard.tts_engine = v;
        }
        if let Some(v) = patch.tts_accelerator {
            guard.tts_accelerator = v;
        }
        if let Some(v) = patch.llm_accelerator {
            guard.llm_accelerator = v;
        }
        if let Some(v) = patch.tts_upstream_url {
            let trimmed = v.trim();
            if !valid_http_url(trimmed) {
                return Err("tts_upstream_url must start with http:// or https://".to_string());
            }
            guard.tts_upstream_url = trimmed.to_string();
        }
        if let Some(v) = patch.tts_qwen_url {
            let trimmed = v.trim();
            if !valid_http_url(trimmed) {
                return Err("tts_qwen_url must start with http:// or https://".to_string());
            }
            guard.tts_qwen_url = trimmed.to_string();
        }
        if let Some(v) = patch.tts_qwen_model {
            if !v.trim().is_empty() {
                guard.tts_qwen_model = v.trim().to_string();
            }
        }
        if let Some(v) = patch.tts_kokoro_dir {
            guard.tts_kokoro_dir = v.trim().to_string();
        }
        if let Some(v) = patch.tts_model {
            guard.tts_model = v.trim().to_string();
        }
        if let Some(v) = patch.tts_voice {
            guard.tts_voice = v.trim().to_string();
        }
        if let Some(v) = patch.tts_api_key {
            if !v.trim().is_empty() {
                guard.tts_api_key = v.trim().to_string();
            }
        }
        if let Some(v) = patch.tts_speed {
            if !v.is_finite() {
                return Err("tts_speed must be a finite number".to_string());
            }
            guard.tts_speed = v.clamp(0.5, 2.0);
        }
        if let Some(v) = patch.tts_streaming {
            guard.tts_streaming = v;
        }
        if let Some(v) = patch.tts_cache_enabled {
            guard.tts_cache_enabled = v;
        }
        if let Some(v) = patch.tts_cache_max_entries {
            guard.tts_cache_max_entries = v.clamp(16, 2048);
        }
        if let Some(v) = patch.tts_cache_max_mb {
            guard.tts_cache_max_mb = v.clamp(4, 512);
        }
        if let Some(v) = patch.tts_cache_ttl_s {
            guard.tts_cache_ttl_s = v.min(604_800);
        }

        let json = serde_json::to_string_pretty(&*guard).map_err(|e| e.to_string())?;
        let tmp = self.path.with_extension("json.part");
        write_private_file(&tmp, &json)?;
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())?;
        Ok(guard.clone())
    }

    pub fn resolve_stt_prompt(&self, nlu_asr_boost: Option<&str>) -> String {
        let s = self.get();
        let mut parts: Vec<String> = Vec::new();
        if !s.stt_prompt_file.is_empty() {
            let p = Path::new(&s.stt_prompt_file);
            let resolved = if p.is_absolute() { p.to_path_buf() } else { self.voice_dir.join(p) };
            if let Ok(meta) = fs::metadata(&resolved) {
                if meta.is_file() && meta.len() <= MAX_PROMPT_FILE_BYTES as u64 {
                    if let Ok(text) = fs::read_to_string(&resolved) {
                        let trimmed = text.trim();
                        if !trimmed.is_empty() {
                            parts.push(trimmed.to_string());
                        }
                    }
                }
            }
        }
        if !s.stt_prompt.trim().is_empty() {
            parts.push(s.stt_prompt.trim().to_string());
        }
        if s.auto_asr_boost {
            if let Some(boost) = nlu_asr_boost.map(str::trim).filter(|b| !b.is_empty()) {
                parts.push(boost.to_string());
            }
        }
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eos_mode_fast_serializes_and_uses_350ms_silence() {
        assert!((EosMode::Turbo.silence_seconds() - 0.14).abs() < 1e-6);
        assert!((EosMode::Turbo.min_speech_seconds() - 0.32).abs() < 1e-6);
        assert_eq!(serde_json::to_string(&EosMode::Turbo).unwrap(), "\"turbo\"");
        assert_eq!(serde_json::from_str::<EosMode>("\"turbo\"").unwrap(), EosMode::Turbo);
        assert!((EosMode::Fast.silence_seconds() - 0.35).abs() < 1e-6);
        assert_eq!(serde_json::to_string(&EosMode::Fast).unwrap(), "\"fast\"");
        assert_eq!(serde_json::from_str::<EosMode>("\"fast\"").unwrap(), EosMode::Fast);
    }

    #[test]
    fn ha_stt_entity_validation_blocks_loops_and_injection() {
        assert_eq!(validate_ha_stt_entity("stt.home_assistant_cloud").unwrap(), "stt.home_assistant_cloud");
        assert_eq!(validate_ha_stt_entity("").unwrap(), "");
        assert!(validate_ha_stt_entity("stt.klar_voice").is_err());
        assert!(validate_ha_stt_entity("stt.klar_voice_2").is_err());
        assert!(validate_ha_stt_entity("stt.foo/bar").is_err());
        assert!(validate_ha_stt_entity("sensor.temp").is_err());
        assert_eq!(serde_json::to_string(&UpstreamMode::HaStt).unwrap(), "\"ha_stt\"");
        assert_eq!(serde_json::from_str::<UpstreamMode>("\"ha_stt\"").unwrap(), UpstreamMode::HaStt);
    }
}
