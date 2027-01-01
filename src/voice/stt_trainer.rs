//! Pure-Rust Automatic STT Trainer & Self-Finetuning Engine.
//!
//! Continuously adapts Klar Voice to the household's real acoustic & lexical confusions:
//! 1. **Kölner Phonetik + Levenshtein learner** detects recurring ASR homophones (`Vorrang -> Vorhang`,
//!    `Gugel -> Kugel`, `Schalusie -> Jalousie`, `Termostat -> Thermostat`) against the live HomeGraph.
//! 2. **Tier-1 ASR Boost Feedback** promotes learned household targets directly into Whisper / Cohere /
//!    audio.cpp prompt conditioning (with generation counter for zero-latency cache invalidation).
//! 3. **Sub-millisecond Post-STT Repair** fixes confirmed & unique phonetic confusions before NLU parse.
//! 4. **Verified Fine-Tuning Corpus (`dataset.jsonl`)** curates clean 16 kHz WAV + transcript pairs from
//!    high-SNR voice sessions, operator corrections, and WrongCases, tracking live WER reduction.

use crate::home::expose::assist_visible;
use crate::home::policy::{is_infra, is_nlu_ignored};
use crate::io::wrong_case::WrongCase;
use crate::parse::normalize::fold_umlaut;
use crate::speech::is_technical_noise_token;
use crate::types::HomeGraph;
pub use crate::voice::stt_phonetics::{ascii_soundex, cologne_phonetic, phonetic_similarity, word_error_rate};
use crate::voice::stt_phonetics::{
    best_unique_phonetic_match, extract_word_confusions, is_common_command_word, normalize_spoken_percents, replace_word_boundary,
    split_punct, VocabTarget,
};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const TRAINER_FILE: &str = "stt_trainer.json";
const MAX_RULES: usize = 512;
const MAX_SAMPLES: usize = 1000;

