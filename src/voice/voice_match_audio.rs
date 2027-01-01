//! Audio splicing, spectral denoise, wakeword chime detection & segment helpers for VoiceMatchSession.

use crate::voice::audio::{append_trailing_silence, normalize_speech, spectral_denoise};
use crate::voice::config::{FRAME_SAMPLES, SAMPLE_RATE};
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::f32::consts::PI;
use std::sync::{Arc, OnceLock};

const SR: usize = SAMPLE_RATE as usize;

/// Classification of a single 32 ms (512-sample) leading audio frame for wakeword chime suppression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeChimeKind {
    /// Broadband or vocal-band audio (normal speech or room noise).
    None,
    /// Narrowband, mid/high-frequency tonal burst typical of a satellite wakeword chime.
    Direct,
    /// Quiet decay / tonal tail that should only be suppressed immediately after a `Direct` chime frame.
    Tail,
}

struct ChimeFftResources {
    fft: Arc<dyn Fft<f32>>,
    hann: [f32; FRAME_SAMPLES],
}

static CHIME_FFT: OnceLock<ChimeFftResources> = OnceLock::new();

fn chime_fft() -> &'static ChimeFftResources {
    CHIME_FFT.get_or_init(|| {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FRAME_SAMPLES);
        let mut hann = [0.0_f32; FRAME_SAMPLES];
        let denom = (FRAME_SAMPLES - 1) as f32;
        for (i, slot) in hann.iter_mut().enumerate() {
            *slot = 0.5 - 0.5 * (2.0 * PI * i as f32 / denom).cos();
        }
        ChimeFftResources { fft, hann }
    })
}

/// Classify a 32 ms (512-sample) frame at 16 kHz for electronic wakeword chime characteristics.
///
/// Satellite wakeword chimes (ESPHome Satellite1, HA Voice PE, Wyoming, etc.) are synthesized
/// melodic tones with energy concentrated in narrow spectral peaks at >= 530 Hz and very low
/// spectral flatness (Wiener entropy). Human voiced speech carries strong fundamental/F1 energy
/// below 530 Hz, while unvoiced fricatives ("s", "sh", "f") have high spectral flatness.
pub fn classify_wake_chime_frame(frame: &[f32]) -> WakeChimeKind {
    if frame.len() < FRAME_SAMPLES {
        return WakeChimeKind::None;
    }

    // 1st-order high-pass filter (~120 Hz) removing DC offset and 50/60 Hz room hum.
    let mut hp = [0.0_f32; FRAME_SAMPLES];
    let mut y = 0.0_f32;
    let mut prev = 0.0_f32;
    let mut sum_sq = 0.0_f64;
    for (dst, &x) in hp.iter_mut().zip(&frame[..FRAME_SAMPLES]) {
        y = x - prev + 0.92 * y;
        prev = x;
        *dst = y;
        sum_sq += (y as f64) * (y as f64);
    }
    let hp_rms = (sum_sq / FRAME_SAMPLES as f64).sqrt() as f32;
    if hp_rms < 0.008 {
        return WakeChimeKind::Tail;
    }

    let res = chime_fft();
    let mut spectrum = [Complex32::new(0.0, 0.0); FRAME_SAMPLES];
    for i in 0..FRAME_SAMPLES {
        spectrum[i] = Complex32::new(hp[i] * res.hann[i], 0.0);
    }
    res.fft.process(&mut spectrum);

    // Analyze 125 Hz .. 4000 Hz (bins 4..=128 at 31.25 Hz/bin).
    const BIN_LO: usize = 4;
    const BIN_HI_SPLIT: usize = 17; // 531.25 Hz
    const BIN_END: usize = 129;
    const BAND_LEN: usize = BIN_END - BIN_LO;

    let mut band = [0.0_f64; BAND_LEN];
    let mut total = 0.0_f64;
    let mut hi_energy = 0.0_f64;
    let mut log_sum = 0.0_f64;
    let mut top_idx = 0usize;
    let mut top_val = -1.0_f64;

    for (offset, bin) in (BIN_LO..BIN_END).enumerate() {
        let p = spectrum[bin].norm_sqr() as f64 + 1e-18;
        band[offset] = p;
        total += p;
        if bin >= BIN_HI_SPLIT {
            hi_energy += p;
        }
        log_sum += p.ln();
        if p > top_val {
            top_val = p;
            top_idx = offset;
        }
    }

    if total <= 1e-12 {
        return WakeChimeKind::Tail;
    }

    let peak_hz = ((top_idx + BIN_LO) * SR) as f32 / FRAME_SAMPLES as f32;
    let hi_ratio = (hi_energy / total) as f32;
    let mean_p = total / BAND_LEN as f64;
    let sfm = ((log_sum / BAND_LEN as f64).exp() / mean_p) as f32;

    // Energy concentrated in the top 3 narrow peaks (±1 bin each) — handles single tones, 2-tone chords & bells.
    let mut rem = band;
    let mut narrow_sum = 0.0_f64;
    for _ in 0..3 {
        let mut best_i = 0usize;
        let mut best_v = -1.0_f64;
        for (i, &v) in rem.iter().enumerate() {
            if v > best_v {
                best_v = v;
                best_i = i;
            }
        }
        if best_v <= 0.0 {
            break;
        }
        let lo = best_i.saturating_sub(1);
        let hi = (best_i + 2).min(BAND_LEN);
        for slot in &mut rem[lo..hi] {
            narrow_sum += *slot;
            *slot = 0.0;
        }
    }
    let narrow3 = (narrow_sum / total) as f32;

    if peak_hz >= 530.0 && hi_ratio >= 0.78 && sfm < 0.045 && narrow3 >= 0.65 {
        WakeChimeKind::Direct
    } else if hp_rms < 0.015 || (peak_hz >= 530.0 && hi_ratio >= 0.78 && narrow3 >= 0.55) {
        WakeChimeKind::Tail
    } else {
        WakeChimeKind::None
    }
}

