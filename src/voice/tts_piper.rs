//! Pure-Rust in-process Piper VITS ONNX TTS (`espeak-ng --ipa` + `ort`) and native SVOX PicoTTS (`pico2wave`).

use crate::voice::accel::SttAccelerator;
use crate::voice::audio::{decode_wav_bytes, f32_to_pcm16};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use uuid::Uuid;

#[cfg(any(feature = "voice-onnx", test))]
use std::collections::HashMap;
#[cfg(any(feature = "voice-onnx", test))]
use unicode_normalization::UnicodeNormalization;

#[cfg(feature = "voice-onnx")]
use crate::voice::accel::{build_ort_session_builder, SessionRole};
#[cfg(feature = "voice-onnx")]
use crate::voice::vad::shared_ort_env;
#[cfg(feature = "voice-onnx")]
use ort::session::Session;
#[cfg(feature = "voice-onnx")]
use ort::value::Tensor;
#[cfg(feature = "voice-onnx")]
use parking_lot::Mutex;
#[cfg(feature = "voice-onnx")]
use serde::Deserialize;

#[cfg(feature = "voice-onnx")]
#[derive(Debug, Clone, Deserialize)]
struct PiperAudioCfg {
    #[serde(default = "default_piper_sr")]
    sample_rate: u32,
}

#[cfg(feature = "voice-onnx")]
fn default_piper_sr() -> u32 {
    22_050
}

#[cfg(feature = "voice-onnx")]
#[derive(Debug, Clone, Deserialize)]
struct PiperInferCfg {
    #[serde(default = "default_noise_scale")]
    noise_scale: f32,
    #[serde(default = "default_length_scale")]
    length_scale: f32,
    #[serde(default = "default_noise_w")]
    noise_w: f32,
}

#[cfg(feature = "voice-onnx")]
fn default_noise_scale() -> f32 {
    0.667
}
#[cfg(feature = "voice-onnx")]
fn default_length_scale() -> f32 {
    1.0
}
#[cfg(feature = "voice-onnx")]
fn default_noise_w() -> f32 {
    0.8
}

#[cfg(feature = "voice-onnx")]
impl Default for PiperInferCfg {
    fn default() -> Self {
        Self { noise_scale: 0.667, length_scale: 1.0, noise_w: 0.8 }
    }
}

#[cfg(feature = "voice-onnx")]
#[derive(Debug, Clone, Deserialize, Default)]
struct PiperEspeakCfg {
    #[serde(default)]
    voice: String,
}

#[cfg(feature = "voice-onnx")]
#[derive(Debug, Clone, Deserialize)]
struct PiperConfigJson {
    audio: PiperAudioCfg,
    #[serde(default)]
    inference: PiperInferCfg,
    #[serde(default)]
    espeak: PiperEspeakCfg,
    #[serde(default)]
    phoneme_id_map: HashMap<String, Vec<i64>>,
}

#[cfg(feature = "voice-onnx")]
struct LoadedPiper {
    key: String,
    session: Session,
    cfg: PiperConfigJson,
}

pub struct PiperOnnxEngine {
    models_dir: PathBuf,
    #[allow(dead_code)]
    threads: usize,
    #[cfg(feature = "voice-onnx")]
    loaded: Mutex<Option<LoadedPiper>>,
}

impl PiperOnnxEngine {
    pub fn new(models_dir: PathBuf, threads: usize) -> Self {
        Self {
            models_dir,
            threads: threads.max(1),
            #[cfg(feature = "voice-onnx")]
            loaded: Mutex::new(None),
        }
    }

    pub fn clear_cache(&self) {
        #[cfg(feature = "voice-onnx")]
        {
            *self.loaded.lock() = None;
        }
    }

    pub fn available_voices(&self) -> Vec<String> {
        let mut out = Vec::new();
        for key in ["piper-de-thorsten", "piper-en-lessac"] {
            if self.resolve_bundle(key).is_some() {
                out.push(key.to_string());
            }
        }
        out
    }

    pub fn is_available(&self) -> bool {
        !self.available_voices().is_empty()
    }

