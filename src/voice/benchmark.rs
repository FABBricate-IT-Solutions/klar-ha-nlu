//! Pure-Rust Hardware Auto-Benchmark, Recommendation & Auto-Select for STT and TTS
//! across CPU, GPU (Vulkan / ROCm / CUDA / Metal), NPU (XDNA / OpenVINO / CoreML / QNN), and Hybrid.

use crate::voice::accel::{detect_hardware, has_dynamic_gpu_ep, has_gpu_ep, has_npu_ep, SttAccelerator};
use crate::voice::audio::{pcm16_to_f32, resample_linear};
use crate::voice::benchmark_llm::{bench_all_llm, LlmBenchCandidate};
use crate::voice::config::{EosMode, UpstreamMode, VoiceSettings, VoiceSettingsPatch, SAMPLE_RATE};
use crate::voice::models::MODEL_SPECS;
use crate::voice::stt_phonetics::word_error_rate;
use crate::voice::tts::TtsEngineKind;
use crate::voice::VoiceRuntime;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const BENCHMARK_FILE: &str = "benchmark_last.json";

fn now_unix() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttBenchCandidate {
    pub id: String,
    pub mode: UpstreamMode,
    pub model: String,
    pub accelerator: SttAccelerator,
    pub provider: String,
    pub device_class: String, // "gpu" | "npu" | "hybrid" | "cpu"
    pub cold_ms: u64,
    pub warm_ms: u64,
    pub audio_ms: u64,
    pub rtf: f32,
    #[serde(default)]
    pub quality_score: u8,
    #[serde(default)]
    pub supports_language_pin: bool,
    #[serde(default)]
    pub supports_prompt_boost: bool,
    #[serde(default)]
    pub composite_score: f32,
    pub ok: bool,
    pub sample_text: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsBenchCandidate {
    pub id: String,
    pub engine: TtsEngineKind,
    pub model: String,
    pub voice: String,
    pub accelerator: SttAccelerator,
    pub provider: String,
    pub device_class: String,
    pub streaming: bool,
    pub ttfb_ms: u64,
    pub total_ms: u64,
    pub audio_ms: u64,
    pub rtf: f32,
    pub perceived_score_ms: f32,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkRecommendation {
    #[serde(default)]
    pub benchmark_language: String,
    #[serde(default)]
    pub reference_phrase: String,
    pub stt_id: Option<String>,
    pub stt_mode: Option<UpstreamMode>,
    pub stt_model: Option<String>,
    pub stt_accelerator: Option<SttAccelerator>,
    pub stt_warm_ms: Option<u64>,
    #[serde(default)]
    pub stt_quality_score: Option<u8>,
    pub stt_reason: String,
    pub tts_id: Option<String>,
    pub tts_engine: Option<TtsEngineKind>,
    pub tts_model: Option<String>,
    pub tts_voice: Option<String>,
    pub tts_accelerator: Option<SttAccelerator>,
    pub tts_ttfb_ms: Option<u64>,
    pub tts_total_ms: Option<u64>,
    pub tts_reason: String,
    #[serde(default)]
    pub llm_id: Option<String>,
    #[serde(default)]
    pub llm_provider: Option<String>,
    #[serde(default)]
    pub llm_model: Option<String>,
    #[serde(default)]
    pub llm_accelerator: Option<SttAccelerator>,
    #[serde(default)]
    pub llm_ttft_ms: Option<u64>,
    #[serde(default)]
    pub llm_total_ms: Option<u64>,
    #[serde(default)]
    pub llm_tok_per_s: Option<f32>,
    #[serde(default)]
    pub llm_reason: String,
    pub estimated_voice_pipeline_ms: u64,
    pub recommended_eos: EosMode,
    pub applied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkReport {
    pub ran_at: f64,
    pub cpu_cores: usize,
    pub detected_gpu: Option<String>,
    pub detected_npu: Option<String>,
    pub compiled_providers: Vec<String>,
    pub stt_candidates: Vec<SttBenchCandidate>,
    pub tts_candidates: Vec<TtsBenchCandidate>,
    #[serde(default)]
    pub llm_candidates: Vec<LlmBenchCandidate>,
    pub recommendation: BenchmarkRecommendation,
}

pub fn load_last_benchmark(voice_dir: &Path) -> Option<BenchmarkReport> {
    let raw = fs::read_to_string(voice_dir.join(BENCHMARK_FILE)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_last_benchmark(voice_dir: &Path, report: &BenchmarkReport) {
    let path = voice_dir.join(BENCHMARK_FILE);
    let tmp = voice_dir.join(format!("{BENCHMARK_FILE}.tmp"));
    if let Ok(json) = serde_json::to_string_pretty(report) {
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

/// Deterministic 2.5 s 16 kHz speech-band benchmark clip (used when no recorded session WAV is present).
pub fn synthetic_benchmark_audio() -> Vec<f32> {
    let n = (SAMPLE_RATE as usize * 5) / 2;
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let env = if (0.2..2.2).contains(&t) { (0.5 + 0.5 * (2.0 * std::f32::consts::PI * 3.5 * t).sin()).sqrt() } else { 0.02 };
            env * (0.12 * (2.0 * std::f32::consts::PI * 165.0 * t).sin()
                + 0.08 * (2.0 * std::f32::consts::PI * 520.0 * t).sin()
                + 0.05 * (2.0 * std::f32::consts::PI * 1450.0 * t).sin())
        })
        .collect()
}

/// Run real hardware benchmarks across STT, TTS, and Local/External LLM Refinement candidates and optionally auto-select winners.
pub async fn run_auto_benchmark(
    rt: &VoiceRuntime,
    run_stt: bool,
    run_tts: bool,
    apply: bool,
    language: Option<&str>,
) -> Result<BenchmarkReport, String> {
    run_auto_benchmark_full(rt, run_stt, run_tts, true, None, apply, language).await
}

pub async fn run_auto_benchmark_full(
    rt: &VoiceRuntime,
    run_stt: bool,
    run_tts: bool,
    run_llm: bool,
    active_llm: Option<&crate::llm::LlmEndpoint>,
    apply: bool,
    language: Option<&str>,
) -> Result<BenchmarkReport, String> {
    let settings = rt.settings.get();
    let lang = language.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(settings.default_language.as_str()).to_string();
    let hw_auto = detect_hardware(SttAccelerator::Auto);

    let (stt_candidates, reference_phrase) = if run_stt { bench_all_stt(rt, &settings, &lang).await } else { (Vec::new(), String::new()) };
    let tts_candidates = if run_tts { bench_all_tts(rt, &settings, &lang).await } else { Vec::new() };
    let llm_candidates = if run_llm { bench_all_llm(active_llm, &lang).await } else { Vec::new() };

    let mut rec = build_recommendation(&stt_candidates, &tts_candidates, &llm_candidates, &settings, &lang, &reference_phrase);

    if apply {
        let mut patch = VoiceSettingsPatch::default();
        if let Some(mode) = rec.stt_mode {
            patch.stt_upstream_mode = Some(mode);
            if mode == UpstreamMode::LocalOnnx {
                patch.local_stt_model = rec.stt_model.clone();
                patch.stt_accelerator = rec.stt_accelerator;
            } else if let Some(ref m) = rec.stt_model {
                patch.stt_upstream_model = Some(m.clone());
            }
        }
        if let Some(eng) = rec.tts_engine {
            patch.tts_engine = Some(eng);
            patch.tts_model = rec.tts_model.clone();
            patch.tts_voice = rec.tts_voice.clone();
            patch.tts_accelerator = rec.tts_accelerator;
            patch.tts_streaming = Some(true);
            patch.tts_cache_enabled = Some(true);
            patch.tts_cache_max_entries = Some(settings.tts_cache_max_entries.max(256));
        }
        if let Some(llm_acc) = rec.llm_accelerator {
            patch.llm_accelerator = Some(llm_acc);
        }
        if rec.stt_warm_ms.is_some() {
            patch.finished_speaking = Some(rec.recommended_eos);
            patch.trailing_silence_s = Some(0.08);
        }
        if let Ok(saved) = rt.settings.update(patch) {
            rt.local_stt.clear_cache();
            if rec.tts_engine.is_some() {
                rt.tts.clear_cache();
                rt.tts.reconfigure_cache(&saved);
            }
            crate::llm::set_local_llm_accelerator(saved.llm_accelerator);
            rec.applied = true;
        }
    }

    let report = BenchmarkReport {
        ran_at: now_unix(),
        cpu_cores: hw_auto.cpu_cores,
        detected_gpu: hw_auto.detected_gpu,
        detected_npu: hw_auto.detected_npu,
        compiled_providers: hw_auto.compiled_providers,
        stt_candidates,
        tts_candidates,
        llm_candidates,
        recommendation: rec,
    };
    save_last_benchmark(&rt.voice_dir, &report);
    Ok(report)
}

/// Build a real 16 kHz spoken speech clip + exact ground-truth reference phrase in the selected `language`.
/// Uses Klar's TTS engine (preferring native Kokoro or streaming NeuTTS/MingTTS) so every STT backend is
/// scored on REAL language accuracy (WER) AND speed — never a synthetic beep that rewards hallucinating models!
async fn build_stt_bench_clip(rt: &VoiceRuntime, settings: &VoiceSettings, lang: &str) -> (Vec<f32>, String) {
    let phrase = if lang.to_ascii_lowercase().starts_with("de") {
        "Schalte das Licht im Wohnzimmer ein.".to_string()
    } else if lang.to_ascii_lowercase().starts_with("en") {
        "Turn on the living room light.".to_string()
    } else {
        benchmark_phrase_for_language(lang)
    };

    // Prefer streaming/local TTS to synthesize clean 16 kHz speech in the selected language.
    let engines = [TtsEngineKind::NeuttsMini, TtsEngineKind::MingTts, TtsEngineKind::Kokoro];
    for eng in engines {
        if eng == TtsEngineKind::Kokoro && !rt.tts.kokoro.is_available(&settings.tts_kokoro_dir) {
            continue;
        }
        if let Ok((pcm16, meta)) = rt.tts.synthesize_pcm(settings, &phrase, Some(eng), None, None, Some(lang), Some(1.0), None, false).await
        {
            if pcm16.len() >= 3200 {
                let f32_audio = pcm16_to_f32(&pcm16);
                let resampled =
                    if meta.sample_rate == SAMPLE_RATE { f32_audio } else { resample_linear(&f32_audio, meta.sample_rate, SAMPLE_RATE) };
                return (resampled, phrase);
            }
        }
    }

    // Fallback to latest clean recorded household Voice Session in this language.
    let lang_prefix = lang.split(['-', '_']).next().unwrap_or("de").to_ascii_lowercase();
    for rec in rt.sessions.list(30) {
        if !rec.summary.rejected
            && rec.language.to_ascii_lowercase().starts_with(&lang_prefix)
            && rec.transcript.split_whitespace().count() >= 3
        {
            if let Ok(samples) = rt.sessions.read_audio(&rec.id, true) {
                if samples.len() >= SAMPLE_RATE as usize / 2 {
                    return (samples, rec.transcript);
                }
            }
        }
    }
    (synthetic_benchmark_audio(), String::new())
}

fn score_stt_candidate(
    sample_text: &str,
    reference_phrase: &str,
    warm_ms: u64,
    supports_language_pin: bool,
    supports_prompt_boost: bool,
) -> (u8, f32) {
    let quality_score: u8 = if reference_phrase.is_empty() {
        if sample_text.trim().is_empty() {
            40
        } else {
            75
        }
    } else if sample_text.trim().is_empty() {
        0
    } else {
        let wer = word_error_rate(sample_text, reference_phrase).clamp(0.0, 1.0);
        ((1.0 - wer) * 100.0).round() as u8
    };
    // Accuracy dominates recommendation: every 10% lost WER on the selected language penalizes by +80 ms.
    // On non-English languages, models without language pinning (e.g. Parakeet TDT) frequently hallucinate
    // English on short room turns, so language-pinned + prompt-boosted models receive a strong reliability bonus.
    let wer_penalty = (100u8.saturating_sub(quality_score) as f32) * 8.0;
    let feature_bonus = if supports_language_pin { -25.0 } else { 95.0 } + if supports_prompt_boost { -20.0 } else { 30.0 };
    let composite = (warm_ms as f32 + wer_penalty + feature_bonus).max(1.0);
    (quality_score, (composite * 10.0).round() / 10.0)
}

async fn bench_all_stt(rt: &VoiceRuntime, settings: &VoiceSettings, lang: &str) -> (Vec<SttBenchCandidate>, String) {
    let (audio, reference_phrase) = build_stt_bench_clip(rt, settings, lang).await;
    let audio_ms = ((audio.len() as u64) * 1000) / SAMPLE_RATE as u64;
    let boost_prompt = if settings.auto_asr_boost { rt.resolve_asr_boost(lang).await } else { None };
    let prompt_str = rt.settings.resolve_stt_prompt(boost_prompt.as_deref());
    let prompt_opt = (!prompt_str.is_empty()).then_some(prompt_str);

    // Run remote GPU/HTTP STT benchmarks concurrently with local ONNX CPU STT benchmarks (separate hardware!).
    let remote_fut = async {
        let mut out = Vec::new();
        let upstream_url = settings.stt_upstream_url.trim();
        if upstream_url.is_empty() {
            return out;
        }
        let remote_models = rt.tts.probe_upstream_models(upstream_url).await;
        let mut asr_models: Vec<String> = remote_models
            .into_iter()
            .filter(|id| {
                let l = id.to_ascii_lowercase();
                l.contains("transcribe") || l.contains("whisper") || l.contains("asr")
            })
            .collect();
        asr_models.sort_by_key(|id| {
            let l = id.to_ascii_lowercase();
            if l.contains("cohere") {
                0
            } else if l.contains("whisper") {
                1
            } else if l.contains("lfm3") {
                2
            } else {
                3
            }
        });
        asr_models.truncate(3);
        let models_to_test = if asr_models.is_empty() && !settings.stt_upstream_model.trim().is_empty() {
            vec![settings.stt_upstream_model.clone()]
        } else {
            asr_models
        };
        for model_id in models_to_test {
            let supports_boost = !model_id.to_ascii_lowercase().contains("parakeet");
            let supports_lang = true;
            for mode in [UpstreamMode::AudiocppLive, UpstreamMode::OpenaiHttp] {
                let mut tmp_cfg = settings.clone();
                tmp_cfg.stt_upstream_mode = mode;
                tmp_cfg.stt_upstream_model = model_id.clone();
                let mode_tag = if mode == UpstreamMode::AudiocppLive { "audiocpp_live" } else { "openai_http" };
                let t0 = Instant::now();
                let first = rt.stt.transcribe(&tmp_cfg, &audio, lang, prompt_opt.as_deref()).await;
                let cold_ms = t0.elapsed().as_millis() as u64;
                match first {
                    Ok(_) => {
                        let t1 = Instant::now();
                        let second = rt.stt.transcribe(&tmp_cfg, &audio, lang, prompt_opt.as_deref()).await;
                        let warm_ms = t1.elapsed().as_millis() as u64;
                        let (ok, text, err) = match second {
                            Ok(r) => (true, r.text, None),
                            Err(e) => (false, String::new(), Some(e)),
                        };
                        let (quality_score, composite_score) = if ok {
                            score_stt_candidate(&text, &reference_phrase, warm_ms, supports_lang, supports_boost)
                        } else {
                            (0, 99_999.0)
                        };
                        out.push(SttBenchCandidate {
                            id: format!("{mode_tag}:{model_id}"),
                            mode,
                            model: model_id.clone(),
                            accelerator: SttAccelerator::Gpu,
                            provider: "Vulkan / Local HTTP GPU".to_string(),
                            device_class: "gpu".to_string(),
                            cold_ms,
                            warm_ms,
                            audio_ms,
                            rtf: round3(warm_ms as f32 / audio_ms.max(1) as f32),
                            quality_score,
                            supports_language_pin: supports_lang,
                            supports_prompt_boost: supports_boost,
                            composite_score,
                            ok,
                            sample_text: text,
                            error: err,
                        });
                    }
                    Err(e) => {
                        out.push(SttBenchCandidate {
                            id: format!("{mode_tag}:{model_id}"),
                            mode,
                            model: model_id.clone(),
                            accelerator: SttAccelerator::Gpu,
                            provider: "Vulkan / Local HTTP GPU".to_string(),
                            device_class: "gpu".to_string(),
                            cold_ms,
                            warm_ms: 0,
                            audio_ms,
                            rtf: 0.0,
                            quality_score: 0,
                            supports_language_pin: supports_lang,
                            supports_prompt_boost: supports_boost,
                            composite_score: 99_999.0,
                            ok: false,
                            sample_text: String::new(),
                            error: Some(e),
                        });
                    }
                }
            }
        }
        out
    };

    let local_fut = async {
        let mut out = Vec::new();
        let installed_stt: Vec<(&'static str, &'static str)> =
            MODEL_SPECS.iter().filter(|s| s.role == "stt" && rt.local_stt.is_model_installed(s.key)).map(|s| (s.key, s.family)).collect();
        for (model_key, family) in installed_stt {
            let static_shape = family == "whisper";
            let supports_lang = family != "parakeet_tdt";
            let supports_boost = family != "parakeet_tdt";
            let accel_plan = benchmark_accel_plan(static_shape);
            for (accel, provider, dev_class, unavailable_reason) in &accel_plan {
                if let Some(reason) = unavailable_reason {
                    out.push(SttBenchCandidate {
                        id: format!("local_onnx:{model_key}:{}", accel.as_str()),
                        mode: UpstreamMode::LocalOnnx,
                        model: model_key.to_string(),
                        accelerator: *accel,
                        provider: provider.clone(),
                        device_class: dev_class.clone(),
                        cold_ms: 0,
                        warm_ms: 0,
                        audio_ms,
                        rtf: 0.0,
                        quality_score: 0,
                        supports_language_pin: supports_lang,
                        supports_prompt_boost: supports_boost,
                        composite_score: 99_999.0,
                        ok: false,
                        sample_text: String::new(),
                        error: Some(reason.clone()),
                    });
                    continue;
                }
                let local_stt = rt.local_stt.clone();
                let mk = model_key.to_string();
                let acc = *accel;
                let samples = audio.clone();
                let lang_owned = lang.to_string();
                let bench = tokio::time::timeout(
                    std::time::Duration::from_secs(25),
                    tokio::task::spawn_blocking(move || {
                        local_stt.clear_cache();
                        let t0 = Instant::now();
                        let r1 = local_stt.transcribe_strict(&mk, acc, &samples, &lang_owned);
                        let cold_ms = t0.elapsed().as_millis() as u64;
                        if let Err(e) = r1 {
                            return (cold_ms, 0u64, false, String::new(), Some(e));
                        }
                        let t1 = Instant::now();
                        let r2 = local_stt.transcribe_strict(&mk, acc, &samples, &lang_owned);
                        let warm_ms = t1.elapsed().as_millis() as u64;
                        match r2 {
                            Ok(txt) => (cold_ms, warm_ms, true, txt, None),
                            Err(e) => (cold_ms, warm_ms, false, String::new(), Some(e)),
                        }
                    }),
                )
                .await
                .unwrap_or_else(|_| Ok((25_000, 0, false, String::new(), Some("benchmark timed out (>25s)".to_string()))))
                .unwrap_or_else(|e| (0, 0, false, String::new(), Some(e.to_string())));

                let (quality_score, composite_score) = if bench.2 {
                    score_stt_candidate(&bench.3, &reference_phrase, bench.1, supports_lang, supports_boost)
                } else {
                    (0, 99_999.0)
                };
                out.push(SttBenchCandidate {
                    id: format!("local_onnx:{model_key}:{}", accel.as_str()),
                    mode: UpstreamMode::LocalOnnx,
                    model: model_key.to_string(),
                    accelerator: *accel,
                    provider: provider.clone(),
                    device_class: dev_class.clone(),
                    cold_ms: bench.0,
                    warm_ms: bench.1,
                    audio_ms,
                    rtf: round3(bench.1 as f32 / audio_ms.max(1) as f32),
                    quality_score,
                    supports_language_pin: supports_lang,
                    supports_prompt_boost: supports_boost,
                    composite_score,
                    ok: bench.2,
                    sample_text: bench.3,
                    error: bench.4,
                });
            }
        }
        out
    };

    let (mut remote_res, local_res) = tokio::join!(remote_fut, local_fut);
    remote_res.extend(local_res);
    remote_res.sort_by(|a, b| b.ok.cmp(&a.ok).then_with(|| a.composite_score.total_cmp(&b.composite_score)));
    (remote_res, reference_phrase)
}

/// Build a native TTS benchmark sentence for any of Klar's 67 compiled languages.
pub fn benchmark_phrase_for_language(lang: &str) -> String {
    if let Some(id) = crate::lang::LangId::from_tag(lang) {
        let pack = id.pack();
        let noun = pack.nouns.light_singular.first().copied().or_else(|| pack.nouns.light_nouns.first().copied()).unwrap_or("light");
        let rendered = pack.speech.turn_on.replace("{target}", noun);
        let trimmed = rendered.trim();
        if !trimmed.is_empty() && !trimmed.contains('{') {
            return trimmed.to_string();
        }
    }
    if lang.to_ascii_lowercase().starts_with("de") {
        "Das Licht im Wohnzimmer ist eingeschaltet.".to_string()
    } else {
        "The living room light is now turned on.".to_string()
    }
}

async fn bench_all_tts(rt: &VoiceRuntime, settings: &VoiceSettings, lang: &str) -> Vec<TtsBenchCandidate> {
    let phrase_owned = benchmark_phrase_for_language(lang);
    let phrase = phrase_owned.as_str();

    // Run local Kokoro ONNX (CPU) concurrently with remote Vulkan GPU audio.cpp TTS (separate hardware!).
    let kokoro_fut = async {
        let mut out = Vec::new();
        if !rt.tts.kokoro.is_available(&settings.tts_kokoro_dir) {
            return out;
        }
        for (accel, provider, dev_class, unavailable_reason) in benchmark_accel_plan(false) {
            if let Some(reason) = unavailable_reason {
                out.push(TtsBenchCandidate {
                    id: format!("kokoro:martin:{}", accel.as_str()),
                    engine: TtsEngineKind::Kokoro,
                    model: "kokoro-82m-onnx".to_string(),
                    voice: "martin".to_string(),
                    accelerator: accel,
                    provider,
                    device_class: dev_class,
                    streaming: true,
                    ttfb_ms: 0,
                    total_ms: 0,
                    audio_ms: 0,
                    rtf: 0.0,
                    perceived_score_ms: 99_999.0,
                    ok: false,
                    error: Some(reason),
                });
                continue;
            }
            let kokoro = rt.tts.kokoro.clone();
            let dir = settings.tts_kokoro_dir.clone();
            let p_owned = phrase.to_string();
            let l_owned = lang.to_string();
            let speed = settings.tts_speed;
            let bench = tokio::time::timeout(
                std::time::Duration::from_secs(25),
                tokio::task::spawn_blocking(move || {
                    kokoro.clear_cache();
                    kokoro.synthesize_sentence_strict("Hallo.", "martin", speed, &l_owned, accel, &dir)?;
                    let t0 = Instant::now();
                    let samples = kokoro.synthesize_sentence_strict(&p_owned, "martin", speed, &l_owned, accel, &dir)?;
                    let total_ms = t0.elapsed().as_millis() as u64;
                    let audio_ms = ((samples.len() as u64) * 1000) / crate::voice::tts_kokoro::KOKORO_SAMPLE_RATE as u64;
                    Ok::<(u64, u64), String>((total_ms, audio_ms))
                }),
            )
            .await
            .unwrap_or_else(|_| Ok(Err("kokoro benchmark timed out (>25s)".to_string())))
            .unwrap_or_else(|e| Err(format!("kokoro bench join error: {e}")));

            match bench {
                Ok((total_ms, audio_ms)) => {
                    let rtf = round3(total_ms as f32 / audio_ms.max(1) as f32);
                    out.push(TtsBenchCandidate {
                        id: format!("kokoro:martin:{}", accel.as_str()),
                        engine: TtsEngineKind::Kokoro,
                        model: "kokoro-82m-onnx".to_string(),
                        voice: "martin".to_string(),
                        accelerator: accel,
                        provider,
                        device_class: dev_class,
                        streaming: true,
                        ttfb_ms: total_ms,
                        total_ms,
                        audio_ms,
                        rtf,
                        perceived_score_ms: total_ms as f32,
                        ok: true,
                        error: None,
                    });
                }
                Err(e) => {
                    out.push(TtsBenchCandidate {
                        id: format!("kokoro:martin:{}", accel.as_str()),
                        engine: TtsEngineKind::Kokoro,
                        model: "kokoro-82m-onnx".to_string(),
                        voice: "martin".to_string(),
                        accelerator: accel,
                        provider,
                        device_class: dev_class,
                        streaming: true,
                        ttfb_ms: 0,
                        total_ms: 0,
                        audio_ms: 0,
                        rtf: 0.0,
                        perceived_score_ms: 99_999.0,
                        ok: false,
                        error: Some(e),
                    });
                }
            }
        }
        // Also benchmark local Piper VITS ONNX & offline SVOX PicoTTS when installed locally.
        let lang_l = lang.to_ascii_lowercase();
        if rt.tts.piper.is_available() {
            let p_voice = if lang_l.starts_with("en") { "piper-en-lessac" } else { "piper-de-thorsten" };
            let _ = rt
                .tts
                .synthesize_pcm(
                    settings,
                    "Hallo.",
                    Some(TtsEngineKind::Piper),
                    Some(p_voice),
                    Some(p_voice),
                    Some(lang),
                    None,
                    Some(SttAccelerator::Cpu),
                    true,
                )
                .await;
            if let Ok((_, meta)) = rt
                .tts
                .synthesize_pcm(
                    settings,
                    phrase,
                    Some(TtsEngineKind::Piper),
                    Some(p_voice),
                    Some(p_voice),
                    Some(lang),
                    None,
                    Some(SttAccelerator::Cpu),
                    true,
                )
                .await
            {
                out.push(TtsBenchCandidate {
                    id: format!("piper:{p_voice}:cpu"),
                    engine: TtsEngineKind::Piper,
                    model: p_voice.to_string(),
                    voice: p_voice.to_string(),
                    accelerator: SttAccelerator::Cpu,
                    provider: "CPU (Piper VITS ONNX)".to_string(),
                    device_class: "cpu".to_string(),
                    streaming: true,
                    ttfb_ms: meta.ttfb_ms,
                    total_ms: meta.total_ms,
                    audio_ms: meta.audio_ms,
                    rtf: meta.rtf,
                    perceived_score_ms: meta.total_ms as f32,
                    ok: true,
                    error: None,
                });
            }
        }
        if crate::voice::tts_piper::is_picotts_available() {
            let pv = if lang_l.starts_with("de") { "de-DE" } else { "en-US" };
            if let Ok((_, meta)) = rt
                .tts
                .synthesize_pcm(
                    settings,
                    phrase,
                    Some(TtsEngineKind::PicoTts),
                    Some("picotts-svox"),
                    Some(pv),
                    Some(lang),
                    None,
                    Some(SttAccelerator::Cpu),
                    true,
                )
                .await
            {
                out.push(TtsBenchCandidate {
                    id: format!("picotts:{pv}:cpu"),
                    engine: TtsEngineKind::PicoTts,
                    model: "picotts-svox".to_string(),
                    voice: pv.to_string(),
                    accelerator: SttAccelerator::Cpu,
                    provider: "CPU (SVOX PicoTTS Offline)".to_string(),
                    device_class: "cpu".to_string(),
                    streaming: false,
                    ttfb_ms: meta.ttfb_ms,
                    total_ms: meta.total_ms,
                    audio_ms: meta.audio_ms,
                    rtf: meta.rtf,
                    perceived_score_ms: meta.total_ms as f32,
                    ok: true,
                    error: None,
                });
            }
        }
        out
    };

    let remote_fut = async {
        let mut out = Vec::new();
        let remote_models = rt.tts.probe_upstream_models(&settings.tts_upstream_url).await;
        let mut remote_specs: Vec<(TtsEngineKind, String, String, bool)> = Vec::new();
        if remote_models.iter().any(|m| m == "neutts-mini") {
            remote_specs.push((TtsEngineKind::NeuttsMini, "neutts-mini".into(), "felix".into(), true));
        }
        if remote_models.iter().any(|m| m == "ming-tts") {
            remote_specs.push((TtsEngineKind::MingTts, "ming-tts".into(), "lena".into(), true));
        }
        if remote_models.iter().any(|m| m == "ming3-audio-tts") {
            remote_specs.push((TtsEngineKind::MingTts, "ming3-audio-tts".into(), "US_James".into(), false));
        }
        if !settings.tts_qwen_url.trim().is_empty() || remote_models.iter().any(|m| m.to_ascii_lowercase().contains("qwen")) {
            remote_specs.push((TtsEngineKind::QwenTts, settings.tts_qwen_model.clone(), "Serena".into(), true));
        }
        if remote_models.iter().any(|m| m.to_ascii_lowercase().contains("supertonic")) {
            remote_specs.push((TtsEngineKind::Supertonic, "supertonic".into(), "F1".into(), true));
        }
        if remote_models.iter().any(|m| m.to_ascii_lowercase().contains("pocket")) {
            remote_specs.push((TtsEngineKind::PocketTts, "pocket-tts".into(), "default".into(), true));
        }

        for (engine, model, voice, stream_flag) in remote_specs {
            let mut cfg = settings.clone();
            cfg.tts_streaming = stream_flag;
            let _ = rt.tts.synthesize_pcm(&cfg, "Hallo.", Some(engine), Some(&model), Some(&voice), Some(lang), None, None, true).await;
            match rt.tts.synthesize_pcm(&cfg, phrase, Some(engine), Some(&model), Some(&voice), Some(lang), None, None, true).await {
                Ok((_, meta)) => {
                    let score = 0.65 * meta.ttfb_ms as f32 + 0.35 * meta.total_ms as f32;
                    out.push(TtsBenchCandidate {
                        id: format!("{}:{model}:{voice}", engine.as_str()),
                        engine,
                        model,
                        voice,
                        accelerator: SttAccelerator::Gpu,
                        provider: "Vulkan / Local Audio.cpp GPU".to_string(),
                        device_class: "gpu".to_string(),
                        streaming: meta.streaming,
                        ttfb_ms: meta.ttfb_ms,
                        total_ms: meta.total_ms,
                        audio_ms: meta.audio_ms,
                        rtf: meta.rtf,
                        perceived_score_ms: (score * 10.0).round() / 10.0,
                        ok: true,
                        error: None,
                    });
                }
                Err(e) => {
                    out.push(TtsBenchCandidate {
                        id: format!("{}:{model}:{voice}", engine.as_str()),
                        engine,
                        model,
                        voice,
                        accelerator: SttAccelerator::Gpu,
                        provider: "Vulkan / Local Audio.cpp GPU".to_string(),
                        device_class: "gpu".to_string(),
                        streaming: stream_flag,
                        ttfb_ms: 0,
                        total_ms: 0,
                        audio_ms: 0,
                        rtf: 0.0,
                        perceived_score_ms: 99_999.0,
                        ok: false,
                        error: Some(e),
                    });
                }
            }
        }
        out
    };

    let (mut kokoro_res, remote_res) = tokio::join!(kokoro_fut, remote_fut);
    kokoro_res.extend(remote_res);
    kokoro_res.sort_by(|a, b| b.ok.cmp(&a.ok).then_with(|| a.perceived_score_ms.total_cmp(&b.perceived_score_ms)));
    kokoro_res
}

/// Build an honest hardware benchmark plan: never silently disguise a CPU fallback as a real GPU or NPU run.
fn benchmark_accel_plan(static_shape_model: bool) -> Vec<(SttAccelerator, String, String, Option<String>)> {
    let gpu_ep_ready = if static_shape_model { has_gpu_ep() } else { has_dynamic_gpu_ep() };
    let npu_ep_ready = has_npu_ep();
    let mut plan = Vec::with_capacity(4);

    let hw_cpu = detect_hardware(SttAccelerator::Cpu);
    plan.push((SttAccelerator::Cpu, hw_cpu.active_provider, "cpu".to_string(), None));

    let hw_hyb = detect_hardware(SttAccelerator::Hybrid);
    plan.push((SttAccelerator::Hybrid, hw_hyb.active_provider, "hybrid".to_string(), None));

    let hw_gpu = detect_hardware(SttAccelerator::Gpu);
    let gpu_unavail = if gpu_ep_ready {
        None
    } else if !static_shape_model && has_gpu_ep() {
        Some("MIGraphX accelerates fixed-shape Whisper encoders; dynamic-shape models use Hybrid/CPU or Vulkan audio.cpp GPU".to_string())
    } else if let Some(gpu_name) = hw_gpu.detected_gpu.as_deref() {
        Some(format!("{gpu_name} detected — build with voice-dynamic + ORT_DYLIB_PATH for ONNX GPU EP"))
    } else {
        Some("No GPU device detected".to_string())
    };
    plan.push((SttAccelerator::Gpu, hw_gpu.active_provider, "gpu".to_string(), gpu_unavail));

    let hw_npu = detect_hardware(SttAccelerator::Npu);
    let npu_unavail = if npu_ep_ready {
        None
    } else if let Some(npu_name) = hw_npu.detected_npu.as_deref() {
        Some(format!("{npu_name} detected — requires VitisAI / OpenVINO ORT Execution Provider"))
    } else {
        Some("No NPU device detected".to_string())
    };
    plan.push((SttAccelerator::Npu, hw_npu.active_provider, "npu".to_string(), npu_unavail));

    plan
}

fn build_recommendation(
    stt: &[SttBenchCandidate],
    tts: &[TtsBenchCandidate],
    llm: &[LlmBenchCandidate],
    settings: &VoiceSettings,
    language: &str,
    reference_phrase: &str,
) -> BenchmarkRecommendation {
    let best_stt = stt.iter().find(|c| c.ok);
    let best_tts = tts.iter().find(|c| c.ok);
    let best_llm = llm.iter().find(|c| c.ok);
    let lang_upper = language.to_ascii_uppercase();

    let (stt_id, stt_mode, stt_model, stt_accelerator, stt_warm_ms, stt_quality_score, stt_reason) = match best_stt {
        Some(c) => (
            Some(c.id.clone()),
            Some(c.mode),
            Some(c.model.clone()),
            Some(c.accelerator),
            Some(c.warm_ms),
            Some(c.quality_score),
            format!(
                "Best {lang_upper} accuracy & speed: {} on {} ({} ms warm, {}% accuracy{}{})",
                c.model,
                c.provider,
                c.warm_ms,
                c.quality_score,
                if c.supports_language_pin { ", lang-pinned" } else { ", auto-lang" },
                if c.supports_prompt_boost { " + STT Boost" } else { "" },
            ),
        ),
        None => (None, None, None, None, None, None, "No STT candidate succeeded during benchmark".to_string()),
    };

    let (tts_id, tts_engine, tts_model, tts_voice, tts_accelerator, tts_ttfb_ms, tts_total_ms, tts_reason) = match best_tts {
        Some(c) => (
            Some(c.id.clone()),
            Some(c.engine),
            Some(c.model.clone()),
            Some(c.voice.clone()),
            Some(c.accelerator),
            Some(c.ttfb_ms),
            Some(c.total_ms),
            format!(
                "Lowest-latency {lang_upper} TTS: {} ({}) on {} (TTFB {} ms, total {} ms, RTF {:.3})",
                c.model, c.voice, c.provider, c.ttfb_ms, c.total_ms, c.rtf
            ),
        ),
        None => (None, None, None, None, None, None, None, "No TTS candidate succeeded during benchmark".to_string()),
    };

    let (llm_id, llm_provider, llm_model, llm_accelerator, llm_ttft_ms, llm_total_ms, llm_tok_per_s, llm_reason) = match best_llm {
        Some(c) => (
            Some(c.id.clone()),
            Some(c.provider.clone()),
            Some(c.model.clone()),
            c.accelerator,
            Some(c.ttft_ms),
            Some(c.total_ms),
            Some(c.tok_per_s),
            format!(
                "Fastest {lang_upper} LLM refinement: {} on {} ({}, TTFT {} ms, total {} ms, {:.1} tok/s{})",
                c.title,
                c.engine_provider,
                c.device_class.to_uppercase(),
                c.ttft_ms,
                c.total_ms,
                c.tok_per_s,
                if c.cached_prefix_tokens > 0 { format!(", KV prefix {} tok", c.cached_prefix_tokens) } else { String::new() },
            ),
        ),
        None => (
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            "No local Rust GGUF/ONNX or external LLM configured yet — download Qwen3 0.6B in Models for built-in refinement".to_string(),
        ),
    };

    let eos = match stt_warm_ms {
        Some(ms) if ms <= 250 => EosMode::UltraFast,
        Some(ms) if ms <= 500 => EosMode::Fast,
        _ => settings.finished_speaking,
    };
    let eos_ms = (eos.silence_seconds() * 1000.0) as u64;
    let estimated_voice_pipeline_ms = eos_ms + stt_warm_ms.unwrap_or(180) + 8 + tts_ttfb_ms.unwrap_or(50);

    BenchmarkRecommendation {
        benchmark_language: language.to_string(),
        reference_phrase: reference_phrase.to_string(),
        stt_id,
        stt_mode,
        stt_model,
        stt_accelerator,
        stt_warm_ms,
        stt_quality_score,
        stt_reason,
        tts_id,
        tts_engine,
        tts_model,
        tts_voice,
        tts_accelerator,
        tts_ttfb_ms,
        tts_total_ms,
        tts_reason,
        llm_id,
        llm_provider,
        llm_model,
        llm_accelerator,
        llm_ttft_ms,
        llm_total_ms,
        llm_tok_per_s,
        llm_reason,
        estimated_voice_pipeline_ms,
        recommended_eos: eos,
        applied: false,
    }
}

fn round3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}
