//! Universal Home Assistant Assist Satellite registry, per-device policies & satellite enrollment mode.

use crate::voice::config::{EosMode, RejectFeedbackMode};
use crate::voice::enroll::GuidedEnrollment;
use crate::voice::voice_match::{AccessPolicy, RecognizedSpeaker};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Notify;

fn now_unix() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

pub const MAX_CHIME_CUT_MS: u32 = 2000;
/// Built-in virtual satellite used for Home Assistant Companion App (Smartphone), Browser Assist,
/// and any Wyoming STT client without an active hardware `assist_satellite.*` entity.
pub const DEFAULT_SATELLITE_ID: &str = "assist_satellite.default";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SatelliteConfig {
    pub entity_id: String,
    pub name: String,
    pub area: Option<String>,
    pub voice_match_enabled: bool,
    pub policy: AccessPolicy,
    pub allowed_people: Vec<String>,
    pub allowed_groups: Vec<String>,
    pub trimming_enabled: bool,
    pub denoise_enabled: bool,
    pub isolation_enabled: bool,
    pub agc_enabled: bool,
    pub chime_cut_ms: u32,
    pub eos_override: Option<EosMode>,
    pub recognition_threshold_override: Option<f32>,
    pub other_voice_threshold_override: Option<f32>,
    pub reject_feedback_override: Option<RejectFeedbackMode>,
    /// Optional RGB light entity (e.g. satellite LED ring) flashed with the recognized person's Klar color.
    pub led_entity: Option<String>,
    pub led_indicator_enabled: bool,
    /// Visual LED effect on speaker recognition: "pulse" | "blink" | "double_blink" | "breathe" | "solid" | "rainbow".
    pub led_effect: String,
}

impl SatelliteConfig {
    pub fn effective_recognition_threshold(&self, global: f32) -> f32 {
        self.recognition_threshold_override.filter(|v| v.is_finite()).map(|v| v.clamp(0.10, 0.95)).unwrap_or(global)
    }

    pub fn effective_other_voice_threshold(&self, global: f32) -> f32 {
        self.other_voice_threshold_override.filter(|v| v.is_finite()).map(|v| v.clamp(0.05, 0.85)).unwrap_or(global)
    }

    pub fn effective_reject_feedback(&self, global: RejectFeedbackMode) -> RejectFeedbackMode {
        self.reject_feedback_override.unwrap_or(global)
    }

    pub fn effective_chime_cut_ms(&self) -> u32 {
        self.chime_cut_ms.min(MAX_CHIME_CUT_MS)
    }
}

