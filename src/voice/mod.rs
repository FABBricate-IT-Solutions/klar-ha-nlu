//! Native Klar Voice engine embedded in Klar NLU:
//! Wyoming STT proxy, ReDimNet2 Speaker Recognition, VoxLock v2 Isolation, Silero VAD & Satellite Enrollment.

pub mod accel;
pub mod audio;
pub mod benchmark;
pub mod benchmark_llm;
pub mod config;
pub mod denoise;
pub mod embedder;
pub mod enroll;
pub mod events;
pub mod feedback;
pub mod ha_bridge;
pub mod isolator;
pub mod local_stt;
pub mod mel;
pub mod model_manifest;
pub mod models;
pub mod people;
pub mod satellites;
pub mod scoring;
pub mod sessions;
pub mod stt_phonetics;
pub mod stt_trainer;
pub mod stt_upstream;
pub mod tts;
pub mod tts_cache;
pub mod tts_http;
pub mod tts_kokoro;
pub mod tts_piper;
pub mod tts_voices;
pub mod vad;
pub mod voice_match;
pub mod voice_match_audio;
pub mod wyoming_stt;
pub mod wyoming_tts;
pub mod wyoming_turn;

use crate::voice::config::{UpstreamMode, VoiceSettingsStore};
use crate::voice::embedder::EmbedderManager;
use crate::voice::enroll::GuidedEnrollment;
use crate::voice::events::VoiceEventHub;
use crate::voice::ha_bridge::{FallbackHaCreds, HaBridge};
use crate::voice::isolator::VoxLockIsolator;
use crate::voice::local_stt::LocalSttEngine;
use crate::voice::models::ModelManager;
use crate::voice::people::PeopleStore;
use crate::voice::satellites::SatelliteStore;
use crate::voice::sessions::SessionStore;
use crate::voice::stt_trainer::SttTrainer;
use crate::voice::stt_upstream::SttUpstream;
use crate::voice::tts::{TtsEngine, TtsEngineKind};
use crate::voice::vad::{load_vad_model, VadModel};
use crate::voice::voice_match::RecognizedSpeaker;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;
use tracing::{debug, info};

