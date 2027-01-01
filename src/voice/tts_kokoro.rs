//! Pure-Rust Kokoro-82M ONNX TTS engine with built-in `.npz` voice loader,
//! German/English text normalizer, exact Kokoro IPA vocabulary, and CPU/GPU/NPU/Hybrid ORT routing.

use crate::voice::accel::SttAccelerator;
use flate2::read::DeflateDecoder;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(feature = "voice-onnx")]
use crate::voice::accel::{build_ort_session_builder, SessionRole};
#[cfg(feature = "voice-onnx")]
use crate::voice::vad::shared_ort_env;
#[cfg(feature = "voice-onnx")]
use ort::session::Session;
#[cfg(feature = "voice-onnx")]
use ort::value::Tensor;
#[cfg(feature = "voice-onnx")]
use parking_lot::{Mutex, RwLock};
#[cfg(feature = "voice-onnx")]
use tracing::{info, warn};

pub const KOKORO_SAMPLE_RATE: u32 = 24_000;
const MAX_KOKORO_TOKENS: usize = 510;

/// Exact Kokoro-82M v1.0 IPA token ID map (matches `kokoro-martin.onnx` & official Kokoro v1.0 ONNX).
pub fn kokoro_ipa_id(ch: char) -> Option<i64> {
    Some(match ch {
        ';' => 1,
        ':' => 2,
        ',' => 3,
        '.' => 4,
        '!' => 5,
        '?' => 6,
        '\u{2014}' => 9,
        '\u{2026}' => 10,
        '"' => 11,
        '(' => 12,
        ')' => 13,
        '\u{201c}' => 14,
        '\u{201d}' => 15,
        ' ' => 16,
        '\u{0303}' => 17,
        '\u{02a3}' => 18,
        '\u{02a5}' => 19,
        '\u{02a6}' => 20,
        '\u{02a8}' => 21,
        '\u{1d5d}' => 22,
        '\u{ab67}' => 23,
        'A' => 24,
        'I' => 25,
        'O' => 31,
        'Q' => 33,
        'S' => 35,
        'T' => 36,
        'W' => 39,
        'Y' => 41,
        '\u{1d4a}' => 42,
        'a' => 43,
        'b' => 44,
        'c' => 45,
        'd' => 46,
        'e' => 47,
        'f' => 48,
        'h' => 50,
        'i' => 51,
        'j' => 52,
        'k' => 53,
        'l' => 54,
        'm' => 55,
        'n' => 56,
        'o' => 57,
        'p' => 58,
        'q' => 59,
        'r' => 60,
        's' => 61,
        't' => 62,
        'u' => 63,
        'v' => 64,
        'w' => 65,
        'x' => 66,
        'y' => 67,
        'z' => 68,
        '\u{0251}' => 69,
        '\u{0250}' => 70,
        '\u{0252}' => 71,
        '\u{00e6}' => 72,
        '\u{03b2}' => 75,
        '\u{0254}' => 76,
        '\u{0255}' => 77,
        '\u{00e7}' => 78,
        '\u{0256}' => 80,
        '\u{00f0}' => 81,
        '\u{02a4}' => 82,
        '\u{0259}' => 83,
        '\u{025a}' => 85,
        '\u{025b}' => 86,
        '\u{025c}' => 87,
        '\u{025f}' => 90,
        '\u{0261}' => 92,
        '\u{0265}' => 99,
        '\u{0268}' => 101,
        '\u{026a}' => 102,
        '\u{029d}' => 103,
        '\u{026f}' => 110,
        '\u{0270}' => 111,
        '\u{014b}' => 112,
        '\u{0273}' => 113,
        '\u{0272}' => 114,
        '\u{0274}' => 115,
        '\u{00f8}' => 116,
        '\u{0278}' => 118,
        '\u{03b8}' => 119,
        '\u{0153}' => 120,
        '\u{0279}' => 123,
        '\u{027e}' => 125,
        '\u{027b}' => 126,
        '\u{0281}' => 128,
        '\u{027d}' => 129,
        '\u{0282}' => 130,
        '\u{0283}' => 131,
        '\u{0288}' => 132,
        '\u{02a7}' => 133,
        '\u{028a}' => 135,
        '\u{028b}' => 136,
        '\u{028c}' => 138,
        '\u{0263}' => 139,
        '\u{0264}' => 140,
        '\u{03c7}' => 142,
        '\u{028e}' => 143,
        '\u{0292}' => 147,
        '\u{0294}' => 148,
        '\u{02c8}' => 156,
        '\u{02cc}' => 157,
        '\u{02d0}' => 158,
        '\u{02b0}' => 162,
        '\u{02b2}' => 164,
        '\u{2193}' => 169,
        '\u{2192}' => 171,
        '\u{2197}' => 172,
        '\u{2198}' => 173,
        '\u{1d7b}' => 177,
        _ => return None,
    })
}