pub fn sample_speech_mask(buf_len: usize, speech_frames: &[bool], other_voice_frames: &[bool], exclude_other: bool) -> Vec<bool> {
    let mut mask = vec![false; buf_len];
    for (f, &is_sp) in speech_frames.iter().enumerate() {
        if is_sp && (!exclude_other || !other_voice_frames[f]) {
            let s = f * FRAME_SAMPLES;
            let e = (s + FRAME_SAMPLES).min(mask.len());
            for m in &mut mask[s..e] {
                *m = true;
            }
        }
    }
    mask
}

#[allow(clippy::too_many_arguments)]
pub fn build_cleaned_audio(
    buf: &[f32],
    speech_frames: &[bool],
    other_voice_frames: &[bool],
    rejected: bool,
    trimming_enabled: bool,
    denoise_enabled: bool,
    trailing_silence_s: f32,
    min_keep_frame: usize,
) -> Vec<f32> {
    if rejected || buf.is_empty() {
        return Vec::new();
    }
    if !trimming_enabled {
        let start = (min_keep_frame * FRAME_SAMPLES).min(buf.len());
        if start >= buf.len() {
            return Vec::new();
        }
        let trimmed = &buf[start..];
        let base = if denoise_enabled {
            let dilated = dilated_speech_mask(buf.len(), speech_frames, other_voice_frames, 10, false);
            let mask_slice = if start < dilated.len() { &dilated[start..] } else { &dilated };
            spectral_denoise(trimmed, Some(mask_slice), 0.50, 0.25)
        } else {
            trimmed.to_vec()
        };
        let leveled = normalize_speech(&base, -18.0, 0.85, 28.0);
        return append_trailing_silence(&leveled, trailing_silence_s);
    }

    let total_frames = speech_frames.len();
    let floor_frame = min_keep_frame.min(total_frames);
    let floor_sample = (floor_frame * FRAME_SAMPLES).min(buf.len());
    let has_other_voice = other_voice_frames.iter().skip(floor_frame).any(|&b| b);

    // Run spectral denoise BEFORE cropping on the full uncropped post-chime audio using a dilated
    // (±320 ms) speech mask so opening/closing syllables ("Wie", "Schalte", "Wetter") are NEVER
    // mistaken for background noise and subtracted out of the speaker's own voice!
    let source_owned: Vec<f32>;
    let source_buf: &[f32] = if denoise_enabled && buf.len().saturating_sub(floor_sample) >= 1024 {
        let dilated = dilated_speech_mask(buf.len(), speech_frames, other_voice_frames, 10, false);
        let denoised_tail = spectral_denoise(&buf[floor_sample..], Some(&dilated[floor_sample..]), 0.50, 0.25);
        let mut full = Vec::with_capacity(buf.len());
        full.extend_from_slice(&buf[..floor_sample]);
        full.extend_from_slice(&denoised_tail);
        source_owned = full;
        &source_owned
    } else {
        buf
    };

    let mut keep = vec![false; total_frames];
    // Use generous pre-speech pad (704 ms) when no foreign voice was present so late Silero VAD
    // triggers on soft far-field opening words ("Wie ist...") NEVER clip the start of a command!
    let pre_pad = if has_other_voice { 12usize } else { 22usize };
    let post_pad = 10usize;
    for f in floor_frame..total_frames {
        if speech_frames[f] && !other_voice_frames[f] {
            let lo = f.saturating_sub(pre_pad).max(floor_frame);
            let hi = (f + post_pad + 1).min(total_frames);
            for k in lo..hi {
                if !other_voice_frames[k] {
                    keep[k] = true;
                }
            }
        }
    }

    if !keep.iter().any(|&b| b) {
        return Vec::new();
    }

    let mut spliced = Vec::with_capacity(source_buf.len());
    let mut gap_frames = 0usize;
    let max_gap_frames = 8usize;
    let mut started = false;

    for (f, &k) in keep.iter().enumerate() {
        let s = f * FRAME_SAMPLES;
        let e = (s + FRAME_SAMPLES).min(source_buf.len());
        if e <= s {
            continue;
        }
        if k {
            if started && gap_frames > 0 {
                let insert = gap_frames.min(max_gap_frames) * FRAME_SAMPLES;
                spliced.resize(spliced.len() + insert, 0.0);
            }
            started = true;
            gap_frames = 0;
            spliced.extend_from_slice(&source_buf[s..e]);
        } else if started {
            gap_frames += 1;
        }
    }

    let leveled = normalize_speech(&spliced, -18.0, 0.85, 28.0);
    append_trailing_silence(&leveled, trailing_silence_s)
}

