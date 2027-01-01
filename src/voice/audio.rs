//! Pure-Rust audio utilities: PCM/WAV encoding, resampling, AGC, loudness normalization & peaks.

use crate::voice::config::SAMPLE_RATE;
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use std::f32::consts::PI;
use std::fs;
use std::io::Cursor;
use std::path::Path;

pub use crate::voice::denoise::{spectral_denoise, suppress_stationary_whine};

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
    const MIN_WAV_RATE: u32 = 4_000;
    const MAX_WAV_RATE: u32 = 192_000;
    const MAX_DECODED_SECONDS: usize = 600; // 10 min cap to prevent resampling OOM bombs

    let mut reader = WavReader::new(Cursor::new(data)).map_err(|e| format!("invalid WAV: {e}"))?;
    let spec = reader.spec();
    if spec.channels == 0 || spec.channels > 16 {
        return Err(format!("unsupported WAV channel count: {}", spec.channels));
    }
    if !(MIN_WAV_RATE..=MAX_WAV_RATE).contains(&spec.sample_rate) {
        return Err(format!("unsupported WAV sample rate: {} Hz (expected {MIN_WAV_RATE}..={MAX_WAV_RATE})", spec.sample_rate));
    }
    let channels = spec.channels as usize;
    let raw: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Float, 32) => reader
            .samples::<f32>()
            .map(|r| r.map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 }))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?,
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
    if mono.len() > spec.sample_rate as usize * MAX_DECODED_SECONDS {
        return Err(format!("WAV audio exceeds maximum length of {MAX_DECODED_SECONDS}s"));
    }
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

/// Default 4th-order Butterworth high-pass cutoff (Hz) removing DC offset and 50/60 Hz mains hum
/// (>20 dB attenuation at 50 Hz, >14 dB at 60 Hz, <0.8 dB loss at >=110 Hz speech fundamentals).
pub const VOICE_HIGHPASS_HZ: f32 = 90.0;

#[derive(Debug, Clone)]
struct BiquadStage {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BiquadStage {
    fn highpass(cutoff_hz: f32, q: f32, sample_rate: u32) -> Self {
        if cutoff_hz <= 0.0 || sample_rate == 0 {
            return Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0 };
        }
        let w0 = 2.0 * PI * cutoff_hz / sample_rate as f32;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0 }
    }

    #[inline]
    fn process_sample(&mut self, x0: f32) -> f32 {
        let y0 = self.b0 * x0 + self.b1 * self.x1 + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x0;
        self.y2 = self.y1;
        self.y1 = y0;
        y0
    }
}

/// Stateful 4th-order Butterworth high-pass filter (24 dB/oct) for streaming satellite audio.
/// Preserves filter state across chunks so chunk boundaries remain click-free while stripping
/// 50/60 Hz mains hum and sub-vocal rumble before AGC, VAD, speaker embedding, and VoxLock.
#[derive(Debug, Clone)]
pub struct StreamingHighpass {
    s1: BiquadStage,
    s2: BiquadStage,
}

impl StreamingHighpass {
    pub fn new(cutoff_hz: f32, sample_rate: u32) -> Self {
        // 4th-order Butterworth pole Q factors: 1/(2*cos(3*pi/8)) and 1/(2*cos(pi/8)).
        Self {
            s1: BiquadStage::highpass(cutoff_hz, 0.541_196_1, sample_rate),
            s2: BiquadStage::highpass(cutoff_hz, 1.306_563, sample_rate),
        }
    }

    pub fn voice() -> Self {
        Self::new(VOICE_HIGHPASS_HZ, SAMPLE_RATE)
    }

    pub fn process(&mut self, chunk: &[f32]) -> Vec<f32> {
        if chunk.is_empty() {
            return Vec::new();
        }
        let mut out = chunk.to_vec();
        self.process_in_place(&mut out);
        out
    }

    /// Zero-allocation in-place filtering for real-time Wyoming audio chunks.
    pub fn process_in_place(&mut self, buf: &mut [f32]) {
        for s in buf.iter_mut() {
            let y1 = self.s1.process_sample(*s);
            let y2 = self.s2.process_sample(y1);
            *s = y2.clamp(-1.0, 1.0);
        }
    }
}

/// Offline 4th-order 90 Hz Butterworth high-pass filter for 16 kHz voice audio.
pub fn highpass_voice(audio: &[f32]) -> Vec<f32> {
    if audio.len() < 4 {
        return audio.to_vec();
    }
    StreamingHighpass::voice().process(audio)
}

