//! Pure-Rust TTS Voice Studio store: standard voice catalog, per-model capability matrix,
//! saved voice profiles (Standard / Voice Cloning / Voice Design), WAV normalization, and base64 codec.

use crate::voice::audio::{decode_wav_bytes, f32_to_pcm16};
use crate::voice::config::VoiceSettings;
use crate::voice::tts::{pcm16_to_wav, TtsEngineKind, DEFAULT_TTS_SAMPLE_RATE};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_CLONE_WAV_BYTES: usize = 4_500_000; // stay safely under audio.cpp's 5 MiB base64 WAV cap
const MIN_CLONE_SAMPLES_24K: usize = 12_000; // 0.5 s at 24 kHz
const MAX_CLONE_SAMPLES_24K: usize = 720_000; // 30 s at 24 kHz

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TtsVoiceKind {
    #[default]
    Standard,
    Cloned,
    Designed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTtsVoice {
    pub id: String,
    pub name: String,
    pub kind: TtsVoiceKind,
    pub engine: TtsEngineKind,
    pub model: String,
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_voice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instruct: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_wav_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_duration_ms: Option<u64>,
    #[serde(default)]
    pub created_at_unix: u64,
}

fn default_lang() -> String {
    "de".to_string()
}

fn default_speed() -> f32 {
    1.05
}

#[derive(Debug, Clone, Serialize)]
pub struct TtsEngineCapabilities {
    pub engine: String,
    pub model: String,
    pub supports_standard_voices: bool,
    pub supports_voice_cloning: bool,
    pub supports_voice_design: bool,
    pub supports_streaming: bool,
    pub supports_speed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StandardVoicePreset {
    pub id: String,
    pub label: String,
    pub engine: String,
    pub model: String,
    pub language: String,
    pub gender: String,
    pub style: String,
    pub streaming: bool,
    pub available: bool,
    pub from_server: bool,
}

#[derive(Debug, Clone)]
pub struct SaveVoiceInput {
    pub id: Option<String>,
    pub name: String,
    pub kind: TtsVoiceKind,
    pub engine: TtsEngineKind,
    pub model: String,
    pub language: String,
    pub speed: f32,
    pub base_voice: Option<String>,
    pub instruct: Option<String>,
    pub reference_text: Option<String>,
    pub reference_wav_bytes: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct VoiceIndexDisk {
    #[serde(default)]
    voices: Vec<SavedTtsVoice>,
}

pub struct TtsVoiceStore {
    dir: PathBuf,
    index_path: PathBuf,
    voices: RwLock<Vec<SavedTtsVoice>>,
    b64_cache: RwLock<HashMap<String, String>>,
}

impl TtsVoiceStore {
    pub fn load(voice_dir: &Path) -> Self {
        let dir = voice_dir.join("tts_voices");
        let _ = fs::create_dir_all(&dir);
        let index_path = dir.join("index.json");
        let voices = fs::read_to_string(&index_path)
            .ok()
            .and_then(|s| serde_json::from_str::<VoiceIndexDisk>(&s).ok())
            .map(|d| d.voices)
            .unwrap_or_default();
        Self { dir, index_path, voices: RwLock::new(voices), b64_cache: RwLock::new(HashMap::new()) }
    }

    pub fn list(&self) -> Vec<SavedTtsVoice> {
        self.voices.read().clone()
    }

    pub fn get(&self, id_or_ref: &str) -> Option<SavedTtsVoice> {
        let raw = id_or_ref.trim();
        let key = raw.strip_prefix("saved:").unwrap_or(raw);
        if key.is_empty() {
            return None;
        }
        self.voices.read().iter().find(|v| v.id == key).cloned()
    }

    pub fn save_profile(&self, input: SaveVoiceInput) -> Result<SavedTtsVoice, String> {
        let name = input.name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err("voice name must be 1..=80 characters".to_string());
        }
        let slug = sanitize_slug(input.id.as_deref().unwrap_or(name));
        if slug.is_empty() {
            return Err("voice id could not be derived from name".to_string());
        }
        let model = input.model.trim().to_string();
        if model.is_empty() {
            return Err("model must not be empty".to_string());
        }
        let caps = capabilities_for(input.engine, &model);
        let language = if input.language.trim().is_empty() { "de".to_string() } else { input.language.trim().to_string() };
        let speed = input.speed.clamp(0.5, 2.0);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);

        let mut reference_wav_file: Option<String> = None;
        let mut reference_duration_ms: Option<u64> = None;
        let mut reference_text = input.reference_text.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let mut instruct = input.instruct.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let base_voice = input.base_voice.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

        match input.kind {
            TtsVoiceKind::Standard => {
                if base_voice.is_none() {
                    return Err("standard voice preset requires base_voice".to_string());
                }
                instruct = None;
                reference_text = None;
            }
            TtsVoiceKind::Cloned => {
                if !caps.supports_voice_cloning {
                    return Err(format!("model '{model}' ({}) does not support voice cloning", input.engine.as_str()));
                }
                let raw_wav = input.reference_wav_bytes.ok_or_else(|| "cloned voice requires reference WAV audio".to_string())?;
                let (norm_wav, dur_ms) = normalize_clone_wav(&raw_wav)?;
                let wav_name = format!("{slug}.wav");
                let wav_path = self.dir.join(&wav_name);
                let tmp_path = self.dir.join(format!(".{slug}.wav.tmp"));
                fs::create_dir_all(&self.dir).map_err(|e| format!("create tts_voices dir failed: {e}"))?;
                fs::write(&tmp_path, &norm_wav).map_err(|e| format!("write reference WAV failed: {e}"))?;
                fs::rename(&tmp_path, &wav_path).map_err(|e| format!("commit reference WAV failed: {e}"))?;
                self.b64_cache.write().insert(slug.clone(), base64_encode(&norm_wav));
                reference_wav_file = Some(wav_name);
                reference_duration_ms = Some(dur_ms);
                instruct = None;
            }
            TtsVoiceKind::Designed => {
                if !caps.supports_voice_design {
                    return Err(format!("model '{model}' ({}) does not support voice design", input.engine.as_str()));
                }
                if instruct.is_none() {
                    return Err("voice design profile requires an 'instruct' voice description".to_string());
                }
                reference_text = None;
            }
        }

        let entry = SavedTtsVoice {
            id: slug.clone(),
            name: name.to_string(),
            kind: input.kind,
            engine: input.engine,
            model,
            language,
            speed,
            base_voice,
            instruct,
            reference_text,
            reference_wav_file,
            reference_duration_ms,
            created_at_unix: now,
        };

        {
            let mut list = self.voices.write();
            if let Some(existing) = list.iter_mut().find(|v| v.id == slug) {
                *existing = entry.clone();
            } else {
                list.push(entry.clone());
            }
        }
        self.persist()?;
        Ok(entry)
    }

    pub fn load_reference_wav_bytes(&self, id: &str) -> Option<Vec<u8>> {
        let entry = self.get(id)?;
        let fname = entry.reference_wav_file?;
        if fname.contains('/') || fname.contains('\\') || fname.contains("..") {
            return None;
        }
        fs::read(self.dir.join(fname)).ok()
    }

    pub fn load_reference_wav_b64(&self, id: &str) -> Option<String> {
        let key = id.trim().strip_prefix("saved:").unwrap_or(id.trim());
        if let Some(cached) = self.b64_cache.read().get(key) {
            return Some(cached.clone());
        }
        let bytes = self.load_reference_wav_bytes(key)?;
        let b64 = base64_encode(&bytes);
        self.b64_cache.write().insert(key.to_string(), b64.clone());
        Some(b64)
    }

    pub fn export_profile(&self, id: &str) -> Option<Value> {
        let entry = self.get(id)?;
        let wav_b64 = if entry.kind == TtsVoiceKind::Cloned { self.load_reference_wav_b64(&entry.id) } else { None };
        Some(json!({
            "schema": "klar.tts_voice.v1",
            "id": entry.id,
            "name": entry.name,
            "kind": entry.kind,
            "engine": entry.engine,
            "model": entry.model,
            "language": entry.language,
            "speed": entry.speed,
            "base_voice": entry.base_voice,
            "instruct": entry.instruct,
            "reference_text": entry.reference_text,
            "reference_duration_ms": entry.reference_duration_ms,
            "reference_audio_base64": wav_b64,
        }))
    }

    pub fn delete(&self, id: &str) -> bool {
        let key = id.trim().strip_prefix("saved:").unwrap_or(id.trim());
        let removed = {
            let mut list = self.voices.write();
            let Some(pos) = list.iter().position(|v| v.id == key) else {
                return false;
            };
            list.remove(pos)
        };
        self.b64_cache.write().remove(key);
        if let Some(fname) = removed.reference_wav_file {
            if !fname.contains('/') && !fname.contains('\\') && !fname.contains("..") {
                let _ = fs::remove_file(self.dir.join(fname));
            }
        }
        let _ = self.persist();
        true
    }

    fn persist(&self) -> Result<(), String> {
        let disk = VoiceIndexDisk { voices: self.voices.read().clone() };
        let body = serde_json::to_string_pretty(&disk).map_err(|e| format!("serialize tts voices: {e}"))?;
        let tmp = self.dir.join(".index.json.tmp");
        fs::create_dir_all(&self.dir).map_err(|e| format!("create tts_voices dir: {e}"))?;
        fs::write(&tmp, body).map_err(|e| format!("write tts_voices index: {e}"))?;
        fs::rename(&tmp, &self.index_path).map_err(|e| format!("commit tts_voices index: {e}"))?;
        Ok(())
    }
}

/// Normalize arbitrary WAV input (any sample rate / channel count / float or int) to 24 kHz mono PCM16 WAV.
pub fn normalize_clone_wav(raw: &[u8]) -> Result<(Vec<u8>, u64), String> {
    if raw.is_empty() {
        return Err("reference WAV is empty".to_string());
    }
    let samples = decode_wav_bytes(raw, DEFAULT_TTS_SAMPLE_RATE)?;
    if samples.len() < MIN_CLONE_SAMPLES_24K {
        return Err("reference audio must be at least 0.5 seconds long".to_string());
    }
    let trimmed = if samples.len() > MAX_CLONE_SAMPLES_24K { &samples[..MAX_CLONE_SAMPLES_24K] } else { &samples[..] };
    let pcm = f32_to_pcm16(trimmed);
    let wav = pcm16_to_wav(&pcm, DEFAULT_TTS_SAMPLE_RATE);
    if wav.len() > MAX_CLONE_WAV_BYTES {
        return Err(format!("normalized WAV exceeds {} MiB limit", MAX_CLONE_WAV_BYTES / 1_000_000));
    }
    let dur_ms = (trimmed.len() as u64 * 1000) / DEFAULT_TTS_SAMPLE_RATE as u64;
    Ok((wav, dur_ms))
}

/// Return truthful capability flags per engine & model so the UI only enables supported studios.
pub fn capabilities_for(engine: TtsEngineKind, model: &str) -> TtsEngineCapabilities {
    let ml = model.trim().to_ascii_lowercase();
    let design_capable_model = ml.contains("qwen")
        || ml.contains("design")
        || ml.contains("instruct")
        || ml.contains("breeze")
        || ml.contains("firered")
        || ml.contains("voicegen")
        || ml.contains("gpt-4o");
    let clone_capable_model = ml.contains("neutts")
        || ml.contains("ming")
        || ml.contains("clone")
        || ml.contains("qwen")
        || ml.contains("xtts")
        || ml.contains("chatterbox")
        || ml.contains("cosyvoice")
        || ml.contains("f5");

    match engine {
        TtsEngineKind::Kokoro => TtsEngineCapabilities {
            engine: "kokoro".into(),
            model: if model.is_empty() { "kokoro-82m-onnx".into() } else { model.to_string() },
            supports_standard_voices: true,
            supports_voice_cloning: false,
            supports_voice_design: false,
            supports_streaming: true,
            supports_speed: true,
        },
        TtsEngineKind::Piper => TtsEngineCapabilities {
            engine: "piper".into(),
            model: if model.is_empty() { "piper-de-thorsten".into() } else { model.to_string() },
            supports_standard_voices: true,
            supports_voice_cloning: false,
            supports_voice_design: false,
            supports_streaming: true,
            supports_speed: true,
        },
        TtsEngineKind::PicoTts => TtsEngineCapabilities {
            engine: "picotts".into(),
            model: "picotts-svox".into(),
            supports_standard_voices: true,
            supports_voice_cloning: false,
            supports_voice_design: false,
            supports_streaming: false,
            supports_speed: false,
        },
        TtsEngineKind::Supertonic => TtsEngineCapabilities {
            engine: "supertonic".into(),
            model: if model.is_empty() { "supertonic".into() } else { model.to_string() },
            supports_standard_voices: true,
            supports_voice_cloning: false,
            supports_voice_design: false,
            supports_streaming: true,
            supports_speed: true,
        },
        TtsEngineKind::PocketTts => TtsEngineCapabilities {
            engine: "pocket_tts".into(),
            model: if model.is_empty() { "pocket-tts".into() } else { model.to_string() },
            supports_standard_voices: true,
            supports_voice_cloning: true,
            supports_voice_design: false,
            supports_streaming: true,
            supports_speed: false,
        },
        TtsEngineKind::NeuttsMini => TtsEngineCapabilities {
            engine: "neutts_mini".into(),
            model: if model.is_empty() { "neutts-mini".into() } else { model.to_string() },
            supports_standard_voices: true,
            supports_voice_cloning: true,
            supports_voice_design: design_capable_model,
            supports_streaming: true,
            supports_speed: false,
        },
        TtsEngineKind::MingTts => TtsEngineCapabilities {
            engine: "ming_tts".into(),
            model: if model.is_empty() { "ming-tts".into() } else { model.to_string() },
            supports_standard_voices: true,
            supports_voice_cloning: clone_capable_model || !ml.contains("lfm3"),
            supports_voice_design: design_capable_model,
            supports_streaming: !ml.contains("ming3-audio"),
            supports_speed: false,
        },
        TtsEngineKind::QwenTts => TtsEngineCapabilities {
            engine: "qwentts".into(),
            model: if model.is_empty() { "qwentts".into() } else { model.to_string() },
            supports_standard_voices: true,
            supports_voice_cloning: true,
            supports_voice_design: true,
            supports_streaming: true,
            supports_speed: true,
        },
        TtsEngineKind::Auto => capabilities_for(TtsEngineKind::NeuttsMini, model),
    }
}

/// Build the full capability matrix for all TTS engines given current settings.
pub fn all_engine_capabilities(settings: &VoiceSettings) -> Vec<TtsEngineCapabilities> {
    vec![
        capabilities_for(TtsEngineKind::NeuttsMini, "neutts-mini"),
        capabilities_for(TtsEngineKind::MingTts, "ming-tts"),
        capabilities_for(TtsEngineKind::Kokoro, "kokoro-82m-onnx"),
        capabilities_for(TtsEngineKind::Piper, "piper-de-thorsten"),
        capabilities_for(TtsEngineKind::PicoTts, "picotts-svox"),
        capabilities_for(TtsEngineKind::QwenTts, &settings.tts_qwen_model),
        capabilities_for(TtsEngineKind::Supertonic, "supertonic"),
        capabilities_for(TtsEngineKind::PocketTts, "pocket-tts"),
    ]
}

/// Curated + dynamically discovered standard voices across all Klar TTS engines.
pub fn build_standard_voices(
    settings: &VoiceSettings,
    kokoro_ok: bool,
    kokoro_voices: &[String],
    piper_voices: &[String],
    pico_ok: bool,
    server_voices: &[(String, String, Vec<String>)], // (engine, model, voice_ids)
) -> Vec<StandardVoicePreset> {
    let has_upstream = !settings.tts_upstream_url.trim().is_empty();
    let has_qwen = !settings.tts_qwen_url.trim().is_empty() || has_upstream;
    let mut out = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();

    let curated_neutts: &[(&str, &str, &str, &str, &str)] = &[
        ("lena", "Lena · DE Assistent", "de", "female", "assistant"),
        ("felix", "Felix · DE/EN Warm", "de", "male", "warm"),
        ("amelia", "Amelia · EN Klar", "en", "female", "natural"),
        ("jonas", "Jonas · DE Natürlich", "de", "male", "natural"),
        ("oscar", "Oscar · EN Studio", "en", "male", "assistant"),
        ("storyteller", "Storyteller · DE Tief", "de", "male", "narrator"),
        ("storytellerin", "Storytellerin · DE Warm", "de", "female", "narrator"),
        ("alex", "Alex · DE Smart Home", "de", "male", "assistant"),
        ("dylan", "Dylan · DE Klar", "de", "male", "bright"),
        ("camille", "Camille · FR", "fr", "female", "natural"),
        ("lucia", "Lucia · ES", "es", "female", "natural"),
        ("giulia", "Giulia · IT", "it", "female", "natural"),
        ("haruka", "Haruka · JA", "ja", "female", "natural"),
    ];
    for &(id, label, lang, gender, style) in curated_neutts {
        seen.insert(("neutts_mini".into(), id.into()));
        out.push(StandardVoicePreset {
            id: id.into(),
            label: label.into(),
            engine: "neutts_mini".into(),
            model: "neutts-mini".into(),
            language: lang.into(),
            gender: gender.into(),
            style: style.into(),
            streaming: true,
            available: has_upstream,
            from_server: false,
        });
    }

    let curated_ming: &[(&str, &str, &str, &str, &str, &str, bool)] = &[
        ("lena", "Lena · MingTTS Streaming", "ming-tts", "de", "female", "assistant", true),
        ("storyteller", "Storyteller · MingTTS", "ming-tts", "de", "male", "narrator", true),
        ("storytellerin", "Storytellerin · MingTTS", "ming-tts", "de", "female", "narrator", true),
        ("UK_George", "UK George · MingTTS", "ming-tts", "en", "male", "warm", true),
        ("US_Emma", "US Emma · MingTTS", "ming-tts", "en", "female", "assistant", true),
        ("US_James", "US James · Ming3 Audio", "ming3-audio-tts", "en", "male", "natural", false),
    ];
    for &(id, label, model, lang, gender, style, streaming) in curated_ming {
        seen.insert(("ming_tts".into(), id.into()));
        out.push(StandardVoicePreset {
            id: id.into(),
            label: label.into(),
            engine: "ming_tts".into(),
            model: model.into(),
            language: lang.into(),
            gender: gender.into(),
            style: style.into(),
            streaming,
            available: has_upstream,
            from_server: false,
        });
    }

    if kokoro_ok {
        for kv in kokoro_voices {
            seen.insert(("kokoro".into(), kv.clone()));
            let lang = if kv.starts_with("af_") || kv.starts_with("am_") || kv.starts_with("bf_") || kv.starts_with("bm_") {
                "en"
            } else if kv.starts_with("ff_") {
                "fr"
            } else if kv.starts_with("ef_") || kv.starts_with("em_") {
                "es"
            } else {
                "de"
            };
            let gender = if kv.contains("_m") || kv.eq_ignore_ascii_case("martin") || kv.starts_with("am_") || kv.starts_with("bm_") {
                "male"
            } else if kv.starts_with("af_") || kv.starts_with("bf_") {
                "female"
            } else {
                "neutral"
            };
            out.push(StandardVoicePreset {
                id: kv.clone(),
                label: format!("{kv} · Kokoro ONNX"),
                engine: "kokoro".into(),
                model: "kokoro-82m-onnx".into(),
                language: lang.into(),
                gender: gender.into(),
                style: "local".into(),
                streaming: true,
                available: true,
                from_server: true,
            });
        }
    }

    let curated_qwen: &[(&str, &str, &str, &str)] = &[
        ("qwen_default", "Qwen Default · Multi", "multi", "neutral"),
        ("Serena", "Serena · Qwen3 Warm", "multi", "female"),
        ("Ryan", "Ryan · Qwen3 Clear", "en", "male"),
        ("Vivian", "Vivian · Qwen3 Bright", "multi", "female"),
        ("Aiden", "Aiden · Qwen3 Studio", "en", "male"),
        ("Dylan", "Dylan · Qwen3 Natural", "multi", "male"),
        ("Eric", "Eric · Qwen3 Deep", "multi", "male"),
        ("Ono_Anna", "Ono Anna · Qwen3 JA", "ja", "female"),
        ("Sohee", "Sohee · Qwen3 KO", "ko", "female"),
    ];
    for &(id, label, lang, gender) in curated_qwen {
        seen.insert(("qwentts".into(), id.into()));
        out.push(StandardVoicePreset {
            id: id.into(),
            label: label.into(),
            engine: "qwentts".into(),
            model: settings.tts_qwen_model.clone(),
            language: lang.into(),
            gender: gender.into(),
            style: "design".into(),
            streaming: true,
            available: has_qwen,
            from_server: false,
        });
    }

    // Piper VITS ONNX local voices (zero external server).
    for &(id, label, lang, gender) in &[
        ("piper-de-thorsten", "Thorsten High · Piper ONNX", "de", "male"),
        ("piper-en-lessac", "Lessac Medium · Piper ONNX", "en", "female"),
    ] {
        let installed = piper_voices.iter().any(|v| v == id);
        seen.insert(("piper".into(), id.into()));
        out.push(StandardVoicePreset {
            id: id.into(),
            label: label.into(),
            engine: "piper".into(),
            model: id.into(),
            language: lang.into(),
            gender: gender.into(),
            style: "local".into(),
            streaming: true,
            available: installed,
            from_server: installed,
        });
    }

    // Native SVOX PicoTTS offline voices (<15 MB RAM, zero GPU).
    for &(id, label, lang) in &[
        ("de-DE", "Pico DE · SVOX Offline", "de"),
        ("en-US", "Pico EN-US · SVOX Offline", "en"),
        ("en-GB", "Pico EN-GB · SVOX Offline", "en"),
        ("fr-FR", "Pico FR · SVOX Offline", "fr"),
        ("es-ES", "Pico ES · SVOX Offline", "es"),
        ("it-IT", "Pico IT · SVOX Offline", "it"),
    ] {
        seen.insert(("picotts".into(), id.into()));
        out.push(StandardVoicePreset {
            id: id.into(),
            label: label.into(),
            engine: "picotts".into(),
            model: "picotts-svox".into(),
            language: lang.into(),
            gender: "female".into(),
            style: "offline".into(),
            streaming: false,
            available: pico_ok,
            from_server: pico_ok,
        });
    }

    // Supertone Supertonic 3 (31 languages, ultra-fast streaming).
    for &(id, label, gender) in &[
        ("F1", "Supertonic F1 · 31 Langs", "female"),
        ("F2", "Supertonic F2 · 31 Langs", "female"),
        ("F3", "Supertonic F3 · 31 Langs", "female"),
        ("M1", "Supertonic M1 · 31 Langs", "male"),
        ("M2", "Supertonic M2 · 31 Langs", "male"),
        ("M3", "Supertonic M3 · 31 Langs", "male"),
    ] {
        seen.insert(("supertonic".into(), id.into()));
        out.push(StandardVoicePreset {
            id: id.into(),
            label: label.into(),
            engine: "supertonic".into(),
            model: "supertonic".into(),
            language: "multi".into(),
            gender: gender.into(),
            style: "fast".into(),
            streaming: true,
            available: has_upstream,
            from_server: false,
        });
    }

    // Kyutai PocketTTS 100M (CPU-friendly streaming + small-footprint Voice Cloning).
    seen.insert(("pocket_tts".into(), "default".into()));
    out.push(StandardVoicePreset {
        id: "default".into(),
        label: "PocketTTS Default · EU 6 Langs".into(),
        engine: "pocket_tts".into(),
        model: "pocket-tts".into(),
        language: "multi".into(),
        gender: "neutral".into(),
        style: "clone".into(),
        streaming: true,
        available: has_upstream,
        from_server: false,
    });

    // Merge dynamically probed server voices (marks matching presets as `from_server` and appends custom ones).
    for (eng, mdl, ids) in server_voices {
        for vid in ids {
            let trimmed = vid.trim();
            if trimmed.is_empty() || trimmed.starts_with("demo_") {
                continue;
            }
            if let Some(existing) = out.iter_mut().find(|p| p.engine == *eng && p.id == trimmed) {
                existing.from_server = true;
                existing.available = true;
            } else if seen.insert((eng.clone(), trimmed.to_string())) {
                out.push(StandardVoicePreset {
                    id: trimmed.to_string(),
                    label: format!("{trimmed} · Server Preset"),
                    engine: eng.clone(),
                    model: mdl.clone(),
                    language: settings.default_language.clone(),
                    gender: "neutral".into(),
                    style: "preset".into(),
                    streaming: !mdl.contains("ming3-audio"),
                    available: true,
                    from_server: true,
                });
            }
        }
    }

    out
}

pub fn sanitize_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(48));
    let mut prev_sep = false;
    for ch in raw.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_sep = false;
        } else if (lower == '-' || lower == '_' || lower.is_whitespace()) && !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    out.trim_matches('_').to_string()
}

