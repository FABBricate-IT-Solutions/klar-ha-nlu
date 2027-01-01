//! Log-Mel spectrogram extractors (Whisper Slaney & NeMo/Cohere) and Hugging Face / SentencePiece token decoders.

use rustfft::{num_complex::Complex, FftPlanner};
use serde_json::Value;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::fs;
use std::path::Path;

/// Whisper Slaney Mel spectrogram (`[1, n_mels, 3000]` flattened row-major `[n_mels * 3000]`).
pub fn whisper_log_mel(audio: &[f32], n_mels: usize) -> Vec<f32> {
    const N_FFT: usize = 400;
    const HOP: usize = 160;
    const N_SAMPLES: usize = 480_000; // 30s @ 16 kHz
    const N_FRAMES: usize = 3000;
    const N_BINS: usize = N_FFT / 2 + 1;

    // Pad or trim to 30 seconds, plus reflect padding of N_FFT / 2 on each side.
    let mut padded = vec![0.0_f32; N_SAMPLES + N_FFT];
    let pad = N_FFT / 2;
    let copy_len = audio.len().min(N_SAMPLES);
    padded[pad..pad + copy_len].copy_from_slice(&audio[..copy_len]);
    for (i, slot) in padded.iter_mut().enumerate().take(pad) {
        let src = (pad - i).min(copy_len.saturating_sub(1));
        *slot = if copy_len > 0 { audio[src] } else { 0.0 };
    }

    let window: Vec<f32> = (0..N_FFT).map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / N_FFT as f32).cos())).collect();
    let filters = slaney_mel_filterbank(16_000.0, N_FFT, n_mels, 0.0, 8000.0);

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N_FFT);
    let mut buf = vec![Complex::new(0.0_f32, 0.0); N_FFT];
    let mut mag = vec![0.0_f32; N_BINS];
    let mut out = vec![0.0_f32; n_mels * N_FRAMES];

    let mut max_val = f32::NEG_INFINITY;
    for frame in 0..N_FRAMES {
        let start = frame * HOP;
        for i in 0..N_FFT {
            buf[i] = Complex::new(padded[start + i] * window[i], 0.0);
        }
        fft.process(&mut buf);
        for k in 0..N_BINS {
            let c = buf[k];
            mag[k] = c.re * c.re + c.im * c.im;
        }
        for m in 0..n_mels {
            let row = &filters[m * N_BINS..(m + 1) * N_BINS];
            let mut sum = 0.0_f32;
            for k in 0..N_BINS {
                sum += row[k] * mag[k];
            }
            let log_v = sum.max(1e-10).log10();
            if log_v > max_val {
                max_val = log_v;
            }
            out[m * N_FRAMES + frame] = log_v;
        }
    }

    let floor = max_val - 8.0;
    for v in &mut out {
        *v = ((*v).max(floor) + 4.0) / 4.0;
    }
    out
}

/// NeMo / Cohere 128-mel log-mel spectrogram (`[1, 128, frames]` flattened row-major `[128 * frames]`).
pub fn nemo_log_mel_128(audio: &[f32]) -> (Vec<f32>, usize) {
    const N_FFT: usize = 512;
    const WIN_LEN: usize = 400;
    const HOP: usize = 160;
    const N_MELS: usize = 128;
    const N_BINS: usize = N_FFT / 2 + 1;
    const PREEMPH: f32 = 0.97;

    if audio.is_empty() {
        return (vec![0.0; N_MELS], 1);
    }

    let mut pre = Vec::with_capacity(audio.len());
    pre.push(audio[0]);
    for i in 1..audio.len() {
        pre.push(audio[i] - PREEMPH * audio[i - 1]);
    }

    let pad = N_FFT / 2;
    let mut padded = vec![0.0_f32; pre.len() + N_FFT];
    padded[pad..pad + pre.len()].copy_from_slice(&pre);

    let frames = (pre.len() / HOP) + 1;
    let mut window = vec![0.0_f32; N_FFT];
    let win_offset = (N_FFT - WIN_LEN) / 2;
    for i in 0..WIN_LEN {
        window[win_offset + i] = 0.5 * (1.0 - (2.0 * PI * i as f32 / (WIN_LEN - 1) as f32).cos());
    }
    let filters = slaney_mel_filterbank(16_000.0, N_FFT, N_MELS, 0.0, 8000.0);

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N_FFT);
    let mut buf = vec![Complex::new(0.0_f32, 0.0); N_FFT];
    let mut mag = vec![0.0_f32; N_BINS];
    let mut out = vec![0.0_f32; N_MELS * frames];

    for frame in 0..frames {
        let start = frame * HOP;
        for i in 0..N_FFT {
            let s = padded.get(start + i).copied().unwrap_or(0.0);
            buf[i] = Complex::new(s * window[i], 0.0);
        }
        fft.process(&mut buf);
        for k in 0..N_BINS {
            let c = buf[k];
            mag[k] = c.re * c.re + c.im * c.im;
        }
        for m in 0..N_MELS {
            let row = &filters[m * N_BINS..(m + 1) * N_BINS];
            let mut sum = 0.0_f32;
            for k in 0..N_BINS {
                sum += row[k] * mag[k];
            }
            out[m * frames + frame] = (sum + 5.9604645e-8).ln();
        }
    }

    // Per-feature mean/std normalization (NeMo / Cohere standard).
    for m in 0..N_MELS {
        let row = &mut out[m * frames..(m + 1) * frames];
        let mean = row.iter().sum::<f32>() / frames as f32;
        let var = row.iter().map(|&x| (x - mean) * (x - mean)).sum::<f32>() / (frames.saturating_sub(1).max(1) as f32);
        let denom = var.sqrt() + 1e-5;
        for v in row {
            *v = (*v - mean) / denom;
        }
    }
    (out, frames)
}