/// Measure how much active speech-band RMS `output` retained relative to `input` (ignoring silent padding frames).
/// Both buffers should already be high-pass filtered so 50/60 Hz hum cannot inflate either energy.
pub fn speech_retention_ratio(input: &[f32], output: &[f32]) -> f32 {
    const FRAME: usize = 512; // 32 ms @ 16 kHz
    let n = input.len().min(output.len());
    if n < 64 {
        return 0.0;
    }
    let mut in_rms = Vec::with_capacity(n / FRAME + 1);
    let mut out_rms = Vec::with_capacity(n / FRAME + 1);
    for start in (0..n).step_by(FRAME) {
        let end = (start + FRAME).min(n);
        if end - start < 64 {
            continue;
        }
        let len = (end - start) as f64;
        let in_sq: f64 = input[start..end].iter().map(|&s| (s as f64) * (s as f64)).sum();
        let out_sq: f64 = output[start..end].iter().map(|&s| (s as f64) * (s as f64)).sum();
        in_rms.push((in_sq / len).sqrt() as f32);
        out_rms.push((out_sq / len).sqrt() as f32);
    }
    if in_rms.is_empty() {
        return 0.0;
    }
    let mut sorted = in_rms.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let p95 = sorted[((sorted.len() as f32 * 0.95) as usize).min(sorted.len() - 1)];
    if p95 < 1e-4 {
        return 0.0;
    }
    let active_thresh = p95 * 0.25;
    let (mut sum_in_sq, mut sum_out_sq) = (0.0_f64, 0.0_f64);
    for (&ir, &or) in in_rms.iter().zip(&out_rms) {
        if ir >= active_thresh {
            sum_in_sq += (ir as f64) * (ir as f64);
            sum_out_sq += (or as f64) * (or as f64);
        }
    }
    if sum_in_sq <= 1e-12 {
        return 0.0;
    }
    (sum_out_sq / sum_in_sq).sqrt() as f32
}

/// Measure how well `output` preserves high-frequency consonant energy (>= 1.5 kHz) relative to
/// broadband speech energy on active frames of `input`.
///
/// Returns `1.0` when high-band share is preserved (or when `input` carries negligible high-band
/// energy), and drops below `0.65` when a neural separator muffles sibilants/plosives while
/// keeping low-frequency vowels intact.
pub fn consonant_retention_ratio(input: &[f32], output: &[f32]) -> f32 {
    const FRAME: usize = 512; // 32 ms @ 16 kHz
    const CONSONANT_HP_HZ: f32 = 1500.0;
    let n = input.len().min(output.len());
    if n < 64 {
        return 1.0;
    }
    let inp = &input[..n];
    let out = &output[..n];
    let hi_in = StreamingHighpass::new(CONSONANT_HP_HZ, SAMPLE_RATE).process(inp);
    let hi_out = StreamingHighpass::new(CONSONANT_HP_HZ, SAMPLE_RATE).process(out);

    let mut in_bb = Vec::with_capacity(n / FRAME + 1);
    let mut out_bb = Vec::with_capacity(n / FRAME + 1);
    let mut in_hi = Vec::with_capacity(n / FRAME + 1);
    let mut out_hi = Vec::with_capacity(n / FRAME + 1);
    for start in (0..n).step_by(FRAME) {
        let end = (start + FRAME).min(n);
        if end - start < 64 {
            continue;
        }
        let len = (end - start) as f64;
        let sq = |buf: &[f32]| -> f32 {
            let s: f64 = buf[start..end].iter().map(|&v| (v as f64) * (v as f64)).sum();
            (s / len).sqrt() as f32
        };
        in_bb.push(sq(inp));
        out_bb.push(sq(out));
        in_hi.push(sq(&hi_in));
        out_hi.push(sq(&hi_out));
    }
    if in_bb.is_empty() {
        return 1.0;
    }
    let mut sorted = in_bb.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let p95 = sorted[((sorted.len() as f32 * 0.95) as usize).min(sorted.len() - 1)];
    if p95 < 1e-4 {
        return 1.0;
    }
    let active_thresh = p95 * 0.25;
    let (mut sib, mut sob, mut sih, mut soh) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for i in 0..in_bb.len() {
        if in_bb[i] >= active_thresh {
            sib += (in_bb[i] as f64).powi(2);
            sob += (out_bb[i] as f64).powi(2);
            sih += (in_hi[i] as f64).powi(2);
            soh += (out_hi[i] as f64).powi(2);
        }
    }
    if sib <= 1e-12 || sob <= 1e-12 {
        return 0.0;
    }
    let in_share = (sih / sib).sqrt();
    if in_share < 0.02 {
        return 1.0;
    }
    let out_share = (soh / sob).sqrt();
    (out_share / in_share) as f32
}