pub type AsrBoostProvider = Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = String> + Send>> + Send + Sync>;
pub type GroupMembersProvider = Arc<dyn Fn(&[String]) -> Vec<String> + Send + Sync>;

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
    pub wyoming_tts_up: bool,
    pub wyoming_tts_addr: Option<String>,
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
    pub created_at: Instant,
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
    pub local_stt: Arc<LocalSttEngine>,
    pub stt: Arc<SttUpstream>,
    pub stt_trainer: Arc<SttTrainer>,
    pub tts: Arc<TtsEngine>,
    pub events: Arc<VoiceEventHub>,
    pub ha: Arc<HaBridge>,
    pub browser_enrolls: RwLock<HashMap<String, Arc<BrowserEnrollSession>>>,
    pub wyoming_stt_up: Arc<AtomicBool>,
    pub wyoming_stt_addr: RwLock<Option<String>>,
    pub wyoming_tts_up: Arc<AtomicBool>,
    pub wyoming_tts_addr: RwLock<Option<String>>,
    pub http_port: AtomicU16,
    asr_boost_provider: RwLock<Option<AsrBoostProvider>>,
    group_members_provider: RwLock<Option<GroupMembersProvider>>,
    asr_boost_cache: RwLock<HashMap<String, (u64, Instant, String)>>,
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
            .unwrap_or_else(|| std::thread::available_parallelism().map(|n| (n.get() / 2).clamp(2, 8)).unwrap_or(2));

        let settings = Arc::new(VoiceSettingsStore::load(&voice_dir));
        let people = Arc::new(PeopleStore::load(&voice_dir));
        let satellites = Arc::new(SatelliteStore::load(&voice_dir));
        let sessions = Arc::new(SessionStore::load(&voice_dir));
        let stt_trainer = Arc::new(SttTrainer::load(&voice_dir));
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
        let local_stt = Arc::new(LocalSttEngine::new(models_dir.clone(), threads));
        let tts = Arc::new(TtsEngine::new(voice_dir.clone(), models_dir.clone(), threads));
        let ha = Arc::new(HaBridge::new(
            Arc::clone(&settings),
            Arc::clone(&satellites),
            Arc::clone(&people),
            Arc::clone(&events),
            fallback_ha_creds,
        ));
        let ha_for_stt = Arc::clone(&ha);
        let ha_creds_for_stt: FallbackHaCreds = Arc::new(move || ha_for_stt.resolve_credentials());
        let stt = Arc::new(SttUpstream::with_backends(Arc::clone(&local_stt), Some(ha_creds_for_stt)));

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
            local_stt,
            stt,
            stt_trainer,
            tts,
            events,
            ha,
            browser_enrolls: RwLock::new(HashMap::new()),
            wyoming_stt_up: Arc::new(AtomicBool::new(false)),
            wyoming_stt_addr: RwLock::new(None),
            wyoming_tts_up: Arc::new(AtomicBool::new(false)),
            wyoming_tts_addr: RwLock::new(None),
            http_port: AtomicU16::new(10520),
            asr_boost_provider: RwLock::new(None),
            group_members_provider: RwLock::new(None),
            asr_boost_cache: RwLock::new(HashMap::new()),
            recent_speaker: RwLock::new(None),
        });
        rt.prewarm_loaded_models();
        rt
    }

    pub fn set_asr_boost_provider(&self, provider: AsrBoostProvider) {
        *self.asr_boost_provider.write() = Some(provider);
        self.invalidate_asr_boost_cache();
    }

    pub fn invalidate_asr_boost_cache(&self) {
        self.asr_boost_cache.write().clear();
    }

    pub async fn resolve_asr_boost(&self, language: &str) -> Option<String> {
        let gen = self.stt_trainer.generation();
        // Fast-path cached lookup (<5 us) — avoids locking HomeGraph/Catalog on every voice turn.
        if let Some((cached_gen, cached_at, prompt)) = self.asr_boost_cache.read().get(language).cloned() {
            if cached_gen == gen && cached_at.elapsed().as_secs() < 30 {
                return (!prompt.is_empty()).then_some(prompt);
            }
        }
        let provider = self.asr_boost_provider.read().clone()?;
        let s = provider(language.to_string()).await;
        let trimmed = s.trim().to_string();
        self.asr_boost_cache.write().insert(language.to_string(), (gen, Instant::now(), trimmed.clone()));
        (!trimmed.is_empty()).then_some(trimmed)
    }

    pub fn current_vad(&self) -> Arc<dyn VadModel> {
        Arc::clone(&self.vad.read())
    }

    pub fn current_isolator(&self) -> Option<Arc<VoxLockIsolator>> {
        self.isolator.read().clone()
    }

    /// Hot-reload Silero VAD, ReDimNet2 embedders, VoxLock, Local ONNX STT, and Kokoro TTS after a model download/upload.
    pub fn reload_models(&self) {
        self.embedders.clear_cache();
        self.local_stt.clear_cache();
        self.tts.clear_cache();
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

    pub fn clear_recent_speaker(&self) {
        *self.recent_speaker.write() = None;
    }

    pub fn clear_recent_speaker_if(&self, person_id: &str) {
        let mut guard = self.recent_speaker.write();
        if guard.as_ref().and_then(|(_, r)| r.speaker.id.as_deref()) == Some(person_id) {
            *guard = None;
        }
    }

    pub fn prune_stale_browser_enrolls(&self) {
        const MAX_AGE_SECS: u64 = 900;
        self.browser_enrolls.write().retain(|_, s| s.created_at.elapsed().as_secs() < MAX_AGE_SECS);
    }

    pub fn recent_speaker(&self, max_age_s: f64) -> Option<RecentSpeaker> {
        let guard = self.recent_speaker.read();
        let (ts, rec) = guard.as_ref()?;
        (ts.elapsed().as_secs_f64() <= max_age_s).then(|| rec.clone())
    }

    pub fn active_speaker(&self, max_age_s: f64) -> Option<crate::session::ActiveSpeaker> {
        let rec = self.recent_speaker(max_age_s)?;
        let name = rec.speaker.name.as_deref().map(str::trim).filter(|s| !s.is_empty())?.to_string();
        let person = rec.speaker.id.as_deref().and_then(|id| self.people.get(id));
        let things = person.as_ref().map(|p| &p.things);
        Some(crate::session::ActiveSpeaker {
            id: rec.speaker.id,
            name,
            score: rec.speaker.score,
            satellite_name: rec.satellite_name,
            person_entity: things.and_then(|t| t.person_entity.clone()).or(rec.speaker.person_entity),
            calendar: things.and_then(|t| t.calendar.clone()),
            todo_list: things.and_then(|t| t.todo_list.clone()),
            playlist: things.and_then(|t| t.playlist.clone()),
        })
    }

    pub fn speaker_llm_context(&self, max_age_s: f64, language: &str) -> Option<String> {
        let spk = self.active_speaker(max_age_s)?;
        Some(format_speaker_llm_context(&spk, language))
    }

    pub fn set_group_members_provider(&self, provider: GroupMembersProvider) {
        *self.group_members_provider.write() = Some(provider);
    }

    /// Resolve RBAC group IDs into matching Klar Voice `person.id`s (matching by id, person_entity, or name).
    pub fn resolve_group_people(&self, group_ids: &[String]) -> Vec<String> {
        if group_ids.is_empty() {
            return Vec::new();
        }
        let raw_members: Vec<String> = {
            let guard = self.group_members_provider.read();
            match guard.as_ref() {
                Some(f) => f(group_ids),
                None => return Vec::new(),
            }
        };
        if raw_members.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for p in self.people.list() {
            let matches = raw_members.iter().any(|m| {
                m == &p.id
                    || m.eq_ignore_ascii_case(&p.name)
                    || p.things.person_entity.as_deref().is_some_and(|pe| pe.eq_ignore_ascii_case(m))
            });
            if matches {
                out.push(p.id);
            }
        }
        out
    }

    /// Return the recognized speaker's personal Klar preferences (personality, extra prompt, TTS voice, LED effect).
    pub fn active_speaker_prefs(&self, max_age_s: f64) -> Option<crate::voice::people::PersonPreferences> {
        let rec = self.recent_speaker(max_age_s)?;
        let person = rec.speaker.id.as_deref().and_then(|id| self.people.get(id))?;
        Some(person.prefs)
    }

    pub fn spawn_background(self: &Arc<Self>, shutdown: watch::Receiver<bool>) {
        self.ha.spawn(shutdown.clone());
        // Parallel startup pre-warming of Local ONNX STT, Kokoro ONNX TTS & frequent reply cache entries
        // so the very first voice turn incurs zero cold-load penalty.
        let rt_warm = Arc::clone(self);
        tokio::spawn(async move {
            let cfg = rt_warm.settings.get();
            let warm_stt = async {
                if cfg.stt_upstream_mode == UpstreamMode::LocalOnnx && rt_warm.local_stt.is_model_installed(&cfg.local_stt_model) {
                    let stt = Arc::clone(&rt_warm.local_stt);
                    let model = cfg.local_stt_model.clone();
                    let acc = cfg.stt_accelerator;
                    let _ = tokio::task::spawn_blocking(move || {
                        if let Err(e) = stt.prewarm(&model, acc) {
                            debug!("Local ONNX STT prewarm skipped ({model}): {e}");
                        } else {
                            info!("Pre-warmed Local ONNX STT model '{model}' (accel={})", acc.as_str());
                        }
                    })
                    .await;
                }
            };
            let warm_tts = async {
                if cfg.tts_engine == TtsEngineKind::Kokoro && rt_warm.tts.kokoro.is_available(&cfg.tts_kokoro_dir) {
                    let kokoro = Arc::clone(&rt_warm.tts.kokoro);
                    let dir = cfg.tts_kokoro_dir.clone();
                    let acc = cfg.tts_accelerator;
                    let voice = cfg.tts_voice.clone();
                    let lang = cfg.default_language.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        if let Err(e) = kokoro.synthesize_sentence("Hallo.", &voice, 1.0, &lang, acc, &dir) {
                            debug!("Kokoro ONNX TTS prewarm skipped: {e}");
                        } else {
                            info!("Pre-warmed Kokoro ONNX TTS (voice={voice}, accel={})", acc.as_str());
                        }
                    })
                    .await;
                }
                if cfg.tts_cache_enabled {
                    let acks: &[&str] = if cfg.default_language.to_ascii_lowercase().starts_with("de") {
                        &["Alles klar.", "Erledigt."]
                    } else {
                        &["Done.", "Okay."]
                    };
                    for phrase in acks {
                        let _ = rt_warm.tts.synthesize_pcm(&cfg, phrase, None, None, None, None, None, None, false).await;
                    }
                }
            };
            tokio::join!(warm_stt, warm_tts);
        });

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
            wyoming_tts_up: self.wyoming_tts_up.load(Ordering::Relaxed),
            wyoming_tts_addr: self.wyoming_tts_addr.read().clone(),
            vad_backend: self.current_vad().backend_name().to_string(),
            voxlock_loaded: self.current_isolator().is_some(),
            available_models: self.embedders.available_models().into_iter().map(|m| m.as_str().to_string()).collect(),
            enrolled_people,
            satellites: self.satellites.list().len(),
            ha_connected: self.ha.snapshot().connected,
        }
    }
}

