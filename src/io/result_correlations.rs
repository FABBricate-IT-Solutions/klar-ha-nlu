//! Correlation, latency and confidence-vs-margin aggregations for local operator telemetry.

use crate::types::{Intent, ParseOutcome};
use serde::Serialize;
use std::collections::BTreeMap;

const TOP_CORRELATIONS: usize = 10;
const MAX_SCATTER_POINTS: usize = 60;

pub(crate) fn total_parse_us(outcome: &ParseOutcome) -> u64 {
    outcome.trace.stages.iter().map(|stage| stage.duration_us).fold(0u64, u64::saturating_add)
}

pub(crate) fn is_repeat_within<T>(events: &[T], index: usize, window_ms: u64, key: impl Fn(&T) -> (u64, u64)) -> bool {
    let (ts_ms, fingerprint) = key(&events[index]);
    if fingerprint == 0 {
        return false;
    }
    let start = ts_ms.saturating_sub(window_ms);
    events[..index].iter().any(|prior| {
        let (prior_ts, prior_fp) = key(prior);
        prior_fp == fingerprint && prior_ts >= start && prior_ts <= ts_ms
    })
}

pub(crate) fn extract_domain(outcome: &ParseOutcome) -> Option<String> {
    let intent = primary_intent(outcome)?;
    let raw = intent.slot("domain").or_else(|| intent.slot("entity_id").and_then(|id| id.split_once('.').map(|(d, _)| d)))?;
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > 32 || !trimmed.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
        return None;
    }
    Some(trimmed)
}

pub(crate) fn extract_area(outcome: &ParseOutcome) -> Option<String> {
    let from_slot = primary_intent(outcome).and_then(|intent| intent.slot("area"));
    let from_evidence = outcome.evidence.iter().find(|ev| ev.kind == "preferred_area").map(|ev| ev.value.as_str());
    let raw = from_slot.or(from_evidence)?.trim();
    if raw.is_empty() || raw.chars().count() > 64 || raw.chars().any(char::is_control) {
        return None;
    }
    Some(raw.to_string())
}

fn primary_intent(outcome: &ParseOutcome) -> Option<&Intent> {
    if let Some(intent) = outcome.plan.as_ref().and_then(|plan| plan.steps.first()).map(|step| &step.intent) {
        return Some(intent);
    }
    if let Some(id) = outcome.selected_candidate_id.as_deref() {
        if let Some(intent) =
            outcome.candidates.iter().find(|row| row.id == id).and_then(|row| row.plan.steps.first()).map(|step| &step.intent)
        {
            return Some(intent);
        }
    }
    outcome.candidates.first().and_then(|row| row.plan.steps.first()).map(|step| &step.intent)
}