/// Discover local Kokoro ONNX + voices `.npz` paths (explicit setting, env, models dir, or host path).
pub fn resolve_kokoro_paths(models_dir: &Path, custom_dir: &str) -> Option<(PathBuf, PathBuf)> {
    let mut dirs = Vec::new();
    if !custom_dir.trim().is_empty() {
        let p = PathBuf::from(custom_dir.trim());
        if p.is_file() {
            if let Some(parent) = p.parent() {
                for vname in ["voices-martin.npz", "voices-v1.0.bin", "voices-v1.0.npz", "voices.npz"] {
                    let vp = parent.join(vname);
                    if vp.is_file() {
                        return Some((p, vp));
                    }
                }
            }
        } else if p.is_absolute() {
            dirs.push(p);
        } else {
            dirs.push(models_dir.join(&p));
            dirs.push(p);
        }
    }
    for env_key in ["KLAR_TTS_KOKORO_DIR", "TTS_KOKORO_DIR"] {
        if let Ok(env_p) = std::env::var(env_key) {
            if !env_p.trim().is_empty() {
                dirs.push(PathBuf::from(env_p.trim()));
            }
        }
    }
    dirs.push(models_dir.join("kokoro-german-martin"));
    dirs.push(models_dir.join("kokoro-v1-int8"));
    dirs.push(models_dir.join("kokoro"));
    dirs.push(models_dir.to_path_buf());
    dirs.push(PathBuf::from("/opt/kokoro"));
    dirs.push(PathBuf::from("/home/lars/AI/Kokoro-82M-ONNX-German-Martin"));

    for dir in dirs {
        let model = ["kokoro-martin.onnx", "kokoro-v1.0.int8.onnx", "kokoro-v1.0.onnx", "kokoro.onnx"]
            .into_iter()
            .map(|f| dir.join(f))
            .find(|p| p.is_file());
        let voices = ["voices-martin.npz", "voices-v1.0.bin", "voices-v1.0.npz", "voices.npz"]
            .into_iter()
            .map(|f| dir.join(f))
            .find(|p| p.is_file());
        if let (Some(m), Some(v)) = (model, voices) {
            return Some((m, v));
        }
    }
    None
}

/// Pure-Rust `.npz` loader (ZIP archive of little-endian float32 `.npy` style banks `[510, 1, 256]`).
pub fn load_npz_voices(path: &Path) -> Result<HashMap<String, Vec<f32>>, String> {
    let bytes = fs::read(path).map_err(|e| format!("read voices npz {}: {e}", path.display()))?;
    parse_npz_bytes(&bytes)
}

