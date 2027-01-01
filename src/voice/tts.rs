//! Unified Pure-Rust TTS Inference Engine (`kokoro`, `neutts-mini`, `ming-tts`, `qwentts`)
//! with streaming PCM delivery, in-memory LRU reply cache, and hardware accelerator routing.

use crate::voice::accel::SttAccelerator;
use crate::voice::audio::f32_to_pcm16;
use crate::voice::config::VoiceSettings;
use crate::voice::tts_kokoro::{split_sentences, KokoroOnnxEngine, KOKORO_SAMPLE_RATE};
use futures_util::StreamExt;
use parking_lot::Mutex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub const DEFAULT_TTS_SAMPLE_RATE: u32 = 24_000;
const LRU_CACHE_CAPACITY: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TtsEngineKind {
    #[default]
    Auto,
    Kokoro,
    NeuttsMini,
    MingTts,
    QwenTts,
}

impl TtsEngineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Kokoro => "kokoro",
            Self::NeuttsMini => "neutts_mini",
            Self::MingTts => "ming_tts",
            Self::QwenTts => "qwentts",
        }
    }

    pub fn from_str_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "auto" => Some(Self::Auto),
            "kokoro" | "kokoro_onnx" | "kokoro_martin" => Some(Self::Kokoro),
            "neutts_mini" | "neutts" => Some(Self::NeuttsMini),
            "ming_tts" | "mingtts" | "ming3" | "ming3_audio_tts" => Some(Self::MingTts),
            "qwentts" | "qwen_tts" | "qwen3_tts" => Some(Self::QwenTts),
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

#[derive(Debug, Clone, Serialize)]
pub struct TtsStatusSummary {
    pub active_engine: String,
    pub kokoro_local_available: bool,
    pub kokoro_voices: Vec<String>,
    pub cache_entries: usize,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub last_ttfb_ms: u64,
    pub last_total_ms: u64,
    pub voices: Vec<TtsVoiceInfo>,
}

struct CachedPcm {
    pcm16: Vec<u8>,
    sample_rate: u32,
    engine: String,
    model: String,
}

struct TtsLruCache {
    map: HashMap<String, CachedPcm>,
    order: VecDeque<String>,
}

impl TtsLruCache {
    fn new() -> Self {
        Self { map: HashMap::new(), order: VecDeque::new() }
    }

    fn get(&mut self, key: &str) -> Option<(Vec<u8>, u32, String, String)> {
        let entry = self.map.get(key)?;
        let out = (entry.pcm16.clone(), entry.sample_rate, entry.engine.clone(), entry.model.clone());
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
        Some(out)
    }

    fn insert(&mut self, key: String, val: CachedPcm) {
        if self.map.contains_key(&key) {
            if let Some(pos) = self.order.iter().position(|k| k == &key) {
                self.order.remove(pos);
            }
        } else if self.map.len() >= LRU_CACHE_CAPACITY {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, val);
    }

    fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
    }

    fn len(&self) -> usize {
        self.map.len()
    }
}

pub struct TtsEngine {
    http: Client,
    pub kokoro: Arc<KokoroOnnxEngine>,
    cache: Mutex<TtsLruCache>,
    cache_hits: AtomicU64,
    cache_misses: AtomicU64,
    last_ttfb_ms: AtomicU64,
    last_total_ms: AtomicU64,
}

impl TtsEngine {
    pub fn new(models_dir: PathBuf, threads: usize) -> Self {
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
            kokoro: Arc::new(KokoroOnnxEngine::new(models_dir, threads)),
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
    }

