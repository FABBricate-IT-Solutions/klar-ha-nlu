//! Comprehensive pure-Rust all-language NLU benchmark across all 67 compiled locales.
//!
//! Replaces the old Python-generated `full_home` YAML bloat and `suite_bounds.yaml`
//! failure ceilings with a strict, honest V2 benchmark covering every Klar NLU
//! capability on a full 3-floor, 18-room, 65+ entity reference smart home plus
//! hand-authored natural gold sentences with ZERO soft waivers.

mod cases_core;
mod cases_gold_speech;
mod cases_rich;
mod cases_v2;
mod home;
mod lexicon;
mod oracle;
mod rooms;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Instant;

use serde::Serialize;

use crate::lang::LangId;
use crate::types::HomeGraph;

use cases_core::build_core_cases;
use cases_gold_speech::{build_gold_cases, eval_speech_checks};
use cases_rich::build_rich_cases;
use cases_v2::build_v2_cases;
use home::{build_no_music_home, build_reference_home};
use lexicon::LocaleLex;
use oracle::eval_case;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Category {
    Lights,
    Floors,
    Exceptions,
    Covers,
    Climate,
    Fans,
    Locks,
    Switches,
    Vacuum,
    Media,
    Timers,
    Lists,
    Calendar,
    ScenesScripts,
    Queries,
    MultiClause,
    Conversation,
    Household,
    ChatNews,
    SafetyReject,
    NaturalGold,
    SpeechQuality,
}

impl Category {
    pub const ALL: &'static [Self] = &[
        Self::Lights,
        Self::Floors,
        Self::Exceptions,
        Self::Covers,
        Self::Climate,
        Self::Fans,
        Self::Locks,
        Self::Switches,
        Self::Vacuum,
        Self::Media,
        Self::Timers,
        Self::Lists,
        Self::Calendar,
        Self::ScenesScripts,
        Self::Queries,
        Self::MultiClause,
        Self::Conversation,
        Self::Household,
        Self::ChatNews,
        Self::SafetyReject,
        Self::NaturalGold,
        Self::SpeechQuality,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Lights => "lights",
            Self::Floors => "floors",
            Self::Exceptions => "exceptions",
            Self::Covers => "covers",
            Self::Climate => "climate",
            Self::Fans => "fans",
            Self::Locks => "locks",
            Self::Switches => "switches",
            Self::Vacuum => "vacuum",
            Self::Media => "media",
            Self::Timers => "timers",
            Self::Lists => "lists",
            Self::Calendar => "calendar",
            Self::ScenesScripts => "scenes",
            Self::Queries => "queries",
            Self::MultiClause => "multi",
            Self::Conversation => "conversation",
            Self::Household => "household",
            Self::ChatNews => "chat_news",
            Self::SafetyReject => "safety",
            Self::NaturalGold => "gold",
            Self::SpeechQuality => "speech",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        let lower = slug.trim().to_ascii_lowercase();
        Self::ALL.iter().copied().find(|c| c.slug() == lower)
    }
}

#[derive(Debug, Clone, Default)]
pub struct BenchmarkConfig {
    /// Empty means all 67 compiled languages (`LangId::all()`).
    pub languages: Vec<String>,
    /// Empty means all 22 categories.
    pub categories: Vec<Category>,
}

