use crate::home::overlay::apply_overlay;
use crate::home::{HomeStore, LoadedHome, OverlayStore};
use crate::io::bundle::{entry_from_parse, BundleStore};
use crate::io::conversations::{turn_from_outcome, ConversationJournal};
use crate::io::llm::load_endpoint;
use crate::io::llm_calls::LlmCallStore;
use crate::io::metrics::MetricsStore;
use crate::io::parse_run::ParseLimiter;
use crate::io::result_metrics::ResultMetricsStore;
use crate::io::trainer::TrainerConsentHub;
use crate::io::wrong_case::WrongCaseStore;
use crate::llm::{LlmEndpoint, PersonContextStore};
use crate::rbac::{load_rbac, RbacConfig};
use crate::session::Sessions;
use crate::speech::{build_asr_boost_with_options, AsrBoostOptions, DEFAULT_MAX_TOKENS};
use crate::types::{CustomSentence, HomeGraph, MatchControl, ParseOutcome, ParseResult, PolicyRule, Settings, SpeechBank};
use crate::voice::VoiceRuntime;
use axum::http::StatusCode;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct AppState {
    pub home: HomeStore,
    pub sessions: Arc<Mutex<Sessions>>,
    pub settings: Arc<Mutex<Settings>>,
    pub custom: Arc<Mutex<Vec<CustomSentence>>>,
    pub policies: Arc<Mutex<Vec<PolicyRule>>>,
    pub speech_bank: Arc<Mutex<SpeechBank>>,
    pub match_controls: Arc<Mutex<Vec<MatchControl>>>,
    pub rbac: Arc<parking_lot::RwLock<RbacConfig>>,
    pub journal: ConversationJournal,
    pub bundle: BundleStore,
    pub wrong_cases: WrongCaseStore,
    pub metrics: Arc<MetricsStore>,
    pub result_metrics: Arc<ResultMetricsStore>,
    pub llm_calls: Arc<LlmCallStore>,
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    /// The only writer of `klar_nlu.json` in `data_dir`.
    pub overlay: OverlayStore,
    pub live_sync: Arc<AtomicBool>,
    /// Unix millis of the last successful `POST /api/v2/home`. Zero until the first push.
    pub home_synced_ms: Arc<AtomicU64>,
    /// The home as Home Assistant last pushed it, before the overlays. `None` until the
    /// first push; the registry files are the base until then.
    pub live_base: Arc<Mutex<Option<Arc<HomeGraph>>>>,
    /// Wyoming accept loop is running (set from the Wyoming server task).
    pub wyoming_up: Arc<AtomicBool>,
    pub token: Option<String>,
    pub llm: Arc<Mutex<Option<LlmEndpoint>>>,
    /// Isolated per-detected-person conversation history & KV-slot telemetry.
    pub person_contexts: Arc<PersonContextStore>,
    pub trainer_consent: Arc<TrainerConsentHub>,
    /// CPU slots + deadline for parse (package 3.4).
    pub parse_limiter: ParseLimiter,
    /// Native Klar Voice runtime (Wyoming STT, ReDimNet2 Voice Match, VoxLock v2, Silero VAD).
    pub voice: Arc<VoiceRuntime>,
}

impl AppState {
    pub fn new(loaded: LoadedHome, data_dir: PathBuf, token: Option<String>) -> Self {
        let llm = load_endpoint(&data_dir);
        let home = HomeStore::new(loaded.graph.clone());
        let custom = Arc::new(Mutex::new(loaded.custom));
        let voice = VoiceRuntime::init(&data_dir, None);
        crate::llm::register_models_dir(voice.models.models_dir().to_path_buf());
        crate::llm::set_local_llm_accelerator(voice.settings.get().llm_accelerator);
        voice.stt_trainer.sync_home_vocab(&loaded.graph);
        let boost_home = home.clone();
        let boost_custom = Arc::clone(&custom);
        let boost_voice = Arc::clone(&voice);
        voice.set_asr_boost_provider(Arc::new(move |language: String| {
            let home = boost_home.clone();
            let custom = Arc::clone(&boost_custom);
            let v = Arc::clone(&boost_voice);
            Box::pin(async move {
                let catalog = crate::lang::catalog_for(std::slice::from_ref(&language));
                let snap = home.snapshot().await;
                let cust = custom.lock().await.clone();
                let learned = v.stt_trainer.boost_terms(&language, 32);
                let people: Vec<String> = v.people.list().into_iter().map(|p| p.name).collect();
                let full_cmds = v.settings.get().asr_boost_full_commands;
                let opts =
                    AsrBoostOptions { learned_terms: &learned, people_names: &people, include_places: true, include_commands: full_cmds };
                build_asr_boost_with_options(&snap, &catalog, &cust, &language, DEFAULT_MAX_TOKENS, &opts).prompt
            })
        }));
        let journal =
            ConversationJournal::open_with_retention(&data_dir, loaded.settings.journal_retention_hours, loaded.settings.journal_max_turns);
        let tts_journal = journal.clone();
        voice.ha.set_on_tts_done(Arc::new(move |tts_ms: u64| {
            tts_journal.note_tts_ms(tts_ms);
        }));
        let rbac = Arc::new(parking_lot::RwLock::new(load_rbac(&data_dir)));
        let rbac_for_voice = Arc::clone(&rbac);
        voice.set_group_members_provider(Arc::new(move |group_ids: &[String]| {
            let cfg = rbac_for_voice.read();
            let mut members = Vec::new();
            for g in &cfg.groups {
                if group_ids.iter().any(|wanted| wanted == &g.id || wanted.eq_ignore_ascii_case(&g.name)) {
                    members.extend(g.member_ids.iter().cloned());
                }
            }
            members
        }));
        Self {
            home,
            sessions: Arc::new(Mutex::new(Sessions::default())),
            settings: Arc::new(Mutex::new(loaded.settings)),
            custom,
            policies: Arc::new(Mutex::new(loaded.policies)),
            speech_bank: Arc::new(Mutex::new(loaded.speech_bank)),
            match_controls: Arc::new(Mutex::new(loaded.match_controls)),
            rbac,
            journal,
            bundle: BundleStore::open(&data_dir),
            wrong_cases: WrongCaseStore::open(&data_dir),
            metrics: Arc::new(MetricsStore::default()),
            result_metrics: Arc::new(ResultMetricsStore::default()),
            llm_calls: Arc::new(LlmCallStore::default()),
            config_dir: data_dir.clone(),
            overlay: OverlayStore::open(&data_dir),
            data_dir,
            live_sync: Arc::new(AtomicBool::new(false)),
            home_synced_ms: Arc::new(AtomicU64::new(0)),
            live_base: Arc::new(Mutex::new(None)),
            wyoming_up: Arc::new(AtomicBool::new(false)),
            token,
            llm: Arc::new(Mutex::new(llm)),
            person_contexts: Arc::new(PersonContextStore::new()),
            trainer_consent: TrainerConsentHub::new(),
            parse_limiter: ParseLimiter::new(),
            voice,
        }
    }