pub fn parse_npz_bytes(bytes: &[u8]) -> Result<HashMap<String, Vec<f32>>, String> {
    let mut voices = HashMap::new();
    let mut pos = 0usize;
    // Standard ZIP local file header signature: PK\x03\x04
    while pos + 30 <= bytes.len() && &bytes[pos..pos + 4] == b"PK\x03\x04" {
        let flags = u16::from_le_bytes([bytes[pos + 6], bytes[pos + 7]]);
        let method = u16::from_le_bytes([bytes[pos + 8], bytes[pos + 9]]);
        let comp_size = u32::from_le_bytes([bytes[pos + 18], bytes[pos + 19], bytes[pos + 20], bytes[pos + 21]]) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 26], bytes[pos + 27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let data_start = pos + 30 + name_len + extra_len;
        if data_start > bytes.len() {
            break;
        }
        let name = String::from_utf8_lossy(&bytes[pos + 30..pos + 30 + name_len]).to_string();
        // Handle data descriptor (bit 3) by scanning for next PK header if comp_size == 0.
        let actual_comp = if (flags & 0x0008) != 0 && comp_size == 0 {
            find_next_pk(&bytes[data_start..]).unwrap_or(bytes.len() - data_start)
        } else {
            comp_size
        };
        if data_start + actual_comp > bytes.len() {
            break;
        }
        let raw_slice = &bytes[data_start..data_start + actual_comp];
        let mut npy_bytes = Vec::new();
        let ok = match method {
            0 => {
                npy_bytes.extend_from_slice(raw_slice);
                true
            }
            8 => DeflateDecoder::new(raw_slice).read_to_end(&mut npy_bytes).is_ok(),
            _ => false,
        };
        if ok && name.ends_with(".npy") {
            if let Ok(floats) = parse_npy_f32(&npy_bytes) {
                let voice_key = name.trim_end_matches(".npy").to_string();
                voices.insert(voice_key, floats);
            }
        }
        pos = data_start + actual_comp;
        if (flags & 0x0008) != 0 && pos + 16 <= bytes.len() && &bytes[pos..pos + 4] == b"PK\x07\x08" {
            pos += 16;
        }
    }
    if voices.is_empty() {
        return Err("no .npy voice tables found in .npz archive".to_string());
    }
    Ok(voices)
}

fn find_next_pk(slice: &[u8]) -> Option<usize> {
    slice.windows(4).position(|w| w == b"PK\x07\x08" || w == b"PK\x03\x04" || w == b"PK\x01\x02")
}

fn parse_npy_f32(data: &[u8]) -> Result<Vec<f32>, String> {
    if data.len() < 10 || &data[0..6] != b"\x93NUMPY" {
        return Err("invalid .npy magic".to_string());
    }
    let major = data[6];
    let (header_len, payload_offset) = if major == 1 {
        let len = u16::from_le_bytes([data[8], data[9]]) as usize;
        (len, 10 + len)
    } else if major >= 2 && data.len() >= 12 {
        let len = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
        (len, 12 + len)
    } else {
        return Err("unsupported .npy header version".to_string());
    };
    if payload_offset > data.len() || header_len == 0 {
        return Err("truncated .npy file".to_string());
    }
    let payload = &data[payload_offset..];
    let count = payload.len() / 4;
    let mut out = Vec::with_capacity(count);
    for chunk in payload.as_chunks::<4>().0 {
        out.push(f32::from_le_bytes(*chunk));
    }
    Ok(out)
}

/// Normalize German/English text for clean natural speech (units, °C, %, abbreviations, numbers).
pub fn normalize_tts_text(input: &str, language: &str) -> String {
    let mut text = input.replace('\n', " ").trim().to_string();
    if text.is_empty() {
        return text;
    }
    if language.to_ascii_lowercase().starts_with("de") {
        for (pat, rep) in [
            ("z. B.", "zum Beispiel"),
            ("z.B.", "zum Beispiel"),
            ("d. h.", "das heißt"),
            ("d.h.", "das heißt"),
            ("usw.", "und so weiter"),
            ("etc.", "ezetera"),
            ("ca.", "zirka"),
            ("Dr.", "Doktor"),
            ("Prof.", "Professor"),
            ("Std.", "Stunden"),
            ("Min.", "Minuten"),
            ("Sek.", "Sekunden"),
            ("°C", " Grad Celsius"),
            ("°", " Grad"),
            ("kWh", " Kilowattstunden"),
            ("%", " Prozent"),
            ("€", " Euro"),
        ] {
            text = text.replace(pat, rep);
        }
    } else {
        for (pat, rep) in [("°C", " degrees Celsius"), ("°F", " degrees Fahrenheit"), ("°", " degrees"), ("%", " percent")] {
            text = text.replace(pat, rep);
        }
    }
    // Expand standalone integers 0..999 in German/English so fallback G2P pronounces them cleanly.
    let is_de = language.to_ascii_lowercase().starts_with("de");
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            let clean = w.trim_matches(|c: char| matches!(c, ',' | '.' | '!' | '?' | ':'));
            let trail = &w[clean.len()..];
            if let Ok(n) = clean.parse::<u32>() {
                if n <= 999 {
                    return format!("{}{trail}", number_to_words(n, is_de));
                }
            }
            w.to_string()
        })
        .collect();
    words.join(" ")
}

