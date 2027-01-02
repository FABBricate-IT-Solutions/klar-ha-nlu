//! Real-time Voice Match engine: speaker recognition, surgical other-voice trimming & smart EOS.

use crate::voice::audio::{normalize_speech, suppress_stationary_whine};
use crate::voice::config::{FRAME_SAMPLES, SAMPLE_RATE};
use crate::voice::embedder::SpeakerEmbedder;
use crate::voice::people::{PeopleStore, Person};
use crate::voice::satellites::MAX_CHIME_CUT_MS;
use crate::voice::scoring::{dot, score_voiceprints, short_answer_threshold, short_command_threshold};
use crate::voice::vad::{VadModel, VadStream};
use crate::voice::voice_match_audio::{build_cleaned_audio, classify_wake_chime_frame, frames_to_segments, round2, round3, WakeChimeKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

const SR: usize = SAMPLE_RATE as usize;
const MIN_SPEECH_START_FRAMES: usize = 3;
/// Leading window (50 × 32 ms = 1.60 s) inspected for satellite wakeword chimes before speech starts.
/// Covers both immediate chimes (ESPHome) and late chimes after wake-boundary pre-roll (Tater Sat1: 0.55–1.25 s).
const WAKE_CHIME_WINDOW_FRAMES: usize = 50;
/// Maximum number of decaying/hangover frames (5 × 32 ms = 160 ms) suppressed after a detected wakeword chime frame.
const WAKE_CHIME_TAIL_FRAMES: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccessPolicy {
    #[default]
    Anyone,
    Enrolled,
    People,
    Groups,
}

#[derive(Debug, Clone)]
pub struct VoiceMatchConfig {
    pub policy: AccessPolicy,
    pub allowed_people: Vec<String>,
    pub recognition_threshold: f32,
    pub other_voice_threshold: f32,
    pub check_cadence_s: f32,
    pub eos_silence_s: f32,
    pub eos_min_speech_s: f32,
    pub max_s: f32,
    pub trimming_enabled: bool,
    pub denoise_enabled: bool,
    pub trailing_silence_s: f32,
    pub take_short_answers: bool,
    pub is_followup: bool,
    pub chime_cut_ms: u32,
}

impl Default for VoiceMatchConfig {
    fn default() -> Self {
        Self {
            policy: AccessPolicy::Anyone,
            allowed_people: Vec::new(),
            recognition_threshold: 0.50,
            other_voice_threshold: 0.29,
            check_cadence_s: 0.20,
            eos_silence_s: 0.55,
            eos_min_speech_s: 0.55,
            max_s: 30.0,
            trimming_enabled: true,
            denoise_enabled: true,
            trailing_silence_s: 0.15,
            take_short_answers: true,
            is_followup: false,
            chime_cut_ms: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecognizedSpeaker {
    pub id: Option<String>,
    pub name: Option<String>,
    pub color: Option<String>,
    pub person_entity: Option<String>,
    pub score: Option<f32>,
    pub margin: Option<f32>,
    pub method: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub t: f32,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub enum LiveEvent {
    SpeechStart { t: f32 },
    SpeakerIdentified(RecognizedSpeaker),
    OtherVoiceSegment { start_s: f32, end_s: f32, score: f32 },
    Rejected { t: f32, score: Option<f32>, reason: String },
    EndOfSpeech { t: f32, reason: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VoiceMatchSummary {
    pub audio_s: f32,
    pub speech_s: f32,
    pub trimmed_speech_s: f32,
    pub other_voice_removed_s: f32,
    pub speaker: Option<RecognizedSpeaker>,
    pub rejected: bool,
    pub reject_reason: Option<String>,
    pub end_reason: Option<String>,
    pub checks: usize,
    pub lowest_check: Option<f32>,
    pub model: String,
    pub wall_ms: u64,
    /// Exact post-speech silence + VAD settle time before EOS (unpolluted by leading wakeword chimes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_speech_eos_ms: Option<u64>,
    /// Exact milliseconds of STT compute overlapped with the trailing EOS/VAD silence window before EOS fired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stt_overlap_ms: Option<u64>,
    /// True when speculative parallel STT (`AudiocppLive` live-stream or `LocalOnnx` EOS pre-decode) produced the transcript.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stt_speculative: Option<bool>,
    #[serde(default)]
    pub isolated_by_voxlock: bool,
    #[serde(default)]
    pub isolation_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied_recognition_threshold: Option<f32>,
    pub vad_segments: Vec<(f32, f32)>,
    pub kept_segments: Vec<(f32, f32)>,
    pub removed_segments: Vec<(f32, f32)>,
    pub timeline: Vec<TimelineEvent>,
}

impl VoiceMatchSummary {
    /// Shift segment and timeline timestamps after stripping `cut_s` of leading wake chime from raw audio.
    pub fn strip_leading_chime(&mut self, cut_s: f32, remaining_samples: usize) {
        if cut_s <= 0.0 {
            return;
        }
        self.audio_s = round2(remaining_samples as f32 / SR as f32);
        let shift_segs = |segs: &mut Vec<(f32, f32)>| {
            segs.retain_mut(|(a, b)| {
                *a = round3((*a - cut_s).max(0.0));
                *b = round3((*b - cut_s).max(0.0));
                *b > *a
            });
        };
        shift_segs(&mut self.vad_segments);
        shift_segs(&mut self.kept_segments);
        shift_segs(&mut self.removed_segments);
        let mut saw_chime = false;
        for ev in &mut self.timeline {
            if ev.kind == "wake_chime" {
                saw_chime = true;
                ev.t = 0.0;
                ev.detail = Some(format!("removed {:.2}s", round2(cut_s)));
            } else {
                ev.t = round3((ev.t - cut_s).max(0.0));
            }
        }
        if !saw_chime {
            self.timeline.insert(
                0,
                TimelineEvent {
                    t: 0.0,
                    kind: "wake_chime".to_string(),
                    score: None,
                    person_id: None,
                    person_name: None,
                    detail: Some(format!("removed {:.2}s", round2(cut_s))),
                },
            );
        }
    }
}

pub struct VoiceMatchSession {
    cfg: VoiceMatchConfig,
    embedder: Arc<dyn SpeakerEmbedder>,
    vad: Box<dyn VadStream>,
    people: Arc<PeopleStore>,
    centroids: HashMap<String, Vec<f32>>,
    sample_banks: HashMap<String, Vec<Vec<f32>>>,
    only_unvoiced_person: Option<Person>,

    buf: Vec<f32>,
    speech_frames: Vec<bool>,
    other_voice_frames: Vec<bool>,
    speech_frame_indices: Vec<usize>,
    vad_active: bool,
    chime_seen: bool,
    frames_since_chime: usize,
    chime_end_frame: usize,
    chime_logged: bool,
    speech_start_sample: Option<usize>,
    speech_run: usize,
    silence_run: usize,
    target_silence_run: usize,
    last_speech_end: usize,
    last_target_speech_end: usize,

    next_identify_s: f32,
    speaker: Option<RecognizedSpeaker>,
    speaker_ref: Option<Vec<f32>>,
    self_ref: Option<Vec<f32>>,
    next_check_sample: usize,
    low_streak: usize,
    in_other_voice: bool,
    other_voice_start_frame: usize,
    checks: usize,
    lowest_check: Option<f32>,

    pub rejected: bool,
    pub reject_reason: Option<String>,
    pub ended_reason: Option<String>,
    ended_at_sample: Option<usize>,
    pub timeline: Vec<TimelineEvent>,
    started: Instant,
}

impl VoiceMatchSession {
    pub fn new(cfg: VoiceMatchConfig, embedder: Arc<dyn SpeakerEmbedder>, vad: &dyn VadModel, people: Arc<PeopleStore>) -> Self {
        let (centroids, sample_banks) = people.voiceprints(embedder.spec().key);
        let all = people.list();
        let only_unvoiced_person = if all.len() == 1 && !all[0].has_voice { people.get(&all[0].id) } else { None };
        let max_samples = (cfg.max_s * SR as f32) as usize + SR;
        Self {
            cfg,
            embedder,
            vad: vad.stream(),
            people,
            centroids,
            sample_banks,
            only_unvoiced_person,
            buf: Vec::with_capacity(max_samples.min(SR * 32)),
            speech_frames: Vec::new(),
            other_voice_frames: Vec::new(),
            speech_frame_indices: Vec::new(),
            vad_active: false,
            chime_seen: false,
            frames_since_chime: usize::MAX / 2,
            chime_end_frame: 0,
            chime_logged: false,
            speech_start_sample: None,
            speech_run: 0,
            silence_run: 0,
            target_silence_run: 0,
            last_speech_end: 0,
            last_target_speech_end: 0,
            next_identify_s: 0.75,
            speaker: None,
            speaker_ref: None,
            self_ref: None,
            next_check_sample: 0,
            low_streak: 0,
            in_other_voice: false,
            other_voice_start_frame: 0,
            checks: 0,
            lowest_check: None,
            rejected: false,
            reject_reason: None,
            ended_reason: None,
            ended_at_sample: None,
            timeline: Vec::new(),
            started: Instant::now(),
        }
    }

    pub fn current_speaker(&self) -> Option<&RecognizedSpeaker> {
        self.speaker.as_ref()
    }

    pub fn is_ended(&self) -> bool {
        self.ended_reason.is_some()
    }

    pub fn raw_audio(&self) -> &[f32] {
        &self.buf
    }

    /// Sample index where the user's most recent target speech ended (`0` if no speech has occurred yet).
    pub fn last_speech_end_sample(&self) -> usize {
        self.last_target_speech_end.max(self.last_speech_end)
    }

    /// True once enough target speech has been captured and trailing silence has entered the EOS pre-decode window
    /// (early enough to overlap local ONNX STT with the rest of EOS, late enough not to fire mid-syllable).
    pub fn ready_for_speculative_stt(&self) -> bool {
        if self.rejected || self.ended_reason.is_some() || self.in_other_voice || self.speech_start_sample.is_none() {
            return false;
        }
        let speech_s = self.kept_speech_seconds();
        if speech_s < self.cfg.eos_min_speech_s.max(0.20) {
            return false;
        }
        let silence_s = (self.target_silence_run * FRAME_SAMPLES) as f32 / SR as f32;
        let trigger_s = (self.cfg.eos_silence_s * 0.45).clamp(0.064, 0.16);
        silence_s >= trigger_s && (!self.cfg.trimming_enabled || silence_s < self.cfg.eos_silence_s)
    }

    fn configured_chime_cut_frames(&self) -> usize {
        let cut_ms = self.cfg.chime_cut_ms.min(MAX_CHIME_CUT_MS);
        if self.cfg.is_followup || cut_ms == 0 {
            0
        } else {
            ((cut_ms as usize) * SR).div_ceil(1000 * FRAME_SAMPLES)
        }
    }

    fn effective_chime_end_frame(&self) -> usize {
        self.chime_end_frame.max(self.configured_chime_cut_frames())
    }

    pub fn chime_floor_sample(&self) -> usize {
        (self.effective_chime_end_frame() * FRAME_SAMPLES).min(self.buf.len())
    }

    pub fn speech_span_samples(&self, pad_s: f32) -> Option<(usize, usize)> {
        let mut first_f: Option<usize> = None;
        let mut last_f: usize = 0;
        for (f, &is_speech) in self.speech_frames.iter().enumerate() {
            let is_other = self.other_voice_frames.get(f).copied().unwrap_or(false);
            if is_speech && !is_other {
                if first_f.is_none() {
                    first_f = Some(f);
                }
                last_f = f;
            }
        }
        let first = first_f?;
        let pad = (pad_s.max(0.0) * SR as f32) as usize;
        let chime_floor = self.chime_floor_sample();
        let lo = (first * FRAME_SAMPLES).saturating_sub(pad).max(chime_floor);
        let hi = ((last_f + 1) * FRAME_SAMPLES + pad).min(self.buf.len());
        (hi > lo).then_some((lo, hi))
    }

    pub fn build_cleaned_audio_now(&self) -> Vec<f32> {
        build_cleaned_audio(
            &self.buf,
            &self.speech_frames,
            &self.other_voice_frames,
            self.rejected,
            self.cfg.trimming_enabled,
            self.cfg.denoise_enabled,
            self.cfg.trailing_silence_s,
            self.effective_chime_end_frame(),
        )
    }

    pub fn feed(&mut self, audio: &[f32]) -> Vec<LiveEvent> {
        let mut events = Vec::new();
        if audio.is_empty() || self.ended_reason.is_some() {
            return events;
        }
        let max_samples = (self.cfg.max_s * SR as f32) as usize;
        let room = max_samples.saturating_sub(self.buf.len());
        if room == 0 {
            return events;
        }
        let slice = &audio[..audio.len().min(room)];
        self.buf.extend_from_slice(slice);

        for p in self.vad.feed(slice) {
            self.process_frame(p, &mut events);
            if self.ended_reason.is_some() {
                break;
            }
        }
        if self.ended_reason.is_none() && self.buf.len() >= max_samples {
            self.mark_ended("max_length", self.buf.len(), &mut events);
        }
        events
    }

    pub fn finish(&mut self) -> (Vec<f32>, VoiceMatchSummary) {
        self.finish_with_options(true)
    }

    pub fn finish_with_options(&mut self, build_cleaned: bool) -> (Vec<f32>, VoiceMatchSummary) {
        let mut events = Vec::new();
        let needs_final_id = self.speaker.as_ref().map(|s| s.id.is_none()).unwrap_or(true);
        if needs_final_id && !self.rejected && !self.centroids.is_empty() {
            self.run_final_rescore(&mut events);
        }
        if self.in_other_voice {
            let end_frame = self.speech_frames.len();
            for f in self.other_voice_start_frame..end_frame {
                if f < self.other_voice_frames.len() {
                    self.other_voice_frames[f] = true;
                }
            }
            self.in_other_voice = false;
        }
        let cleaned = if build_cleaned { self.build_cleaned_audio_now() } else { Vec::new() };
        let summary = self.build_summary(&cleaned);
        (cleaned, summary)
    }

    fn process_frame(&mut self, prob: f32, events: &mut Vec<LiveEvent>) {
        let idx = self.speech_frames.len();
        let raw_speech = prob >= 0.50 || (self.vad_active && prob >= 0.35);
        let frame_start = idx * FRAME_SAMPLES;
        let end_sample = (idx + 1) * FRAME_SAMPLES;

        let cut_ms = self.cfg.chime_cut_ms.min(MAX_CHIME_CUT_MS);
        let chime_cut_frames = self.configured_chime_cut_frames();
        let chime_active = self.chime_seen && self.frames_since_chime <= WAKE_CHIME_TAIL_FRAMES;
        let chime_finished = self.chime_seen && self.frames_since_chime > WAKE_CHIME_TAIL_FRAMES;
        let mut is_manual_cut = false;
        let is_chime = if chime_cut_frames > 0 && idx < chime_cut_frames {
            is_manual_cut = true;
            true
        } else if self.speech_start_sample.is_none() && !chime_finished && idx < WAKE_CHIME_WINDOW_FRAMES && end_sample <= self.buf.len() {
            match classify_wake_chime_frame(&self.buf[frame_start..end_sample]) {
                WakeChimeKind::Direct => {
                    self.chime_seen = true;
                    self.frames_since_chime = 0;
                    // Discard 1-2 pre-onset chime ramp-up frames that may have triggered VAD as Tail.
                    self.speech_run = 0;
                    true
                }
                WakeChimeKind::Tail if chime_active => {
                    self.frames_since_chime = self.frames_since_chime.saturating_add(1);
                    true
                }
                _ => {
                    if self.chime_seen {
                        self.frames_since_chime = self.frames_since_chime.saturating_add(1);
                    }
                    false
                }
            }
        } else {
            if self.chime_seen {
                self.frames_since_chime = self.frames_since_chime.saturating_add(1);
            }
            false
        };

        if is_chime {
            self.chime_end_frame = idx + 1;
            let should_log = if is_manual_cut { !self.chime_logged } else { (raw_speech || self.chime_seen) && !self.chime_logged };
            if should_log {
                self.chime_logged = true;
                let detail = if is_manual_cut { format!("cut {cut_ms}ms") } else { "auto".to_string() };
                self.timeline.push(TimelineEvent {
                    t: round3(frame_start as f32 / SR as f32),
                    kind: "wake_chime".to_string(),
                    score: None,
                    person_id: None,
                    person_name: None,
                    detail: Some(detail),
                });
            }
        }

        let is_speech = raw_speech && !is_chime;
        self.vad_active = is_speech;
        let was_committed_speech = self.speech_frames.last().copied().unwrap_or(false);
        self.other_voice_frames.push(false);

        if self.speech_start_sample.is_none() {
            // Do not commit pre-speech transient blips (< 3 consecutive frames) into speech_frames or kept_segments.
            self.speech_frames.push(false);
            if is_speech {
                self.speech_run += 1;
                self.silence_run = 0;
                if self.speech_run >= MIN_SPEECH_START_FRAMES {
                    let start_frame = idx + 1 - MIN_SPEECH_START_FRAMES;
                    let start = start_frame * FRAME_SAMPLES;
                    self.speech_start_sample = Some(start);
                    for f in start_frame..=idx {
                        self.speech_frames[f] = true;
                        self.speech_frame_indices.push(f);
                    }
                    self.target_silence_run = 0;
                    self.last_target_speech_end = end_sample;
                    let t = round3(start as f32 / SR as f32);
                    self.timeline.push(TimelineEvent {
                        t,
                        kind: "speech_start".to_string(),
                        score: None,
                        person_id: None,
                        person_name: None,
                        detail: None,
                    });
                    events.push(LiveEvent::SpeechStart { t });
                    if let Some(person) = self.only_unvoiced_person.clone() {
                        self.set_speaker(Some(&person), None, None, Some("only_person"), end_sample, events);
                    }
                }
            } else {
                self.speech_run = 0;
                self.silence_run += 1;
                self.target_silence_run += 1;
            }
        } else {
            self.speech_frames.push(is_speech);
            if is_speech {
                self.speech_frame_indices.push(idx);
                self.speech_run += 1;
                self.silence_run = 0;
                if !self.in_other_voice {
                    self.target_silence_run = 0;
                    self.last_target_speech_end = end_sample;
                } else {
                    self.target_silence_run += 1;
                }
            } else {
                if was_committed_speech {
                    self.last_speech_end = idx * FRAME_SAMPLES;
                }
                self.speech_run = 0;
                self.silence_run += 1;
                self.target_silence_run += 1;
            }
        }

        if self.speech_start_sample.is_none() {
            return;
        }
        let speech_s = (self.speech_frame_indices.len() * FRAME_SAMPLES) as f32 / SR as f32;

        let unnamed = self.speaker.as_ref().map(|s| s.id.is_none()).unwrap_or(true);
        if unnamed && speech_s >= self.next_identify_s && speech_s <= 6.0 {
            self.next_identify_s = speech_s + 0.9;
            self.try_identify(speech_s, end_sample, events);
        }
        if self.rejected {
            return;
        }

        if self.speaker_ref.is_none() && self.self_ref.is_none() && speech_s >= 1.8 {
            let speech_audio = self.collect_embedding_audio(2.5);
            if let Ok(emb) = self.embed_normalized(&speech_audio) {
                self.self_ref = Some(emb);
                self.next_check_sample = end_sample;
            }
        }

        if self.cfg.trimming_enabled && is_speech {
            self.maybe_check_other_voice(end_sample, events);
        }

        let target_speech_s = self.kept_speech_seconds();
        let target_silence_s = (self.target_silence_run * FRAME_SAMPLES) as f32 / SR as f32;
        if self.cfg.trimming_enabled && target_speech_s >= self.cfg.eos_min_speech_s && target_silence_s >= self.cfg.eos_silence_s {
            let reason = if self.in_other_voice { "other_voice_after_user" } else { "silence" };
            self.mark_ended(reason, self.last_target_speech_end.max(self.last_speech_end), events);
        }
    }

    fn embed_normalized(&self, audio: &[f32]) -> Result<Vec<f32>, String> {
        let cleaned = if self.cfg.denoise_enabled { suppress_stationary_whine(audio, None) } else { audio.to_vec() };
        let leveled = normalize_speech(&cleaned, -18.0, 0.85, 34.0);
        self.embedder.embed(&leveled)
    }

    fn try_identify(&mut self, speech_s: f32, end_sample: usize, events: &mut Vec<LiveEvent>) {
        if self.centroids.is_empty() {
            return;
        }
        let clip = self.collect_embedding_audio(4.0);
        let Ok(emb) = self.embed_normalized(&clip) else {
            return;
        };
        let ranked = score_voiceprints(&emb, &self.centroids, Some(&self.sample_banks), 0.25);
        let Some(top) = ranked.first() else {
            return;
        };
        let person = self.people.get(&top.person_id);
        self.timeline.push(TimelineEvent {
            t: round3(end_sample as f32 / SR as f32),
            kind: "identify".to_string(),
            score: Some(top.score),
            person_id: Some(top.person_id.clone()),
            person_name: person.as_ref().map(|p| p.name.clone()),
            detail: Some(format!("raw={:.3} margin={:.3}", top.raw_score, top.margin)),
        });

        if top.score >= self.cfg.recognition_threshold {
            self.speaker_ref = self.centroids.get(&top.person_id).cloned();
            self.next_check_sample = end_sample;
            self.set_speaker(person.as_ref(), Some(top.score), Some(top.margin), Some("voice"), end_sample, events);
            if matches!(self.cfg.policy, AccessPolicy::People | AccessPolicy::Groups) && !self.cfg.allowed_people.contains(&top.person_id) {
                let name = person.as_ref().map(|p| p.name.as_str()).unwrap_or("person");
                self.reject_turn(end_sample, Some(top.score), format!("{name} is not allowed on this satellite"), events);
            }
        } else if speech_s >= 2.2
            && self.speaker.is_none()
            && matches!(self.cfg.policy, AccessPolicy::Enrolled | AccessPolicy::People | AccessPolicy::Groups)
        {
            self.set_speaker(None, Some(top.score), Some(top.margin), None, end_sample, events);
            self.reject_turn(
                end_sample,
                Some(top.score),
                format!("voice not recognized ({:.2} < {:.2})", top.score, self.cfg.recognition_threshold),
                events,
            );
        }
    }

    fn run_final_rescore(&mut self, events: &mut Vec<LiveEvent>) {
        let speech_s = self.kept_speech_seconds();
        if speech_s < 0.20 {
            if matches!(self.cfg.policy, AccessPolicy::Enrolled | AccessPolicy::People | AccessPolicy::Groups) {
                self.reject_turn(self.buf.len(), None, "too little speech to verify speaker".to_string(), events);
            }
            return;
        }
        let clip = self.collect_embedding_audio(4.0);
        if clip.is_empty() {
            return;
        }
        let Ok(emb) = self.embed_normalized(&clip) else {
            return;
        };
        let ranked = score_voiceprints(&emb, &self.centroids, Some(&self.sample_banks), 0.25);
        let Some(top) = ranked.first() else {
            return;
        };
        let person = self.people.get(&top.person_id);
        self.timeline.push(TimelineEvent {
            t: round3(self.buf.len() as f32 / SR as f32),
            kind: "final_identify".to_string(),
            score: Some(top.score),
            person_id: Some(top.person_id.clone()),
            person_name: person.as_ref().map(|p| p.name.clone()),
            detail: Some(format!("speech_s={speech_s:.2} thr={:.2}", self.cfg.recognition_threshold)),
        });

        if top.score >= self.cfg.recognition_threshold {
            self.speaker_ref = self.centroids.get(&top.person_id).cloned();
            self.set_speaker(person.as_ref(), Some(top.score), Some(top.margin), Some("voice"), self.buf.len(), events);
            if matches!(self.cfg.policy, AccessPolicy::People | AccessPolicy::Groups) && !self.cfg.allowed_people.contains(&top.person_id) {
                self.reject_turn(self.buf.len(), Some(top.score), "speaker not allowed on this satellite".to_string(), events);
            }
            return;
        }

        if self.cfg.take_short_answers {
            let allowed =
                !matches!(self.cfg.policy, AccessPolicy::People | AccessPolicy::Groups) || self.cfg.allowed_people.contains(&top.person_id);
            let clear_margin = top.margin >= 0.15;
            if self.cfg.is_followup && speech_s < 2.0 {
                let short_thr = short_answer_threshold(speech_s, self.cfg.recognition_threshold, self.cfg.other_voice_threshold);
                if top.score >= short_thr && allowed {
                    let matched = if clear_margin { person.as_ref() } else { None };
                    if matched.is_some() {
                        self.speaker_ref = self.centroids.get(&top.person_id).cloned();
                    }
                    self.set_speaker(matched, Some(top.score), Some(top.margin), Some("short_answer"), self.buf.len(), events);
                    return;
                }
            } else if !self.cfg.is_followup && speech_s < 1.2 && clear_margin {
                let short_thr = short_command_threshold(speech_s, self.cfg.recognition_threshold, self.cfg.other_voice_threshold);
                if top.score >= short_thr && allowed {
                    self.speaker_ref = self.centroids.get(&top.person_id).cloned();
                    self.set_speaker(person.as_ref(), Some(top.score), Some(top.margin), Some("short_utterance"), self.buf.len(), events);
                    return;
                }
            }
        }

        self.set_speaker(None, Some(top.score), Some(top.margin), None, self.buf.len(), events);
        if matches!(self.cfg.policy, AccessPolicy::Enrolled | AccessPolicy::People | AccessPolicy::Groups) {
            self.reject_turn(
                self.buf.len(),
                Some(top.score),
                format!("voice did not reach recognition threshold ({:.2} < {:.2})", top.score, self.cfg.recognition_threshold),
                events,
            );
        }
    }

    fn maybe_check_other_voice(&mut self, end_sample: usize, events: &mut Vec<LiveEvent>) {
        let Some(ref_vec) = self.speaker_ref.as_ref().or(self.self_ref.as_ref()).cloned() else {
            return;
        };
        if end_sample < self.next_check_sample || end_sample < SR {
            return;
        }
        self.next_check_sample = end_sample + ((self.cfg.check_cadence_s * SR as f32) as usize).max(FRAME_SAMPLES);
        let start = end_sample - SR;
        if start < self.speech_start_sample.unwrap_or(0) {
            return;
        }
        let f0 = start / FRAME_SAMPLES;
        let f1 = (end_sample / FRAME_SAMPLES).min(self.speech_frames.len());
        if f1 <= f0 {
            return;
        }
        let active = self.speech_frames[f0..f1].iter().filter(|&&b| b).count();
        if (active as f32 / (f1 - f0) as f32) < 0.45 {
            return;
        }
        let Ok(emb) = self.embed_normalized(&self.buf[start..end_sample]) else {
            return;
        };
        let score = dot(&ref_vec, &emb);
        self.checks += 1;
        self.lowest_check = Some(self.lowest_check.map(|p| p.min(score)).unwrap_or(score));

        let is_low = score < self.cfg.other_voice_threshold;
        self.timeline.push(TimelineEvent {
            t: round3(end_sample as f32 / SR as f32),
            kind: "check".to_string(),
            score: Some(round3(score)),
            person_id: None,
            person_name: None,
            detail: Some(if is_low { "other_voice" } else { "match" }.to_string()),
        });

        if !is_low {
            if self.in_other_voice {
                for f in self.other_voice_start_frame..f0.min(self.other_voice_frames.len()) {
                    self.other_voice_frames[f] = true;
                }
                events.push(LiveEvent::OtherVoiceSegment {
                    start_s: round3((self.other_voice_start_frame * FRAME_SAMPLES) as f32 / SR as f32),
                    end_s: round3((f0 * FRAME_SAMPLES) as f32 / SR as f32),
                    score: round3(score),
                });
                self.in_other_voice = false;
                self.target_silence_run = 0;
                self.last_target_speech_end = end_sample;
            }
            self.low_streak = 0;
        } else {
            self.low_streak += 1;
            if self.low_streak == 2 && !self.in_other_voice {
                self.in_other_voice = true;
                let cut_frame = self.find_boundary_frame(f0.saturating_sub(8), f0);
                self.other_voice_start_frame = cut_frame;
                self.timeline.push(TimelineEvent {
                    t: round3((cut_frame * FRAME_SAMPLES) as f32 / SR as f32),
                    kind: "other_voice".to_string(),
                    score: Some(round3(score)),
                    person_id: None,
                    person_name: None,
                    detail: Some("excised".to_string()),
                });
            }
            if self.in_other_voice {
                for f in self.other_voice_start_frame..f1.min(self.other_voice_frames.len()) {
                    self.other_voice_frames[f] = true;
                }
            }
        }
    }

    fn find_boundary_frame(&self, lo: usize, hi: usize) -> usize {
        let lo = lo.max(self.speech_start_sample.unwrap_or(0) / FRAME_SAMPLES);
        let hi = hi.min(self.speech_frames.len());
        for f in (lo + 1..=hi).rev() {
            if f < self.speech_frames.len() && self.speech_frames[f - 1] && !self.speech_frames[f] {
                return f;
            }
        }
        lo
    }

    fn set_speaker(
        &mut self,
        person: Option<&Person>,
        score: Option<f32>,
        margin: Option<f32>,
        method: Option<&str>,
        at_sample: usize,
        events: &mut Vec<LiveEvent>,
    ) {
        let rec = RecognizedSpeaker {
            id: person.map(|p| p.id.clone()),
            name: person.map(|p| p.name.clone()),
            color: person.map(|p| p.color.clone()),
            person_entity: person.and_then(|p| p.things.person_entity.clone()),
            score: score.map(round3),
            margin: margin.map(round3),
            method: method.map(|s| s.to_string()),
        };
        self.timeline.push(TimelineEvent {
            t: round3(at_sample as f32 / SR as f32),
            kind: "speaker".to_string(),
            score: rec.score,
            person_id: rec.id.clone(),
            person_name: rec.name.clone(),
            detail: rec.method.clone(),
        });
        self.speaker = Some(rec.clone());
        events.push(LiveEvent::SpeakerIdentified(rec));
    }

    fn reject_turn(&mut self, at_sample: usize, score: Option<f32>, reason: String, events: &mut Vec<LiveEvent>) {
        self.rejected = true;
        self.reject_reason = Some(reason.clone());
        let t = round3(at_sample as f32 / SR as f32);
        self.timeline.push(TimelineEvent {
            t,
            kind: "rejected".to_string(),
            score: score.map(round3),
            person_id: None,
            person_name: None,
            detail: Some(reason.clone()),
        });
        events.push(LiveEvent::Rejected { t, score: score.map(round3), reason });
        self.mark_ended("rejected", at_sample, events);
    }

    fn mark_ended(&mut self, reason: &str, at_sample: usize, events: &mut Vec<LiveEvent>) {
        if self.ended_reason.is_some() {
            return;
        }
        self.ended_reason = Some(reason.to_string());
        self.ended_at_sample = Some(at_sample);
        let t = round3(at_sample as f32 / SR as f32);
        self.timeline.push(TimelineEvent {
            t,
            kind: "end_of_speech".to_string(),
            score: None,
            person_id: None,
            person_name: None,
            detail: Some(reason.to_string()),
        });
        events.push(LiveEvent::EndOfSpeech { t, reason: reason.to_string() });
    }

    /// Extract natural speech audio for speaker embedding, preserving ±150 ms consonant
    /// onsets/decays and intra-sentence pauses when no other-speaker audio was excised.
    fn collect_embedding_audio(&self, max_s: f32) -> Vec<f32> {
        let max_samples = ((max_s.max(0.5)) * SR as f32) as usize;
        let has_other_voice = self.other_voice_frames.iter().any(|&ov| ov);
        if !has_other_voice {
            if let Some((lo, hi)) = self.speech_span_samples(0.15) {
                let start = lo.max(hi.saturating_sub(max_samples));
                if hi > start {
                    return self.buf[start..hi].to_vec();
                }
            }
        }

        // Multi-speaker turn: keep padded target frames while strictly excluding excised frames and chime.
        let total_frames = self.speech_frames.len();
        let floor_frame = self.effective_chime_end_frame().min(total_frames);
        let mut keep = vec![false; total_frames];
        const PAD_FRAMES: usize = 3; // ~96 ms
        for f in floor_frame..total_frames {
            let is_other = self.other_voice_frames.get(f).copied().unwrap_or(false);
            if self.speech_frames[f] && !is_other {
                let lo = f.saturating_sub(PAD_FRAMES).max(floor_frame);
                let hi = (f + PAD_FRAMES + 1).min(total_frames);
                for (k, slot) in keep.iter_mut().enumerate().take(hi).skip(lo) {
                    if !self.other_voice_frames.get(k).copied().unwrap_or(false) {
                        *slot = true;
                    }
                }
            }
        }
        let mut out = Vec::new();
        for (f, &k) in keep.iter().enumerate() {
            if !k {
                continue;
            }
            let s = f * FRAME_SAMPLES;
            let e = (s + FRAME_SAMPLES).min(self.buf.len());
            if e > s {
                out.extend_from_slice(&self.buf[s..e]);
            }
        }
        if out.len() > max_samples {
            out.drain(..out.len() - max_samples);
        }
        out
    }

    fn kept_speech_seconds(&self) -> f32 {
        let kept = self.speech_frame_indices.iter().filter(|&&f| !self.other_voice_frames.get(f).copied().unwrap_or(false)).count();
        (kept * FRAME_SAMPLES) as f32 / SR as f32
    }

    fn build_summary(&self, cleaned: &[f32]) -> VoiceMatchSummary {
        let vad_segments = frames_to_segments(&self.speech_frames);
        let removed_segments = frames_to_segments(&self.other_voice_frames);
        let kept_flags: Vec<bool> = self.speech_frames.iter().zip(self.other_voice_frames.iter()).map(|(&sp, &ov)| sp && !ov).collect();
        let kept_segments = frames_to_segments(&kept_flags);
        let other_frames = self.speech_frames.iter().zip(self.other_voice_frames.iter()).filter(|(&sp, &ov)| sp && ov).count();

        let last_end = self.last_target_speech_end.max(self.last_speech_end);
        let post_speech_eos_ms =
            if last_end > 0 && self.buf.len() >= last_end { Some((((self.buf.len() - last_end) as u64) * 1000) / SR as u64) } else { None };

        VoiceMatchSummary {
            audio_s: round2(self.buf.len() as f32 / SR as f32),
            speech_s: round2((self.speech_frame_indices.len() * FRAME_SAMPLES) as f32 / SR as f32),
            trimmed_speech_s: round2(cleaned.len() as f32 / SR as f32),
            other_voice_removed_s: round2((other_frames * FRAME_SAMPLES) as f32 / SR as f32),
            speaker: self.speaker.clone(),
            rejected: self.rejected,
            reject_reason: self.reject_reason.clone(),
            end_reason: self.ended_reason.clone(),
            checks: self.checks,
            lowest_check: self.lowest_check.map(round3),
            model: self.embedder.spec().key.as_str().to_string(),
            wall_ms: self.started.elapsed().as_millis() as u64,
            post_speech_eos_ms,
            stt_overlap_ms: None,
            stt_speculative: None,
            isolated_by_voxlock: false,
            isolation_ms: 0,
            applied_recognition_threshold: Some(round2(self.cfg.recognition_threshold)),
            vad_segments,
            kept_segments,
            removed_segments,
            timeline: self.timeline.clone(),
        }
    }
}
