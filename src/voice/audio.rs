//! Pure-Rust audio utilities: PCM/WAV encoding, resampling, AGC, loudness normalization & peaks.

use crate::voice::config::SAMPLE_RATE;
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use std::f32::consts::PI;
use std::fs;
use std::io::Cursor;
use std::path::Path;

pub use crate::voice::denoise::spectral_denoise;

/// Convert little-endian signed 16-bit mono PCM bytes to `f32` in `[-1.0, 1.0]`.
pub fn pcm16_to_f32(pcm: &[u8]) -> Vec<f32> {
    let (chunks, _) = pcm.as_chunks::<2>();
    let mut out = Vec::with_capacity(chunks.len());
    for &chunk in chunks {
        let sample = i16::from_le_bytes(chunk);
        out.push(sample as f32 / 32768.0);
    }
    out
}

/// Convert `f32` samples in `[-1.0, 1.0]` to little-endian signed 16-bit mono PCM bytes.
pub fn f32_to_pcm16(audio: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(audio.len() * 2);
    for &s in audio {
        let q = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

/// Linear resampler with anti-aliasing boxcar pre-filter when downsampling (e.g. 48 kHz -> 16 kHz).
pub fn resample_linear(audio: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if audio.is_empty() || src_rate == dst_rate || src_rate == 0 || dst_rate == 0 {
        return audio.to_vec();
    }
    let filtered: Vec<f32> = if src_rate > dst_rate {
        let ratio = ((src_rate as f32 / dst_rate as f32).round() as usize).max(1);
        if ratio > 1 && audio.len() >= ratio {
            let half = ratio / 2;
            let mut out = Vec::with_capacity(audio.len());
            for i in 0..audio.len() {
                let lo = i.saturating_sub(half);
                let hi = (lo + ratio).min(audio.len());
                let sum: f32 = audio[lo..hi].iter().sum();
                out.push(sum / (hi - lo) as f32);
            }
            out
        } else {
            audio.to_vec()
        }
    } else {
        audio.to_vec()
    };

    let dst_len = ((filtered.len() as f64 * dst_rate as f64 / src_rate as f64).round() as usize).max(1);
    if filtered.len() == 1 {
        return vec![filtered[0]; dst_len];
    }
    let mut out = Vec::with_capacity(dst_len);
    let max_idx = (filtered.len() - 1) as f64;
    let step = if dst_len > 1 { max_idx / (dst_len - 1) as f64 } else { 0.0 };
    for i in 0..dst_len {
        let pos = (i as f64 * step).min(max_idx);
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let a = filtered[idx];
        let b = filtered[(idx + 1).min(filtered.len() - 1)];
        out.push(a + (b - a) * frac);
    }
    out
}

/// Decode WAV bytes (integer or float, any channel count or sample rate) to 16 kHz mono `f32`.
pub fn decode_wav_bytes(data: &[u8], target_rate: u32) -> Result<Vec<f32>, String> {
    let mut reader = WavReader::new(Cursor::new(data)).map_err(|e| format!("invalid WAV: {e}"))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let raw: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Float, 32) => reader.samples::<f32>().collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?,
        (SampleFormat::Int, 8) => {
            reader.samples::<i8>().map(|r| r.map(|v| v as f32 / 128.0)).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        }
        (SampleFormat::Int, 16) => {
            reader.samples::<i16>().map(|r| r.map(|v| v as f32 / 32768.0)).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        }
        (SampleFormat::Int, 24) => {
            reader.samples::<i32>().map(|r| r.map(|v| v as f32 / 8_388_608.0)).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        }
        (SampleFormat::Int, 32) => reader
            .samples::<i32>()
            .map(|r| r.map(|v| v as f32 / 2_147_483_648.0))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?,
        (fmt, bits) => return Err(format!("unsupported WAV format: {fmt:?} {bits}-bit")),
    };

    let mono: Vec<f32> =
        if channels > 1 { raw.chunks_exact(channels).map(|ch| ch.iter().sum::<f32>() / channels as f32).collect() } else { raw };
    Ok(resample_linear(&mono, spec.sample_rate, target_rate))
}

