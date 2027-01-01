//! Pure-Rust STFT Wiener spectral denoiser & automatic stationary electrical whine notch filter.

use crate::voice::audio::highpass_voice;
use crate::voice::config::SAMPLE_RATE;
use rustfft::{num_complex::Complex32, FftPlanner};
use std::f32::consts::PI;

fn median_f32(vals: &mut [f32]) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    vals[vals.len() / 2]
}

/// Automatically detect and surgically notch stationary narrowband electrical whine / PWM combs
/// (e.g. Satellite1 535 Hz switching/LED-ring PWM comb, 1 kHz USB SOF tone, 150/250 Hz mains
/// harmonics) while leaving speech formants and broadband audio bit-for-bit untouched.
pub fn suppress_stationary_whine(audio: &[f32], speech_mask: Option<&[bool]>) -> Vec<f32> {
    const N_FFT: usize = 2048; // 7.8125 Hz/bin @ 16 kHz
    const HOP: usize = 256; // 16 ms hop for accurate tracking even on short <1s turns
    const HALF: usize = N_FFT / 2 + 1;

    if audio.len() < N_FFT {
        return audio.to_vec();
    }

    let win: Vec<f32> = (0..N_FFT).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / (N_FFT - 1) as f32).cos()).collect();
    let pad_tail = N_FFT + (HOP - (audio.len() % HOP)) % HOP;
    let mut padded = Vec::with_capacity(HOP + audio.len() + pad_tail);
    padded.resize(HOP, 0.0);
    padded.extend_from_slice(audio);
    padded.resize(HOP + audio.len() + pad_tail, 0.0);

    let num_frames = 1 + (padded.len() - N_FFT) / HOP;
    if num_frames < 5 {
        return audio.to_vec();
    }

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N_FFT);
    let ifft = planner.plan_fft_inverse(N_FFT);

    let mut spectra: Vec<Vec<Complex32>> = Vec::with_capacity(num_frames);
    let mut powers: Vec<Vec<f32>> = Vec::with_capacity(num_frames);
    let mut frame_energies: Vec<(usize, f32)> = Vec::with_capacity(num_frames);

    for f in 0..num_frames {
        let start = f * HOP;
        let mut buf: Vec<Complex32> = (0..N_FFT).map(|i| Complex32::new(padded[start + i] * win[i], 0.0)).collect();
        fft.process(&mut buf);
        let p: Vec<f32> = buf.iter().take(HALF).map(|c| c.norm_sqr()).collect();
        let energy = p.iter().sum::<f32>() / HALF as f32;
        frame_energies.push((f, energy));
        powers.push(p);
        spectra.push(buf);
    }

    // Collect stationary background frames (explicit non-speech mask when available, else quietest
    // 25% of non-zero frames only when the turn has >= 6 dB speech-to-silence dynamic range).
    let mut noise_frames: Vec<usize> = Vec::new();
    if let Some(mask) = speech_mask {
        if mask.len() == audio.len() {
            for (f, &(_, energy)) in frame_energies.iter().enumerate() {
                let lo = (f * HOP).saturating_sub(HOP);
                let hi = (f * HOP + N_FFT.saturating_sub(HOP)).min(mask.len());
                if hi > lo {
                    let sp = mask[lo..hi].iter().filter(|&&b| b).count();
                    if (sp as f32 / (hi - lo) as f32) < 0.10 && energy > 1e-12 {
                        noise_frames.push(f);
                    }
                }
            }
        }
    }
    if noise_frames.len() < 4 {
        let mut active: Vec<(usize, f32)> = frame_energies.iter().copied().filter(|&(_, e)| e > 1e-12).collect();
        if active.len() < 6 {
            return audio.to_vec();
        }
        active.sort_by(|a, b| a.1.total_cmp(&b.1));
        let p15 = active[(active.len() as f32 * 0.15) as usize].1;
        let p90 = active[((active.len() as f32 * 0.90) as usize).min(active.len() - 1)].1;
        if speech_mask.is_none() && p90 / p15.max(1e-18) < 4.0 {
            return audio.to_vec();
        }
        let k = ((active.len() as f32 * 0.25).round() as usize).max(4);
        noise_frames = active.iter().take(k).map(|&(idx, _)| idx).collect();
    }

    // Per-bin stationary background power (median across background frames).
    let mut p_stat = vec![0.0_f32; HALF];
    let mut tmp = Vec::with_capacity(noise_frames.len());
    for bin in 0..HALF {
        tmp.clear();
        for &nf in &noise_frames {
            tmp.push(powers[nf][bin]);
        }
        p_stat[bin] = median_f32(&mut tmp);
    }

    // Local broadband spectral floor around each bin (±188 Hz excluding ±39 Hz center).
    let mut local_med = p_stat.clone();
    let mut neigh = Vec::with_capacity(40);
    for (k, slot) in local_med.iter_mut().enumerate().take(HALF - 12).skip(10) {
        let lo = k.saturating_sub(24).max(2);
        let hi = (k + 25).min(HALF);
        neigh.clear();
        for (j, &v) in p_stat.iter().enumerate().take(hi).skip(lo) {
            if j + 5 <= k || j >= k + 6 {
                neigh.push(v);
            }
        }
        *slot = median_f32(&mut neigh);
    }

    // 1. Primary narrowband stationary tone peaks (>= +5.5 dB prominence, -6 dB width <= 10 bins / 78 Hz).
    let mut peak_mask = vec![false; HALF];
    for k in 10..(HALF - 12) {
        let med = local_med[k];
        if med <= 1e-18 {
            continue;
        }
        if p_stat[k] >= p_stat[k - 1] && p_stat[k] >= p_stat[k + 1] && (p_stat[k] / med) >= 3.5 {
            let half_thr = p_stat[k] * 0.25;
            let mut bw = 1usize;
            for d in 1..12 {
                if k >= d && p_stat[k - d] >= half_thr {
                    bw += 1;
                } else {
                    break;
                }
            }
            for d in 1..12 {
                if k + d < HALF && p_stat[k + d] >= half_thr {
                    bw += 1;
                } else {
                    break;
                }
            }
            if bw <= 10 {
                peak_mask[k] = true;
            }
        }
    }

    // 2. Harmonic comb propagation: if a stationary fundamental in 200..=2500 Hz is found,
    //    notch any elevated integer harmonics (2x..12x up to 7.8 kHz) at >= +3 dB above floor.
    let bin_hz = SAMPLE_RATE as f32 / N_FFT as f32;
    let fundamentals: Vec<usize> = peak_mask
        .iter()
        .enumerate()
        .filter_map(|(k, &on)| {
            let hz = k as f32 * bin_hz;
            (on && (200.0..=2500.0).contains(&hz)).then_some(k)
        })
        .collect();
    for f0_k in fundamentals {
        let f0 = f0_k as f32 * bin_hz;
        for h in 2..=12usize {
            let target_hz = f0 * h as f32;
            if target_hz > 7800.0 {
                break;
            }
            let center = (target_hz / bin_hz).round() as usize;
            let tol = (((12.0 * h as f32) / bin_hz).round() as usize).clamp(3, 14);
            let lo = center.saturating_sub(tol).max(10);
            let hi = (center + tol + 1).min(HALF - 12);
            if hi <= lo {
                continue;
            }
            let mut best_k = lo;
            let mut best_v = -1.0_f32;
            for (j, &v) in p_stat.iter().enumerate().take(hi).skip(lo) {
                if v > best_v {
                    best_v = v;
                    best_k = j;
                }
            }
            let med = local_med[best_k];
            if med > 1e-18 && (best_v / med) >= 2.0 {
                peak_mask[best_k] = true;
            }
        }
    }

    // 3. Expand each peak to its contiguous elevated sidelobe shoulders (up to ±6 bins / ±47 Hz).
    let mut notch_mask = vec![false; HALF];
    let mut notch_floor = vec![0.0_f32; HALF];
    let mut notch_whine = vec![0.0_f32; HALF];
    let mut any_notch = false;
    for k in 10..(HALF - 12) {
        if !peak_mask[k] {
            continue;
        }
        let med = local_med[k].max(1e-18);
        notch_mask[k] = true;
        any_notch = true;
        notch_floor[k] = if notch_floor[k] == 0.0 { med } else { notch_floor[k].min(med) };
        notch_whine[k] = notch_whine[k].max((p_stat[k] - med).max(0.0));
        for sign in [-1isize, 1isize] {
            for d in 1..=6isize {
                let j = (k as isize + sign * d) as usize;
                if (10..HALF - 10).contains(&j) && p_stat[j] >= med * 1.4 {
                    notch_mask[j] = true;
                    notch_floor[j] = if notch_floor[j] == 0.0 { med } else { notch_floor[j].min(med) };
                    notch_whine[j] = notch_whine[j].max((p_stat[j] - med).max(0.0));
                } else {
                    break;
                }
            }
        }
    }

    if !any_notch {
        return audio.to_vec();
    }

    // 4. Compute surgical per-frame attenuation ONLY on notched whine bins; all other bins stay 1.0.
    let mut gains = vec![vec![1.0_f32; HALF]; num_frames];
    for k in 0..HALF {
        if !notch_mask[k] {
            continue;
        }
        let med = notch_floor[k].max(1e-18);
        let whine_p = notch_whine[k];
        let stat_p = p_stat[k];
        for (f, g_row) in gains.iter_mut().enumerate() {
            let pk = powers[f][k].max(1e-18);
            let g = if pk <= 5.0 * stat_p { ((0.5 * med) / pk).sqrt() } else { ((pk - 2.0 * whine_p).max(0.5 * med) / pk).sqrt() };
            g_row[k] = g.clamp(0.015, 1.0);
        }
    }

    let mut smooth = gains.clone();
    for f in 1..num_frames - 1 {
        for k in 0..HALF {
            if notch_mask[k] {
                smooth[f][k] = 0.2 * gains[f - 1][k] + 0.6 * gains[f][k] + 0.2 * gains[f + 1][k];
            }
        }
    }

    let mut out = vec![0.0_f32; padded.len()];
    let mut norm = vec![0.0_f32; padded.len()];
    let inv_n = 1.0 / N_FFT as f32;
    for f in 0..num_frames {
        let mut buf = spectra[f].clone();
        for k in 0..HALF {
            let g = smooth[f][k];
            if g < 0.9999 {
                buf[k] *= g;
                if k > 0 && k < N_FFT / 2 {
                    buf[N_FFT - k] *= g;
                }
            }
        }
        ifft.process(&mut buf);
        let start = f * HOP;
        for i in 0..N_FFT {
            let sample = buf[i].re * inv_n * win[i];
            out[start + i] += sample;
            norm[start + i] += win[i] * win[i];
        }
    }

    let mut result = Vec::with_capacity(audio.len());
    for i in 0..audio.len() {
        let idx = HOP + i;
        result.push((out[idx] / norm[idx].max(1e-6)).clamp(-1.0, 1.0));
    }
    result
}

