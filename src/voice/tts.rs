//! Unified Pure-Rust TTS Inference Engine (`kokoro`, `neutts-mini`, `ming-tts`, `qwentts`)
//! with streaming PCM delivery, in-memory LRU reply cache, and hardware accelerator routing.

use crate::voice::accel::SttAccelerator;
use crate::voice::audio::f32_to_pcm16;
use crate::voice::config::VoiceSettings;
use crate::voice::tts_cache::{CachedPcm, TtsLruCache};
use crate::voice::tts_http::{
    probe_upstream_models, probe_upstream_voices, stream_openai_speech, style_cache_fingerprint, OpenAiTtsRequest,
};
use crate::voice::tts_kokoro::{split_sentences, KokoroOnnxEngine, KOKORO_SAMPLE_RATE};
use crate::voice::tts_piper::{is_picotts_available, synthesize_picotts, PiperOnnxEngine};
use crate::voice::tts_voices::{
    all_engine_capabilities, base64_decode, base64_encode, build_standard_voices, normalize_clone_wav, SavedTtsVoice, StandardVoicePreset,
    TtsEngineCapabilities, TtsVoiceKind, TtsVoiceStore,
};
use parking_lot::Mutex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub const DEFAULT_TTS_SAMPLE_RATE: u32 = 24_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TtsEngineKind {
    #[default]
    Auto,
    Kokoro,
    Piper,
    PicoTts,
    NeuttsMini,
    MingTts,
    QwenTts,
    Supertonic,
    PocketTts,
}

impl TtsEngineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Kokoro => "kokoro",
            Self::Piper => "piper",
            Self::PicoTts => "picotts",
            Self::NeuttsMini => "neutts_mini",
            Self::MingTts => "ming_tts",
            Self::QwenTts => "qwentts",
            Self::Supertonic => "supertonic",
            Self::PocketTts => "pocket_tts",
        }
    }

    pub fn from_str_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "auto" => Some(Self::Auto),
            "kokoro" | "kokoro_onnx" | "kokoro_martin" => Some(Self::Kokoro),
            "piper" | "piper_tts" | "piper_onnx" => Some(Self::Piper),
            "picotts" | "pico" | "pico_tts" | "pico2wave" => Some(Self::PicoTts),
            "neutts_mini" | "neutts" => Some(Self::NeuttsMini),
            "ming_tts" | "mingtts" | "ming3" | "ming3_audio_tts" => Some(Self::MingTts),
            "qwentts" | "qwen_tts" | "qwen3_tts" => Some(Self::QwenTts),
            "supertonic" | "supertonic2" | "supertonic3" | "supertone" => Some(Self::Supertonic),
            "pocket_tts" | "pockettts" | "pocket" => Some(Self::PocketTts),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TtsSynthesisMeta {
    pub engine: String,
    pub model: String,
    pub voice: String,
    pub sample_rate: u32,
    pub ttfb_ms: u64,
    pub total_ms: u64,
    pub audio_ms: u64,
    pub rtf: f32,
    pub cache_hit: bool,
    pub streaming: bool,
}