pub fn read_wav(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    decode_wav_bytes(&bytes, SAMPLE_RATE)
}

/// Encode mono `f32` audio as 16-bit PCM WAV bytes.
pub fn encode_wav_bytes(audio: &[f32], sample_rate: u32) -> Result<Vec<u8>, String> {
    let mut cursor = Cursor::new(Vec::with_capacity(audio.len() * 2 + 64));
    let spec = WavSpec { channels: 1, sample_rate, bits_per_sample: 16, sample_format: SampleFormat::Int };
    {
        let mut writer = WavWriter::new(&mut cursor, spec).map_err(|e| e.to_string())?;
        for &s in audio {
            let q = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
            writer.write_sample(q).map_err(|e| e.to_string())?;
        }
        writer.finalize().map_err(|e| e.to_string())?;
    }
    Ok(cursor.into_inner())
}

pub fn write_wav(path: &Path, audio: &[f32]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = encode_wav_bytes(audio, SAMPLE_RATE)?;
    let tmp = path.with_extension("wav.part");
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Return RMS loudness in dBFS (floored at -96.0 dBFS).
pub fn rms_dbfs(audio: &[f32]) -> f32 {
    if audio.is_empty() {
        return -96.0;
    }
    let sum_sq: f64 = audio.iter().map(|&s| (s as f64) * (s as f64)).sum();
    let rms = (sum_sq / audio.len() as f64).sqrt();
    if rms <= 1e-5 {
        return -96.0;
    }
    ((20.0 * rms.log10()) as f32 * 10.0).round() / 10.0
}

/// Compute normalized peak waveform buckets in `[0.0, 1.0]` for timeline rendering.
pub fn waveform_peaks(audio: &[f32], buckets: usize) -> Vec<f32> {
    if audio.is_empty() || buckets == 0 {
        return Vec::new();
    }
    let n = audio.len();
    if n <= buckets {
        return audio.iter().map(|&v| (v.abs() * 1000.0).round() / 1000.0).collect();
    }
    let mut peaks = Vec::with_capacity(buckets);
    for i in 0..buckets {
        let lo = i * n / buckets;
        let hi = ((i + 1) * n / buckets).max(lo + 1).min(n);
        let peak = audio[lo..hi].iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()));
        peaks.push((peak * 1000.0).round() / 1000.0);
    }
    peaks
}

/// Append clean digital silence so STT models never truncate the final word.
pub fn append_trailing_silence(audio: &[f32], silence_s: f32) -> Vec<f32> {
    if audio.is_empty() || silence_s <= 0.0 {
        return audio.to_vec();
    }
    let pad = (silence_s * SAMPLE_RATE as f32).round() as usize;
    let mut out = Vec::with_capacity(audio.len() + pad);
    out.extend_from_slice(audio);
    out.resize(audio.len() + pad, 0.0);
    out
}

/// Second-order biquad high-pass filter (80 Hz at 16 kHz) removing DC offset & room rumble.
pub fn highpass_filter(audio: &[f32], cutoff_hz: f32, sample_rate: u32) -> Vec<f32> {
    if audio.len() < 4 || cutoff_hz <= 0.0 {
        return audio.to_vec();
    }
    let w0 = 2.0 * PI * cutoff_hz / sample_rate as f32;
    let cos_w0 = w0.cos();
    let alpha = w0.sin() / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
    let b0 = (1.0 + cos_w0) * 0.5;
    let b1 = -(1.0 + cos_w0);
    let b2 = (1.0 + cos_w0) * 0.5;
    let a0 = 1.0 + alpha;
    let a1 = -2.0 * cos_w0;
    let a2 = 1.0 - alpha;

    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    let mut out = Vec::with_capacity(audio.len());
    let (mut x1, mut x2, mut y1, mut y2) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
    for &x0 in audio {
        let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        out.push(y0.clamp(-1.0, 1.0));
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
    }
    out
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    const KNEE: f32 = 0.90;
    let a = x.abs();
    if a <= KNEE {
        x
    } else {
        let excess = (a - KNEE) / (1.0 - KNEE);
        x.signum() * (KNEE + (1.0 - KNEE) * excess.tanh())
    }
}