fn dilated_speech_mask(
    buf_len: usize,
    speech_frames: &[bool],
    other_voice_frames: &[bool],
    pad_frames: usize,
    exclude_other: bool,
) -> Vec<bool> {
    let total = speech_frames.len();
    let mut frame_mask = vec![false; total];
    for f in 0..total {
        if speech_frames[f] && (!exclude_other || !other_voice_frames[f]) {
            let lo = f.saturating_sub(pad_frames);
            let hi = (f + pad_frames + 1).min(total);
            frame_mask[lo..hi].fill(true);
        }
    }
    let mut out = vec![false; buf_len];
    for (f, &is_sp) in frame_mask.iter().enumerate() {
        if is_sp {
            let s = f * FRAME_SAMPLES;
            let e = (s + FRAME_SAMPLES).min(out.len());
            out[s..e].fill(true);
        }
    }
    out
}

pub fn frames_to_segments(flags: &[bool]) -> Vec<(f32, f32)> {
    let mut segs = Vec::new();
    let mut start: Option<usize> = None;
    for (i, &flag) in flags.iter().enumerate() {
        if flag && start.is_none() {
            start = Some(i);
        } else if !flag {
            if let Some(s) = start.take() {
                segs.push((round3((s * FRAME_SAMPLES) as f32 / SR as f32), round3((i * FRAME_SAMPLES) as f32 / SR as f32)));
            }
        }
    }
    if let Some(s) = start {
        segs.push((round3((s * FRAME_SAMPLES) as f32 / SR as f32), round3((flags.len() * FRAME_SAMPLES) as f32 / SR as f32)));
    }
    segs
}

pub fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

pub fn round3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaned_audio_preserves_pre_vad_opening_syllable_without_self_cancellation() {
        // 120 frames = 3.84 s at 16 kHz:
        // - frames 0..34: quiet stationary room noise (rms ~0.004)
        // - frames 34..48 (1.09s..1.54s): soft opening syllable ("Wie") BEFORE Silero VAD fires
        // - frames 48..88 (1.54s..2.82s): main utterance ("geht es dir?") where Silero VAD fires
        // - frames 88..120: trailing room noise
        let total_frames = 120usize;
        let mut buf = vec![0.0_f32; total_frames * FRAME_SAMPLES];
        for (i, sample) in buf.iter_mut().enumerate() {
            let t = i as f32 / SR as f32;
            // Quiet broadband-ish hum/noise floor
            let noise = 0.003 * (2.0 * PI * 180.0 * t).sin() + 0.002 * (2.0 * PI * 1100.0 * t).sin();
            let f = i / FRAME_SAMPLES;
            let voice = if (34..48).contains(&f) {
                // Soft opening syllable (e.g. far-field "Wie") — same vocal formants as main speech
                0.08 * (2.0 * PI * 260.0 * t).sin() + 0.05 * (2.0 * PI * 520.0 * t).sin()
            } else if (48..88).contains(&f) {
                0.20 * (2.0 * PI * 260.0 * t).sin() + 0.14 * (2.0 * PI * 520.0 * t).sin()
            } else {
                0.0
            };
            *sample = noise + voice;
        }
        let mut speech = vec![false; total_frames];
        for flag in &mut speech[48..88] {
            *flag = true;
        }
        let other = vec![false; total_frames];

        let cleaned = build_cleaned_audio(&buf, &speech, &other, false, true, true, 0.0, 0);
        // Kept frames start at 48 - 22 = 26, so opening syllable (frames 34..48) maps to frames 8..22 in `cleaned`
        let onset_start = (34 - (48 - 22)) * FRAME_SAMPLES;
        let onset_end = (48 - (48 - 22)) * FRAME_SAMPLES;
        let main_start = (48 - (48 - 22)) * FRAME_SAMPLES;
        let main_end = (80 - (48 - 22)) * FRAME_SAMPLES;
        assert!(cleaned.len() >= main_end, "expected full utterance plus pre-pad, got {} samples", cleaned.len());
        let rms = |xs: &[f32]| (xs.iter().map(|&v| v * v).sum::<f32>() / xs.len().max(1) as f32).sqrt();
        let onset_rms = rms(&cleaned[onset_start..onset_end]);
        let main_rms = rms(&cleaned[main_start..main_end]);
        // Opening syllable must retain at least 25% of main speech RMS (input ratio was 0.08 / 0.20 = 40%);
        // previously post-crop denoise subtracted it almost completely as "noise"!
        assert!(
            onset_rms > main_rms * 0.25,
            "opening syllable was clipped or self-cancelled: onset_rms={onset_rms:.4}, main_rms={main_rms:.4}"
        );
    }
}
