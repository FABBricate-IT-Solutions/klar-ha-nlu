//! Audio splicing, spectral denoise & segment helpers for VoiceMatchSession.

use crate::voice::audio::{append_trailing_silence, normalize_speech, spectral_denoise};
use crate::voice::config::{FRAME_SAMPLES, SAMPLE_RATE};

const SR: usize = SAMPLE_RATE as usize;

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

pub fn build_cleaned_audio(
    buf: &[f32],
    speech_frames: &[bool],
    other_voice_frames: &[bool],
    rejected: bool,
    trimming_enabled: bool,
    denoise_enabled: bool,
    trailing_silence_s: f32,
) -> Vec<f32> {
    if rejected || buf.is_empty() {
        return Vec::new();
    }
    if !trimming_enabled {
        let base = if denoise_enabled {
            let mask = sample_speech_mask(buf.len(), speech_frames, other_voice_frames, false);
            spectral_denoise(buf, Some(&mask), 0.80, 0.14)
        } else {
            buf.to_vec()
        };
        let leveled = normalize_speech(&base, -18.0, 0.85, 28.0);
        return append_trailing_silence(&leveled, trailing_silence_s);
    }

    let total_frames = speech_frames.len();
    let mut keep = vec![false; total_frames];
    let pad = 4usize;
    for f in 0..total_frames {
        if speech_frames[f] && !other_voice_frames[f] {
            let lo = f.saturating_sub(pad);
            let hi = (f + pad + 1).min(total_frames);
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

    let mut spliced = Vec::with_capacity(buf.len());
    let mut mask = Vec::with_capacity(buf.len());
    let mut gap_frames = 0usize;
    let max_gap_frames = 8usize;
    let mut started = false;

    for (f, &k) in keep.iter().enumerate() {
        let s = f * FRAME_SAMPLES;
        let e = (s + FRAME_SAMPLES).min(buf.len());
        if e <= s {
            continue;
        }
        if k {
            if started && gap_frames > 0 {
                let insert = gap_frames.min(max_gap_frames) * FRAME_SAMPLES;
                spliced.resize(spliced.len() + insert, 0.0);
                mask.resize(mask.len() + insert, false);
            }
            started = true;
            gap_frames = 0;
            spliced.extend_from_slice(&buf[s..e]);
            mask.resize(mask.len() + (e - s), speech_frames[f]);
        } else if started {
            gap_frames += 1;
        }
    }

    let denoised = if denoise_enabled && spliced.len() >= 1024 { spectral_denoise(&spliced, Some(&mask), 0.80, 0.14) } else { spliced };
    let leveled = normalize_speech(&denoised, -18.0, 0.85, 28.0);
    append_trailing_silence(&leveled, trailing_silence_s)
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