fn number_to_words(n: u32, de: bool) -> String {
    if de {
        const UNITS: &[&str] = &[
            "null",
            "eins",
            "zwei",
            "drei",
            "vier",
            "fünf",
            "sechs",
            "sieben",
            "acht",
            "neun",
            "zehn",
            "elf",
            "zwölf",
            "dreizehn",
            "vierzehn",
            "fünfzehn",
            "sechzehn",
            "siebzehn",
            "achtzehn",
            "neunzehn",
        ];
        const TENS: &[&str] = &["", "", "zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig"];
        if n < 20 {
            return UNITS[n as usize].to_string();
        }
        if n < 100 {
            let u = (n % 10) as usize;
            let t = (n / 10) as usize;
            return if u == 0 {
                TENS[t].to_string()
            } else if u == 1 {
                format!("einund{}", TENS[t])
            } else {
                format!("{}und{}", UNITS[u], TENS[t])
            };
        }
        let h = (n / 100) as usize;
        let rem = n % 100;
        let h_str = if h == 1 { "einhundert".to_string() } else { format!("{}hundert", UNITS[h]) };
        return if rem == 0 { h_str } else { format!("{h_str}{}", number_to_words(rem, true)) };
    }
    const EN_UNITS: &[&str] = &[
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const EN_TENS: &[&str] = &["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    if n < 20 {
        return EN_UNITS[n as usize].to_string();
    }
    if n < 100 {
        let u = (n % 10) as usize;
        let t = (n / 10) as usize;
        return if u == 0 { EN_TENS[t].to_string() } else { format!("{} {}", EN_TENS[t], EN_UNITS[u]) };
    }
    let h = (n / 100) as usize;
    let rem = n % 100;
    if rem == 0 {
        format!("{} hundred", EN_UNITS[h])
    } else {
        format!("{} hundred {}", EN_UNITS[h], number_to_words(rem, false))
    }
}

/// Map any of Klar's 67 BCP-47 language tags to its corresponding `espeak-ng` voice identifier.
pub fn espeak_voice_for_lang(language: &str) -> String {
    let norm = language.trim().replace('_', "-").to_ascii_lowercase();
    match norm.as_str() {
        "" | "en" | "en-us" => "en-us".to_string(),
        "en-gb" => "en-gb".to_string(),
        "de" | "de-de" | "de-at" | "de-ch" => "de".to_string(),
        "pt-br" => "pt-br".to_string(),
        "zh" | "zh-cn" | "zh-tw" | "zh-hans" | "zh-hant" => "cmn".to_string(),
        "zh-hk" => "yue".to_string(),
        "sr-latn" => "sr".to_string(),
        other => other.split('-').next().unwrap_or("en-us").to_string(),
    }
}

/// Convert text into IPA phonemes using `espeak-ng` if available, falling back to pure-Rust G2P rules.
pub fn text_to_ipa(text: &str, language: &str) -> String {
    let lang_voice = espeak_voice_for_lang(language);
    if let Ok(output) = Command::new("espeak-ng").args(["-q", "--ipa=3", "-v", &lang_voice, text]).output() {
        if output.status.success() {
            let ipa = String::from_utf8_lossy(&output.stdout).replace(['\r', '\n', '_'], " ");
            let cleaned = ipa.split_whitespace().collect::<Vec<_>>().join(" ");
            if !cleaned.is_empty() {
                return cleaned;
            }
        }
    }
    fallback_rust_g2p(text, language)
}

/// Zero-dependency pure-Rust German/English rule-based G2P fallback producing Kokoro IPA.
fn fallback_rust_g2p(text: &str, language: &str) -> String {
    let is_de = language.to_ascii_lowercase().starts_with("de");
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut out = String::with_capacity(chars.len() * 2);
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let next2 = chars.get(i + 2).copied();
        if is_de {
            if c == 's' && next == Some('c') && next2 == Some('h') {
                out.push('\u{0283}'); // ʃ
                i += 3;
                continue;
            }
            if c == 'c' && next == Some('h') {
                let prev = i.checked_sub(1).and_then(|j| chars.get(j).copied());
                out.push(if matches!(prev, Some('a' | 'o' | 'u')) { '\u{03c7}' } else { '\u{00e7}' });
                i += 2;
                continue;
            }
            if c == 'e' && matches!(next, Some('i' | 'y')) {
                out.push_str("a\u{026a}");
                i += 2;
                continue;
            }
            if c == 'i' && next == Some('e') {
                out.push_str("i\u{02d0}");
                i += 2;
                continue;
            }
            if c == 'a' && next == Some('u') {
                out.push_str("a\u{028a}");
                i += 2;
                continue;
            }
            if matches!(c, 'e' | 'ä') && next == Some('u') {
                out.push_str("\u{0254}\u{026a}");
                i += 2;
                continue;
            }
            if c == 'n' && next == Some('g') {
                out.push('\u{014b}');
                i += 2;
                continue;
            }
            if c == 's' && matches!(next, Some('p' | 't')) && (i == 0 || chars[i - 1] == ' ') {
                out.push('\u{0283}');
                i += 1;
                continue;
            }
            match c {
                'ä' => out.push('\u{025b}'),
                'ö' => out.push('\u{00f8}'),
                'ü' => out.push('y'),
                'ß' => out.push('s'),
                'w' => out.push('v'),
                'v' => out.push('f'),
                'z' => out.push_str("ts"),
                'g' => out.push('\u{0261}'),
                'r' => out.push('\u{0281}'),
                _ => out.push(c),
            }
        } else {
            if c == 't' && next == Some('h') {
                out.push('\u{03b8}');
                i += 2;
                continue;
            }
            if c == 's' && next == Some('h') {
                out.push('\u{0283}');
                i += 2;
                continue;
            }
            if c == 'c' && next == Some('h') {
                out.push('\u{02a7}');
                i += 2;
                continue;
            }
            if c == 'n' && next == Some('g') {
                out.push('\u{014b}');
                i += 2;
                continue;
            }
            out.push(if c == 'g' { '\u{0261}' } else { c });
        }
        i += 1;
    }
    out
}

