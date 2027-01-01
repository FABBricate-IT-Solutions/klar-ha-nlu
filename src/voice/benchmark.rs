//! Pure-Rust Hardware Auto-Benchmark, Recommendation & Auto-Select for STT and TTS
//! across CPU, GPU (Vulkan / ROCm / CUDA / Metal), NPU (XDNA / OpenVINO / CoreML / QNN), and Hybrid.

use crate::voice::accel::{detect_hardware, SttAccelerator};
use crate::voice::config::{EosMode, UpstreamMode, VoiceSettings, VoiceSettingsPatch, SAMPLE_RATE};
use crate::voice::models::MODEL_SPECS;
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
    pub stt_id: Option<String>,
    pub stt_mode: Option<UpstreamMode>,
    pub stt_model: Option<String>,
    pub stt_accelerator: Option<SttAccelerator>,
    pub stt_warm_ms: Option<u64>,
    pub stt_reason: String,
    pub tts_id: Option<String>,
    pub tts_engine: Option<TtsEngineKind>,
    pub tts_model: Option<String>,
    pub tts_voice: Option<String>,
    pub tts_accelerator: Option<SttAccelerator>,
    pub tts_ttfb_ms: Option<u64>,
    pub tts_total_ms: Option<u64>,
    pub tts_reason: String,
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

/// Run real hardware benchmarks across STT & TTS candidates and optionally auto-select winners.
pub async fn run_auto_benchmark(
    rt: &VoiceRuntime,
    run_stt: bool,
    run_tts: bool,
    apply: bool,
    language: Option<&str>,
) -> Result<BenchmarkReport, String> {
    let settings = rt.settings.get();
    let lang = language.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(settings.default_language.as_str()).to_string();
    let hw_auto = detect_hardware(SttAccelerator::Auto);

    let stt_candidates = if run_stt { bench_all_stt(rt, &settings, &lang).await } else { Vec::new() };
    let tts_candidates = if run_tts { bench_all_tts(rt, &settings, &lang).await } else { Vec::new() };

    let mut rec = build_recommendation(&stt_candidates, &tts_candidates, &settings);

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
        }
        patch.finished_speaking = Some(rec.recommended_eos);
        patch.trailing_silence_s = Some(0.08);
        if rt.settings.update(patch).is_ok() {
            rt.local_stt.clear_cache();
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
        recommendation: rec,
    };
    save_last_benchmark(&rt.voice_dir, &report);
    Ok(report)
}