fn hz_to_mel_slaney(hz: f32) -> f32 {
    const F_SP: f32 = 200.0 / 3.0;
    const MIN_LOG_HZ: f32 = 1000.0;
    const MIN_LOG_MEL: f32 = MIN_LOG_HZ / F_SP;
    let logstep = (6.4_f32).ln() / 27.0;
    if hz >= MIN_LOG_HZ {
        MIN_LOG_MEL + (hz / MIN_LOG_HZ).ln() / logstep
    } else {
        hz / F_SP
    }
}

fn mel_to_hz_slaney(mel: f32) -> f32 {
    const F_SP: f32 = 200.0 / 3.0;
    const MIN_LOG_HZ: f32 = 1000.0;
    const MIN_LOG_MEL: f32 = MIN_LOG_HZ / F_SP;
    let logstep = (6.4_f32).ln() / 27.0;
    if mel >= MIN_LOG_MEL {
        MIN_LOG_HZ * (logstep * (mel - MIN_LOG_MEL)).exp()
    } else {
        mel * F_SP
    }
}

fn slaney_mel_filterbank(sr: f32, n_fft: usize, n_mels: usize, fmin: f32, fmax: f32) -> Vec<f32> {
    let n_bins = n_fft / 2 + 1;
    let fft_freqs: Vec<f32> = (0..n_bins).map(|i| i as f32 * sr / n_fft as f32).collect();
    let min_mel = hz_to_mel_slaney(fmin);
    let max_mel = hz_to_mel_slaney(fmax);
    let mel_pts: Vec<f32> =
        (0..n_mels + 2).map(|i| mel_to_hz_slaney(min_mel + (max_mel - min_mel) * i as f32 / (n_mels + 1) as f32)).collect();

    let mut weights = vec![0.0_f32; n_mels * n_bins];
    for m in 0..n_mels {
        let f_left = mel_pts[m];
        let f_center = mel_pts[m + 1];
        let f_right = mel_pts[m + 2];
        let enorm = 2.0 / (f_right - f_left).max(1e-6);
        for (k, &f) in fft_freqs.iter().enumerate() {
            let lower = (f - f_left) / (f_center - f_left).max(1e-6);
            let upper = (f_right - f) / (f_right - f_center).max(1e-6);
            weights[m * n_bins + k] = lower.min(upper).max(0.0) * enorm;
        }
    }
    weights
}

/// Lightweight tokenizer decoded directly from Hugging Face `tokenizer.json`.
#[derive(Debug, Clone)]
pub struct HfTokenizer {
    pub id_to_token: HashMap<i64, String>,
    pub token_to_id: HashMap<String, i64>,
    pub special_ids: HashMap<i64, String>,
    pub byte_level: bool,
}