pub fn ipa_to_kokoro_tokens(ipa: &str) -> Vec<i64> {
    let mut ids = Vec::with_capacity(ipa.len() + 2);
    ids.push(0);
    for ch in ipa.chars() {
        if ids.len() >= MAX_KOKORO_TOKENS - 1 {
            break;
        }
        if let Some(id) = kokoro_ipa_id(ch) {
            ids.push(id);
        }
    }
    ids.push(0);
    ids
}

pub fn split_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        cur.push(ch);
        if matches!(ch, '.' | '!' | '?') && cur.trim().len() >= 2 {
            sentences.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        sentences.push(cur.trim().to_string());
    }
    sentences
}

#[cfg(feature = "voice-onnx")]
struct LoadedKokoro {
    model_path: PathBuf,
    accel: SttAccelerator,
    session: Session,
    voices: HashMap<String, Vec<f32>>,
}

pub struct KokoroOnnxEngine {
    models_dir: PathBuf,
    #[allow(dead_code)]
    threads: usize,
    #[cfg(feature = "voice-onnx")]
    cache: Mutex<Option<LoadedKokoro>>,
    #[cfg(feature = "voice-onnx")]
    token_cache: RwLock<HashMap<String, Vec<i64>>>,
}

impl KokoroOnnxEngine {
    pub fn new(models_dir: PathBuf, threads: usize) -> Self {
        Self {
            models_dir,
            threads: threads.max(1),
            #[cfg(feature = "voice-onnx")]
            cache: Mutex::new(None),
            #[cfg(feature = "voice-onnx")]
            token_cache: RwLock::new(HashMap::new()),
        }
    }