async fn bench_all_stt(rt: &VoiceRuntime, settings: &VoiceSettings, lang: &str) -> Vec<SttBenchCandidate> {
    let audio = synthetic_benchmark_audio();
    let audio_ms = ((audio.len() as u64) * 1000) / SAMPLE_RATE as u64;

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
            for mode in [UpstreamMode::AudiocppLive, UpstreamMode::OpenaiHttp] {
                let mut tmp_cfg = settings.clone();
                tmp_cfg.stt_upstream_mode = mode;
                tmp_cfg.stt_upstream_model = model_id.clone();
                let mode_tag = if mode == UpstreamMode::AudiocppLive { "audiocpp_live" } else { "openai_http" };
                let t0 = Instant::now();
                let first = rt.stt.transcribe(&tmp_cfg, &audio, lang, None).await;
                let cold_ms = t0.elapsed().as_millis() as u64;
                match first {
                    Ok(_) => {
                        let t1 = Instant::now();
                        let second = rt.stt.transcribe(&tmp_cfg, &audio, lang, None).await;
                        let warm_ms = t1.elapsed().as_millis() as u64;
                        let (ok, text, err) = match second {
                            Ok(r) => (true, r.text, None),
                            Err(e) => (false, String::new(), Some(e)),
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
        let installed_stt: Vec<&'static str> =
            MODEL_SPECS.iter().filter(|s| s.role == "stt" && rt.local_stt.is_model_installed(s.key)).map(|s| s.key).collect();
        let accel_modes = distinct_accel_modes();
        for model_key in installed_stt {
            for (accel, provider, dev_class) in &accel_modes {
                let local_stt = rt.local_stt.clone();
                let mk = model_key.to_string();
                let acc = *accel;
                let samples = audio.clone();
                let lang_owned = lang.to_string();
                let bench = tokio::task::spawn_blocking(move || {
                    local_stt.clear_cache();
                    let t0 = Instant::now();
                    let r1 = local_stt.transcribe(&mk, acc, &samples, &lang_owned);
                    let cold_ms = t0.elapsed().as_millis() as u64;
                    if let Err(e) = r1 {
                        return (cold_ms, 0u64, false, String::new(), Some(e));
                    }
                    let t1 = Instant::now();
                    let r2 = local_stt.transcribe(&mk, acc, &samples, &lang_owned);
                    let warm_ms = t1.elapsed().as_millis() as u64;
                    match r2 {
                        Ok(txt) => (cold_ms, warm_ms, true, txt, None),
                        Err(e) => (cold_ms, warm_ms, false, String::new(), Some(e)),
                    }
                })
                .await
                .unwrap_or_else(|e| (0, 0, false, String::new(), Some(e.to_string())));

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
    remote_res.sort_by(|a, b| b.ok.cmp(&a.ok).then_with(|| a.warm_ms.cmp(&b.warm_ms)));
    remote_res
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
        for (accel, provider, dev_class) in distinct_accel_modes() {
            rt.tts.kokoro.clear_cache();
            let _ = rt
                .tts
                .synthesize_pcm(settings, "Hallo.", Some(TtsEngineKind::Kokoro), None, Some("martin"), Some(lang), None, Some(accel), true)
                .await;
            let res = rt
                .tts
                .synthesize_pcm(settings, phrase, Some(TtsEngineKind::Kokoro), None, Some("martin"), Some(lang), None, Some(accel), true)
                .await;
            match res {
                Ok((_, meta)) => {
                    let score = 0.65 * meta.ttfb_ms as f32 + 0.35 * meta.total_ms as f32;
                    out.push(TtsBenchCandidate {
                        id: format!("kokoro:martin:{}", accel.as_str()),
                        engine: TtsEngineKind::Kokoro,
                        model: "kokoro-82m-onnx".to_string(),
                        voice: "martin".to_string(),
                        accelerator: accel,
                        provider,
                        device_class: dev_class,
                        streaming: true,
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
            remote_specs.push((TtsEngineKind::QwenTts, settings.tts_qwen_model.clone(), "qwen_default".into(), true));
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

fn distinct_accel_modes() -> Vec<(SttAccelerator, String, String)> {
    let mut modes = Vec::new();
    let mut seen_providers = std::collections::HashSet::new();
    for acc in [SttAccelerator::Cpu, SttAccelerator::Gpu, SttAccelerator::Npu, SttAccelerator::Hybrid] {
        let hw = detect_hardware(acc);
        let key = format!("{}|{}", hw.active_provider, hw.hybrid_plan.as_deref().unwrap_or(""));
        if acc == SttAccelerator::Cpu || seen_providers.insert(key.clone()) {
            seen_providers.insert(key);
            let is_cpu_fallback = hw.active_provider.to_ascii_lowercase().contains("fallback");
            let dev = if is_cpu_fallback {
                "cpu"
            } else {
                match acc {
                    SttAccelerator::Gpu => "gpu",
                    SttAccelerator::Npu => "npu",
                    SttAccelerator::Hybrid => "hybrid",
                    _ => "cpu",
                }
            };
            modes.push((acc, hw.active_provider, dev.to_string()));
        }
    }
    modes
}

fn build_recommendation(stt: &[SttBenchCandidate], tts: &[TtsBenchCandidate], settings: &VoiceSettings) -> BenchmarkRecommendation {
    let best_stt = stt.iter().find(|c| c.ok);
    let best_tts = tts.iter().find(|c| c.ok);

    let (stt_id, stt_mode, stt_model, stt_accelerator, stt_warm_ms, stt_reason) = match best_stt {
        Some(c) => (
            Some(c.id.clone()),
            Some(c.mode),
            Some(c.model.clone()),
            Some(c.accelerator),
            Some(c.warm_ms),
            format!("Fastest verified STT: {} on {} ({} ms warm, RTF {:.3})", c.model, c.provider, c.warm_ms, c.rtf),
        ),
        None => (None, None, None, None, None, "No STT candidate succeeded during benchmark".to_string()),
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
                "Lowest-latency TTS: {} ({}) on {} (TTFB {} ms, total {} ms, RTF {:.3})",
                c.model, c.voice, c.provider, c.ttfb_ms, c.total_ms, c.rtf
            ),
        ),
        None => (None, None, None, None, None, None, None, "No TTS candidate succeeded during benchmark".to_string()),
    };

    let eos = if stt_warm_ms.unwrap_or(500) <= 250 {
        EosMode::UltraFast
    } else if stt_warm_ms.unwrap_or(500) <= 500 {
        EosMode::Fast
    } else {
        settings.finished_speaking
    };
    let eos_ms = (eos.silence_seconds() * 1000.0) as u64;
    let estimated_voice_pipeline_ms = eos_ms + stt_warm_ms.unwrap_or(180) + 8 + tts_ttfb_ms.unwrap_or(50);

    BenchmarkRecommendation {
        stt_id,
        stt_mode,
        stt_model,
        stt_accelerator,
        stt_warm_ms,
        stt_reason,
        tts_id,
        tts_engine,
        tts_model,
        tts_voice,
        tts_accelerator,
        tts_ttfb_ms,
        tts_total_ms,
        tts_reason,
        estimated_voice_pipeline_ms,
        recommended_eos: eos,
        applied: false,
    }
}

fn round3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}