    pub async fn record_parse(&self, source: &str, language: Option<&str>, result: &ParseResult) {
        let include_text = self.settings.lock().await.support_bundle_raw_text;
        self.metrics.record(source, language, result, include_text);
        if !self.settings.lock().await.support_bundle {
            return;
        }
        self.bundle.append(entry_from_parse(source, language, result, include_text));
    }

    pub async fn record_outcome(&self, outcome: &ParseOutcome, last_names: Vec<String>) {
        let area = outcome.evidence.iter().find(|item| item.kind == "preferred_area").map(|item| item.value.clone());
        self.result_metrics.record(outcome);
        // The journal is local; raw-text consent gates the bundle and the metrics, not it.
        let mut turn = turn_from_outcome(outcome, last_names, area);
        if let Some(recent) = self.voice.recent_speaker(20.0) {
            turn.speaker_id = recent.speaker.id.clone();
            turn.speaker_name = recent.speaker.name.clone();
            turn.speaker_color = recent.speaker.color.clone();
            turn.speaker_score = recent.speaker.score;
        }
        if matches!(outcome.decision, crate::types::ParseDecision::Execute) {
            let summary = if !outcome.speech.trim().is_empty() {
                format!("{} → {}", outcome.text.trim(), outcome.speech.trim())
            } else {
                outcome.text.trim().to_string()
            };
            self.person_contexts.record_nlu_action(
                turn.speaker_id.as_deref(),
                turn.speaker_name.as_deref(),
                turn.speaker_color.as_deref(),
                Some(&turn.conversation_id),
                &summary,
            );
        }
        self.journal.append(turn);
    }

    pub async fn catalog_for_settings(&self) -> std::sync::Arc<crate::lang::Catalog> {
        crate::lang::bound_catalog(&*self.settings.lock().await)
    }

    pub async fn apply_teach(&self, entity_id: &str, alias: &str) {
        if entity_id.split('.').count() != 2
            || alias.chars().count() < 2
            || alias.chars().count() > 40
            || alias.chars().any(char::is_control)
        {
            return;
        }
        let home = self.home.snapshot().await;
        if !home.entities.iter().any(|entity| entity.entity_id == entity_id) {
            return;
        }
        let saved = self.overlay.update(|overlay| {
            let aliases = overlay.aliases.entry(entity_id.to_string()).or_default();
            if !aliases.iter().any(|existing| existing == alias) {
                aliases.push(alias.to_string());
            }
            overlay.clone()
        });
        let Ok(overlay) = saved.map_err(save_failed) else {
            return;
        };
        self.home
            .edit(|next| {
                apply_overlay(next, &overlay);
                None::<()>
            })
            .await;
    }

    pub async fn apply_areas(&self, rows: &[(String, String)]) {
        if rows.is_empty() {
            return;
        }
        let saved = self.overlay.update(|overlay| {
            for (entity_id, area) in rows {
                overlay.areas.insert(entity_id.clone(), area.clone());
            }
            overlay.clone()
        });
        let Ok(overlay) = saved.map_err(save_failed) else {
            return;
        };
        self.home
            .edit(|next| {
                apply_overlay(next, &overlay);
                None::<()>
            })
            .await;
    }
}

/// A change that did not reach `klar_nlu.json`: log why and answer 500. The caller must not
/// have changed the running state yet.
pub(crate) fn save_failed(err: std::io::Error) -> StatusCode {
    tracing::error!("klar_nlu.json nicht gespeichert: {err}");
    StatusCode::INTERNAL_SERVER_ERROR
}