    fn resolve_bundle(&self, voice_or_key: &str) -> Option<(PathBuf, PathBuf)> {
        let lowered = voice_or_key.trim().to_ascii_lowercase();
        let key = match lowered.as_str() {
            "piper-en-lessac" | "en_us-lessac-medium" | "lessac" => "piper-en-lessac",
            "piper-de-thorsten" | "de_de-thorsten-high" | "thorsten" | "" => "piper-de-thorsten",
            other => other,
        };
        let candidates = [self.models_dir.join(key), self.models_dir.join("piper-de-thorsten"), self.models_dir.join("piper-en-lessac")];
        for dir in candidates {
            if let Ok(rd) = fs::read_dir(&dir) {
                let mut onnx: Option<PathBuf> = None;
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("onnx") && p.is_file() {
                        let json_p = PathBuf::from(format!("{}.json", p.display()));
                        if json_p.is_file() {
                            onnx = Some(p);
                            break;
                        }
                    }
                }
                if let Some(m) = onnx {
                    let j = PathBuf::from(format!("{}.json", m.display()));
                    return Some((m, j));
                }
            }
        }
        None
    }

    #[cfg(not(feature = "voice-onnx"))]
    pub fn synthesize(
        &self,
        _text: &str,
        _voice: &str,
        _speed: f32,
        _lang: &str,
        _accel: SttAccelerator,
    ) -> Result<(Vec<u8>, u32), String> {
        Err("Klar built without voice-onnx feature (Piper ONNX unavailable)".to_string())
    }

    #[cfg(feature = "voice-onnx")]
    pub fn synthesize(&self, text: &str, voice: &str, speed: f32, lang: &str, accel: SttAccelerator) -> Result<(Vec<u8>, u32), String> {
        let (onnx_path, json_path) = self
            .resolve_bundle(voice)
            .ok_or_else(|| "Piper ONNX voice not downloaded yet (download under Settings → Models)".to_string())?;
        let key = format!("{}|{}", onnx_path.display(), accel.as_str());

        let mut guard = self.loaded.lock();
        if guard.as_ref().is_none_or(|l| l.key != key) {
            let raw_cfg = fs::read_to_string(&json_path).map_err(|e| format!("read piper config {}: {e}", json_path.display()))?;
            let cfg: PiperConfigJson = serde_json::from_str(&raw_cfg).map_err(|e| format!("parse piper config: {e}"))?;
            let env = shared_ort_env()?;
            let session = build_ort_session_builder(env, accel, self.threads, SessionRole::Tts)?
                .commit_from_file(&onnx_path)
                .map_err(|e| format!("load piper onnx {}: {e}", onnx_path.display()))?;
            *guard = Some(LoadedPiper { key, session, cfg });
        }
        let loaded = guard.as_mut().unwrap();
        let espeak_voice = if !loaded.cfg.espeak.voice.trim().is_empty() {
            loaded.cfg.espeak.voice.as_str()
        } else if lang.to_ascii_lowercase().starts_with("en") {
            "en-us"
        } else {
            "de"
        };
        let ipa = espeak_ipa(text, espeak_voice)?;
        let ids = piper_ipa_to_ids(&ipa, &loaded.cfg.phoneme_id_map);
        if ids.len() < 3 {
            return Err("Piper phonemizer produced empty token sequence".to_string());
        }
        let t_len = ids.len();
        let input_t = Tensor::from_array(([1usize, t_len], ids)).map_err(|e| format!("piper input tensor: {e}"))?;
        let len_t = Tensor::from_array(([1usize], vec![t_len as i64])).map_err(|e| format!("piper length tensor: {e}"))?;
        let eff_len_scale = (loaded.cfg.inference.length_scale / speed.clamp(0.5, 2.0)).clamp(0.35, 2.5);
        let scales_t = Tensor::from_array(([3usize], vec![loaded.cfg.inference.noise_scale, eff_len_scale, loaded.cfg.inference.noise_w]))
            .map_err(|e| format!("piper scales tensor: {e}"))?;

        let out = loaded
            .session
            .run(ort::inputs![
                "input" => input_t,
                "input_lengths" => len_t,
                "scales" => scales_t,
            ])
            .map_err(|e| format!("piper onnx run failed: {e}"))?;
        let (_, samples) = out[0].try_extract_tensor::<f32>().map_err(|e| format!("piper output extract: {e}"))?;
        let pcm = f32_to_pcm16(samples);
        Ok((pcm, loaded.cfg.audio.sample_rate))
    }
}

#[cfg(feature = "voice-onnx")]
fn espeak_ipa(text: &str, voice: &str) -> Result<String, String> {
    let clauses = split_clauses_with_punct(text);
    if clauses.is_empty() {
        return Ok(String::new());
    }
    let mut joined = String::with_capacity(text.len() * 2);
    for (idx, (clause, punct)) in clauses.iter().enumerate() {
        if idx > 0 && !joined.ends_with(' ') {
            joined.push(' ');
        }
        let out = Command::new("espeak-ng")
            .args(["-q", "--ipa", "-v", voice, clause])
            .output()
            .map_err(|e| format!("espeak-ng execution failed: {e}"))?;
        if !out.status.success() {
            return Err(format!("espeak-ng exited with {}", out.status));
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        for line in raw.lines() {
            let clean = line.replace(['\u{200d}', '_'], "").trim().to_string();
            if !clean.is_empty() {
                if !joined.is_empty() && !joined.ends_with(' ') {
                    joined.push(' ');
                }
                joined.push_str(&clean);
            }
        }
        if let Some(p) = punct {
            joined.push(*p);
        }
    }
    Ok(joined)
}

#[cfg(any(feature = "voice-onnx", test))]
fn split_clauses_with_punct(text: &str) -> Vec<(String, Option<char>)> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        let next_is_digit = chars.peek().is_some_and(|n| n.is_ascii_digit());
        let is_clause_punct = matches!(ch, '!' | '?' | ';') || (matches!(ch, '.' | ',' | ':') && !next_is_digit);
        if is_clause_punct {
            let trimmed = buf.trim();
            if !trimmed.is_empty() {
                out.push((trimmed.to_string(), Some(ch)));
            }
            buf.clear();
        } else {
            buf.push(ch);
        }
    }
    let tail = buf.trim();
    if !tail.is_empty() {
        out.push((tail.to_string(), None));
    }
    out
}

