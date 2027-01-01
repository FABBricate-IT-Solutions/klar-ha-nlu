//! Speaker similarity scoring, multi-device voiceprint matching & short-answer thresholds.

use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct CandidateScore {
    pub person_id: String,
    pub score: f32,
    pub raw_score: f32,
    pub best_sample_score: f32,
    pub margin: f32,
}

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

pub fn l2_normalize(v: &[f32]) -> Vec<f32> {
    let norm = v.iter().map(|&x| x * x).sum::<f32>().sqrt();
    if norm > 1e-9 {
        v.iter().map(|&x| x / norm).collect()
    } else {
        v.to_vec()
    }
}

/// Rank enrolled people against a unit-norm `embedding`.
pub fn score_voiceprints(
    embedding: &[f32],
    centroids: &HashMap<String, Vec<f32>>,
    sample_banks: Option<&HashMap<String, Vec<Vec<f32>>>>,
    sample_blend: f32,
) -> Vec<CandidateScore> {
    if centroids.is_empty() || embedding.is_empty() {
        return Vec::new();
    }
    let emb = l2_normalize(embedding);
    let mut ranked: Vec<(String, f32, f32, f32)> = Vec::with_capacity(centroids.len());

    for (pid, centroid) in centroids {
        if centroid.len() != emb.len() {
            continue;
        }
        let c_score = dot(centroid, &emb);
        let mut best_s = c_score;
        if let Some(banks) = sample_banks {
            if let Some(samples) = banks.get(pid) {
                let mut sims: Vec<f32> = samples.iter().filter(|s| s.len() == emb.len()).map(|s| dot(s, &emb)).collect();
                if !sims.is_empty() {
                    sims.sort_by(|a, b| b.total_cmp(a));
                    best_s = if sims.len() >= 2 { (sims[0] + sims[1]) * 0.5 } else { sims[0] };
                }
            }
        }
        let combined = (1.0 - sample_blend) * c_score + sample_blend * c_score.max(best_s);
        ranked.push((pid.clone(), combined, c_score, best_s));
    }

    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out = Vec::with_capacity(ranked.len());
    for (idx, (pid, combined, c_score, best_s)) in ranked.iter().enumerate() {
        let runner_up = if idx + 1 < ranked.len() {
            ranked[idx + 1].1
        } else if idx > 0 {
            ranked[0].1
        } else {
            0.0
        };
        let margin = if ranked.len() > 1 { combined - runner_up } else { *combined };
        out.push(CandidateScore {
            person_id: pid.clone(),
            score: (combined * 10_000.0).round() / 10_000.0,
            raw_score: (c_score * 10_000.0).round() / 10_000.0,
            best_sample_score: (best_s * 10_000.0).round() / 10_000.0,
            margin: (margin * 10_000.0).round() / 10_000.0,
        });
    }
    out
}

/// Dynamic threshold for short follow-up replies (0.2 s – 2.0 s).
pub fn short_answer_threshold(speech_s: f32, recognition_threshold: f32, other_threshold: f32) -> f32 {
    let base = other_threshold + (recognition_threshold - other_threshold) / 7.0;
    if speech_s <= 0.75 {
        return base;
    }
    if speech_s >= 2.0 {
        return recognition_threshold;
    }
    let frac = (speech_s - 0.75) / (2.0 - 0.75);
    base + frac * (recognition_threshold - base)
}

/// Conservative length-compensated threshold for short single-turn commands (`0.2 s – 1.2 s`).
///
/// Speaker embeddings trained on multi-second windows naturally drop ~0.04–0.06 cosine similarity
/// on sub-second utterances ("Licht aus", "Stopp"). Ease the threshold slightly only when the
/// caller also checks for a clear margin over competing speakers, and never dip below
/// `other_threshold + 0.04`.
pub fn short_command_threshold(speech_s: f32, recognition_threshold: f32, other_threshold: f32) -> f32 {
    const FULL_LEN_S: f32 = 1.2;
    const SHORT_LEN_S: f32 = 0.4;
    const MAX_RELIEF: f32 = 0.06;

    if speech_s >= FULL_LEN_S {
        return recognition_threshold;
    }
    let floor = (other_threshold + 0.04).min(recognition_threshold);
    let relief_cap = (recognition_threshold - floor).clamp(0.0, MAX_RELIEF);
    let t = ((FULL_LEN_S - speech_s) / (FULL_LEN_S - SHORT_LEN_S)).clamp(0.0, 1.0);
    (recognition_threshold - t * relief_cap).max(floor)
}
