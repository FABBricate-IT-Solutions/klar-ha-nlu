//! Native Klar Voice engine embedded in Klar NLU:
//! Wyoming STT proxy, ReDimNet2 Speaker Recognition, VoxLock v2 Isolation, Silero VAD & Satellite Enrollment.

pub mod audio;
pub mod config;
pub mod denoise;
pub mod embedder;
pub mod enroll;
pub mod events;
pub mod ha_bridge;
pub mod isolator;
pub mod models;
pub mod people;
pub mod satellites;
pub mod scoring;
pub mod sessions;
pub mod stt_upstream;
pub mod vad;
pub mod voice_match;
pub mod voice_match_audio;
pub mod wyoming_stt;
pub mod wyoming_turn;

use crate::voice::config::VoiceSettingsStore;
use crate::voice::embedder::EmbedderManager;
use crate::voice::enroll::GuidedEnrollment;
use crate::voice::events::VoiceEventHub;
use crate::voice::ha_bridge::{FallbackHaCreds, HaBridge};
use crate::voice::isolator::VoxLockIsolator;
use crate::voice::models::ModelManager;
use crate::voice::people::PeopleStore;
use crate::voice::satellites::SatelliteStore;
use crate::voice::sessions::SessionStore;
use crate::voice::stt_upstream::SttUpstream;
use crate::voice::vad::{load_vad_model, VadModel};
use crate::voice::voice_match::RecognizedSpeaker;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;
use tracing::{debug, info};

pub type AsrBoostProvider = Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = String> + Send>> + Send + Sync>;

