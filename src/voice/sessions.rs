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

fn is_safe_session_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn write_meta_atomic(dir: &Path, rec: &SessionRecord) -> Result<(), String> {
    let json = serde_json::to_string_pretty(rec).map_err(|e| e.to_string())?;
    let path = dir.join("meta.json");
    let tmp = dir.join("meta.json.part");
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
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
        retention_days: u32,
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

        write_meta_atomic(&dir, &rec)?;

        let mut guard = self.records.write();
        guard.insert(0, rec.clone());
        let _ = self.prune_locked(&mut guard, now_unix(), retention_days, max_stored);
        Ok(rec)
    }

    /// Enforce age-based retention (`retention_days > 0`) and count cap (`max_stored`).
    /// Returns the number of deleted sessions.
    pub fn prune(&self, retention_days: u32, max_stored: usize) -> usize {
        self.prune_at(now_unix(), retention_days, max_stored)
    }

    pub fn prune_at(&self, now_secs: f64, retention_days: u32, max_stored: usize) -> usize {
        let mut guard = self.records.write();
        self.prune_locked(&mut guard, now_secs, retention_days, max_stored)
    }

    fn prune_locked(&self, guard: &mut Vec<SessionRecord>, now_secs: f64, retention_days: u32, max_stored: usize) -> usize {
        let mut removed = 0usize;
        if retention_days > 0 {
            let cutoff = now_secs - (retention_days as f64) * 86_400.0;
            let mut i = 0;
            while i < guard.len() {
                if guard[i].created_at < cutoff {
                    let old = guard.remove(i);
                    let _ = fs::remove_dir_all(self.root.join(&old.id));
                    removed += 1;
                } else {
                    i += 1;
                }
            }
        }
        while guard.len() > max_stored {
            if let Some(old) = guard.pop() {
                let _ = fs::remove_dir_all(self.root.join(&old.id));
                removed += 1;
            }
        }
        removed
    }

    /// Delete sessions matching a bulk/time-range filter.
    /// At least one filter (`all`, `older_than_hours`, `from_ms`, or `to_ms`) must be provided.
    pub fn delete_matching(
        &self,
        all: bool,
        older_than_hours: Option<f64>,
        from_ms: Option<u64>,
        to_ms: Option<u64>,
    ) -> Result<(usize, usize), String> {
        self.delete_matching_at(now_unix(), all, older_than_hours, from_ms, to_ms)
    }

    pub fn delete_matching_at(
        &self,
        now_secs: f64,
        all: bool,
        older_than_hours: Option<f64>,
        from_ms: Option<u64>,
        to_ms: Option<u64>,
    ) -> Result<(usize, usize), String> {
        if !all && older_than_hours.is_none() && from_ms.is_none() && to_ms.is_none() {
            return Err("specify all=true, older_than_hours, from_ms, or to_ms".to_string());
        }
        if let Some(h) = older_than_hours {
            if !h.is_finite() || h < 0.0 {
                return Err("older_than_hours must be a non-negative finite number".to_string());
            }
        }
        if let (Some(from), Some(to)) = (from_ms, to_ms) {
            if from > to {
                return Err("from_ms must be <= to_ms".to_string());
            }
        }

        let cutoff = older_than_hours.map(|h| now_secs - h * 3600.0);
        let from_secs = from_ms.map(|ms| (ms as f64) / 1000.0);
        let to_secs = to_ms.map(|ms| (ms as f64) / 1000.0);

        let mut guard = self.records.write();
        let mut deleted = 0usize;
        let mut i = 0;
        while i < guard.len() {
            let ts = guard[i].created_at;
            let matches = if all {
                true
            } else {
                let age_ok = cutoff.is_none_or(|c| ts < c);
                let from_ok = from_secs.is_none_or(|f| ts >= f);
                let to_ok = to_secs.is_none_or(|t| ts <= t);
                age_ok && from_ok && to_ok
            };
            if matches {
                let old = guard.remove(i);
                let _ = fs::remove_dir_all(self.root.join(&old.id));
                deleted += 1;
            } else {
                i += 1;
            }
        }
        Ok((deleted, guard.len()))
    }

    pub fn wav_path(&self, id: &str, clean: bool) -> Option<PathBuf> {
        if !is_safe_session_id(id) || self.get(id).is_none() {
            return None;
        }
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
        if !is_safe_session_id(id) {
            return Err(format!("invalid session id '{id}'"));
        }
        let mut guard = self.records.write();
        let rec = guard.iter_mut().find(|r| r.id == id).ok_or_else(|| format!("session '{id}' not found"))?;
        rec.assigned_person_id = Some(person_id.to_string());
        write_meta_atomic(&self.root.join(id), rec)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        if !is_safe_session_id(id) {
            return Err(format!("session '{id}' not found"));
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;

    fn seed_session(store: &SessionStore, id: &str, created_at: f64) {
        let dir = store.root.join(id);
        fs::create_dir_all(&dir).unwrap();
        let rec = SessionRecord {
            id: id.to_string(),
            created_at,
            satellite_id: "sat.test".to_string(),
            satellite_name: "Test".to_string(),
            language: "de".to_string(),
            transcript: id.to_string(),
            stt_ms: 10,
            has_clean_audio: false,
            raw_peaks: Vec::new(),
            clean_peaks: Vec::new(),
            summary: VoiceMatchSummary::default(),
            assigned_person_id: None,
        };
        fs::write(dir.join("meta.json"), serde_json::to_string(&rec).unwrap()).unwrap();
    }

    #[test]
    fn prune_and_delete_matching_remove_disk_dirs() {
        let scratch = TestDir::new("voice-sessions-retention");
        let day = 86_400.0;
        let now = 1_800_000_000.0;

        let init = SessionStore::load(scratch.path());
        seed_session(&init, "s_30d", now - 30.0 * day);
        seed_session(&init, "s_10d", now - 10.0 * day);
        seed_session(&init, "s_2d", now - 2.0 * day);
        seed_session(&init, "s_1h", now - 3600.0);

        let store = SessionStore::load(scratch.path());
        assert_eq!(store.len(), 4);

        // retention_days = 0 keeps all 4
        assert_eq!(store.prune_at(now, 0, 100), 0);
        assert_eq!(store.len(), 4);

        // retention_days = 14 removes s_30d and its directory on disk
        assert_eq!(store.prune_at(now, 14, 100), 1);
        assert!(!store.root.join("s_30d").exists());
        assert_eq!(store.len(), 3);

        // delete_matching_at custom window [now - 11d, now - 1d] deletes s_10d and s_2d
        let from_ms = ((now - 11.0 * day) * 1000.0) as u64;
        let to_ms = ((now - 1.0 * day) * 1000.0) as u64;
        let (deleted, remaining) = store.delete_matching_at(now, false, None, Some(from_ms), Some(to_ms)).unwrap();
        assert_eq!((deleted, remaining), (2, 1));
        assert!(!store.root.join("s_10d").exists());
        assert!(!store.root.join("s_2d").exists());
        assert!(store.root.join("s_1h").exists());

        // delete all
        let (deleted, remaining) = store.delete_matching_at(now, true, None, None, None).unwrap();
        assert_eq!((deleted, remaining), (1, 0));
        assert!(!store.root.join("s_1h").exists());
    }
}