#[cfg(any(feature = "voice-onnx", test))]
pub(crate) fn piper_ipa_to_ids(ipa: &str, map: &HashMap<String, Vec<i64>>) -> Vec<i64> {
    let mut ids = Vec::with_capacity(ipa.len() * 2 + 4);
    let pad = map.get("_").and_then(|v| v.first().copied()).unwrap_or(0);
    if let Some(bos) = map.get("^") {
        ids.extend_from_slice(bos);
        ids.push(pad);
    }
    for ch in ipa.nfd() {
        let key = ch.to_string();
        if let Some(seq) = map.get(&key) {
            ids.extend_from_slice(seq);
            ids.push(pad);
        } else if ch.is_whitespace() {
            if let Some(sp) = map.get(" ") {
                ids.extend_from_slice(sp);
                ids.push(pad);
            }
        }
    }
    if let Some(eos) = map.get("$") {
        ids.extend_from_slice(eos);
    }
    ids
}

/// Detect whether native SVOX PicoTTS (`pico2wave`) is installed on this host/container.
pub fn is_picotts_available() -> bool {
    Path::new("/usr/bin/pico2wave").is_file() || Command::new("pico2wave").arg("--help").output().is_ok()
}

/// Synthesize offline speech with native SVOX PicoTTS (`pico2wave`), returning `(pcm16_bytes, 16000)`.
pub fn synthesize_picotts(text: &str, language: &str, voice: &str) -> Result<(Vec<u8>, u32), String> {
    let lang_tag = resolve_pico_lang(language, voice);
    let tmp = std::env::temp_dir().join(format!("klar-pico-{}.wav", Uuid::new_v4().simple()));
    let status = Command::new("pico2wave")
        .args(["-l", lang_tag, "-w"])
        .arg(&tmp)
        .arg(text)
        .status()
        .map_err(|e| format!("pico2wave not installed or failed: {e}"))?;
    if !status.success() {
        let _ = fs::remove_file(&tmp);
        return Err(format!("pico2wave exited with status {status}"));
    }
    let wav = fs::read(&tmp).map_err(|e| format!("read pico2wave output: {e}"))?;
    let _ = fs::remove_file(&tmp);
    let samples = decode_wav_bytes(&wav, 16_000)?;
    Ok((f32_to_pcm16(&samples), 16_000))
}

fn resolve_pico_lang(language: &str, voice: &str) -> &'static str {
    let v = voice.trim().to_ascii_lowercase();
    let l = language.trim().to_ascii_lowercase();
    let pick = if matches!(v.as_str(), "de-de" | "en-us" | "en-gb" | "fr-fr" | "es-es" | "it-it") { v } else { l };
    if pick.starts_with("de") {
        "de-DE"
    } else if pick == "en-gb" || pick.starts_with("en_gb") {
        "en-GB"
    } else if pick.starts_with("en") {
        "en-US"
    } else if pick.starts_with("fr") {
        "fr-FR"
    } else if pick.starts_with("es") {
        "es-ES"
    } else if pick.starts_with("it") {
        "it-IT"
    } else {
        "en-US"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piper_ipa_encoder_wraps_bos_pad_eos() {
        let mut map = HashMap::new();
        map.insert("_".into(), vec![0]);
        map.insert("^".into(), vec![1]);
        map.insert("$".into(), vec![2]);
        map.insert("a".into(), vec![10]);
        map.insert(" ".into(), vec![3]);
        assert_eq!(piper_ipa_to_ids("a a", &map), vec![1, 0, 10, 0, 3, 0, 10, 0, 2]);
    }

    #[test]
    fn clause_splitter_preserves_punctuation_and_numbers() {
        let parts = split_clauses_with_punct("Guten Abend, es sind 21,5 Grad um 14:30 Uhr! Wie geht es?");
        assert_eq!(
            parts,
            vec![
                ("Guten Abend".to_string(), Some(',')),
                ("es sind 21,5 Grad um 14:30 Uhr".to_string(), Some('!')),
                ("Wie geht es".to_string(), Some('?')),
            ]
        );
    }

    #[test]
    fn pico_lang_mapping_covers_all_six_svox_locales() {
        assert_eq!(resolve_pico_lang("de", ""), "de-DE");
        assert_eq!(resolve_pico_lang("en-GB", ""), "en-GB");
        assert_eq!(resolve_pico_lang("fr", ""), "fr-FR");
        assert_eq!(resolve_pico_lang("es", ""), "es-ES");
        assert_eq!(resolve_pico_lang("it", ""), "it-IT");
        assert_eq!(resolve_pico_lang("de", "en-US"), "en-US");
    }
}