    pub fn clear_cache(&self) {
        #[cfg(feature = "voice-onnx")]
        {
            *self.cache.lock() = None;
            self.token_cache.write().clear();
        }
    }

    /// Pre-phonemize a sentence into cached Kokoro IPA token IDs (lock-free & parallel-safe across sentences).
    pub fn phonemize_cached(&self, text: &str, language: &str) -> Vec<i64> {
        #[cfg(feature = "voice-onnx")]
        let key = format!("{language}|{text}");
        #[cfg(feature = "voice-onnx")]
        if let Some(hit) = self.token_cache.read().get(&key).cloned() {
            return hit;
        }
        let normalized = normalize_tts_text(text, language);
        let ipa = text_to_ipa(&normalized, language);
        let tokens = ipa_to_kokoro_tokens(&ipa);
        #[cfg(feature = "voice-onnx")]
        {
            let mut map = self.token_cache.write();
            if map.len() >= 256 {
                map.clear();
            }
            map.insert(key, tokens.clone());
        }
        tokens
    }

    pub fn is_available(&self, custom_dir: &str) -> bool {
        cfg!(feature = "voice-onnx") && resolve_kokoro_paths(&self.models_dir, custom_dir).is_some()
    }

    pub fn available_voices(&self, custom_dir: &str) -> Vec<String> {
        let Some((_, voices_path)) = resolve_kokoro_paths(&self.models_dir, custom_dir) else {
            return Vec::new();
        };
        load_npz_voices(&voices_path).map(|m| m.into_keys().collect()).unwrap_or_default()
    }

    /// Synthesize one sentence into 24 kHz mono f32 samples directly via ONNX Runtime (with automatic zero-crash CPU fallback).
    pub fn synthesize_sentence(
        &self,
        text: &str,
        voice: &str,
        speed: f32,
        language: &str,
        accel: SttAccelerator,
        custom_dir: &str,
    ) -> Result<Vec<f32>, String> {
        self.synthesize_sentence_inner(text, voice, speed, language, accel, custom_dir, true)
    }

    /// Benchmark-mode Kokoro synthesis without silent CPU fallback so GPU/NPU/Hybrid issues surface honestly.
    pub fn synthesize_sentence_strict(
        &self,
        text: &str,
        voice: &str,
        speed: f32,
        language: &str,
        accel: SttAccelerator,
        custom_dir: &str,
    ) -> Result<Vec<f32>, String> {
        self.synthesize_sentence_inner(text, voice, speed, language, accel, custom_dir, false)
    }