#[derive(Debug, Clone)]
pub struct TtsAudioChunk {
    pub pcm16: Vec<u8>,
    pub sample_rate: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct TtsVoiceInfo {
    pub id: String,
    pub engine: String,
    pub model: String,
    pub language: String,
    pub streaming: bool,
    pub available: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TtsSynthOptions {
    pub saved_voice_id: Option<String>,
    pub instruct: Option<String>,
    pub reference_audio_base64: Option<String>,
    pub reference_text: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TtsStatusSummary {
    pub active_engine: String,
    pub kokoro_local_available: bool,
    pub kokoro_voices: Vec<String>,
    pub cache_entries: usize,
    pub cache_max_entries: usize,
    pub cache_max_mb: usize,
    pub cache_ttl_s: u64,
    pub cache_bytes: usize,
    pub cache_hit_rate: f32,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub last_ttfb_ms: u64,
    pub last_total_ms: u64,
    pub voices: Vec<TtsVoiceInfo>,
    pub standard_voices: Vec<StandardVoicePreset>,
    pub saved_voices: Vec<SavedTtsVoice>,
    pub capabilities: Vec<TtsEngineCapabilities>,
}

pub struct TtsEngine {
    http: Client,
    pub kokoro: Arc<KokoroOnnxEngine>,
    pub piper: Arc<PiperOnnxEngine>,
    pub voices: Arc<TtsVoiceStore>,
    qwen_registered_voices: Mutex<HashSet<String>>,
    cache: Mutex<TtsLruCache>,
    cache_hits: AtomicU64,
    cache_misses: AtomicU64,
    last_ttfb_ms: AtomicU64,
    last_total_ms: AtomicU64,
}

impl TtsEngine {
    pub fn new(voice_dir: PathBuf, models_dir: PathBuf, threads: usize) -> Self {
        let http = Client::builder()
            .tcp_nodelay(true)
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(8)
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(45))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            http,
            kokoro: Arc::new(KokoroOnnxEngine::new(models_dir.clone(), threads)),
            piper: Arc::new(PiperOnnxEngine::new(models_dir, threads)),
            voices: Arc::new(TtsVoiceStore::load(&voice_dir)),
            qwen_registered_voices: Mutex::new(HashSet::new()),
            cache: Mutex::new(TtsLruCache::new()),
            cache_hits: AtomicU64::new(0),
            cache_misses: AtomicU64::new(0),
            last_ttfb_ms: AtomicU64::new(0),
            last_total_ms: AtomicU64::new(0),
        }
    }

    pub fn clear_cache(&self) {
        self.cache.lock().clear();
        self.kokoro.clear_cache();
        self.piper.clear_cache();
        self.qwen_registered_voices.lock().clear();
    }

    pub fn reconfigure_cache(&self, settings: &VoiceSettings) {
        self.cache.lock().configure(settings.tts_cache_max_entries, settings.tts_cache_max_mb, settings.tts_cache_ttl_s);
    }

    /// Resolve `Auto` to the fastest concrete backend (preferring streaming NeuTTS-Mini when configured,
    /// then local Kokoro ONNX, local Piper ONNX, or offline PicoTTS).
    pub fn resolve_engine(&self, settings: &VoiceSettings, requested: Option<TtsEngineKind>) -> TtsEngineKind {
        let kind = requested.unwrap_or(settings.tts_engine);
        if kind != TtsEngineKind::Auto {
            return kind;
        }
        if !settings.tts_upstream_url.trim().is_empty() {
            return TtsEngineKind::NeuttsMini;
        }
        if self.kokoro.is_available(&settings.tts_kokoro_dir) {
            return TtsEngineKind::Kokoro;
        }
        if self.piper.is_available() {
            return TtsEngineKind::Piper;
        }
        if is_picotts_available() {
            return TtsEngineKind::PicoTts;
        }
        TtsEngineKind::MingTts
    }

    pub fn status(&self, settings: &VoiceSettings) -> TtsStatusSummary {
        self.status_with_server_voices(settings, &[])
    }

    pub fn status_with_server_voices(&self, settings: &VoiceSettings, server_voices: &[(String, String, Vec<String>)]) -> TtsStatusSummary {
        let kokoro_ok = self.kokoro.is_available(&settings.tts_kokoro_dir);
        let kokoro_voices = if kokoro_ok { self.kokoro.available_voices(&settings.tts_kokoro_dir) } else { Vec::new() };
        let piper_voices = self.piper.available_voices();
        let pico_ok = is_picotts_available();
        let standard_voices = build_standard_voices(settings, kokoro_ok, &kokoro_voices, &piper_voices, pico_ok, server_voices);
        let saved_voices = self.voices.list();
        let capabilities = all_engine_capabilities(settings);
        let voices: Vec<TtsVoiceInfo> = standard_voices
            .iter()
            .map(|p| TtsVoiceInfo {
                id: p.id.clone(),
                engine: p.engine.clone(),
                model: p.model.clone(),
                language: p.language.clone(),
                streaming: p.streaming,
                available: p.available,
            })
            .collect();
        let (cache_entries, cache_bytes) = {
            let mut c = self.cache.lock();
            c.configure(settings.tts_cache_max_entries, settings.tts_cache_max_mb, settings.tts_cache_ttl_s);
            (c.len(), c.total_bytes)
        };
        let hits = self.cache_hits.load(Ordering::Relaxed);
        let misses = self.cache_misses.load(Ordering::Relaxed);
        let hit_rate = if hits + misses > 0 { ((hits as f32 / (hits + misses) as f32) * 1000.0).round() / 10.0 } else { 0.0 };
        TtsStatusSummary {
            active_engine: self.resolve_engine(settings, None).as_str().to_string(),
            kokoro_local_available: kokoro_ok,
            kokoro_voices,
            cache_entries,
            cache_max_entries: settings.tts_cache_max_entries,
            cache_max_mb: settings.tts_cache_max_mb,
            cache_ttl_s: settings.tts_cache_ttl_s,
            cache_bytes,
            cache_hit_rate: hit_rate,
            cache_hits: hits,
            cache_misses: misses,
            last_ttfb_ms: self.last_ttfb_ms.load(Ordering::Relaxed),
            last_total_ms: self.last_total_ms.load(Ordering::Relaxed),
            voices,
            standard_voices,
            saved_voices,
            capabilities,
        }
    }

    /// Synthesize text and return `(pcm16_bytes, meta)` — uses instant LRU cache on repeat phrases.
    #[allow(clippy::too_many_arguments)]
    pub async fn synthesize_pcm(
        &self,
        settings: &VoiceSettings,
        text: &str,
        engine_override: Option<TtsEngineKind>,
        model_override: Option<&str>,
        voice_override: Option<&str>,
        language_override: Option<&str>,
        speed_override: Option<f32>,
        accel_override: Option<SttAccelerator>,
        bypass_cache: bool,
    ) -> Result<(Vec<u8>, TtsSynthesisMeta), String> {
        self.synthesize_pcm_with_options(
            settings,
            text,
            engine_override,
            model_override,
            voice_override,
            language_override,
            speed_override,
            accel_override,
            bypass_cache,
            TtsSynthOptions::default(),
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn synthesize_pcm_with_options(
        &self,
        settings: &VoiceSettings,
        text: &str,
        engine_override: Option<TtsEngineKind>,
        model_override: Option<&str>,
        voice_override: Option<&str>,
        language_override: Option<&str>,
        speed_override: Option<f32>,
        accel_override: Option<SttAccelerator>,
        bypass_cache: bool,
        opts: TtsSynthOptions,
    ) -> Result<(Vec<u8>, TtsSynthesisMeta), String> {
        let (tx, mut rx) = mpsc::channel::<TtsAudioChunk>(64);
        let fut = self.synthesize_stream_with_options(
            settings,
            text,
            engine_override,
            model_override,
            voice_override,
            language_override,
            speed_override,
            accel_override,
            bypass_cache,
            opts,
            tx,
        );
        let collect = async {
            let mut all = Vec::with_capacity(48_000);
            while let Some(chunk) = rx.recv().await {
                all.extend_from_slice(&chunk.pcm16);
            }
            all
        };
        let (res, pcm) = tokio::join!(fut, collect);
        let meta = res?;
        Ok((pcm, meta))
    }

    /// True streaming TTS: emits `TtsAudioChunk`s into `tx` as soon as the first PCM bytes arrive.
    #[allow(clippy::too_many_arguments)]
    pub async fn synthesize_stream(
        &self,
        settings: &VoiceSettings,
        text: &str,
        engine_override: Option<TtsEngineKind>,
        model_override: Option<&str>,
        voice_override: Option<&str>,
        language_override: Option<&str>,
        speed_override: Option<f32>,
        accel_override: Option<SttAccelerator>,
        bypass_cache: bool,
        tx: mpsc::Sender<TtsAudioChunk>,
    ) -> Result<TtsSynthesisMeta, String> {
        self.synthesize_stream_with_options(
            settings,
            text,
            engine_override,
            model_override,
            voice_override,
            language_override,
            speed_override,
            accel_override,
            bypass_cache,
            TtsSynthOptions::default(),
            tx,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn synthesize_stream_with_options(
        &self,
        settings: &VoiceSettings,
        text: &str,
        engine_override: Option<TtsEngineKind>,
        model_override: Option<&str>,
        voice_override: Option<&str>,
        language_override: Option<&str>,
        speed_override: Option<f32>,
        accel_override: Option<SttAccelerator>,
        bypass_cache: bool,
        opts: TtsSynthOptions,
        tx: mpsc::Sender<TtsAudioChunk>,
    ) -> Result<TtsSynthesisMeta, String> {
        let cleaned = text.trim();
        if cleaned.is_empty() {
            return Err("TTS input text is empty".to_string());
        }
        let t0 = Instant::now();

        // Resolve saved voice profile if referenced via `opts.saved_voice_id`, `voice_override`, or `settings.tts_voice`.
        let saved_ref =
            opts.saved_voice_id.as_deref().or(voice_override).or(Some(settings.tts_voice.as_str())).and_then(|v| self.voices.get(v));

        let mut resolved_engine = self.resolve_engine(settings, engine_override);
        let mut resolved_speed = speed_override.unwrap_or(settings.tts_speed).clamp(0.5, 2.0);
        let mut resolved_model_override = model_override.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        let mut resolved_voice_override = voice_override.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        let mut instruct = opts.instruct.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let mut ref_audio_b64 = opts.reference_audio_base64.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let mut ref_text = opts.reference_text.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let mut voice_label_override: Option<String> = None;

        if let Some(sv) = saved_ref {
            if engine_override.is_none() {
                resolved_engine = sv.engine;
            }
            if resolved_model_override.is_none() && !sv.model.is_empty() {
                resolved_model_override = Some(sv.model.clone());
            }
            if speed_override.is_none() {
                resolved_speed = sv.speed.clamp(0.5, 2.0);
            }
            voice_label_override = Some(format!("saved:{}", sv.id));
            match sv.kind {
                TtsVoiceKind::Standard => {
                    if let Some(bv) = sv.base_voice.clone() {
                        resolved_voice_override = Some(bv);
                    }
                }
                TtsVoiceKind::Cloned => {
                    if ref_audio_b64.is_none() {
                        ref_audio_b64 = self.voices.load_reference_wav_b64(&sv.id);
                    }
                    if ref_text.is_none() {
                        ref_text = sv.reference_text.clone();
                    }
                }
                TtsVoiceKind::Designed => {
                    if instruct.is_none() {
                        instruct = sv.instruct.clone();
                    }
                    if let Some(bv) = sv.base_voice.clone() {
                        resolved_voice_override = Some(bv);
                    }
                }
            }
        } else if let Some(raw_b64) = ref_audio_b64.take() {
            // Inline preview of a WAV before saving: decode + normalize to 24 kHz mono PCM16 WAV.
            let raw_bytes = base64_decode(&raw_b64)?;
            let (norm_wav, _) = normalize_clone_wav(&raw_bytes)?;
            ref_audio_b64 = Some(base64_encode(&norm_wav));
        }

        let engine = resolved_engine;
        let speed = resolved_speed;
        let language = language_override.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(settings.default_language.as_str());
        let accel = accel_override.unwrap_or(settings.tts_accelerator);

        let (model, voice) =
            resolve_model_and_voice(settings, engine, resolved_model_override.as_deref(), resolved_voice_override.as_deref());
        let display_voice = voice_label_override.clone().unwrap_or_else(|| voice.clone());
        let style_sig = style_cache_fingerprint(instruct.as_deref(), ref_audio_b64.as_deref(), ref_text.as_deref());
        let cache_key = format!("{}|{}|{}|{}|{:.2}|{}|{}", engine.as_str(), model, display_voice, language, speed, style_sig, cleaned);

        if settings.tts_cache_enabled && !bypass_cache {
            let hit = {
                let mut c = self.cache.lock();
                c.configure(settings.tts_cache_max_entries, settings.tts_cache_max_mb, settings.tts_cache_ttl_s);
                c.get(&cache_key)
            };
            if let Some((pcm16, sr, eng, mdl)) = hit {
                self.cache_hits.fetch_add(1, Ordering::Relaxed);
                let ttfb_ms = t0.elapsed().as_millis() as u64;
                for slice in pcm16.chunks(8192) {
                    if tx.send(TtsAudioChunk { pcm16: slice.to_vec(), sample_rate: sr }).await.is_err() {
                        break;
                    }
                }
                let total_ms = t0.elapsed().as_millis() as u64;
                let audio_ms = pcm16_duration_ms(pcm16.len(), sr);
                self.last_ttfb_ms.store(ttfb_ms, Ordering::Relaxed);
                self.last_total_ms.store(total_ms, Ordering::Relaxed);
                return Ok(TtsSynthesisMeta {
                    engine: eng,
                    model: mdl,
                    voice: display_voice,
                    sample_rate: sr,
                    ttfb_ms,
                    total_ms,
                    audio_ms,
                    rtf: compute_rtf(total_ms, audio_ms),
                    cache_hit: true,
                    streaming: true,
                });
            }
        }
        self.cache_misses.fetch_add(1, Ordering::Relaxed);

        let mut acc_pcm = Vec::with_capacity(48_000);
        let mut ttfb_ms: Option<u64> = None;
        let sample_rate: u32;
        let streaming: bool;

        match engine {
            TtsEngineKind::Kokoro => {
                sample_rate = KOKORO_SAMPLE_RATE;
                streaming = true;
                let sentences = split_sentences(cleaned);
                let kokoro = Arc::clone(&self.kokoro);
                let custom_dir = settings.tts_kokoro_dir.clone();
                let pause_bytes = vec![0u8; ((KOKORO_SAMPLE_RATE as f32 * 0.14) as usize) * 2];

                // Concurrently pre-phonemize all sentences in parallel so espeak-ng never serializes across multi-sentence replies.
                if sentences.len() > 1 {
                    let mut g2p_handles = Vec::with_capacity(sentences.len());
                    for s in &sentences {
                        let k = Arc::clone(&kokoro);
                        let s_owned = s.clone();
                        let l_owned = language.to_string();
                        g2p_handles.push(tokio::task::spawn_blocking(move || k.phonemize_cached(&s_owned, &l_owned)));
                    }
                    for h in g2p_handles {
                        let _ = h.await;
                    }
                }

                // Pipeline sentence synthesis concurrently with PCM chunk streaming: start sentence i+1 while sentence i flushes!
                let mut next_synth = sentences.first().map(|s| {
                    let k = Arc::clone(&kokoro);
                    let s_owned = s.clone();
                    let v = voice.clone();
                    let l = language.to_string();
                    let cd = custom_dir.clone();
                    tokio::task::spawn_blocking(move || k.synthesize_sentence(&s_owned, &v, speed, &l, accel, &cd))
                });
                for idx in 0..sentences.len() {
                    let current = next_synth.take();
                    if let Some(next_s) = sentences.get(idx + 1) {
                        let k = Arc::clone(&kokoro);
                        let s_owned = next_s.clone();
                        let v = voice.clone();
                        let l = language.to_string();
                        let cd = custom_dir.clone();
                        next_synth = Some(tokio::task::spawn_blocking(move || k.synthesize_sentence(&s_owned, &v, speed, &l, accel, &cd)));
                    }
                    let Some(handle) = current else {
                        break;
                    };
                    let samples = handle.await.map_err(|e| format!("kokoro join error: {e}"))??;
                    if !samples.is_empty() {
                        let pcm = f32_to_pcm16(&samples);
                        if ttfb_ms.is_none() {
                            ttfb_ms = Some(t0.elapsed().as_millis() as u64);
                        }
                        acc_pcm.extend_from_slice(&pcm);
                        for slice in pcm.chunks(8192) {
                            let _ = tx.send(TtsAudioChunk { pcm16: slice.to_vec(), sample_rate }).await;
                        }
                        if idx + 1 < sentences.len() {
                            acc_pcm.extend_from_slice(&pause_bytes);
                            let _ = tx.send(TtsAudioChunk { pcm16: pause_bytes.clone(), sample_rate }).await;
                        }
                    }
                }
            }
            TtsEngineKind::Piper => {
                streaming = true;
                let sentences = split_sentences(cleaned);
                let piper = Arc::clone(&self.piper);
                let mut resolved_sr = 22_050u32;
                for (idx, sent) in sentences.iter().enumerate() {
                    let p = Arc::clone(&piper);
                    let s_owned = sent.clone();
                    let v = voice.clone();
                    let l = language.to_string();
                    let (pcm, sr) = tokio::task::spawn_blocking(move || p.synthesize(&s_owned, &v, speed, &l, accel))
                        .await
                        .map_err(|e| format!("piper join error: {e}"))??;
                    resolved_sr = sr;
                    if !pcm.is_empty() {
                        if ttfb_ms.is_none() {
                            ttfb_ms = Some(t0.elapsed().as_millis() as u64);
                        }
                        acc_pcm.extend_from_slice(&pcm);
                        for slice in pcm.chunks(8192) {
                            let _ = tx.send(TtsAudioChunk { pcm16: slice.to_vec(), sample_rate: sr }).await;
                        }
                        if idx + 1 < sentences.len() {
                            let pause = vec![0u8; ((sr as f32 * 0.12) as usize) * 2];
                            acc_pcm.extend_from_slice(&pause);
                            let _ = tx.send(TtsAudioChunk { pcm16: pause, sample_rate: sr }).await;
                        }
                    }
                }
                sample_rate = resolved_sr;
            }
            TtsEngineKind::PicoTts => {
                streaming = false;
                let text_owned = cleaned.to_string();
                let lang_owned = language.to_string();
                let voice_owned = voice.clone();
                let (pcm, sr) = tokio::task::spawn_blocking(move || synthesize_picotts(&text_owned, &lang_owned, &voice_owned))
                    .await
                    .map_err(|e| format!("picotts join error: {e}"))??;
                sample_rate = sr;
                if !pcm.is_empty() {
                    ttfb_ms = Some(t0.elapsed().as_millis() as u64);
                    acc_pcm.extend_from_slice(&pcm);
                    for slice in pcm.chunks(8192) {
                        let _ = tx.send(TtsAudioChunk { pcm16: slice.to_vec(), sample_rate: sr }).await;
                    }
                }
            }
            TtsEngineKind::NeuttsMini
            | TtsEngineKind::MingTts
            | TtsEngineKind::QwenTts
            | TtsEngineKind::Supertonic
            | TtsEngineKind::PocketTts
            | TtsEngineKind::Auto => {
                let is_dedicated_qwen = engine == TtsEngineKind::QwenTts && !settings.tts_qwen_url.trim().is_empty();
                let base_url = if is_dedicated_qwen {
                    settings.tts_qwen_url.trim().trim_end_matches('/')
                } else {
                    settings.tts_upstream_url.trim().trim_end_matches('/')
                };
                if base_url.is_empty() {
                    return Err(format!("TTS endpoint URL not configured for {}", engine.as_str()));
                }
                let use_stream = settings.tts_streaming && !model.contains("ming3-audio");
                streaming = use_stream;
                let (sr, first_ms) = stream_openai_speech(
                    &self.http,
                    &self.qwen_registered_voices,
                    OpenAiTtsRequest {
                        base_url,
                        api_key: &settings.tts_api_key,
                        engine,
                        is_dedicated_qwen,
                        model: &model,
                        voice: &voice,
                        input: cleaned,
                        language,
                        speed,
                        stream: use_stream,
                        instruct: instruct.as_deref(),
                        ref_audio_b64: ref_audio_b64.as_deref(),
                        ref_text: ref_text.as_deref(),
                        saved_label: voice_label_override.as_deref(),
                    },
                    &tx,
                    &mut acc_pcm,
                    t0,
                )
                .await?;
                sample_rate = sr;
                ttfb_ms = first_ms;
            }
        }

        if acc_pcm.is_empty() {
            return Err(format!("TTS engine '{}' produced 0 bytes of audio", engine.as_str()));
        }
        if settings.tts_cache_enabled && !bypass_cache && acc_pcm.len() <= 2 * 1024 * 1024 {
            let mut c = self.cache.lock();
            c.configure(settings.tts_cache_max_entries, settings.tts_cache_max_mb, settings.tts_cache_ttl_s);
            c.insert(
                cache_key,
                CachedPcm {
                    pcm16: acc_pcm.clone(),
                    sample_rate,
                    engine: engine.as_str().to_string(),
                    model: model.clone(),
                    inserted_at: Instant::now(),
                },
            );
        }
        let total_ms = t0.elapsed().as_millis() as u64;
        let first_ms = ttfb_ms.unwrap_or(total_ms);
        let audio_ms = pcm16_duration_ms(acc_pcm.len(), sample_rate);
        self.last_ttfb_ms.store(first_ms, Ordering::Relaxed);
        self.last_total_ms.store(total_ms, Ordering::Relaxed);
        Ok(TtsSynthesisMeta {
            engine: engine.as_str().to_string(),
            model,
            voice: display_voice,
            sample_rate,
            ttfb_ms: first_ms,
            total_ms,
            audio_ms,
            rtf: compute_rtf(total_ms, audio_ms),
            cache_hit: false,
            streaming,
        })
    }

    /// Probe available models from the configured OpenAI/audio.cpp server (`GET /v1/models`).
    pub async fn probe_upstream_models(&self, base_url: &str) -> Vec<String> {
        probe_upstream_models(&self.http, base_url).await
    }

    /// Probe built-in and server-configured voices (`GET /v1/audio/voices?model=<id>`).
    pub async fn probe_upstream_voices(&self, base_url: &str, model: Option<&str>) -> Vec<String> {
        probe_upstream_voices(&self.http, base_url, model).await
    }

    /// Background warm-up of frequent short confirmation replies into the LRU cache (<1 ms hit).
    pub async fn prewarm_common_phrases(&self, settings: &VoiceSettings, language: &str) -> usize {
        if !settings.tts_cache_enabled {
            return 0;
        }
        let lang = if language.trim().is_empty() { settings.default_language.as_str() } else { language };
        let phrases: &[&str] = if lang.to_ascii_lowercase().starts_with("de") {
            &["Erledigt.", "Das habe ich nicht verstanden.", "Wohnzimmer Licht ist an.", "Wohnzimmer Licht ist aus."]
        } else {
            &["Done.", "I didn't catch that.", "Living room light is on.", "Living room light is off."]
        };
        let mut warmed = 0usize;
        for &phrase in phrases {
            if self.synthesize_pcm(settings, phrase, None, None, None, Some(lang), None, None, false).await.is_ok() {
                warmed += 1;
            }
        }
        warmed
    }
}

fn resolve_model_and_voice(
    settings: &VoiceSettings,
    engine: TtsEngineKind,
    model_override: Option<&str>,
    voice_override: Option<&str>,
) -> (String, String) {
    let default_model = match engine {
        TtsEngineKind::Kokoro => "kokoro-82m-onnx",
        TtsEngineKind::Piper => "piper-de-thorsten",
        TtsEngineKind::PicoTts => "picotts-svox",
        TtsEngineKind::NeuttsMini => "neutts-mini",
        TtsEngineKind::MingTts => "ming-tts",
        TtsEngineKind::QwenTts => settings.tts_qwen_model.as_str(),
        TtsEngineKind::Supertonic => "supertonic",
        TtsEngineKind::PocketTts => "pocket-tts",
        TtsEngineKind::Auto => settings.tts_model.as_str(),
    };
    let default_voice = match engine {
        TtsEngineKind::Kokoro => "martin",
        TtsEngineKind::Piper => "piper-de-thorsten",
        TtsEngineKind::PicoTts => "de-DE",
        TtsEngineKind::NeuttsMini => "felix",
        TtsEngineKind::MingTts => "lena",
        TtsEngineKind::QwenTts => "Serena",
        TtsEngineKind::Supertonic => "F1",
        TtsEngineKind::PocketTts => "default",
        TtsEngineKind::Auto => settings.tts_voice.as_str(),
    };
    let model = model_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            if engine == settings.tts_engine && !settings.tts_model.trim().is_empty() {
                Some(settings.tts_model.as_str())
            } else {
                None
            }
        })
        .unwrap_or(default_model)
        .to_string();
    let voice = voice_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            if engine == settings.tts_engine && !settings.tts_voice.trim().is_empty() {
                Some(settings.tts_voice.as_str())
            } else {
                None
            }
        })
        .unwrap_or(default_voice)
        .to_string();
    (model, voice)
}

/// Encode 16-bit mono PCM bytes into a standard RIFF/WAV file.
pub fn pcm16_to_wav(pcm16: &[u8], sample_rate: u32) -> Vec<u8> {
    pcm16_to_wav_channels(pcm16, sample_rate, 1)
}

/// Encode 16-bit PCM bytes (mono or stereo) into a standard RIFF/WAV file.
pub fn pcm16_to_wav_channels(pcm16: &[u8], sample_rate: u32, channels: u16) -> Vec<u8> {
    let ch = channels.clamp(1, 2);
    let data_len = pcm16.len() as u32;
    let byte_rate = sample_rate.saturating_mul(ch as u32).saturating_mul(2);
    let block_align = ch * 2;
    let mut out = Vec::with_capacity(44 + pcm16.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32.saturating_add(data_len)).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm16);
    out
}

