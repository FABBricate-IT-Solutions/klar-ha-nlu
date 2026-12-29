//! Persistent Session History store (raw + trimmed WAVs, waveform peaks, timelines & 1-click calibration).

use crate::voice::audio::{read_wav, waveform_peaks, write_wav};
use crate::voice::voice_match::VoiceMatchSummary;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now_unix() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub created_at: f64,
    pub satellite_id: String,
    pub satellite_name: String,
    pub language: String,
    pub transcript: String,
    pub stt_ms: u64,
    pub has_clean_audio: bool,
    pub raw_peaks: Vec<f32>,
    pub clean_peaks: Vec<f32>,
    pub summary: VoiceMatchSummary,
    pub assigned_person_id: Option<String>,
}

pub struct SessionStore {
    root: PathBuf,
    records: RwLock<Vec<SessionRecord>>,
}

impl SessionStore {
    pub fn load(voice_dir: &Path) -> Self {
        let root = voice_dir.join("sessions");
        let _ = fs::create_dir_all(&root);
        let mut records = Vec::new();
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let meta_path = entry.path().join("meta.json");
                if let Ok(txt) = fs::read_to_string(&meta_path) {
                    if let Ok(rec) = serde_json::from_str::<SessionRecord>(&txt) {
                        records.push(rec);
                    }
                }
            }
        }
        records.sort_by(|a, b| b.created_at.total_cmp(&a.created_at));
        Self { root, records: RwLock::new(records) }
    }

    pub fn list(&self, limit: usize) -> Vec<SessionRecord> {
        let guard = self.records.read();
        guard.iter().take(limit.max(1)).cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.records.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.read().is_empty()
    }

    pub fn get(&self, id: &str) -> Option<SessionRecord> {
        self.records.read().iter().find(|r| r.id == id).cloned()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save(
        &self,
        satellite_id: &str,
        satellite_name: &str,
        language: &str,
        transcript: &str,
        stt_ms: u64,
        raw_audio: &[f32],
        clean_audio: &[f32],
        summary: VoiceMatchSummary,
        max_stored: usize,
    ) -> Result<SessionRecord, String> {
        let id = Uuid::new_v4().simple().to_string()[..12].to_string();
        let dir = self.root.join(&id);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        write_wav(&dir.join("raw.wav"), raw_audio)?;
        let has_clean_audio = !clean_audio.is_empty();
        if has_clean_audio {
            write_wav(&dir.join("clean.wav"), clean_audio)?;
        }

        let rec = SessionRecord {
            id: id.clone(),
            created_at: now_unix(),
            satellite_id: satellite_id.to_string(),
            satellite_name: satellite_name.to_string(),
            language: language.to_string(),
            transcript: transcript.to_string(),
            stt_ms,
            has_clean_audio,
            raw_peaks: waveform_peaks(raw_audio, 200),
            clean_peaks: waveform_peaks(clean_audio, 200),
            summary,
            assigned_person_id: None,
        };

        let json = serde_json::to_string_pretty(&rec).map_err(|e| e.to_string())?;
        fs::write(dir.join("meta.json"), json).map_err(|e| e.to_string())?;

        let mut guard = self.records.write();
        guard.insert(0, rec.clone());
        while guard.len() > max_stored.max(10) {
            if let Some(old) = guard.pop() {
                let _ = fs::remove_dir_all(self.root.join(&old.id));
            }
        }
        Ok(rec)
    }

    pub fn wav_path(&self, id: &str, clean: bool) -> Option<PathBuf> {
        let name = if clean { "clean.wav" } else { "raw.wav" };
        let path = self.root.join(id).join(name);
        path.is_file().then_some(path)
    }

    pub fn read_audio(&self, id: &str, clean: bool) -> Result<Vec<f32>, String> {
        let path =
            self.wav_path(id, clean).or_else(|| self.wav_path(id, false)).ok_or_else(|| format!("audio for session '{id}' not found"))?;
        read_wav(&path)
    }

    pub fn mark_assigned(&self, id: &str, person_id: &str) -> Result<(), String> {
        let mut guard = self.records.write();
        let rec = guard.iter_mut().find(|r| r.id == id).ok_or_else(|| format!("session '{id}' not found"))?;
        rec.assigned_person_id = Some(person_id.to_string());
        let json = serde_json::to_string_pretty(rec).map_err(|e| e.to_string())?;
        fs::write(self.root.join(id).join("meta.json"), json).map_err(|e| e.to_string())
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let mut guard = self.records.write();
        let before = guard.len();
        guard.retain(|r| r.id != id);
        if guard.len() == before {
            return Err(format!("session '{id}' not found"));
        }
        let _ = fs::remove_dir_all(self.root.join(id));
        Ok(())
    }
}
