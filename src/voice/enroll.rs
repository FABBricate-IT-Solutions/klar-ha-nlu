//! Guided voice enrollment engine (works via browser mic OR any Home Assistant satellite).

use crate::voice::audio::{highpass_voice, normalize_speech, rms_dbfs};
use crate::voice::config::{FRAME_SAMPLES, SAMPLE_RATE};
use crate::voice::embedder::SpeakerEmbedder;
use crate::voice::scoring::dot;
use crate::voice::vad::{VadModel, VadStream};
use serde::Serialize;
use std::sync::Arc;

const REFERENCE_S: f32 = 3.5;
const BLOCK_S: f32 = 2.0;
const PAUSE_S: f32 = 0.5;
const FLUSH_S: f32 = 1.0;
const COMPLETE_AT: f32 = 0.5;
const FRAME_S: f32 = FRAME_SAMPLES as f32 / SAMPLE_RATE as f32;

pub const PASSAGE_DE: &[&str] = &[
    "Schalte das Licht im Wohnzimmer an.",
    "Stelle einen Timer auf zehn Minuten.",
    "Wie wird das Wetter morgen draußen?",
    "Setze Milch und Eier auf die Einkaufsliste.",
    "Mach die Heizung im Arbeitszimmer etwas wärmer.",
    "Am Morgen war es kalt, also blieben wir drinnen und machten Kaffee.",
    "Später gingen wir durch den Park und beobachteten die Vögel am See.",
    "Wie spät ist es gerade in Tokio?",
    "Erinnere mich am Montag an den Zahnarzttermin.",
    "Schalte alle Lichter im Erdgeschoss aus.",
    "Wie lange brauche ich heute bis zum Bahnhof?",
    "Gute Nacht.",
];

pub const PASSAGE_EN: &[&str] = &[
    "Turn on the kitchen lights.",
    "Set a timer for ten minutes.",
    "What is the weather like tomorrow?",
    "Add milk and eggs to the shopping list.",
    "Play some quiet music in the living room.",
    "The morning was cold, so we stayed inside and made pancakes.",
    "Later we walked to the park and watched the dogs run across the grass.",
    "Turn off all the lights downstairs.",
    "What time is it in Tokyo?",
    "Remind me to call the dentist on Monday.",
    "Pause the music.",
    "Good night.",
];

pub fn default_passage(language: &str) -> Vec<String> {
    let base = language.to_lowercase();
    let src = if base.starts_with("de") { PASSAGE_DE } else { PASSAGE_EN };
    src.iter().map(|s| (*s).to_string()).collect()
}