/// Build a 44-byte streaming RIFF/WAV header with unknown length (`0xFFFFFFFF`),
/// accepted natively by Home Assistant Assist satellites, ESPHome/Tater Sat1, and FFmpeg.
pub fn streaming_wav_header(sample_rate: u32, channels: u16) -> [u8; 44] {
    let ch = channels.clamp(1, 2);
    let byte_rate = sample_rate.saturating_mul(ch as u32).saturating_mul(2);
    let block_align = ch * 2;
    let mut hdr = [0u8; 44];
    hdr[0..4].copy_from_slice(b"RIFF");
    hdr[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    hdr[8..12].copy_from_slice(b"WAVE");
    hdr[12..16].copy_from_slice(b"fmt ");
    hdr[16..20].copy_from_slice(&16u32.to_le_bytes());
    hdr[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    hdr[22..24].copy_from_slice(&ch.to_le_bytes());
    hdr[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    hdr[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    hdr[32..34].copy_from_slice(&block_align.to_le_bytes());
    hdr[34..36].copy_from_slice(&16u16.to_le_bytes());
    hdr[36..40].copy_from_slice(b"data");
    hdr[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
    hdr
}

/// Fast pure-Rust linear resampling + mono/stereo expansion for streaming 16-bit PCM (<0.05 ms/chunk),
/// eliminating FFmpeg transcoding overhead on Home Assistant hosts (e.g. Raspberry Pi 4).
pub fn pcm16_resample_channels(pcm16: &[u8], in_sr: u32, out_sr: u32, out_channels: u16) -> Vec<u8> {
    let ch = out_channels.clamp(1, 2);
    if pcm16.len() < 2 || in_sr == 0 || out_sr == 0 {
        return Vec::new();
    }
    if in_sr == out_sr && ch == 1 {
        return pcm16.to_vec();
    }
    let in_samples: Vec<i16> = pcm16.as_chunks::<2>().0.iter().map(|&b| i16::from_le_bytes(b)).collect();
    if in_samples.is_empty() {
        return Vec::new();
    }
    let mono_out: Vec<i16> = if in_sr == out_sr {
        in_samples
    } else {
        let out_len = (((in_samples.len() as u64) * (out_sr as u64)) / (in_sr as u64)).max(1) as usize;
        let ratio = in_sr as f64 / out_sr as f64;
        let last = in_samples.len() - 1;
        let mut res = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let pos = i as f64 * ratio;
            let idx = (pos as usize).min(last);
            let frac = pos - idx as f64;
            let s0 = in_samples[idx] as f64;
            let s1 = in_samples[(idx + 1).min(last)] as f64;
            let interp = (s0 + (s1 - s0) * frac).round().clamp(i16::MIN as f64, i16::MAX as f64) as i16;
            res.push(interp);
        }
        res
    };
    let mut out = Vec::with_capacity(mono_out.len() * 2 * ch as usize);
    for s in mono_out {
        let le = s.to_le_bytes();
        out.extend_from_slice(&le);
        if ch == 2 {
            out.extend_from_slice(&le);
        }
    }
    out
}

fn pcm16_duration_ms(pcm_bytes: usize, sample_rate: u32) -> u64 {
    if sample_rate == 0 {
        return 0;
    }
    ((pcm_bytes as u64 / 2) * 1000) / sample_rate as u64
}

fn compute_rtf(total_ms: u64, audio_ms: u64) -> f32 {
    if audio_ms == 0 {
        return 0.0;
    }
    ((total_ms as f32 / audio_ms as f32) * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_wav_header_and_resampler_produce_exact_16khz_pcm() {
        let hdr = streaming_wav_header(16_000, 1);
        assert_eq!(&hdr[0..4], b"RIFF");
        assert_eq!(&hdr[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]), u32::MAX);
        assert_eq!(u32::from_le_bytes([hdr[24], hdr[25], hdr[26], hdr[27]]), 16_000);

        // 240 samples @ 24 kHz (10 ms) -> 160 samples @ 16 kHz (320 bytes mono, 640 bytes stereo)
        let mut src = Vec::with_capacity(480);
        for i in 0..240i16 {
            src.extend_from_slice(&(i.saturating_mul(100)).to_le_bytes());
        }
        let mono = pcm16_resample_channels(&src, 24_000, 16_000, 1);
        assert_eq!(mono.len(), 320);
        let stereo = pcm16_resample_channels(&src, 24_000, 16_000, 2);
        assert_eq!(stereo.len(), 640);
    }
}