impl BenchmarkConfig {
    fn includes_category(&self, cat: Category) -> bool {
        self.categories.is_empty() || self.categories.contains(&cat)
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CategoryScore {
    pub passed: usize,
    pub total: usize,
}

impl CategoryScore {
    pub fn failed(&self) -> usize {
        self.total.saturating_sub(self.passed)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CaseFailure {
    pub category: Category,
    pub case_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LanguageReport {
    pub code: String,
    pub native_name: String,
    pub script: String,
    pub parent: Option<String>,
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub turns: usize,
    pub elapsed_ms: u64,
    pub us_per_turn: u64,
    pub categories: BTreeMap<Category, CategoryScore>,
    pub failures: Vec<CaseFailure>,
}

impl LanguageReport {
    pub fn pass_rate(&self) -> f64 {
        if self.total == 0 {
            100.0
        } else {
            (self.passed as f64) * 100.0 / (self.total as f64)
        }
    }

    pub fn is_perfect(&self) -> bool {
        self.failed == 0 && self.total > 0
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BenchmarkReport {
    pub total_languages: usize,
    pub passing_languages: usize,
    pub total_cases: usize,
    pub passed_cases: usize,
    pub failed_cases: usize,
    pub total_turns: usize,
    pub wall_ms: u64,
    pub languages: Vec<LanguageReport>,
}

impl BenchmarkReport {
    pub fn pass_rate(&self) -> f64 {
        if self.total_cases == 0 {
            100.0
        } else {
            (self.passed_cases as f64) * 100.0 / (self.total_cases as f64)
        }
    }

    pub fn is_perfect(&self) -> bool {
        self.failed_cases == 0 && self.total_languages > 0 && self.passing_languages == self.total_languages
    }
}

/// Builds the 3-floor, 18-room, 65+ entity reference smart home in `lang`'s native vocabulary.
pub fn reference_home(lang: LangId) -> HomeGraph {
    let lex = LocaleLex::for_lang(lang);
    build_reference_home(&lex)
}

/// Returns `(case_id, turn_texts)` for every single- and multi-turn benchmark case in `lang`.
pub fn benchmark_sentences(lang: LangId) -> Vec<(String, Vec<String>)> {
    let lex = LocaleLex::for_lang(lang);
    let mut cases = Vec::with_capacity(160);
    cases.extend(build_core_cases(&lex));
    cases.extend(build_rich_cases(&lex));
    cases.extend(build_v2_cases(&lex));
    cases.into_iter().map(|case| (case.id, case.turns.into_iter().map(|t| t.text).collect())).collect()
}

pub fn run_language(id: LangId, config: &BenchmarkConfig) -> LanguageReport {
    let started = Instant::now();
    let lex = LocaleLex::for_lang(id);
    let default_home = build_reference_home(&lex);
    let no_music_home = build_no_music_home(&lex);

    let mut cases = Vec::new();
    cases.extend(build_core_cases(&lex));
    cases.extend(build_rich_cases(&lex));
    cases.extend(build_v2_cases(&lex));
    cases.extend(build_gold_cases(&lex));
    cases.retain(|c| config.includes_category(c.category));

    let mut categories: BTreeMap<Category, CategoryScore> = BTreeMap::new();
    let mut failures = Vec::new();
    let mut total = 0usize;
    let mut passed = 0usize;
    let mut turns = 0usize;

    for case in &cases {
        total += 1;
        let entry = categories.entry(case.category).or_default();
        entry.total += 1;
        match eval_case(case, &default_home, &no_music_home, id.code()) {
            Ok(n_turns) => {
                passed += 1;
                entry.passed += 1;
                turns += n_turns;
            }
            Err(reason) => {
                failures.push(CaseFailure { category: case.category, case_id: case.id.clone(), reason });
            }
        }
    }

    if config.includes_category(Category::SpeechQuality) {
        let entry = categories.entry(Category::SpeechQuality).or_default();
        for (check_id, res) in eval_speech_checks(&lex) {
            total += 1;
            entry.total += 1;
            turns += 1;
            match res {
                Ok(()) => {
                    passed += 1;
                    entry.passed += 1;
                }
                Err(reason) => {
                    failures.push(CaseFailure { category: Category::SpeechQuality, case_id: check_id, reason });
                }
            }
        }
    }

    let elapsed = started.elapsed();
    let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
    let elapsed_us = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
    let us_per_turn = if turns == 0 { 0 } else { elapsed_us / (turns as u64) };

    LanguageReport {
        code: lex.code.into(),
        native_name: lex.native_name.into(),
        script: lex.script.into(),
        parent: lex.parent.map(|p| p.code().into()),
        total,
        passed,
        failed: total.saturating_sub(passed),
        turns,
        elapsed_ms,
        us_per_turn,
        categories,
        failures,
    }
}

pub fn run_all(config: &BenchmarkConfig) -> Result<BenchmarkReport, String> {
    let ids: Vec<LangId> = if config.languages.is_empty() {
        LangId::all().to_vec()
    } else {
        let mut out = Vec::with_capacity(config.languages.len());
        for code in &config.languages {
            let id = LangId::from_code(code).ok_or_else(|| format!("unknown compiled language: {code}"))?;
            out.push(id);
        }
        out
    };

    let started = Instant::now();
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(ids.len().max(1));
    let chunk_size = ids.len().div_ceil(threads);

    let mut reports: Vec<(usize, LanguageReport)> = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for (chunk_idx, chunk) in ids.chunks(chunk_size).enumerate() {
            let offset = chunk_idx * chunk_size;
            handles.push(
                scope.spawn(move || chunk.iter().enumerate().map(|(i, &id)| (offset + i, run_language(id, config))).collect::<Vec<_>>()),
            );
        }
        let mut merged = Vec::with_capacity(ids.len());
        for handle in handles {
            merged.extend(handle.join().expect("benchmark worker thread"));
        }
        merged
    });
    reports.sort_by_key(|(idx, _)| *idx);
    let languages: Vec<LanguageReport> = reports.into_iter().map(|(_, r)| r).collect();

    let total_languages = languages.len();
    let passing_languages = languages.iter().filter(|r| r.is_perfect()).count();
    let total_cases: usize = languages.iter().map(|r| r.total).sum();
    let passed_cases: usize = languages.iter().map(|r| r.passed).sum();
    let failed_cases: usize = languages.iter().map(|r| r.failed).sum();
    let total_turns: usize = languages.iter().map(|r| r.turns).sum();
    let wall_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(BenchmarkReport { total_languages, passing_languages, total_cases, passed_cases, failed_cases, total_turns, wall_ms, languages })
}

pub fn format_report(report: &BenchmarkReport, verbose: bool) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Klar NLU All-Language Benchmark · {}/{} languages at 100% · {}/{} cases ({:.2}%) · {} turns · {} ms",
        report.passing_languages,
        report.total_languages,
        report.passed_cases,
        report.total_cases,
        report.pass_rate(),
        report.total_turns,
        report.wall_ms
    );
    let _ = writeln!(out, "{:<8} {:<6} {:>7} {:>7} {:>7} {:>8} {:>9}", "LANG", "SCRIPT", "PASS", "FAIL", "TOTAL", "RATE", "µs/TURN");
    let _ = writeln!(out, "{}", "-".repeat(58));
    for lang in &report.languages {
        let _ = writeln!(
            out,
            "{:<8} {:<6} {:>7} {:>7} {:>7} {:>7.2}% {:>9}",
            lang.code,
            lang.script,
            lang.passed,
            lang.failed,
            lang.total,
            lang.pass_rate(),
            lang.us_per_turn
        );
    }

    // Aggregate per-category table across all evaluated languages
    let mut cat_totals: BTreeMap<Category, CategoryScore> = BTreeMap::new();
    for lang in &report.languages {
        for (&cat, score) in &lang.categories {
            let entry = cat_totals.entry(cat).or_default();
            entry.passed += score.passed;
            entry.total += score.total;
        }
    }
    let _ = writeln!(out, "\nBy category:");
    let _ = writeln!(out, "{:<16} {:>7} {:>7} {:>7} {:>8}", "CATEGORY", "PASS", "FAIL", "TOTAL", "RATE");
    let _ = writeln!(out, "{}", "-".repeat(49));
    for (cat, score) in &cat_totals {
        let rate = if score.total == 0 { 100.0 } else { (score.passed as f64) * 100.0 / (score.total as f64) };
        let _ = writeln!(out, "{:<16} {:>7} {:>7} {:>7} {:>7.2}%", cat.slug(), score.passed, score.failed(), score.total, rate);
    }

    if verbose && report.failed_cases > 0 {
        let _ = writeln!(out, "\nFailure details:");
        for lang in &report.languages {
            if lang.failures.is_empty() {
                continue;
            }
            let _ = writeln!(out, "=== {} ({} failures) ===", lang.code, lang.failures.len());
            for fail in &lang.failures {
                let _ = writeln!(out, "  [{}] {}: {}", fail.category.slug(), fail.case_id, fail.reason);
            }
        }
    }
    out
}