fn reading_seconds(sentence: &str) -> f32 {
    let chars = sentence.chars().filter(|c| !c.is_whitespace()).count();
    (chars as f32 / 11.0).max(1.4)
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EnrollEvent {
    Progress {
        speech_s: f32,
        target_s: f32,
        sentence_index: usize,
        sentence_text: String,
        sentence_fill: f32,
        level_dbfs: f32,
        dropped_s: f32,
    },
    OtherVoice {
        score: f32,
        dropped_s: f32,
    },
    Done {
        speech_s: f32,
        dropped_s: f32,
    },
}

pub struct GuidedEnrollment {
    embedder: Arc<dyn SpeakerEmbedder>,
    vad: Box<dyn VadStream>,
    passage: Vec<String>,
    reading: Vec<f32>,
    sentence: usize,
    said_s: f32,
    silence_s: f32,
    target_s: f32,
    same_threshold: f32,
    pending: Vec<f32>,
    recent: Vec<f32>,
    kept: Vec<f32>,
    block: Vec<f32>,
    reference: Option<Vec<f32>>,
    ref_audio: Vec<f32>,
    since_progress_samples: usize,
    pub dropped_s: f32,
    pub done: bool,
}

impl GuidedEnrollment {
    pub fn new(embedder: Arc<dyn SpeakerEmbedder>, vad: &dyn VadModel, target_s: f32, language: &str) -> Self {
        let passage = default_passage(language);
        let reading = passage.iter().map(|s| reading_seconds(s)).collect();
        let same_threshold = (embedder.spec().default_threshold - 0.12).max(0.22);
        Self {
            embedder,
            vad: vad.stream(),
            passage,
            reading,
            sentence: 0,
            said_s: 0.0,
            silence_s: 0.0,
            target_s: target_s.clamp(6.0, 60.0),
            same_threshold,
            pending: Vec::new(),
            recent: Vec::new(),
            kept: Vec::new(),
            block: Vec::new(),
            reference: None,
            ref_audio: Vec::new(),
            since_progress_samples: 0,
            dropped_s: 0.0,
            done: false,
        }
    }

    pub fn speech_s(&self) -> f32 {
        self.kept.len() as f32 / SAMPLE_RATE as f32
    }

    pub fn target_s(&self) -> f32 {
        self.target_s
    }

    pub fn heard_s(&self) -> f32 {
        (self.kept.len() + self.block.len()) as f32 / SAMPLE_RATE as f32
    }

    pub fn current_sentence(&self) -> (usize, String, f32) {
        let text = self.passage.get(self.sentence).cloned().unwrap_or_default();
        let need = self.reading.get(self.sentence).copied().unwrap_or(2.0);
        let fill = (self.said_s / need).clamp(0.0, 1.0);
        (self.sentence, text, fill)
    }

    pub fn speech_audio(&self) -> Vec<f32> {
        let mut out = self.kept.clone();
        if self.reference.is_none() && !self.block.is_empty() {
            out.extend_from_slice(&self.block);
        }
        out
    }

    pub fn feed(&mut self, audio: &[f32]) -> Vec<EnrollEvent> {
        let mut events = Vec::new();
        if self.done || audio.is_empty() {
            return events;
        }
        self.recent.extend_from_slice(audio);
        let half_sec = (SAMPLE_RATE as usize) / 2;
        if self.recent.len() > half_sec {
            let drain = self.recent.len() - half_sec;
            self.recent.drain(..drain);
        }

        self.pending.extend_from_slice(audio);
        let usable = self.pending.len() - (self.pending.len() % FRAME_SAMPLES);
        if usable == 0 {
            return events;
        }
        let chunk: Vec<f32> = self.pending.drain(..usable).collect();
        let probs = self.vad.feed(&chunk);

        for (i, p) in probs.into_iter().enumerate() {
            let frame = &chunk[i * FRAME_SAMPLES..(i + 1) * FRAME_SAMPLES];
            if p >= 0.48 {
                self.silence_s = 0.0;
                self.said_s += FRAME_S;
                let need = self.reading[self.sentence];
                if self.said_s >= need {
                    let carry = self.said_s - need;
                    self.sentence = (self.sentence + 1) % self.passage.len();
                    self.said_s = carry;
                }
                if self.reference.is_none() {
                    self.ref_audio.extend_from_slice(frame);
                    self.kept.extend_from_slice(frame);
                    let max_ref_samples = (REFERENCE_S * SAMPLE_RATE as f32) as usize;
                    if self.ref_audio.len() >= max_ref_samples {
                        let leveled = normalize_speech(&highpass_voice(&self.ref_audio), -18.0, 0.85, 34.0);
                        if let Ok(emb) = self.embedder.embed(&leveled) {
                            self.reference = Some(emb);
                        } else if self.ref_audio.len() > max_ref_samples * 2 {
                            let drain = self.ref_audio.len() - max_ref_samples;
                            self.ref_audio.drain(..drain);
                        }
                    }
                } else {
                    self.block.extend_from_slice(frame);
                    if self.block.len() >= (BLOCK_S * SAMPLE_RATE as f32) as usize {
                        self.flush_block(&mut events);
                    }
                }
            } else {
                self.silence_s += FRAME_S;
                if self.silence_s >= PAUSE_S {
                    let need = self.reading[self.sentence];
                    if self.said_s >= need * COMPLETE_AT {
                        self.sentence = (self.sentence + 1) % self.passage.len();
                        self.said_s = 0.0;
                    }
                    if self.reference.is_some() && self.block.len() >= (FLUSH_S * SAMPLE_RATE as f32) as usize {
                        self.flush_block(&mut events);
                    }
                }
            }
            self.since_progress_samples += FRAME_SAMPLES;
            if self.since_progress_samples >= (SAMPLE_RATE as usize) / 4 {
                self.since_progress_samples = 0;
                events.push(self.progress_event());
            }
            if self.speech_s() >= self.target_s {
                self.done = true;
                events.push(EnrollEvent::Done {
                    speech_s: (self.speech_s() * 100.0).round() / 100.0,
                    dropped_s: (self.dropped_s * 100.0).round() / 100.0,
                });
                break;
            }
        }
        events
    }

    pub fn flush(&mut self) -> Vec<EnrollEvent> {
        let mut events = Vec::new();
        if self.reference.is_some() && self.block.len() >= ((SAMPLE_RATE as f32) * 0.6) as usize {
            self.flush_block(&mut events);
        }
        events.push(self.progress_event());
        if !self.done && self.speech_s() >= self.target_s {
            self.done = true;
            events.push(EnrollEvent::Done {
                speech_s: (self.speech_s() * 100.0).round() / 100.0,
                dropped_s: (self.dropped_s * 100.0).round() / 100.0,
            });
        }
        events
    }

    fn flush_block(&mut self, events: &mut Vec<EnrollEvent>) {
        let block = std::mem::take(&mut self.block);
        if block.is_empty() {
            return;
        }
        if let Some(ref ref_emb) = self.reference {
            let leveled = normalize_speech(&highpass_voice(&block), -18.0, 0.85, 34.0);
            if let Ok(emb) = self.embedder.embed(&leveled) {
                let score = dot(ref_emb, &emb);
                if score >= self.same_threshold {
                    self.kept.extend_from_slice(&block);
                } else {
                    self.dropped_s += block.len() as f32 / SAMPLE_RATE as f32;
                    events.push(EnrollEvent::OtherVoice {
                        score: (score * 1000.0).round() / 1000.0,
                        dropped_s: (self.dropped_s * 100.0).round() / 100.0,
                    });
                }
                return;
            }
        }
        self.kept.extend_from_slice(&block);
    }

    fn progress_event(&self) -> EnrollEvent {
        let (idx, text, fill) = self.current_sentence();
        EnrollEvent::Progress {
            speech_s: (self.heard_s() * 100.0).round() / 100.0,
            target_s: self.target_s,
            sentence_index: idx,
            sentence_text: text,
            sentence_fill: (fill * 1000.0).round() / 1000.0,
            level_dbfs: rms_dbfs(&self.recent),
            dropped_s: (self.dropped_s * 100.0).round() / 100.0,
        }
    }
}