pub fn format_speaker_llm_context(spk: &crate::session::ActiveSpeaker, language: &str) -> String {
    let de = language.to_ascii_lowercase().starts_with("de");
    let mut linked = Vec::new();
    if let Some(ref p) = spk.person_entity {
        linked.push(format!("{}: {p}", if de { "Person" } else { "person" }));
    }
    if let Some(ref c) = spk.calendar {
        linked.push(format!("{}: {c}", if de { "Kalender" } else { "calendar" }));
    }
    if let Some(ref t) = spk.todo_list {
        linked.push(format!("{}: {t}", if de { "Aufgabenliste" } else { "todo list" }));
    }
    if let Some(ref m) = spk.playlist {
        linked.push(format!("{}: {m}", if de { "Mediaplayer" } else { "media player" }));
    }
    let sat = spk.satellite_name.trim();
    let sat_part = if sat.is_empty() {
        String::new()
    } else if de {
        format!(" (Satellit: {sat})")
    } else {
        format!(" (satellite: {sat})")
    };
    let linked_part = if linked.is_empty() {
        String::new()
    } else if de {
        format!(" Verknüpfte Home-Assistant-Entitäten: {}.", linked.join(", "))
    } else {
        format!(" Linked Home Assistant entities: {}.", linked.join(", "))
    };
    if de {
        format!(
            "Aktueller Sprecher (per Klar Voice Stimmerkennung erkannt): {}{sat_part}.{linked_part} Nutze diesen Namen, wenn der Nutzer nach sich fragt oder eine persönliche Ansprache passt.",
            spk.name
        )
    } else {
        format!(
            "Current speaker (recognized by Klar Voice): {}{sat_part}.{linked_part} Use this name when the user asks who they are or when addressing them personally.",
            spk.name
        )
    }
}