    /// Resolve `Auto` to the fastest concrete backend (preferring streaming NeuTTS-Mini/MingTTS when configured, or local Kokoro ONNX).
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
        TtsEngineKind::MingTts
    }

    pub fn status(&self, settings: &VoiceSettings) -> TtsStatusSummary {
        let kokoro_ok = self.kokoro.is_available(&settings.tts_kokoro_dir);
        let kokoro_voices = if kokoro_ok { self.kokoro.available_voices(&settings.tts_kokoro_dir) } else { Vec::new() };
        let has_upstream = !settings.tts_upstream_url.trim().is_empty();
        let has_qwen = !settings.tts_qwen_url.trim().is_empty() || has_upstream;

        let mut voices = vec![
            TtsVoiceInfo {
                id: "felix".into(),
                engine: "neutts_mini".into(),
                model: "neutts-mini".into(),
                language: "de".into(),
                streaming: true,
                available: has_upstream,
            },
            TtsVoiceInfo {
                id: "amelia".into(),
                engine: "neutts_mini".into(),
                model: "neutts-mini".into(),
                language: "de".into(),
                streaming: true,
                available: has_upstream,
            },
            TtsVoiceInfo {
                id: "lena".into(),
                engine: "ming_tts".into(),
                model: "ming-tts".into(),
                language: "de".into(),
                streaming: true,
                available: has_upstream,
            },
            TtsVoiceInfo {
                id: "US_James".into(),
                engine: "ming_tts".into(),
                model: "ming3-audio-tts".into(),
                language: "en".into(),
                streaming: false,
                available: has_upstream,
            },
            TtsVoiceInfo {
                id: "qwen_default".into(),
                engine: "qwentts".into(),
                model: settings.tts_qwen_model.clone(),
                language: "de".into(),
                streaming: true,
                available: has_qwen,
            },
        ];
        if kokoro_ok {
            for kv in &kokoro_voices {
                voices.push(TtsVoiceInfo {
                    id: kv.clone(),
                    engine: "kokoro".into(),
                    model: "kokoro-82m-onnx".into(),
                    language: "de".into(),
                    streaming: true,
                    available: true,
                });
            }
        }
        TtsStatusSummary {
            active_engine: self.resolve_engine(settings, None).as_str().to_string(),
            kokoro_local_available: kokoro_ok,
            kokoro_voices,
            cache_entries: self.cache.lock().len(),
            cache_hits: self.cache_hits.load(Ordering::Relaxed),
            cache_misses: self.cache_misses.load(Ordering::Relaxed),
            last_ttfb_ms: self.last_ttfb_ms.load(Ordering::Relaxed),
            last_total_ms: self.last_total_ms.load(Ordering::Relaxed),
            voices,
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
        let (tx, mut rx) = mpsc::channel::<TtsAudioChunk>(64);
        let fut = self.synthesize_stream(
            settings,
            text,
            engine_override,
            model_override,
            voice_override,
            language_override,
            speed_override,
            accel_override,
            bypass_cache,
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
        let cleaned = text.trim();
        if cleaned.is_empty() {
            return Err("TTS input text is empty".to_string());
        }
        let t0 = Instant::now();
        let engine = self.resolve_engine(settings, engine_override);
        let language = language_override.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(settings.default_language.as_str());
        let speed = speed_override.unwrap_or(settings.tts_speed).clamp(0.5, 2.0);
        let accel = accel_override.unwrap_or(settings.tts_accelerator);

        let (model, voice) = resolve_model_and_voice(settings, engine, model_override, voice_override);
        let cache_key = format!("{}|{}|{}|{}|{:.2}|{}", engine.as_str(), model, voice, language, speed, cleaned);

        if settings.tts_cache_enabled && !bypass_cache {
            let hit = self.cache.lock().get(&cache_key);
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
                    voice,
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
            TtsEngineKind::NeuttsMini | TtsEngineKind::MingTts | TtsEngineKind::QwenTts | TtsEngineKind::Auto => {
                let base_url = if engine == TtsEngineKind::QwenTts && !settings.tts_qwen_url.trim().is_empty() {
                    settings.tts_qwen_url.trim().trim_end_matches('/')
                } else {
                    settings.tts_upstream_url.trim().trim_end_matches('/')
                };
                if base_url.is_empty() {
                    return Err(format!("TTS endpoint URL not configured for {}", engine.as_str()));
                }
                let use_stream = settings.tts_streaming && !model.contains("ming3-audio");
                streaming = use_stream;
                let (sr, first_ms) = self
                    .stream_openai_speech(
                        base_url,
                        &settings.tts_api_key,
                        &model,
                        &voice,
                        cleaned,
                        language,
                        speed,
                        use_stream,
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
            self.cache.lock().insert(
                cache_key,
                CachedPcm { pcm16: acc_pcm.clone(), sample_rate, engine: engine.as_str().to_string(), model: model.clone() },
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
            voice,
            sample_rate,
            ttfb_ms: first_ms,
            total_ms,
            audio_ms,
            rtf: compute_rtf(total_ms, audio_ms),
            cache_hit: false,
            streaming,
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn stream_openai_speech(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
        voice: &str,
        input: &str,
        language: &str,
        speed: f32,
        stream: bool,
        tx: &mpsc::Sender<TtsAudioChunk>,
        acc_pcm: &mut Vec<u8>,
        t0: Instant,
    ) -> Result<(u32, Option<u64>), String> {
        let url = if base_url.ends_with("/audio/speech") { base_url.to_string() } else { format!("{base_url}/audio/speech") };
        let fmt = if stream { "pcm" } else { "wav" };
        let mut body = json!({
            "model": model,
            "input": input,
            "voice": voice,
            "language": language,
            "response_format": fmt,
            "stream": stream,
        });
        // Some local servers (e.g. audio.cpp NeuTTS-Mini / MingTTS) reject the optional `speed` field with HTTP 400.
        if (speed - 1.0).abs() > 0.01 && !model.contains("neutts") && !model.contains("ming") {
            body["speed"] = json!(speed);
        }
        let mut req = self.http.post(&url).json(&body);
        if !api_key.trim().is_empty() {
            req = req.bearer_auth(api_key.trim());
        }
        let mut resp = req.send().await.map_err(|e| format!("TTS HTTP request to {url} failed: {e}"))?;
        if resp.status().as_u16() == 400 && body.get("speed").is_some() {
            body.as_object_mut().map(|m| m.remove("speed"));
            let mut retry = self.http.post(&url).json(&body);
            if !api_key.trim().is_empty() {
                retry = retry.bearer_auth(api_key.trim());
            }
            resp = retry.send().await.map_err(|e| format!("TTS HTTP retry to {url} failed: {e}"))?;
        }
        if !resp.status().is_success() {
            let status = resp.status();
            let err = resp.text().await.unwrap_or_default();
            return Err(format!("TTS HTTP {status} from {url}: {err}"));
        }

        let mut sr = DEFAULT_TTS_SAMPLE_RATE;
        if let Some(h) = resp.headers().get("x-sample-rate").and_then(|v| v.to_str().ok()).and_then(|s| s.parse::<u32>().ok()) {
            sr = h;
        }
        let mut ttfb_ms: Option<u64> = None;

        if stream {
            let mut body_stream = resp.bytes_stream();
            let mut pending_byte: Option<u8> = None;
            let mut first_chunk = true;
            while let Some(item) = body_stream.next().await {
                let bytes = item.map_err(|e| format!("TTS stream error: {e}"))?;
                if bytes.is_empty() {
                    continue;
                }
                let mut slice = bytes.as_ref();
                // Strip RIFF/WAV header if server returned WAV despite response_format=pcm.
                if first_chunk {
                    first_chunk = false;
                    if let Some((wav_sr, offset)) = detect_wav_header(slice) {
                        sr = wav_sr;
                        slice = &slice[offset..];
                    }
                }
                if slice.is_empty() {
                    continue;
                }
                let mut aligned = Vec::with_capacity(slice.len() + 1);
                if let Some(b) = pending_byte.take() {
                    aligned.push(b);
                }
                aligned.extend_from_slice(slice);
                if aligned.len() % 2 == 1 {
                    pending_byte = aligned.pop();
                }
                if !aligned.is_empty() {
                    if ttfb_ms.is_none() {
                        ttfb_ms = Some(t0.elapsed().as_millis() as u64);
                    }
                    acc_pcm.extend_from_slice(&aligned);
                    let _ = tx.send(TtsAudioChunk { pcm16: aligned, sample_rate: sr }).await;
                }
            }
            return Ok((sr, ttfb_ms));
        }

        let raw = resp.bytes().await.map_err(|e| format!("TTS response body read failed: {e}"))?;
        let pcm_slice = if let Some((wav_sr, offset)) = detect_wav_header(&raw) {
            sr = wav_sr;
            &raw[offset..]
        } else {
            &raw[..]
        };
        let even_len = pcm_slice.len() - (pcm_slice.len() % 2);
        if even_len > 0 {
            ttfb_ms = Some(t0.elapsed().as_millis() as u64);
            acc_pcm.extend_from_slice(&pcm_slice[..even_len]);
            for chunk in pcm_slice[..even_len].chunks(8192) {
                let _ = tx.send(TtsAudioChunk { pcm16: chunk.to_vec(), sample_rate: sr }).await;
            }
        }
        Ok((sr, ttfb_ms))
    }

    /// Probe available models from the configured OpenAI/audio.cpp server (`GET /v1/models`).
    pub async fn probe_upstream_models(&self, base_url: &str) -> Vec<String> {
        let base = base_url.trim().trim_end_matches('/');
        if base.is_empty() {
            return Vec::new();
        }
        let Ok(resp) = self.http.get(format!("{base}/models")).timeout(Duration::from_secs(3)).send().await else {
            return Vec::new();
        };
        let Ok(v) = resp.json::<Value>().await else {
            return Vec::new();
        };
        v.get("data")
            .and_then(|d| d.as_array())
            .map(|arr| arr.iter().filter_map(|m| m.get("id").and_then(|x| x.as_str()).map(String::from)).collect())
            .unwrap_or_default()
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
        TtsEngineKind::NeuttsMini => "neutts-mini",
        TtsEngineKind::MingTts => "ming-tts",
        TtsEngineKind::QwenTts => settings.tts_qwen_model.as_str(),
        TtsEngineKind::Auto => settings.tts_model.as_str(),
    };
    let default_voice = match engine {
        TtsEngineKind::Kokoro => "martin",
        TtsEngineKind::NeuttsMini => "felix",
        TtsEngineKind::MingTts => "lena",
        TtsEngineKind::QwenTts => "qwen_default",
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
    let data_len = pcm16.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm16.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32.saturating_add(data_len)).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm16);
    out
}

fn detect_wav_header(buf: &[u8]) -> Option<(u32, usize)> {
    if buf.len() < 44 || &buf[0..4] != b"RIFF" || &buf[8..12] != b"WAVE" {
        return None;
    }
    let sr = u32::from_le_bytes([buf[24], buf[25], buf[26], buf[27]]).clamp(8_000, 48_000);
    // Locate "data" chunk cleanly (some writers append LIST/INFO chunks before data).
    let mut pos = 12usize;
    while pos + 8 <= buf.len() {
        let id = &buf[pos..pos + 4];
        let size = u32::from_le_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize;
        if id == b"data" {
            return Some((sr, pos + 8));
        }
        pos = pos.saturating_add(8).saturating_add(size);
    }
    Some((sr, 44))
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