/// Estimate speech-to-noise ratio (dB) from 95th vs. 15th percentile 32 ms frame RMS,
/// ignoring digital-mute frames (`rms < 1e-4`). Returns `0.0` when too few frames exist.
pub fn speech_snr_db(audio: &[f32]) -> f32 {
    const FRAME: usize = 512;
    let mut rms = Vec::with_capacity(audio.len() / FRAME + 1);
    for start in (0..audio.len()).step_by(FRAME) {
        let end = (start + FRAME).min(audio.len());
        if end - start < FRAME {
            continue;
        }
        let sq: f64 = audio[start..end].iter().map(|&s| (s as f64) * (s as f64)).sum();
        let r = (sq / FRAME as f64).sqrt() as f32;
        if r >= 1e-4 {
            rms.push(r);
        }
    }
    if rms.len() < 8 {
        return 0.0;
    }
    rms.sort_by(|a, b| a.total_cmp(b));
    let p15 = rms[(rms.len() as f32 * 0.15) as usize];
    let p95 = rms[((rms.len() as f32 * 0.95) as usize).min(rms.len() - 1)];
    20.0 * (p95 / p15.max(1e-6)).log10()
}

/// Second-order biquad high-pass filter (80 Hz at 16 kHz) removing DC offset & room rumble.
pub fn highpass_filter(audio: &[f32], cutoff_hz: f32, sample_rate: u32) -> Vec<f32> {
    if audio.len() < 4 || cutoff_hz <= 0.0 {
        return audio.to_vec();
    }
    let mut stage = BiquadStage::highpass(cutoff_hz, std::f32::consts::FRAC_1_SQRT_2, sample_rate);
    audio.iter().map(|&x| stage.process_sample(x).clamp(-1.0, 1.0)).collect()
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
///
/// Uses chunk-size-invariant time constants, an instantaneous per-chunk headroom limiter so sudden
/// speech onsets or wake chimes never hard-clip, and silence-gap gain hold so ambient room noise is
/// never pumped between words or after a hardware-AGC satellite's quiet lead-in.
#[derive(Debug, Clone)]
pub struct StreamingAgc {
    gain: f32,
    target_peak: f32,
    headroom_peak: f32,
    min_active_peak: f32,
    max_gain: f32,
    speech_env_peak: f32,
}

impl Default for StreamingAgc {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamingAgc {
    pub fn new() -> Self {
        Self { gain: 1.0, target_peak: 0.42, headroom_peak: 0.80, min_active_peak: 0.0005, max_gain: 64.0, speech_env_peak: 0.0 }
    }

    pub fn current_gain(&self) -> f32 {
        self.gain
    }

    pub fn process(&mut self, chunk: &[f32]) -> Vec<f32> {
        if chunk.is_empty() {
            return Vec::new();
        }
        let mut out = chunk.to_vec();
        self.process_in_place(&mut out);
        out
    }

    /// Zero-allocation in-place AGC for real-time Wyoming streaming frames.
    pub fn process_in_place(&mut self, buf: &mut [f32]) {
        if buf.is_empty() {
            return;
        }
        let chunk_peak = buf.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()));
        let dt_s = buf.len() as f32 / SAMPLE_RATE as f32;

        // Instant headroom clamp before multiplying any sample: prevents hard square-wave clipping
        // when a loud speech onset or wake chime follows quiet room noise.
        let headroom_cap = if chunk_peak > 1e-6 { (self.headroom_peak / chunk_peak).max(1.0) } else { self.max_gain };
        if self.gain > headroom_cap {
            self.gain = headroom_cap;
        }
        let start_g = self.gain;

        // Track recent active speech envelope (~6 s decay) and hold gain during inter-word silence
        // pauses (>12 dB below recent speech) instead of pumping room noise back up.
        let env_decay = (-dt_s / 6.0).exp();
        self.speech_env_peak = (self.speech_env_peak * env_decay).max(chunk_peak);
        let is_silence_gap = self.speech_env_peak > 0.03 && chunk_peak < self.speech_env_peak * 0.25;

        if chunk_peak >= self.min_active_peak && !is_silence_gap {
            let desired = (self.target_peak / chunk_peak).clamp(1.0, self.max_gain).min(headroom_cap);
            if desired < self.gain {
                let alpha = 1.0 - (-dt_s / 0.045).exp();
                self.gain += (desired - self.gain) * alpha;
            } else {
                let alpha = 1.0 - (-dt_s / 0.14).exp();
                self.gain += (desired - self.gain) * alpha;
            }
        }

        let end_g = self.gain.min(headroom_cap);
        let n = buf.len() as f32;
        for (i, s) in buf.iter_mut().enumerate() {
            let g = start_g + (end_g - start_g) * (i as f32 / n);
            *s = soft_limit(*s * g);
        }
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