impl HfTokenizer {
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("read tokenizer {}: {e}", path.display()))?;
        Self::parse_json(&raw)
    }

    pub fn parse_json(raw: &str) -> Result<Self, String> {
        let root: Value = serde_json::from_str(raw).map_err(|e| format!("invalid tokenizer.json: {e}"))?;
        let mut id_to_token = HashMap::new();
        let mut token_to_id = HashMap::new();
        let mut special_ids = HashMap::new();

        if let Some(vocab) = root.pointer("/model/vocab").and_then(|v| v.as_object()) {
            for (tok, id_v) in vocab {
                if let Some(id) = id_v.as_i64() {
                    id_to_token.insert(id, tok.clone());
                    token_to_id.insert(tok.clone(), id);
                }
            }
        } else if let Some(vocab_arr) = root.pointer("/model/vocab").and_then(|v| v.as_array()) {
            for (idx, item) in vocab_arr.iter().enumerate() {
                if let Some(tok) = item.as_array().and_then(|a| a.first()).and_then(|v| v.as_str()) {
                    let id = idx as i64;
                    id_to_token.insert(id, tok.to_string());
                    token_to_id.insert(tok.to_string(), id);
                }
            }
        }

        if let Some(added) = root.get("added_tokens").and_then(|v| v.as_array()) {
            for item in added {
                if let (Some(id), Some(content)) = (item.get("id").and_then(|v| v.as_i64()), item.get("content").and_then(|v| v.as_str())) {
                    id_to_token.insert(id, content.to_string());
                    token_to_id.insert(content.to_string(), id);
                    if item.get("special").and_then(|v| v.as_bool()).unwrap_or(false)
                        || (content.starts_with("<|") && content.ends_with("|>"))
                    {
                        special_ids.insert(id, content.to_string());
                    }
                }
            }
        }

        let decoder_type = root.pointer("/decoder/type").and_then(|v| v.as_str()).unwrap_or("");
        let byte_level = decoder_type.eq_ignore_ascii_case("ByteLevel")
            || root.pointer("/pre_tokenizer/type").and_then(|v| v.as_str()) == Some("ByteLevel");

        Ok(Self { id_to_token, token_to_id, special_ids, byte_level })
    }

    pub fn token_id(&self, token: &str) -> Option<i64> {
        self.token_to_id.get(token).copied()
    }

    /// Encode text (e.g. ASR boost prompt) into token IDs via greedy longest-match over the vocab.
    pub fn encode(&self, text: &str, max_tokens: usize) -> Vec<i64> {
        let trimmed = text.trim();
        if trimmed.is_empty() || max_tokens == 0 {
            return Vec::new();
        }
        let encoded_str = if self.byte_level {
            encode_gpt2_byte_level(&format!(" {trimmed}"))
        } else {
            format!("\u{2581}{}", trimmed.replace(' ', "\u{2581}"))
        };
        let chars: Vec<char> = encoded_str.chars().collect();
        let mut ids = Vec::with_capacity(max_tokens.min(64));
        let mut i = 0usize;
        while i < chars.len() && ids.len() < max_tokens {
            let max_end = (i + 24).min(chars.len());
            let mut matched: Option<(usize, i64)> = None;
            for end in (i + 1..=max_end).rev() {
                let piece: String = chars[i..end].iter().collect();
                if let Some(&id) = self.token_to_id.get(&piece) {
                    if !self.special_ids.contains_key(&id) {
                        matched = Some((end, id));
                        break;
                    }
                }
            }
            if let Some((next_i, id)) = matched {
                ids.push(id);
                i = next_i;
            } else {
                i += 1;
            }
        }
        ids
    }

    pub fn decode(&self, ids: &[i64]) -> String {
        let mut raw = String::new();
        for &id in ids {
            if self.special_ids.contains_key(&id) {
                continue;
            }
            if let Some(tok) = self.id_to_token.get(&id) {
                if tok.starts_with("<|") && tok.ends_with("|>") {
                    continue;
                }
                raw.push_str(tok);
            }
        }
        if self.byte_level {
            decode_gpt2_byte_level(&raw).trim().to_string()
        } else {
            raw.replace('\u{2581}', " ").trim().to_string()
        }
    }
}

/// Decode Parakeet / NeMo `vocab.txt` (`<token> <id>` per line) into clean text.
pub fn load_vocab_txt(path: &Path) -> Result<Vec<String>, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("read vocab {}: {e}", path.display()))?;
    let mut entries: Vec<(usize, String)> = Vec::new();
    let mut max_id = 0usize;
    for line in raw.lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((tok, id_str)) = trimmed.rsplit_once(' ') {
            if let Ok(id) = id_str.trim().parse::<usize>() {
                max_id = max_id.max(id);
                entries.push((id, tok.to_string()));
            }
        }
    }
    let mut vocab = vec![String::new(); max_id + 1];
    for (id, tok) in entries {
        vocab[id] = tok;
    }
    Ok(vocab)
}