#[derive(Debug, Clone, Serialize)]
pub struct RecentSpeaker {
    pub speaker: RecognizedSpeaker,
    pub satellite_id: String,
    pub satellite_name: String,
    pub recorded_at_unix: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceHealthSummary {
    pub enabled: bool,
    pub onnx_compiled: bool,
    pub wyoming_stt_up: bool,
    pub wyoming_stt_addr: Option<String>,
    pub vad_backend: String,
    pub voxlock_loaded: bool,
    pub available_models: Vec<String>,
    pub enrolled_people: usize,
    pub satellites: usize,
    pub ha_connected: bool,
}

pub struct BrowserEnrollSession {
    pub person_id: String,
    pub language: String,
    pub enrollment: Mutex<GuidedEnrollment>,
}

pub struct VoiceRuntime {
    pub voice_dir: PathBuf,
    pub models_dir: PathBuf,
    pub threads: usize,
    pub settings: Arc<VoiceSettingsStore>,
    pub people: Arc<PeopleStore>,
    pub satellites: Arc<SatelliteStore>,
    pub sessions: Arc<SessionStore>,
    pub embedders: Arc<EmbedderManager>,
    pub models: Arc<ModelManager>,
    pub vad: RwLock<Arc<dyn VadModel>>,
    pub isolator: RwLock<Option<Arc<VoxLockIsolator>>>,
    pub stt: Arc<SttUpstream>,
    pub events: Arc<VoiceEventHub>,
    pub ha: Arc<HaBridge>,
    pub browser_enrolls: RwLock<HashMap<String, Arc<BrowserEnrollSession>>>,
    pub wyoming_stt_up: Arc<AtomicBool>,
    pub wyoming_stt_addr: RwLock<Option<String>>,
    asr_boost_provider: RwLock<Option<AsrBoostProvider>>,
    recent_speaker: RwLock<Option<(Instant, RecentSpeaker)>>,
}

impl VoiceRuntime {
    pub fn init(data_dir: &Path, fallback_ha_creds: Option<FallbackHaCreds>) -> Arc<Self> {
        let voice_dir = std::env::var("KLAR_VOICE_DATA_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.join("voice"));
        let models_dir = std::env::var("KLAR_VOICE_MODELS_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| voice_dir.join("models"));
        let _ = std::fs::create_dir_all(&voice_dir);
        let _ = std::fs::create_dir_all(&models_dir);

        let threads = std::env::var("KLAR_VOICE_THREADS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get().clamp(1, 4)).unwrap_or(2));

        let settings = Arc::new(VoiceSettingsStore::load(&voice_dir));
        let people = Arc::new(PeopleStore::load(&voice_dir));
        let satellites = Arc::new(SatelliteStore::load(&voice_dir));
        let sessions = Arc::new(SessionStore::load(&voice_dir));
        {
            let cfg = settings.get();
            let pruned = sessions.prune(cfg.session_retention_days, cfg.max_stored_sessions);
            if pruned > 0 {
                info!("Voice startup retention GC removed {pruned} expired session(s)");
            }
        }
        let events = Arc::new(VoiceEventHub::new());
        let embedders = Arc::new(EmbedderManager::new(models_dir.clone(), threads));
        let models = Arc::new(ModelManager::new(models_dir.clone(), Arc::clone(&events)));
        let vad = load_vad_model(&models_dir, threads);
        let isolator = VoxLockIsolator::try_load(&models_dir, threads);
        let stt = Arc::new(SttUpstream::new());
        let ha = Arc::new(HaBridge::new(
            Arc::clone(&settings),
            Arc::clone(&satellites),
            Arc::clone(&people),
            Arc::clone(&events),
            fallback_ha_creds,
        ));

        let rt = Arc::new(Self {
            voice_dir,
            models_dir,
            threads,
            settings,
            people,
            satellites,
            sessions,
            embedders,
            models,
            vad: RwLock::new(vad),
            isolator: RwLock::new(isolator),
            stt,
            events,
            ha,
            browser_enrolls: RwLock::new(HashMap::new()),
            wyoming_stt_up: Arc::new(AtomicBool::new(false)),
            wyoming_stt_addr: RwLock::new(None),
            asr_boost_provider: RwLock::new(None),
            recent_speaker: RwLock::new(None),
        });
        rt.prewarm_loaded_models();
        rt
    }

    pub fn set_asr_boost_provider(&self, provider: AsrBoostProvider) {
        *self.asr_boost_provider.write() = Some(provider);
    }

    pub async fn resolve_asr_boost(&self, language: &str) -> Option<String> {
        let provider = self.asr_boost_provider.read().clone()?;
        let s = provider(language.to_string()).await;
        (!s.trim().is_empty()).then_some(s)
    }

    pub fn current_vad(&self) -> Arc<dyn VadModel> {
        Arc::clone(&self.vad.read())
    }

    pub fn current_isolator(&self) -> Option<Arc<VoxLockIsolator>> {
        self.isolator.read().clone()
    }

    /// Hot-reload Silero VAD, ReDimNet2 embedders, and VoxLock after a model download/upload.
    pub fn reload_models(&self) {
        self.embedders.clear_cache();
        *self.vad.write() = load_vad_model(&self.models_dir, self.threads);
        *self.isolator.write() = VoxLockIsolator::try_load(&self.models_dir, self.threads);
        self.prewarm_loaded_models();
        self.events.push_log("info", "models", "Reloaded Voice ONNX models".to_string());
    }

    fn prewarm_loaded_models(&self) {
        let model_key = self.settings.get().resolved_model_key();
        if let Ok(emb) = self.embedders.get(model_key) {
            let _ = self.people.ensure_profiles(emb.as_ref());
        }
        if let Some(iso) = self.current_isolator() {
            let mut warmed = 0usize;
            for p in self.people.list().into_iter().filter(|p| p.has_voice) {
                match iso.get_or_enroll_person(&p.id, || self.people.combined_voice_audio(&p.id)) {
                    Ok(_) => warmed += 1,
                    Err(e) => debug!("VoxLock prewarm skipped for {}: {e}", p.name),
                }
            }
            if warmed > 0 {
                info!("Pre-warmed VoxLock enrollment cache for {warmed} person(s)");
            }
        }
    }

    pub fn record_recent_speaker(&self, satellite_id: &str, satellite_name: &str, speaker: &RecognizedSpeaker) {
        if speaker.name.is_none() {
            return;
        }
        let now_unix = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
        *self.recent_speaker.write() = Some((
            Instant::now(),
            RecentSpeaker {
                speaker: speaker.clone(),
                satellite_id: satellite_id.to_string(),
                satellite_name: satellite_name.to_string(),
                recorded_at_unix: now_unix,
            },
        ));
    }

    pub fn recent_speaker(&self, max_age_s: f64) -> Option<RecentSpeaker> {
        let guard = self.recent_speaker.read();
        let (ts, rec) = guard.as_ref()?;
        (ts.elapsed().as_secs_f64() <= max_age_s).then(|| rec.clone())
    }

    pub fn spawn_background(self: &Arc<Self>, shutdown: watch::Receiver<bool>) {
        self.ha.spawn(shutdown.clone());
        let rt = Arc::clone(self);
        let mut stop = shutdown;
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            // Skip immediate tick; startup init already pruned.
            interval.tick().await;
            loop {
                tokio::select! {
                    _ = stop.changed() => {
                        if *stop.borrow() {
                            break;
                        }
                    }
                    _ = interval.tick() => {
                        let cfg = rt.settings.get();
                        let pruned = rt.sessions.prune(cfg.session_retention_days, cfg.max_stored_sessions);
                        if pruned > 0 {
                            info!("Voice periodic retention GC removed {pruned} expired session(s)");
                            rt.events.emit(
                                "sessions_cleared",
                                serde_json::json!({ "deleted": pruned, "remaining": rt.sessions.len() }),
                            );
                        }
                    }
                }
            }
        });
    }

    pub fn health_summary(&self) -> VoiceHealthSummary {
        let people_list = self.people.list();
        let enrolled_people = people_list.iter().filter(|p| p.has_voice).count();
        VoiceHealthSummary {
            enabled: true,
            onnx_compiled: cfg!(feature = "voice-onnx"),
            wyoming_stt_up: self.wyoming_stt_up.load(Ordering::Relaxed),
            wyoming_stt_addr: self.wyoming_stt_addr.read().clone(),
            vad_backend: self.current_vad().backend_name().to_string(),
            voxlock_loaded: self.current_isolator().is_some(),
            available_models: self.embedders.available_models().into_iter().map(|m| m.as_str().to_string()).collect(),
            enrolled_people,
            satellites: self.satellites.list().len(),
            ha_connected: self.ha.snapshot().connected,
        }
    }
}