#[derive(Debug, Clone)]
pub(crate) struct CorrelationSample {
    pub ts_ms: u64,
    pub decision: &'static str,
    pub parse_us: u64,
    pub confidence: f64,
    pub margin: f64,
    pub matcher: Option<String>,
    pub domain: Option<String>,
    pub area: Option<String>,
    pub is_repeat: bool,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct LatencyBucket {
    pub label: &'static str,
    pub count: usize,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct LatencySummary {
    pub samples: usize,
    pub p50_us: u64,
    pub p90_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
    pub avg_us: u64,
    pub buckets: Vec<LatencyBucket>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct CorrelationBucket {
    pub key: String,
    pub total: usize,
    pub execute: usize,
    pub confirm: usize,
    pub clarify: usize,
    pub reject: usize,
    pub chat: usize,
    pub repeats: usize,
    pub avg_confidence: f64,
    pub avg_latency_us: u64,
    /// (clarify + reject + repeats) / total, clamped to 1.0.
    pub friction_rate: f64,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct ConfidencePoint {
    pub confidence: f64,
    pub margin: f64,
    pub decision: String,
    pub latency_us: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matcher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct HourlyBucket {
    pub hour: u8,
    pub total: usize,
    pub execute: usize,
    pub friction: usize,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CorrelationRollup {
    pub nlu_autonomy_rate: f64,
    pub latency_us: LatencySummary,
    pub by_domain: Vec<CorrelationBucket>,
    pub by_area: Vec<CorrelationBucket>,
    pub confidence_points: Vec<ConfidencePoint>,
    pub hourly_activity: Vec<HourlyBucket>,
}

pub(crate) fn compute_correlations(samples: &[CorrelationSample]) -> CorrelationRollup {
    if samples.is_empty() {
        return CorrelationRollup {
            latency_us: LatencySummary { buckets: empty_latency_buckets(), ..LatencySummary::default() },
            hourly_activity: empty_hourly(),
            ..CorrelationRollup::default()
        };
    }

    let mut local_handled = 0usize;
    let mut latencies = Vec::with_capacity(samples.len());
    let mut bucket_counts = [0usize; 5];
    let mut domains: BTreeMap<String, BucketAcc> = BTreeMap::new();
    let mut areas: BTreeMap<String, BucketAcc> = BTreeMap::new();
    let mut hours = empty_hourly();

    for sample in samples {
        if matches!(sample.decision, "execute" | "confirm") {
            local_handled += 1;
        }
        latencies.push(sample.parse_us);
        bucket_counts[latency_bucket_index(sample.parse_us)] += 1;

        if let Some(domain) = &sample.domain {
            domains.entry(domain.clone()).or_default().add(sample);
        }
        if let Some(area) = &sample.area {
            areas.entry(area.clone()).or_default().add(sample);
        }

        let hour = ((sample.ts_ms / 3_600_000) % 24) as usize;
        hours[hour].total += 1;
        if matches!(sample.decision, "execute" | "confirm") {
            hours[hour].execute += 1;
        } else if matches!(sample.decision, "clarify" | "reject" | "error") || sample.is_repeat {
            hours[hour].friction += 1;
        }
    }

    let latency_us = summarize_latency(&mut latencies, bucket_counts);
    let nlu_autonomy_rate = round4(local_handled as f64 / samples.len() as f64);

    let confidence_points: Vec<ConfidencePoint> = samples
        .iter()
        .rev()
        .take(MAX_SCATTER_POINTS)
        .map(|sample| ConfidencePoint {
            confidence: round4(sample.confidence.clamp(0.0, 1.0)),
            margin: round4(sample.margin.clamp(0.0, 1.0)),
            decision: sample.decision.to_string(),
            latency_us: sample.parse_us,
            matcher: sample.matcher.clone(),
            domain: sample.domain.clone(),
        })
        .collect();

    CorrelationRollup {
        nlu_autonomy_rate,
        latency_us,
        by_domain: finish_buckets(domains),
        by_area: finish_buckets(areas),
        confidence_points,
        hourly_activity: hours,
    }
}

#[derive(Default)]
struct BucketAcc {
    total: usize,
    execute: usize,
    confirm: usize,
    clarify: usize,
    reject: usize,
    chat: usize,
    repeats: usize,
    confidence_sum: f64,
    latency_sum_us: u128,
}

impl BucketAcc {
    fn add(&mut self, sample: &CorrelationSample) {
        self.total += 1;
        match sample.decision {
            "execute" => self.execute += 1,
            "confirm" => self.confirm += 1,
            "clarify" => self.clarify += 1,
            "reject" | "error" => self.reject += 1,
            "chat" | "chat-data-external" => self.chat += 1,
            _ => {}
        }
        if sample.is_repeat {
            self.repeats += 1;
        }
        if sample.confidence.is_finite() {
            self.confidence_sum += sample.confidence.clamp(0.0, 1.0);
        }
        self.latency_sum_us += u128::from(sample.parse_us);
    }

    fn finish(self, key: String) -> CorrelationBucket {
        let total = self.total.max(1);
        let friction_events = self.clarify + self.reject + self.repeats;
        CorrelationBucket {
            key,
            total: self.total,
            execute: self.execute,
            confirm: self.confirm,
            clarify: self.clarify,
            reject: self.reject,
            chat: self.chat,
            repeats: self.repeats,
            avg_confidence: round4(self.confidence_sum / total as f64),
            avg_latency_us: u64::try_from(self.latency_sum_us / total as u128).unwrap_or(u64::MAX),
            friction_rate: round4((friction_events as f64 / total as f64).min(1.0)),
        }
    }
}

fn finish_buckets(map: BTreeMap<String, BucketAcc>) -> Vec<CorrelationBucket> {
    let mut rows: Vec<CorrelationBucket> = map.into_iter().map(|(key, acc)| acc.finish(key)).collect();
    rows.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.key.cmp(&b.key)));
    rows.truncate(TOP_CORRELATIONS);
    rows
}

const LATENCY_LABELS: [&str; 5] = ["<0.5ms", "0.5–1ms", "1–3ms", "3–10ms", ">10ms"];

fn empty_latency_buckets() -> Vec<LatencyBucket> {
    LATENCY_LABELS.iter().map(|label| LatencyBucket { label, count: 0 }).collect()
}

fn latency_bucket_index(us: u64) -> usize {
    match us {
        0..=499 => 0,
        500..=999 => 1,
        1_000..=2_999 => 2,
        3_000..=9_999 => 3,
        _ => 4,
    }
}

fn summarize_latency(latencies: &mut [u64], counts: [usize; 5]) -> LatencySummary {
    latencies.sort_unstable();
    let samples = latencies.len();
    let sum: u128 = latencies.iter().map(|&v| u128::from(v)).sum();
    let avg_us = if samples == 0 { 0 } else { u64::try_from(sum / samples as u128).unwrap_or(u64::MAX) };
    let buckets = LATENCY_LABELS.iter().zip(counts).map(|(&label, count)| LatencyBucket { label, count }).collect();
    LatencySummary {
        samples,
        p50_us: percentile(latencies, 0.50),
        p90_us: percentile(latencies, 0.90),
        p99_us: percentile(latencies, 0.99),
        max_us: latencies.last().copied().unwrap_or(0),
        avg_us,
        buckets,
    }
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn empty_hourly() -> Vec<HourlyBucket> {
    (0..24u8).map(|hour| HourlyBucket { hour, total: 0, execute: 0, friction: 0 }).collect()
}

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(decision: &'static str, parse_us: u64, domain: Option<&str>, area: Option<&str>, is_repeat: bool) -> CorrelationSample {
        CorrelationSample {
            ts_ms: 10 * 3_600_000,
            decision,
            parse_us,
            confidence: if decision == "execute" { 0.95 } else { 0.35 },
            margin: if decision == "execute" { 0.42 } else { 0.05 },
            matcher: Some("grounded_entities".into()),
            domain: domain.map(str::to_string),
            area: area.map(str::to_string),
            is_repeat,
        }
    }

    #[test]
    fn computes_autonomy_latency_and_friction_correlations() {
        let samples = vec![
            sample("execute", 300, Some("light"), Some("wohnzimmer"), false),
            sample("execute", 700, Some("light"), Some("wohnzimmer"), false),
            sample("reject", 1_800, Some("climate"), Some("bad"), false),
            sample("clarify", 4_200, Some("climate"), Some("bad"), true),
        ];
        let out = compute_correlations(&samples);
        assert!((out.nlu_autonomy_rate - 0.5).abs() < 1e-6);
        assert_eq!(out.latency_us.samples, 4);
        assert_eq!(out.latency_us.max_us, 4_200);
        assert_eq!(out.latency_us.buckets[0].count, 1);
        assert_eq!(out.latency_us.buckets[1].count, 1);
        assert_eq!(out.latency_us.buckets[2].count, 1);
        assert_eq!(out.latency_us.buckets[3].count, 1);

        let climate = out.by_domain.iter().find(|row| row.key == "climate").expect("climate");
        assert_eq!(climate.total, 2);
        assert_eq!(climate.repeats, 1);
        assert!((climate.friction_rate - 1.0).abs() < 1e-6);

        let light = out.by_domain.iter().find(|row| row.key == "light").expect("light");
        assert!((light.friction_rate - 0.0).abs() < 1e-6);
        assert_eq!(out.hourly_activity[10].total, 4);
        assert_eq!(out.hourly_activity[10].execute, 2);
        assert_eq!(out.hourly_activity[10].friction, 2);
        assert_eq!(out.confidence_points.len(), 4);
    }
}