pub fn decode_sentencepiece_ids(vocab: &[String], ids: &[usize]) -> String {
    let mut out = String::new();
    for &id in ids {
        if let Some(tok) = vocab.get(id) {
            if tok == "<blk>" || tok == "<unk>" || tok.starts_with("<|") {
                continue;
            }
            out.push_str(tok);
        }
    }
    out.replace('\u{2581}', " ").trim().to_string()
}

/// Forward GPT-2 / Whisper byte-level BPE unicode mapping (`bytes_to_unicode`).
fn encode_gpt2_byte_level(input: &str) -> String {
    let mut table = ['\0'; 256];
    let mut bs: Vec<u8> = Vec::with_capacity(256);
    for b in b'!'..=b'~' {
        bs.push(b);
    }
    for b in 0xA1u8..=0xACu8 {
        bs.push(b);
    }
    for b in 0xAEu8..=0xFFu8 {
        bs.push(b);
    }
    let mut cs: Vec<u32> = bs.iter().map(|&b| b as u32).collect();
    let mut n = 0u32;
    for b in 0u8..=255u8 {
        if !bs.contains(&b) {
            bs.push(b);
            cs.push(256 + n);
            n += 1;
        }
    }
    for (&b, &c) in bs.iter().zip(cs.iter()) {
        table[b as usize] = char::from_u32(c).unwrap_or(' ');
    }
    input.as_bytes().iter().map(|&b| table[b as usize]).collect()
}

/// Inverse GPT-2 / Whisper byte-level BPE unicode mapping (`bytes_to_unicode`).
fn decode_gpt2_byte_level(input: &str) -> String {
    let mut map: HashMap<char, u8> = HashMap::with_capacity(256);
    let mut bs: Vec<u8> = Vec::with_capacity(256);
    for b in b'!'..=b'~' {
        bs.push(b);
    }
    for b in 0xA1u8..=0xACu8 {
        bs.push(b);
    }
    for b in 0xAEu8..=0xFFu8 {
        bs.push(b);
    }
    let mut cs: Vec<u32> = bs.iter().map(|&b| b as u32).collect();
    let mut n = 0u32;
    for b in 0u8..=255u8 {
        if !bs.contains(&b) {
            bs.push(b);
            cs.push(256 + n);
            n += 1;
        }
    }
    for (&b, &c) in bs.iter().zip(cs.iter()) {
        if let Some(ch) = char::from_u32(c) {
            map.insert(ch, b);
        }
    }

    let mut bytes = Vec::with_capacity(input.len());
    for ch in input.chars() {
        if let Some(&b) = map.get(&ch) {
            bytes.push(b);
        } else {
            let mut tmp = [0u8; 4];
            bytes.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whisper_mel_produces_expected_shape_and_finite_values() {
        let audio = vec![0.1_f32; 16_000];
        let mel80 = whisper_log_mel(&audio, 80);
        assert_eq!(mel80.len(), 80 * 3000);
        assert!(mel80.iter().all(|v| v.is_finite()));
        let mel128 = whisper_log_mel(&audio, 128);
        assert_eq!(mel128.len(), 128 * 3000);
    }

    #[test]
    fn nemo_mel_produces_128_bins_and_finite_values() {
        let audio = vec![0.05_f32; 16_000];
        let (mel, frames) = nemo_log_mel_128(&audio);
        assert_eq!(frames, 101);
        assert_eq!(mel.len(), 128 * frames);
        assert!(mel.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn byte_level_bpe_decodes_german_umlauts_and_spaces() {
        // GPT-2 byte-level encoding: 'Ġ' (U+0120) -> space (0x20), "KÃ¼che" -> "Küche"
        let tok_json = r#"{
            "decoder": { "type": "ByteLevel" },
            "model": { "vocab": { "Licht": 1, "Ġin": 2, "Ġder": 3, "ĠK": 4, "Ã¼": 5, "che": 6 } },
            "added_tokens": [
                { "id": 50258, "content": "<|startoftranscript|>", "special": true },
                { "id": 50261, "content": "<|de|>", "special": true }
            ]
        }"#;
        let tok = HfTokenizer::parse_json(tok_json).unwrap();
        assert_eq!(tok.token_id("<|de|>"), Some(50261));
        assert_eq!(tok.decode(&[50258, 50261, 1, 2, 3, 4, 5, 6]), "Licht in der Küche");
    }

    #[test]
    fn sentencepiece_decodes_cleanly() {
        let vocab = vec!["<blk>".into(), "\u{2581}Mach".into(), "\u{2581}das".into(), "\u{2581}Licht".into(), "\u{2581}an".into()];
        assert_eq!(decode_sentencepiece_ids(&vocab, &[0, 1, 2, 3, 4]), "Mach das Licht an");
    }
}
