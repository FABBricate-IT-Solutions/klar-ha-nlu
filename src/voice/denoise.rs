//! Pure-Rust STFT Wiener spectral denoiser.

use crate::voice::audio::highpass_filter;
use crate::voice::config::SAMPLE_RATE;
use rustfft::{num_complex::Complex32, FftPlanner};
use std::f32::consts::PI;

/// Estimate stationary room/fan noise from non-speech frames and apply a temporally smoothed Wiener gain.
pub fn spectral_denoise(audio: &[f32], speech_mask: Option<&[bool]>, strength: f32, floor_gain: f32) -> Vec<f32> {
    if audio.len() < 1024 {
        return highpass_filter(audio, 80.0, SAMPLE_RATE);
    }

    let x = highpass_filter(audio, 80.0, SAMPLE_RATE);
    let n_fft: usize = 512;
    let hop: usize = 256;
    let win: Vec<f32> = (0..n_fft).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / (n_fft - 1) as f32).cos()).collect();

    let pad_tail = n_fft + (hop - (x.len() % hop)) % hop;
    let mut padded = Vec::with_capacity(hop + x.len() + pad_tail);
    padded.resize(hop, 0.0);
    padded.extend_from_slice(&x);
    padded.resize(hop + x.len() + pad_tail, 0.0);

    let num_frames = 1 + (padded.len() - n_fft) / hop;
    if num_frames < 3 {
        return x;
    }

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n_fft);
    let ifft = planner.plan_fft_inverse(n_fft);

    let mut spectra: Vec<Vec<Complex32>> = Vec::with_capacity(num_frames);
    let mut powers: Vec<Vec<f32>> = Vec::with_capacity(num_frames);
    let mut frame_energies: Vec<(usize, f32)> = Vec::with_capacity(num_frames);

    for f in 0..num_frames {
        let start = f * hop;
        let mut buf: Vec<Complex32> = (0..n_fft).map(|i| Complex32::new(padded[start + i] * win[i], 0.0)).collect();
        fft.process(&mut buf);
        let p: Vec<f32> = buf.iter().map(|c| c.norm_sqr()).collect();
        let energy = p.iter().sum::<f32>() / n_fft as f32;
        frame_energies.push((f, energy));
        powers.push(p);
        spectra.push(buf);
    }

    let mut noise_frames: Vec<usize> = Vec::new();
    if let Some(mask) = speech_mask {
        if mask.len() == audio.len() {
            for f in 0..num_frames {
                let lo = (f * hop).saturating_sub(hop);
                let hi = (f * hop + hop).min(mask.len());
                if hi > lo {
                    let speech_count = mask[lo..hi].iter().filter(|&&b| b).count();
                    if (speech_count as f32 / (hi - lo) as f32) < 0.15 {
                        noise_frames.push(f);
                    }
                }
            }
        }
    }
    if noise_frames.len() < 3 {
        frame_energies.sort_by(|a, b| a.1.total_cmp(&b.1));
        let k = ((num_frames as f32 * 0.20).round() as usize).max(2);
        noise_frames = frame_energies.iter().take(k).map(|&(idx, _)| idx).collect();
    }

    let mut noise_psd = vec![0.0_f32; n_fft];
    let mut bin_vals = Vec::with_capacity(noise_frames.len());
    for bin in 0..n_fft {
        bin_vals.clear();
        for &nf in &noise_frames {
            bin_vals.push(powers[nf][bin]);
        }
        bin_vals.sort_by(|a, b| a.total_cmp(b));
        noise_psd[bin] = bin_vals[bin_vals.len() / 2];
    }

    let mut gains: Vec<Vec<f32>> = Vec::with_capacity(num_frames);
    for p in &powers {
        let mut g = Vec::with_capacity(n_fft);
        for bin in 0..n_fft {
            let sig = (p[bin] - strength * noise_psd[bin]).max(0.0);
            let wiener = (sig / p[bin].max(1e-12)).sqrt().clamp(floor_gain, 1.0);
            g.push(wiener);
        }
        gains.push(g);
    }

    let mut smooth_gains = gains.clone();
    for f in 1..num_frames - 1 {
        for bin in 0..n_fft {
            smooth_gains[f][bin] = 0.2 * gains[f - 1][bin] + 0.6 * gains[f][bin] + 0.2 * gains[f + 1][bin];
        }
    }

    let mut out = vec![0.0_f32; padded.len()];
    let mut norm = vec![0.0_f32; padded.len()];
    let inv_n = 1.0 / n_fft as f32;

    for f in 0..num_frames {
        let mut buf = spectra[f].clone();
        for bin in 0..n_fft {
            buf[bin] *= smooth_gains[f][bin];
        }
        ifft.process(&mut buf);
        let start = f * hop;
        for i in 0..n_fft {
            let sample = buf[i].re * inv_n * win[i];
            out[start + i] += sample;
            norm[start + i] += win[i] * win[i];
        }
    }

    let mut result = Vec::with_capacity(x.len());
    for i in 0..x.len() {
        let idx = hop + i;
        let v = out[idx] / norm[idx].max(1e-6);
        result.push(v.clamp(-1.0, 1.0));
    }
    result
}