    #[allow(clippy::too_many_arguments)]
    fn synthesize_sentence_inner(
        &self,
        text: &str,
        voice: &str,
        speed: f32,
        language: &str,
        accel: SttAccelerator,
        custom_dir: &str,
        allow_cpu_fallback: bool,
    ) -> Result<Vec<f32>, String> {
        #[cfg(not(feature = "voice-onnx"))]
        {
            let _ = (text, voice, speed, language, accel, custom_dir, allow_cpu_fallback);
            Err("Binary compiled without voice-onnx feature".to_string())
        }
        #[cfg(feature = "voice-onnx")]
        {
            let (model_path, voices_path) = resolve_kokoro_paths(&self.models_dir, custom_dir)
                .ok_or_else(|| "Kokoro ONNX model (kokoro-martin.onnx + voices-martin.npz) not found".to_string())?;
            let tokens = self.phonemize_cached(text, language);
            if tokens.len() <= 2 {
                return Ok(Vec::new());
            }

            let mut guard = self.cache.lock();
            let needs_load = match guard.as_ref() {
                Some(c) => c.model_path != model_path || c.accel != accel,
                None => true,
            };
            if needs_load {
                let env = shared_ort_env()?;
                let sess_res = build_ort_session_builder(env, accel, self.threads, SessionRole::Tts).and_then(|mut b| {
                    b.commit_from_file(&model_path).map_err(|e| format!("kokoro onnx load failed ({}): {e}", model_path.display()))
                });
                let session = match sess_res {
                    Ok(s) => s,
                    Err(e) if allow_cpu_fallback && accel != SttAccelerator::Cpu => {
                        drop(guard);
                        warn!("Kokoro ONNX failed to load on {:?} ({e}) — falling back to CPU", accel);
                        return self.synthesize_sentence_inner(text, voice, speed, language, SttAccelerator::Cpu, custom_dir, false);
                    }
                    Err(e) => return Err(e),
                };
                let voices = load_npz_voices(&voices_path)?;
                info!(
                    "Loaded Kokoro ONNX TTS ({}, accel={}, threads={}, voices={})",
                    model_path.display(),
                    accel.as_str(),
                    self.threads,
                    voices.len()
                );
                *guard = Some(LoadedKokoro { model_path, accel, session, voices });
            }

            let loaded = guard.as_mut().ok_or_else(|| "kokoro cache empty".to_string())?;
            let voice_bank = loaded
                .voices
                .get(voice)
                .or_else(|| loaded.voices.get("martin"))
                .or_else(|| loaded.voices.values().next())
                .ok_or_else(|| "no voice embeddings in voices.npz".to_string())?;
            let phoneme_len = tokens.len().saturating_sub(2);
            let num_rows = (voice_bank.len() / 256).max(1);
            let row_idx = phoneme_len.min(num_rows - 1);
            let style = voice_bank[row_idx * 256..(row_idx + 1) * 256].to_vec();

            let tokens_t = Tensor::from_array(([1usize, tokens.len()], tokens)).map_err(|e| format!("kokoro tokens tensor: {e}"))?;
            let style_t = Tensor::from_array(([1usize, 256], style)).map_err(|e| format!("kokoro style tensor: {e}"))?;
            let speed_t = Tensor::from_array(([1usize], vec![speed.clamp(0.5, 2.0)])).map_err(|e| format!("kokoro speed tensor: {e}"))?;

            let input_name = loaded.session.inputs().first().map(|i| i.name().to_string()).unwrap_or_else(|| "tokens".to_string());
            let run_res = loaded
                .session
                .run(ort::inputs![
                    input_name.as_str() => tokens_t,
                    "style" => style_t,
                    "speed" => speed_t,
                ])
                .map_err(|e| format!("kokoro run failed: {e}"))
                .and_then(|out| {
                    out[0].try_extract_tensor::<f32>().map(|(_, w)| w.to_vec()).map_err(|e| format!("kokoro waveform extract: {e}"))
                });
            if let Err(e) = &run_res {
                if allow_cpu_fallback && accel != SttAccelerator::Cpu {
                    *guard = None;
                    drop(guard);
                    warn!("Kokoro ONNX failed at runtime on {:?} ({e}) — falling back to CPU", accel);
                    return self.synthesize_sentence_inner(text, voice, speed, language, SttAccelerator::Cpu, custom_dir, false);
                }
            }
            run_res
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizer_and_ipa_produce_valid_kokoro_tokens() {
        let norm = normalize_tts_text("Es sind 21 °C und z.B. 50% im Wohnzimmer.", "de");
        assert!(norm.contains("einundzwanzig"), "{norm}");
        assert!(norm.contains("zum Beispiel"), "{norm}");
        assert!(norm.contains("Prozent"), "{norm}");
        let ipa = fallback_rust_g2p(&norm, "de");
        let tokens = ipa_to_kokoro_tokens(&ipa);
        assert_eq!(tokens.first().copied(), Some(0));
        assert_eq!(tokens.last().copied(), Some(0));
        assert!(tokens.len() > 10);
    }
}