/// Estimate stationary room/fan noise from non-speech frames and apply a temporally smoothed Wiener gain.
pub fn spectral_denoise(audio: &[f32], speech_mask: Option<&[bool]>, strength: f32, floor_gain: f32) -> Vec<f32> {
    if audio.len() < 1024 {
        return highpass_voice(audio);
    }

    let x = suppress_stationary_whine(&highpass_voice(audio), speech_mask);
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
    let mut from_mask = false;
    if let Some(mask) = speech_mask {
        if mask.len() == audio.len() {
            for f in 0..num_frames {
                let lo = (f * hop).saturating_sub(hop);
                let hi = (f * hop + hop).min(mask.len());
                if hi > lo {
                    let speech_count = mask[lo..hi].iter().filter(|&&b| b).count();
                    if (speech_count as f32 / (hi - lo) as f32) < 0.05 {
                        noise_frames.push(f);
                    }
                }
            }
            from_mask = noise_frames.len() >= 4;
        }
    }
    if !from_mask {
        let mut active: Vec<(usize, f32)> = frame_energies.iter().copied().filter(|&(_, e)| e > 1e-12).collect();
        if active.len() < 8 {
            return x;
        }
        active.sort_by(|a, b| a.1.total_cmp(&b.1));
        let p15 = active[(active.len() as f32 * 0.15) as usize].1;
        let p90 = active[((active.len() as f32 * 0.90) as usize).min(active.len() - 1)].1;
        // Speech-protection gate: without >= 10 dB speech-to-silence contrast, the quietest frames
        // still contain speech syllables/consonants; skip broadband subtraction so speech is never self-cancelled!
        if p90 / p15.max(1e-18) < 10.0 {
            return x;
        }
        let k = ((active.len() as f32 * 0.15).round() as usize).max(3);
        noise_frames = active.iter().take(k).map(|&(idx, _)| idx).collect();
    } else {
        // Even with an explicit mask, refuse subtraction if masked non-speech frames are nearly as loud
        // as peak speech (e.g. late VAD trigger where opening syllables sit inside mask==false).
        let mut nf_e: Vec<f32> = noise_frames.iter().map(|&idx| frame_energies[idx].1).filter(|&e| e > 1e-12).collect();
        let mut all_e: Vec<f32> = frame_energies.iter().map(|&(_, e)| e).filter(|&e| e > 1e-12).collect();
        if nf_e.len() < 4 || all_e.len() < 6 {
            return x;
        }
        let n_med = median_f32(&mut nf_e);
        all_e.sort_by(|a, b| a.total_cmp(b));
        let sp_p90 = all_e[((all_e.len() as f32 * 0.90) as usize).min(all_e.len() - 1)];
        if sp_p90 / n_med.max(1e-18) < 4.5 {
            return x;
        }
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