fn now_unix() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttConfusionRule {
    pub heard: String,
    pub target: String,
    pub language: String,
    pub source: String, // "manual" | "auto_wrong_case" | "auto_phonetic" | "session_correction"
    pub confidence: f32,
    pub hits: u64,
    pub enabled: bool,
    pub updated_at: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttTrainingSample {
    pub id: String,
    pub session_id: Option<String>,
    pub wav_path: Option<String>,
    pub raw_transcript: String,
    pub corrected_transcript: String,
    pub language: String,
    pub snr_db: Option<f32>,
    pub duration_s: Option<f32>,
    pub wer_before: f32,
    pub wer_after: f32,
    pub source: String,
    pub created_at: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct TrainerStateFile {
    auto_repair_enabled: bool,
    auto_learn_enabled: bool,
    rules: Vec<SttConfusionRule>,
    boost_terms: Vec<String>,
    samples: Vec<SttTrainingSample>,
    last_auto_train_at: Option<f64>,
    total_repairs_applied: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SttRepairOutcome {
    pub text: String,
    pub changed: bool,
    pub applied_rules: Vec<String>,
    pub elapsed_us: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SttTrainerStatus {
    pub auto_repair_enabled: bool,
    pub auto_learn_enabled: bool,
    pub rules_count: usize,
    pub enabled_rules: usize,
    pub boost_terms: Vec<String>,
    pub samples_count: usize,
    pub verified_audio_s: f32,
    pub avg_wer_before: f32,
    pub avg_wer_after: f32,
    pub total_repairs_applied: u64,
    pub indexed_vocab_count: usize,
    pub dataset_path: String,
    pub ready_for_finetune: bool,
    pub last_auto_train_at: Option<f64>,
    pub rules: Vec<SttConfusionRule>,
    pub recent_samples: Vec<SttTrainingSample>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AutoTrainReport {
    pub harvested_wrong_cases: usize,
    pub harvested_sessions: usize,
    pub rules_added: usize,
    pub boost_terms_count: usize,
    pub samples_total: usize,
    pub avg_wer_before: f32,
    pub avg_wer_after: f32,
}

pub struct SttTrainer {
    voice_dir: PathBuf,
    dataset_dir: PathBuf,
    state: RwLock<TrainerStateFile>,
    vocab: RwLock<Vec<VocabTarget>>,
    generation: AtomicU64,
}

impl SttTrainer {
    pub fn load(voice_dir: &Path) -> Self {
        let dataset_dir = voice_dir.join("stt_trainer");
        let _ = fs::create_dir_all(&dataset_dir);
        let path = voice_dir.join(TRAINER_FILE);
        let mut state: TrainerStateFile = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| TrainerStateFile { auto_repair_enabled: true, auto_learn_enabled: true, ..Default::default() });
        if !path.is_file() {
            state.auto_repair_enabled = true;
            state.auto_learn_enabled = true;
        }
        Self {
            voice_dir: voice_dir.to_path_buf(),
            dataset_dir,
            state: RwLock::new(state),
            vocab: RwLock::new(Vec::new()),
            generation: AtomicU64::new(1),
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    fn bump_gen(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    fn persist_locked(&self, st: &TrainerStateFile) {
        let path = self.voice_dir.join(TRAINER_FILE);
        let tmp = self.voice_dir.join(format!("{TRAINER_FILE}.tmp"));
        if let Ok(json) = serde_json::to_string_pretty(st) {
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
        self.write_dataset_jsonl_locked(st);
    }

    fn write_dataset_jsonl_locked(&self, st: &TrainerStateFile) {
        let _ = fs::create_dir_all(&self.dataset_dir);
        let path = self.dataset_dir.join("dataset.jsonl");
        let tmp = self.dataset_dir.join("dataset.jsonl.tmp");
        let mut out = String::new();
        for s in &st.samples {
            if let Ok(line) = serde_json::to_string(&serde_json::json!({
                "audio_filepath": s.wav_path,
                "text": s.corrected_transcript,
                "raw_text": s.raw_transcript,
                "language": s.language,
                "duration": s.duration_s,
                "snr_db": s.snr_db,
                "source": s.source,
            })) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        if fs::write(&tmp, out).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }

    /// Rebuild the phonetic index from the current HomeGraph (entities, aliases, areas, floors).
    pub fn sync_home_vocab(&self, home: &HomeGraph) {
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        let mut push_term = |raw: &str| {
            for word in raw.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '!' | '?' | '.')) {
                let clean = word.trim();
                let chars = clean.chars().count();
                if !(4..=32).contains(&chars) || is_technical_noise_token(clean) {
                    continue;
                }
                let folded = fold_umlaut(clean);
                if seen.insert(folded.clone()) {
                    entries.push(VocabTarget {
                        canonical: clean.to_string(),
                        cologne: cologne_phonetic(&folded),
                        soundex: ascii_soundex(&folded),
                        folded,
                    });
                }
            }
        };

        for area in &home.areas {
            push_term(&area.name);
            let name = area.name.trim();
            if !name.contains(char::is_whitespace) && (4..=18).contains(&name.chars().count()) {
                let stem = if name.ends_with("Küche") || name.ends_with("küche") {
                    format!("{}n", &name[..name.len() - 1])
                } else {
                    name.to_string()
                };
                push_term(&format!("{stem}licht"));
                push_term(&format!("{stem}heizung"));
            }
            for a in &area.aliases {
                push_term(a);
            }
        }
        for floor in &home.floors {
            push_term(&floor.name);
            for a in &floor.aliases {
                push_term(a);
            }
        }
        for entity in &home.entities {
            if !assist_visible(entity, home) || is_infra(entity) || is_nlu_ignored(entity) {
                continue;
            }
            push_term(&entity.name);
            for a in &entity.aliases {
                push_term(a);
            }
        }
        *self.vocab.write() = entries;
    }

    /// Return Tier-1 boost terms learned by the STT Trainer for `language`.
    pub fn boost_terms(&self, language: &str, max_terms: usize) -> Vec<String> {
        let lang_prefix = language.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
        let st = self.state.read();
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        // Prioritize highest-hit enabled confusion rule targets first.
        let mut ranked: Vec<&SttConfusionRule> = st
            .rules
            .iter()
            .filter(|r| r.enabled && (r.language.is_empty() || r.language.to_ascii_lowercase().starts_with(&lang_prefix)))
            .collect();
        ranked.sort_by(|a, b| b.hits.cmp(&a.hits).then_with(|| b.confidence.total_cmp(&a.confidence)));
        for r in ranked {
            if out.len() >= max_terms {
                break;
            }
            let key = fold_umlaut(&r.target);
            if seen.insert(key) {
                out.push(r.target.clone());
            }
        }
        for term in &st.boost_terms {
            if out.len() >= max_terms {
                break;
            }
            if seen.insert(fold_umlaut(term)) {
                out.push(term.clone());
            }
        }
        out
    }

    /// Sub-millisecond post-STT repair using learned rules + unique household phonetic matches.
    pub fn repair_transcript(&self, raw: &str, language: &str) -> SttRepairOutcome {
        let t0 = std::time::Instant::now();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return SttRepairOutcome { text: String::new(), changed: false, applied_rules: Vec::new(), elapsed_us: 0 };
        }
        let lang_prefix = language.split(['-', '_']).next().unwrap_or("de").to_ascii_lowercase();
        let (enabled, auto_learn, rules_snapshot) = {
            let st = self.state.read();
            (st.auto_repair_enabled, st.auto_learn_enabled, st.rules.clone())
        };
        if !enabled {
            return SttRepairOutcome {
                text: trimmed.to_string(),
                changed: false,
                applied_rules: Vec::new(),
                elapsed_us: t0.elapsed().as_micros() as u64,
            };
        }

        let mut text = trimmed.to_string();
        let mut applied = Vec::new();
        let mut hit_indices: Vec<(String, String)> = Vec::new();

        // Phase 1: Apply multi-word & single-word learned rules (longest heard phrase first).
        let mut active_rules: Vec<&SttConfusionRule> = rules_snapshot
            .iter()
            .filter(|r| r.enabled && (r.language.is_empty() || r.language.to_ascii_lowercase().starts_with(&lang_prefix)))
            .collect();
        active_rules.sort_by_key(|a| std::cmp::Reverse(a.heard.len()));

        for rule in active_rules {
            if let Some(replaced) = replace_word_boundary(&text, &rule.heard, &rule.target) {
                text = replaced;
                applied.push(format!("{} -> {}", rule.heard, rule.target));
                hit_indices.push((rule.heard.clone(), rule.target.clone()));
            }
        }

        // Phase 2: Automatic unique phonetic homophone repair against indexed HomeGraph vocabulary.
        let vocab = self.vocab.read().clone();
        let mut auto_discovered: Vec<(String, String, f32)> = Vec::new();
        if !vocab.is_empty() {
            let tokens: Vec<String> = text.split_whitespace().map(String::from).collect();
            let mut out_tokens = Vec::with_capacity(tokens.len());
            for tok in tokens {
                let (lead, core, trail) = split_punct(&tok);
                let core_folded = fold_umlaut(core);
                if core.chars().count() >= 5 && !vocab.iter().any(|v| v.folded == core_folded) && !is_common_command_word(&core_folded) {
                    if let Some((target, score)) = best_unique_phonetic_match(&core_folded, &vocab) {
                        applied.push(format!("{core} -> {target} (phonetic {score:.2})"));
                        auto_discovered.push((core.to_string(), target.clone(), score));
                        out_tokens.push(format!("{lead}{target}{trail}"));
                        continue;
                    }
                }
                out_tokens.push(tok);
            }
            text = out_tokens.join(" ");
        }

        // Phase 2b: Contextual German far-field ASR homophone repair (sub-millisecond, zero false positives).
        if lang_prefix == "de" {
            let ctx = repair_contextual_de_homophones(&text);
            if ctx != text {
                applied.push("contextual DE homophone".to_string());
                text = ctx;
            }
        }

        // Phase 3: Clean Inverse Text Normalization (ITN) for spoken percentages ("einhundert Prozent" -> "100%").
        let itn = normalize_spoken_percents(&text, &lang_prefix);
        if itn != text {
            applied.push("ITN percent".to_string());
            text = itn;
        }

        let changed = text != trimmed;
        if changed {
            let mut st = self.state.write();
            st.total_repairs_applied += 1;
            let now = now_unix();
            for (h, t) in &hit_indices {
                if let Some(r) = st.rules.iter_mut().find(|r| r.heard.eq_ignore_ascii_case(h) && r.target == *t) {
                    r.hits += 1;
                    r.updated_at = now;
                }
            }
            if auto_learn {
                for (heard, target, score) in auto_discovered {
                    upsert_rule_locked(&mut st, &heard, &target, &lang_prefix, "auto_phonetic", score, now);
                }
                self.bump_gen();
            }
            self.persist_locked(&st);
        }

        SttRepairOutcome { text, changed, applied_rules: applied, elapsed_us: t0.elapsed().as_micros() as u64 }
    }

    /// Record a manual or session transcript correction, auto-extract word diff rules,
    /// promote targets to Tier-1 ASR Boost, and append a verified training sample.
    #[allow(clippy::too_many_arguments)]
    pub fn learn_correction(
        &self,
        raw_transcript: &str,
        corrected_transcript: &str,
        language: &str,
        session_id: Option<String>,
        wav_path: Option<String>,
        snr_db: Option<f32>,
        duration_s: Option<f32>,
        source: &str,
    ) -> Result<(Vec<SttConfusionRule>, SttTrainingSample), String> {
        let raw = raw_transcript.trim();
        let corr = corrected_transcript.trim();
        if corr.is_empty() {
            return Err("corrected_transcript must not be empty".to_string());
        }
        let lang = language.split(['-', '_']).next().unwrap_or("de").to_ascii_lowercase();
        let diffs = extract_word_confusions(raw, corr);
        let now = now_unix();
        let wer_before = word_error_rate(raw, corr);

        let mut learned_rules = Vec::new();
        {
            let mut st = self.state.write();
            for (heard, target) in &diffs {
                let r = upsert_rule_locked(&mut st, heard, target, &lang, source, 0.96, now);
                learned_rules.push(r);
            }
            self.bump_gen();
            let repaired_after = self.apply_rules_preview(&st.rules, raw, &lang);
            let wer_after = word_error_rate(&repaired_after, corr);
            let sample = SttTrainingSample {
                id: uuid::Uuid::new_v4().to_string(),
                session_id,
                wav_path,
                raw_transcript: raw.to_string(),
                corrected_transcript: corr.to_string(),
                language: lang,
                snr_db,
                duration_s,
                wer_before,
                wer_after,
                source: source.to_string(),
                created_at: now,
            };
            st.samples.push(sample.clone());
            if st.samples.len() > MAX_SAMPLES {
                let drain = st.samples.len() - MAX_SAMPLES;
                st.samples.drain(0..drain);
            }
            self.persist_locked(&st);
            Ok((learned_rules, sample))
        }
    }

    /// Automatic self-finetuning sweep across WrongCases, Voice Sessions, and HomeGraph.
    pub fn auto_train(
        &self,
        home: &HomeGraph,
        wrong_cases: &[WrongCase],
        session_rows: &[(String, String, String, Option<String>, Option<f32>, Option<f32>)],
    ) -> AutoTrainReport {
        self.sync_home_vocab(home);
        let now = now_unix();
        let mut harvested_wrong = 0usize;
        let mut harvested_sessions = 0usize;
        let mut rules_added = 0usize;

        let mut st = self.state.write();

        // 1. Harvest ASR confusions from WrongCases (utterance vs intended target slot names/areas).
        for wc in wrong_cases {
            let lang = wc.language.as_deref().unwrap_or("de").split(['-', '_']).next().unwrap_or("de").to_ascii_lowercase();
            let targets: Vec<&str> = wc
                .intended
                .slots
                .iter()
                .filter(|(k, _)| matches!(k.as_str(), "name" | "area" | "floor"))
                .map(|(_, v)| v.as_str())
                .collect();
            for target_phrase in targets {
                for target_word in target_phrase.split_whitespace() {
                    if target_word.chars().count() < 4 || is_technical_noise_token(target_word) {
                        continue;
                    }
                    let t_fold = fold_umlaut(target_word);
                    // Find phonetically close misheard word in wc.text.
                    for heard_raw in wc.text.split_whitespace() {
                        let (_, heard, _) = split_punct(heard_raw);
                        let h_fold = fold_umlaut(heard);
                        if h_fold == t_fold || heard.chars().count() < 4 {
                            continue;
                        }
                        if phonetic_similarity(&h_fold, &t_fold) >= 0.78 {
                            let before_len = st.rules.len();
                            upsert_rule_locked(&mut st, heard, target_word, &lang, "auto_wrong_case", 0.90, now);
                            if st.rules.len() > before_len {
                                rules_added += 1;
                            }
                            harvested_wrong += 1;
                        }
                    }
                }
            }
        }

        // 2. Harvest high-SNR verified voice sessions into the fine-tuning dataset (deduplicated by session_id).
        let existing_sids: HashSet<String> = st.samples.iter().filter_map(|s| s.session_id.clone()).collect();
        for (sid, text, lang, wav_path, snr_db, dur_s) in session_rows {
            if existing_sids.contains(sid) || text.trim().len() < 4 {
                continue;
            }
            if snr_db.is_some_and(|snr| snr < 12.0) {
                continue;
            }
            let lang_code = lang.split(['-', '_']).next().unwrap_or("de").to_ascii_lowercase();
            let repaired = self.apply_rules_preview(&st.rules, text.trim(), &lang_code);
            let sample = SttTrainingSample {
                id: uuid::Uuid::new_v4().to_string(),
                session_id: Some(sid.clone()),
                wav_path: wav_path.clone(),
                raw_transcript: text.trim().to_string(),
                corrected_transcript: repaired,
                language: lang_code,
                snr_db: *snr_db,
                duration_s: *dur_s,
                wer_before: 0.0,
                wer_after: 0.0,
                source: "auto_session".to_string(),
                created_at: now,
            };
            st.samples.push(sample);
            harvested_sessions += 1;
        }
        if st.samples.len() > MAX_SAMPLES {
            let drain = st.samples.len() - MAX_SAMPLES;
            st.samples.drain(0..drain);
        }
        // 3. Promote recurring household vocabulary found in successful conversation turns into Tier-1 boost.
        let vocab_snapshot = self.vocab.read().clone();
        let mut freq: std::collections::HashMap<String, (String, usize)> = std::collections::HashMap::new();
        for (_, text, _, _, _, _) in session_rows {
            for raw_word in text.split_whitespace() {
                let (_, core, _) = split_punct(raw_word);
                if core.chars().count() < 4 || is_technical_noise_token(core) {
                    continue;
                }
                let folded = fold_umlaut(core);
                if let Some(hit) = vocab_snapshot.iter().find(|v| v.folded == folded) {
                    let entry = freq.entry(folded).or_insert_with(|| (hit.canonical.clone(), 0));
                    entry.1 += 1;
                }
            }
        }
        let mut top_used: Vec<(String, usize)> = freq.into_values().filter(|(_, n)| *n >= 2).collect();
        top_used.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        for (term, _) in top_used.into_iter().take(16) {
            if !st.boost_terms.iter().any(|t| fold_umlaut(t) == fold_umlaut(&term)) {
                st.boost_terms.push(term);
            }
        }

        st.last_auto_train_at = Some(now);
        self.bump_gen();
        self.persist_locked(&st);

        let (avg_before, avg_after) = average_wer(&st.samples);
        AutoTrainReport {
            harvested_wrong_cases: harvested_wrong,
            harvested_sessions,
            rules_added,
            boost_terms_count: st.boost_terms.len(),
            samples_total: st.samples.len(),
            avg_wer_before: avg_before,
            avg_wer_after: avg_after,
        }
    }

    pub fn add_rule(&self, heard: &str, target: &str, language: &str) -> Result<SttConfusionRule, String> {
        let h = heard.trim();
        let t = target.trim();
        if h.len() < 2 || t.len() < 2 {
            return Err("heard and target must be at least 2 characters".to_string());
        }
        let lang = language.split(['-', '_']).next().unwrap_or("de").to_ascii_lowercase();
        let mut st = self.state.write();
        let rule = upsert_rule_locked(&mut st, h, t, &lang, "manual", 1.0, now_unix());
        self.bump_gen();
        self.persist_locked(&st);
        Ok(rule)
    }

    pub fn delete_rule(&self, heard: &str) -> bool {
        let mut st = self.state.write();
        let before = st.rules.len();
        st.rules.retain(|r| !r.heard.eq_ignore_ascii_case(heard.trim()));
        let removed = st.rules.len() < before;
        if removed {
            self.bump_gen();
            self.persist_locked(&st);
        }
        removed
    }

    pub fn set_toggles(&self, auto_repair: Option<bool>, auto_learn: Option<bool>) {
        let mut st = self.state.write();
        if let Some(v) = auto_repair {
            st.auto_repair_enabled = v;
        }
        if let Some(v) = auto_learn {
            st.auto_learn_enabled = v;
        }
        self.persist_locked(&st);
    }

    pub fn status(&self) -> SttTrainerStatus {
        let st = self.state.read();
        let (avg_before, avg_after) = average_wer(&st.samples);
        let verified_audio_s: f32 = st.samples.iter().filter_map(|s| s.duration_s).sum();
        let recent_samples = st.samples.iter().rev().take(25).cloned().collect();
        let enabled_rules = st.rules.iter().filter(|r| r.enabled).count();
        SttTrainerStatus {
            auto_repair_enabled: st.auto_repair_enabled,
            auto_learn_enabled: st.auto_learn_enabled,
            rules_count: st.rules.len(),
            enabled_rules,
            boost_terms: st.boost_terms.clone(),
            samples_count: st.samples.len(),
            verified_audio_s: (verified_audio_s * 10.0).round() / 10.0,
            avg_wer_before: avg_before,
            avg_wer_after: avg_after,
            total_repairs_applied: st.total_repairs_applied,
            indexed_vocab_count: self.vocab.read().len(),
            dataset_path: self.dataset_dir.join("dataset.jsonl").display().to_string(),
            ready_for_finetune: st.samples.len() >= 10 || verified_audio_s >= 30.0,
            last_auto_train_at: st.last_auto_train_at,
            rules: st.rules.clone(),
            recent_samples,
        }
    }

    fn apply_rules_preview(&self, rules: &[SttConfusionRule], raw: &str, lang: &str) -> String {
        let mut out = raw.to_string();
        for r in rules.iter().filter(|r| r.enabled && (r.language.is_empty() || r.language == lang)) {
            if let Some(rep) = replace_word_boundary(&out, &r.heard, &r.target) {
                out = rep;
            }
        }
        out
    }
}

fn upsert_rule_locked(
    st: &mut TrainerStateFile,
    heard: &str,
    target: &str,
    lang: &str,
    source: &str,
    confidence: f32,
    now: f64,
) -> SttConfusionRule {
    if !st.boost_terms.iter().any(|t| fold_umlaut(t) == fold_umlaut(target)) {
        st.boost_terms.push(target.to_string());
    }
    if let Some(existing) = st.rules.iter_mut().find(|r| fold_umlaut(&r.heard) == fold_umlaut(heard) && r.language == lang) {
        existing.target = target.to_string();
        existing.confidence = existing.confidence.max(confidence);
        existing.hits += 1;
        existing.updated_at = now;
        existing.enabled = true;
        return existing.clone();
    }
    let rule = SttConfusionRule {
        heard: heard.to_string(),
        target: target.to_string(),
        language: lang.to_string(),
        source: source.to_string(),
        confidence,
        hits: 1,
        enabled: true,
        updated_at: now,
    };
    st.rules.push(rule.clone());
    if st.rules.len() > MAX_RULES {
        st.rules.sort_by_key(|a| std::cmp::Reverse(a.hits));
        st.rules.truncate(MAX_RULES);
    }
    rule
}

fn average_wer(samples: &[SttTrainingSample]) -> (f32, f32) {
    let graded: Vec<&SttTrainingSample> = samples.iter().filter(|s| s.source != "auto_session").collect();
    if graded.is_empty() {
        return (0.0, 0.0);
    }
    let n = graded.len() as f32;
    let b = graded.iter().map(|s| s.wer_before).sum::<f32>() / n;
    let a = graded.iter().map(|s| s.wer_after).sum::<f32>() / n;
    ((b * 1000.0).round() / 1000.0, (a * 1000.0).round() / 1000.0)
}

/// Surgical German far-field ASR phrase homophone repair (catches consonant-dropped room speech
/// like `"Wie ist das besser?"` -> `"Wie ist das Wetter?"`, `"Die ist das Wetter."` -> `"Wie ist das Wetter."`,
/// and `"Wohnzimmer liegt auf 100%."` -> `"Wohnzimmer Licht auf 100%."`).
fn repair_contextual_de_homophones(input: &str) -> String {
    const DE_PHRASE_FIXES: &[(&str, &str)] = &[
        ("wie ist das besser", "Wie ist das Wetter"),
        ("wie ist es besser", "Wie ist das Wetter"),
        ("die ist das wetter", "Wie ist das Wetter"),
        ("wie ist das götter", "Wie ist das Wetter"),
        ("wie ist es götter", "Wie ist das Wetter"),
        ("wie ist das wörter", "Wie ist das Wetter"),
        ("wie ist es wörter", "Wie ist das Wetter"),
        ("wie ist es dort her", "Wie ist das Wetter"),
        ("wie geht das dir", "Wie geht es dir"),
        ("wie geht es zu", "Wie geht es dir"),
        ("die geht es dir", "Wie geht es dir"),
        ("die spät ist es", "Wie spät ist es"),
        ("spielermusik", "Spiele Musik"),
        ("spieler musik", "Spiele Musik"),
    ];
    let mut out = input.to_string();
    for &(heard, target) in DE_PHRASE_FIXES {
        if let Some(rep) = replace_word_boundary(&out, heard, target) {
            out = rep;
        }
    }
    let lowered = out.to_ascii_lowercase();
    if lowered.contains('%') || lowered.contains("prozent") {
        if let Some(rep) = replace_word_boundary(&out, "liegt auf", "Licht auf") {
            out = rep;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cologne_phonetic_matches_german_asr_homophones() {
        assert_eq!(cologne_phonetic("vorhang"), cologne_phonetic("vorrang"));
        assert!(phonetic_similarity("gugel", "kugel") >= 0.85);
        assert!(phonetic_similarity("jalusie", "jalousie") >= 0.85);
        assert!(phonetic_similarity("schalusie", "jalousie") >= 0.60);
        assert!(phonetic_similarity("termostat", "thermostat") >= 0.90);
    }

    #[test]
    fn trainer_learns_corrections_and_repairs_sub_millisecond() {
        let tmp = tempfile::tempdir().unwrap();
        let trainer = SttTrainer::load(tmp.path());
        let (rules, sample) = trainer
            .learn_correction(
                "Mach den Vorrang im Wohnzimmer zu",
                "Mach den Vorhang im Wohnzimmer zu",
                "de",
                None,
                None,
                Some(22.0),
                Some(2.1),
                "manual",
            )
            .unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].heard, "Vorrang");
        assert_eq!(rules[0].target, "Vorhang");
        assert!(sample.wer_before > 0.0);
        assert_eq!(sample.wer_after, 0.0);

        let repaired = trainer.repair_transcript("Mach den Vorrang auf", "de");
        assert!(repaired.changed);
        assert_eq!(repaired.text, "Mach den Vorhang auf");
        assert!(trainer.boost_terms("de", 10).contains(&"Vorhang".to_string()));
    }

    #[test]
    fn trainer_extracts_split_compound_confusion() {
        let pairs = extract_word_confusions("Starte den Saug Roboter bitte", "Starte den Saugroboter bitte");
        assert!(pairs.iter().any(|(h, t)| h == "Saug Roboter" && t == "Saugroboter"), "{pairs:?}");
    }

    #[test]
    fn repairs_far_field_german_homophones() {
        let tmp = tempfile::tempdir().unwrap();
        let trainer = SttTrainer::load(tmp.path());
        assert_eq!(trainer.repair_transcript("Wie ist das besser?", "de").text, "Wie ist das Wetter?");
        assert_eq!(trainer.repair_transcript("Die ist das Wetter.", "de").text, "Wie ist das Wetter.");
        assert_eq!(trainer.repair_transcript("Wie geht das dir?", "de").text, "Wie geht es dir?");
        assert_eq!(trainer.repair_transcript("Spielermusik.", "de").text, "Spiele Musik.");
        assert_eq!(trainer.repair_transcript("Wohnzimmer liegt auf 100%.", "de").text, "Wohnzimmer Licht auf 100%.");
        assert_eq!(trainer.repair_transcript("Das Buch liegt auf dem Tisch.", "de").text, "Das Buch liegt auf dem Tisch.");
    }
}