/// Pure-Rust RFC 4648 base64 encoder.
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Pure-Rust base64 decoder (standard + URL-safe, strips optional `data:...;base64,` prefix & whitespace).
pub fn base64_decode(raw: &str) -> Result<Vec<u8>, String> {
    let trimmed = raw.trim();
    let payload = match trimmed.find(";base64,") {
        Some(idx) => &trimmed[idx + 8..],
        None => trimmed,
    };
    let mut out = Vec::with_capacity((payload.len() / 4) * 3 + 3);
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for &b in payload.as_bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return Err(format!("invalid base64 byte: 0x{b:02x}")),
        };
        acc = (acc << 6) | val as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip_and_data_uri() {
        let orig: Vec<u8> = (0u8..=255).collect();
        let enc = base64_encode(&orig);
        assert_eq!(base64_decode(&enc).unwrap(), orig);
        let uri = format!("data:audio/wav;base64, {enc}\n");
        assert_eq!(base64_decode(&uri).unwrap(), orig);
    }

    #[test]
    fn save_load_export_delete_cloned_and_designed_voices() {
        let dir = tempfile::tempdir().unwrap();
        let store = TtsVoiceStore::load(dir.path());
        // Create 1 second 16 kHz mono WAV -> should normalize to 24 kHz mono WAV.
        let pcm16: Vec<u8> = (0..16_000).flat_map(|i| ((i % 200) as i16 * 100).to_le_bytes()).collect();
        let wav = pcm16_to_wav(&pcm16, 16_000);

        let cloned = store
            .save_profile(SaveVoiceInput {
                id: None,
                name: "Meine Stimme".into(),
                kind: TtsVoiceKind::Cloned,
                engine: TtsEngineKind::NeuttsMini,
                model: "neutts-mini".into(),
                language: "de".into(),
                speed: 1.0,
                base_voice: None,
                instruct: None,
                reference_text: Some("Hallo Klar, das Licht ist an.".into()),
                reference_wav_bytes: Some(wav),
            })
            .unwrap();
        assert_eq!(cloned.id, "meine_stimme");
        assert!(cloned.reference_duration_ms.unwrap_or(0) >= 900);
        assert!(store.load_reference_wav_b64("saved:meine_stimme").is_some());

        let exported = store.export_profile("meine_stimme").unwrap();
        assert!(exported["reference_audio_base64"].as_str().unwrap().len() > 100);

        // Voice design rejected on neutts-mini, accepted on qwentts.
        assert!(store
            .save_profile(SaveVoiceInput {
                id: None,
                name: "Bad Design".into(),
                kind: TtsVoiceKind::Designed,
                engine: TtsEngineKind::NeuttsMini,
                model: "neutts-mini".into(),
                language: "de".into(),
                speed: 1.0,
                base_voice: None,
                instruct: Some("Warm calm voice".into()),
                reference_text: None,
                reference_wav_bytes: None,
            })
            .is_err());

        let designed = store
            .save_profile(SaveVoiceInput {
                id: None,
                name: "Warmer Assistent".into(),
                kind: TtsVoiceKind::Designed,
                engine: TtsEngineKind::QwenTts,
                model: "qwen3-tts-voice-design".into(),
                language: "de".into(),
                speed: 1.05,
                base_voice: Some("Serena".into()),
                instruct: Some("Warm, calm German female assistant".into()),
                reference_text: None,
                reference_wav_bytes: None,
            })
            .unwrap();
        assert_eq!(designed.kind, TtsVoiceKind::Designed);

        // Reload from disk.
        let reloaded = TtsVoiceStore::load(dir.path());
        assert_eq!(reloaded.list().len(), 2);
        assert!(reloaded.delete("meine_stimme"));
        assert_eq!(reloaded.list().len(), 1);
    }
}
