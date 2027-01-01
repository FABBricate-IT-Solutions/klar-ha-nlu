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
            entity_id: "assist_satellite.default".to_string(),
            name: "Default Satellite".to_string(),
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
        Self {
            path,
            configs: RwLock::new(map),
            runtime: RwLock::new(HashMap::new()),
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
        } else if state == "idle" {
            if let Some(since) = rt.responding_since.take() {
                rt.last_responded_at = Some(now);
                let elapsed = ((now - since).max(0.0) * 1000.0).round() as u64;
                if (50..=120_000).contains(&elapsed) {
                    tts_ms = Some(elapsed);
                }
            }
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
        let cfg = cfgs.get_mut(entity_id).ok_or_else(|| format!("satellite '{entity_id}' not found"))?;
        if let Some(n) = patch.name {
            if !n.trim().is_empty() {
                cfg.name = n.trim().to_string();
            }
        }
        if let Some(v) = patch.voice_match_enabled {
            cfg.voice_match_enabled = v;
        }
        if let Some(v) = patch.policy {
            cfg.policy = v;
        }
        if let Some(v) = patch.allowed_people {
            cfg.allowed_people = v;
        }
        if let Some(v) = patch.allowed_groups {
            cfg.allowed_groups = v;
        }
        if let Some(v) = patch.trimming_enabled {
            cfg.trimming_enabled = v;
        }
        if let Some(v) = patch.denoise_enabled {
            cfg.denoise_enabled = v;
        }
        if let Some(v) = patch.isolation_enabled {
            cfg.isolation_enabled = v;
        }
        if let Some(v) = patch.agc_enabled {
            cfg.agc_enabled = v;
        }
        if let Some(v) = patch.chime_cut_ms {
            cfg.chime_cut_ms = v.min(MAX_CHIME_CUT_MS);
        }
        if let Some(v) = patch.eos_override {
            cfg.eos_override = v;
        }
        if let Some(v) = patch.recognition_threshold_override {
            cfg.recognition_threshold_override = v.map(|x| (x.clamp(0.10, 0.95) * 100.0).round() / 100.0);
        }
        if let Some(v) = patch.other_voice_threshold_override {
            cfg.other_voice_threshold_override = v.map(|x| (x.clamp(0.05, 0.85) * 100.0).round() / 100.0);
        }
        if let Some(v) = patch.reject_feedback_override {
            cfg.reject_feedback_override = v;
        }
        if let Some(v) = patch.led_entity {
            cfg.led_entity = v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        }
        if let Some(v) = patch.led_indicator_enabled {
            cfg.led_indicator_enabled = v;
        }
        if let Some(v) = patch.led_effect {
            let trimmed = v.trim().to_ascii_lowercase();
            if matches!(trimmed.as_str(), "blink" | "double_blink" | "pulse" | "breathe" | "solid" | "rainbow") {
                cfg.led_effect = trimmed;
            }
        }
        let cloned = cfg.clone();
        self.save_locked(&cfgs)?;
        drop(cfgs);

        let mut rt = self.runtime.read().get(entity_id).cloned().unwrap_or_default();
        rt.enrolling_person_id = self.active_enroll.read().get(entity_id).map(|e| e.person_id.clone());
        Ok(SatelliteView { config: cloned, runtime: rt })
    }

    pub fn correlate_active_satellite(&self) -> Option<SatelliteConfig> {
        let now = now_unix();
        let rts = self.runtime.read();
        let best_id = rts
            .iter()
            .filter_map(|(id, rt)| {
                let ts = rt.listening_since?;
                (rt.state == "listening" || (now - ts) <= 6.0).then_some((id.clone(), ts))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)?;
        drop(rts);
        Some(self.get_config(&best_id))
    }

    pub fn record_turn_result(&self, entity_id: &str, speaker: Option<RecognizedSpeaker>, transcript: Option<String>) {
        let mut rts = self.runtime.write();
        let rt = rts.entry(entity_id.to_string()).or_default();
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