impl Default for SatelliteConfig {
    fn default() -> Self {
        Self {
            entity_id: DEFAULT_SATELLITE_ID.to_string(),
            name: "Smartphone & Browser Assist".to_string(),
            area: None,
            voice_match_enabled: true,
            policy: AccessPolicy::Anyone,
            allowed_people: Vec::new(),
            allowed_groups: Vec::new(),
            trimming_enabled: true,
            denoise_enabled: true,
            isolation_enabled: true,
            agc_enabled: true,
            chime_cut_ms: 0,
            eos_override: None,
            recognition_threshold_override: None,
            other_voice_threshold_override: None,
            reject_feedback_override: None,
            led_entity: None,
            led_indicator_enabled: false,
            led_effect: "pulse".to_string(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct SatellitePatch {
    pub name: Option<String>,
    pub voice_match_enabled: Option<bool>,
    pub policy: Option<AccessPolicy>,
    pub allowed_people: Option<Vec<String>>,
    pub allowed_groups: Option<Vec<String>>,
    pub trimming_enabled: Option<bool>,
    pub denoise_enabled: Option<bool>,
    pub isolation_enabled: Option<bool>,
    pub agc_enabled: Option<bool>,
    pub chime_cut_ms: Option<u32>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub eos_override: Option<Option<EosMode>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub recognition_threshold_override: Option<Option<f32>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub other_voice_threshold_override: Option<Option<f32>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub reject_feedback_override: Option<Option<RejectFeedbackMode>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub led_entity: Option<Option<String>>,
    pub led_indicator_enabled: Option<bool>,
    pub led_effect: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SatelliteRuntime {
    pub state: String,
    pub listening_since: Option<f64>,
    #[serde(skip)]
    pub responding_since: Option<f64>,
    #[serde(skip)]
    pub last_responded_at: Option<f64>,
    pub last_seen_at: Option<f64>,
    pub last_speaker: Option<RecognizedSpeaker>,
    pub last_transcript: Option<String>,
    pub enrolling_person_id: Option<String>,
}

impl Default for SatelliteRuntime {
    fn default() -> Self {
        Self {
            state: "unknown".to_string(),
            listening_since: None,
            responding_since: None,
            last_responded_at: None,
            last_seen_at: None,
            last_speaker: None,
            last_transcript: None,
            enrolling_person_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SatelliteView {
    #[serde(flatten)]
    pub config: SatelliteConfig,
    #[serde(flatten)]
    pub runtime: SatelliteRuntime,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SatellitesFile {
    satellites: Vec<SatelliteConfig>,
}

pub struct ActiveSatelliteEnroll {
    pub person_id: String,
    pub satellite_id: String,
    pub language: String,
    pub enrollment: Mutex<GuidedEnrollment>,
}

pub struct SatelliteStore {
    path: PathBuf,
    configs: RwLock<HashMap<String, SatelliteConfig>>,
    runtime: RwLock<HashMap<String, SatelliteRuntime>>,
    active_enroll: RwLock<HashMap<String, Arc<ActiveSatelliteEnroll>>>,
    state_notify: Arc<Notify>,
}

impl SatelliteStore {
    pub fn load(voice_dir: &Path) -> Self {
        let _ = fs::create_dir_all(voice_dir);
        let path = voice_dir.join("satellites.json");
        let mut map = HashMap::new();
        if let Ok(txt) = fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<SatellitesFile>(&txt) {
                for sat in parsed.satellites {
                    map.insert(sat.entity_id.clone(), sat);
                }
            }
        }
        // Always expose the built-in virtual satellite for Smartphone (HA Companion App) & Browser Assist
        // so operators can tune Voice Match, RBAC group policies, Smart-EOS, and DSP for mobile/web turns.
        map.entry(DEFAULT_SATELLITE_ID.to_string()).or_default();
        let mut init_rt = HashMap::new();
        init_rt.insert(DEFAULT_SATELLITE_ID.to_string(), SatelliteRuntime { state: "idle".to_string(), ..SatelliteRuntime::default() });
        Self {
            path,
            configs: RwLock::new(map),
            runtime: RwLock::new(init_rt),
            active_enroll: RwLock::new(HashMap::new()),
            state_notify: Arc::new(Notify::new()),
        }
    }

    pub fn list(&self) -> Vec<SatelliteView> {
        let cfgs = self.configs.read();
        let rts = self.runtime.read();
        let enrolls = self.active_enroll.read();
        let mut out: Vec<SatelliteView> = cfgs
            .values()
            .map(|c| {
                let mut rt = rts.get(&c.entity_id).cloned().unwrap_or_default();
                rt.enrolling_person_id = enrolls.get(&c.entity_id).map(|e| e.person_id.clone());
                SatelliteView { config: c.clone(), runtime: rt }
            })
            .collect();
        out.sort_by(|a, b| a.config.name.cmp(&b.config.name));
        out
    }

    pub fn get_config(&self, entity_id: &str) -> SatelliteConfig {
        self.configs.read().get(entity_id).cloned().unwrap_or_else(|| SatelliteConfig {
            entity_id: entity_id.to_string(),
            name: entity_id.to_string(),
            ..SatelliteConfig::default()
        })
    }

    pub fn upsert_discovered(&self, entity_id: &str, name: &str, state: &str, area: Option<String>) {
        let now = now_unix();
        {
            let mut cfgs = self.configs.write();
            let mut changed = false;
            let entry = cfgs.entry(entity_id.to_string()).or_insert_with(|| {
                changed = true;
                SatelliteConfig {
                    entity_id: entity_id.to_string(),
                    name: name.to_string(),
                    area: area.clone(),
                    ..SatelliteConfig::default()
                }
            });
            if !name.is_empty() && entry.name == entry.entity_id && entry.name != name {
                entry.name = name.to_string();
                changed = true;
            }
            if area.is_some() && entry.area != area {
                entry.area = area;
                changed = true;
            }
            if changed {
                let _ = self.save_locked(&cfgs);
            }
        }
        let mut rts = self.runtime.write();
        let rt = rts.entry(entity_id.to_string()).or_default();
        if state == "listening" && rt.state != "listening" {
            rt.listening_since = Some(now);
        } else if state != "listening" {
            rt.listening_since = None;
        }
        rt.state = state.to_string();
        rt.last_seen_at = Some(now);
        drop(rts);
        self.state_notify.notify_waiters();
    }

    /// Update live satellite state and return measured TTS playback duration (ms) on `responding -> idle`.
    pub fn update_state(&self, entity_id: &str, state: &str, friendly_name: Option<&str>) -> Option<u64> {
        let now = now_unix();
        if !self.configs.read().contains_key(entity_id) {
            self.upsert_discovered(entity_id, friendly_name.unwrap_or(entity_id), state, None);
            return None;
        }
        let mut rts = self.runtime.write();
        let rt = rts.entry(entity_id.to_string()).or_default();
        let mut tts_ms: Option<u64> = None;
        if state == "listening" {
            if rt.state == "responding" || rt.responding_since.is_some() {
                rt.last_responded_at = Some(now);
            }
            rt.listening_since = Some(now);
            rt.responding_since = None;
        } else if state == "responding" {
            if rt.state != "responding" {
                rt.responding_since = Some(now);
            }
            rt.listening_since = None;
        } else if state == "idle" {
            rt.listening_since = None;
            if let Some(since) = rt.responding_since.take() {
                rt.last_responded_at = Some(now);
                let elapsed = ((now - since).max(0.0) * 1000.0).round() as u64;
                if (50..=120_000).contains(&elapsed) {
                    tts_ms = Some(elapsed);
                }
            }
        } else if state == "unavailable" || state == "unknown" {
            rt.listening_since = None;
        }
        rt.state = state.to_string();
        rt.last_seen_at = Some(now);
        drop(rts);
        self.state_notify.notify_waiters();
        tts_ms
    }

    pub fn is_idle(&self, entity_id: &str) -> bool {
        let rts = self.runtime.read();
        match rts.get(entity_id).map(|rt| rt.state.as_str()) {
            None => true,
            Some(st) => !matches!(st, "listening" | "processing" | "responding"),
        }
    }

    pub async fn wait_until_idle(&self, entity_id: &str, max_wait: Duration) {
        let deadline = Instant::now() + max_wait;
        while !self.is_idle(entity_id) {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let notified = self.state_notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.is_idle(entity_id) {
                break;
            }
            if tokio::time::timeout(rem, notified).await.is_err() {
                break;
            }
        }
    }

    pub fn is_followup_turn(&self, entity_id: &str, window_s: f64) -> bool {
        let now = now_unix();
        let rts = self.runtime.read();
        let Some(rt) = rts.get(entity_id) else {
            return false;
        };
        rt.last_responded_at.is_some_and(|ts| now >= ts && (now - ts) <= window_s)
    }

    pub fn patch(&self, entity_id: &str, patch: SatellitePatch) -> Result<SatelliteView, String> {
        if let Some(Some(v)) = patch.recognition_threshold_override {
            if !v.is_finite() {
                return Err("recognition_threshold_override must be a finite number".to_string());
            }
        }
        if let Some(Some(v)) = patch.other_voice_threshold_override {
            if !v.is_finite() {
                return Err("other_voice_threshold_override must be a finite number".to_string());
            }
        }
        let mut cfgs = self.configs.write();
        let prev = cfgs.get(entity_id).cloned().ok_or_else(|| format!("satellite '{entity_id}' not found"))?;
        let mut next = prev.clone();
        if let Some(n) = patch.name {
            if !n.trim().is_empty() {
                next.name = n.trim().to_string();
            }
        }
        if let Some(v) = patch.voice_match_enabled {
            next.voice_match_enabled = v;
        }
        if let Some(v) = patch.policy {
            next.policy = v;
        }
        if let Some(v) = patch.allowed_people {
            next.allowed_people = v;
        }
        if let Some(v) = patch.allowed_groups {
            next.allowed_groups = v;
        }
        if let Some(v) = patch.trimming_enabled {
            next.trimming_enabled = v;
        }
        if let Some(v) = patch.denoise_enabled {
            next.denoise_enabled = v;
        }
        if let Some(v) = patch.isolation_enabled {
            next.isolation_enabled = v;
        }
        if let Some(v) = patch.agc_enabled {
            next.agc_enabled = v;
        }
        if let Some(v) = patch.chime_cut_ms {
            next.chime_cut_ms = v.min(MAX_CHIME_CUT_MS);
        }
        if let Some(v) = patch.eos_override {
            next.eos_override = v;
        }
        if let Some(v) = patch.recognition_threshold_override {
            next.recognition_threshold_override = v.map(|x| (x.clamp(0.10, 0.95) * 100.0).round() / 100.0);
        }
        if let Some(v) = patch.other_voice_threshold_override {
            next.other_voice_threshold_override = v.map(|x| (x.clamp(0.05, 0.85) * 100.0).round() / 100.0);
        }
        if let Some(v) = patch.reject_feedback_override {
            next.reject_feedback_override = v;
        }
        if let Some(v) = patch.led_entity {
            next.led_entity = v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        }
        if let Some(v) = patch.led_indicator_enabled {
            next.led_indicator_enabled = v;
        }
        if let Some(v) = patch.led_effect {
            let trimmed = v.trim().to_ascii_lowercase();
            if matches!(trimmed.as_str(), "blink" | "double_blink" | "pulse" | "breathe" | "solid" | "rainbow") {
                next.led_effect = trimmed;
            }
        }
        cfgs.insert(entity_id.to_string(), next.clone());
        if let Err(err) = self.save_locked(&cfgs) {
            cfgs.insert(entity_id.to_string(), prev);
            return Err(err);
        }
        drop(cfgs);

        let mut rt = self.runtime.read().get(entity_id).cloned().unwrap_or_default();
        rt.enrolling_person_id = self.active_enroll.read().get(entity_id).map(|e| e.person_id.clone());
        Ok(SatelliteView { config: next, runtime: rt })
    }

    pub fn delete(&self, entity_id: &str) -> Result<(), String> {
        if entity_id == DEFAULT_SATELLITE_ID {
            return Err("cannot delete built-in Smartphone & Browser Assist satellite".to_string());
        }
        let mut cfgs = self.configs.write();
        let Some(prev) = cfgs.remove(entity_id) else {
            return Err(format!("satellite '{entity_id}' not found"));
        };
        if let Err(err) = self.save_locked(&cfgs) {
            cfgs.insert(entity_id.to_string(), prev);
            return Err(err);
        }
        drop(cfgs);
        self.runtime.write().remove(entity_id);
        self.active_enroll.write().remove(entity_id);
        Ok(())
    }

    pub fn correlate_active_satellite(&self) -> Option<SatelliteConfig> {
        let now = now_unix();
        let rts = self.runtime.read();
        let best_id = rts
            .iter()
            .filter_map(|(id, rt)| {
                if id == DEFAULT_SATELLITE_ID {
                    return None;
                }
                let ts = rt.listening_since?;
                let is_listening = rt.state == "listening";
                (is_listening || (rt.state == "processing" && (now - ts) <= 6.0)).then_some((id.clone(), is_listening, ts))
            })
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)))
            .map(|(id, _, _)| id)?;
        drop(rts);
        Some(self.get_config(&best_id))
    }

    pub fn record_turn_result(&self, entity_id: &str, speaker: Option<RecognizedSpeaker>, transcript: Option<String>) {
        let mut rts = self.runtime.write();
        let rt = rts.entry(entity_id.to_string()).or_default();
        if entity_id == DEFAULT_SATELLITE_ID && rt.state == "unknown" {
            rt.state = "idle".to_string();
        }
        if speaker.is_some() {
            rt.last_speaker = speaker;
        }
        if transcript.is_some() {
            rt.last_transcript = transcript;
        }
        rt.last_seen_at = Some(now_unix());
    }

    pub fn start_enrollment(&self, session: Arc<ActiveSatelliteEnroll>) {
        self.active_enroll.write().insert(session.satellite_id.clone(), session);
    }

    pub fn active_enrollment(&self, satellite_id: &str) -> Option<Arc<ActiveSatelliteEnroll>> {
        self.active_enroll.read().get(satellite_id).cloned()
    }

    pub fn any_active_enrollment(&self) -> Option<Arc<ActiveSatelliteEnroll>> {
        self.active_enroll.read().values().next().cloned()
    }

    pub fn stop_enrollment(&self, satellite_id: &str) -> Option<Arc<ActiveSatelliteEnroll>> {
        self.active_enroll.write().remove(satellite_id)
    }

    pub fn stop_enrollments_for_person(&self, person_id: &str) {
        self.active_enroll.write().retain(|_, enr| enr.person_id != person_id);
    }

    fn save_locked(&self, map: &HashMap<String, SatelliteConfig>) -> Result<(), String> {
        let mut list: Vec<SatelliteConfig> = map.values().cloned().collect();
        list.sort_by(|a, b| a.entity_id.cmp(&b.entity_id));
        let tmp = self.path.with_extension("json.part");
        let json = serde_json::to_string_pretty(&SatellitesFile { satellites: list }).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smartphone_browser_default_satellite_is_always_listed_patchable_and_protected() {
        let dir = std::env::temp_dir().join(format!("klar-sat-test-{}", uuid::Uuid::new_v4()));
        let store = SatelliteStore::load(&dir);

        let list = store.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].config.entity_id, DEFAULT_SATELLITE_ID);
        assert_eq!(list[0].runtime.state, "idle");

        let patched = store
            .patch(DEFAULT_SATELLITE_ID, SatellitePatch { policy: Some(AccessPolicy::Enrolled), ..Default::default() })
            .expect("patch default satellite");
        assert_eq!(patched.config.policy, AccessPolicy::Enrolled);
        assert!(store.delete(DEFAULT_SATELLITE_ID).is_err());

        // Hardware satellite transitions to responding/idle must not hijack a Smartphone Assist turn.
        store.upsert_discovered("assist_satellite.wz", "Wohnzimmer", "listening", Some("Wohnzimmer".into()));
        assert_eq!(store.correlate_active_satellite().map(|c| c.entity_id), Some("assist_satellite.wz".into()));
        store.update_state("assist_satellite.wz", "responding", None);
        assert!(store.correlate_active_satellite().is_none());
        store.update_state("assist_satellite.wz", "idle", None);
        assert!(store.correlate_active_satellite().is_none());

        // Stale hardware satellite can be deleted cleanly.
        store.delete("assist_satellite.wz").expect("delete stale satellite");
        assert_eq!(store.list().len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