/// Real-time streaming Automatic Gain Control (AGC) for far-field Assist Satellites.
#[derive(Debug, Clone)]
pub struct StreamingAgc {
    gain: f32,
    initialized: bool,
    target_peak: f32,
    min_active_peak: f32,
    max_gain: f32,
}

impl Default for StreamingAgc {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamingAgc {
    pub fn new() -> Self {
        Self { gain: 1.0, initialized: false, target_peak: 0.35, min_active_peak: 0.001, max_gain: 36.0 }
    }

    pub fn current_gain(&self) -> f32 {
        self.gain
    }

    pub fn process(&mut self, chunk: &[f32]) -> Vec<f32> {
        if chunk.is_empty() {
            return Vec::new();
        }
        let chunk_peak = chunk.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()));
        let prev_gain = self.gain;

        if chunk_peak >= self.min_active_peak {
            let desired = (self.target_peak / chunk_peak).clamp(1.0, self.max_gain);
            if !self.initialized {
                self.gain = desired;
                self.initialized = true;
            } else if desired < self.gain {
                self.gain += (desired - self.gain) * 0.45;
            } else {
                self.gain += (desired - self.gain) * 0.18;
            }
        }

        let start_g = if self.initialized && prev_gain == 1.0 && chunk_peak >= self.min_active_peak { self.gain } else { prev_gain };
        let end_g = self.gain;
        let n = chunk.len() as f32;
        let mut out = Vec::with_capacity(chunk.len());
        for (i, &s) in chunk.iter().enumerate() {
            let g = start_g + (end_g - start_g) * (i as f32 / n);
            out.push(soft_limit(s * g));
        }
        out
    }
}

/// Offline speech loudness normalization using 95th-percentile frame RMS + peak ceiling.
pub fn normalize_speech(audio: &[f32], target_rms_db: f32, target_peak: f32, max_gain_db: f32) -> Vec<f32> {
    if audio.is_empty() {
        return Vec::new();
    }
    let peak = audio.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    if peak < 0.0005 {
        return audio.to_vec();
    }

    let frame_len = 512usize;
    let mut frame_rms = Vec::with_capacity(audio.len() / frame_len + 1);
    for chunk in audio.chunks(frame_len) {
        if chunk.len() < 64 {
            continue;
        }
        let sum_sq: f64 = chunk.iter().map(|&s| (s as f64) * (s as f64)).sum();
        frame_rms.push((sum_sq / chunk.len() as f64).sqrt() as f32);
    }
    let ref_rms = if frame_rms.is_empty() {
        peak * 0.35
    } else {
        frame_rms.sort_by(|a, b| a.total_cmp(b));
        let idx = ((frame_rms.len() as f32 * 0.95) as usize).min(frame_rms.len() - 1);
        frame_rms[idx].max(1e-5)
    };

    let target_rms = 10.0_f32.powf(target_rms_db / 20.0);
    let max_gain = 10.0_f32.powf(max_gain_db / 20.0);
    let desired_gain = (target_rms / ref_rms).clamp(1.0, max_gain);
    let peak_capped_gain = (target_peak / peak).max(0.25);
    let gain = desired_gain.min(peak_capped_gain);

    if (gain - 1.0).abs() < 0.03 {
        return audio.to_vec();
    }
    audio.iter().map(|&s| soft_limit(s * gain)).collect()
}
