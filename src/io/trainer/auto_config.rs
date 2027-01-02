//! Lotse automatic hardware-aware configuration for Klar NLU, Klar Voice, TTS LRU Cache,
//! and the built-in Pure-Rust GGUF LLM engine.

use super::args::arg_str;
use super::reads::with_view;
use crate::io::state::AppState;
use crate::llm::{global_local_llm, DEFAULT_LOCAL_LLM_MODEL};
use crate::voice::accel::{detect_hardware, SttAccelerator};
use crate::voice::benchmark::{load_last_benchmark, run_auto_benchmark_full};
use crate::voice::benchmark_llm::build_local_endpoint;
use crate::voice::config::{EosMode, UpstreamMode, VoiceSettingsPatch};
use crate::voice::tts::TtsEngineKind;
use serde_json::{json, Value};
use std::sync::Arc;

pub async fn inspect_voice_and_llm(state: &AppState) -> Result<Value, String> {
    let voice_settings = state.voice.settings.get();
    let hw = detect_hardware(voice_settings.stt_accelerator);
    let tts_status = state.voice.tts.status(&voice_settings);
    let local_llm = global_local_llm().status();
    let active_llm = state.llm.lock().await.as_ref().map(|e| e.public());
    let last_bench = load_last_benchmark(&state.voice.voice_dir);
    let models = state.voice.models.list();
    let stt_installed: Vec<String> = models.iter().filter(|m| m.role == "stt" && m.present).map(|m| m.key.clone()).collect();
    let tts_installed: Vec<String> = models.iter().filter(|m| m.role == "tts" && m.present).map(|m| m.key.clone()).collect();
    let llm_installed: Vec<String> = models.iter().filter(|m| m.role == "llm" && m.present).map(|m| m.key.clone()).collect();

    Ok(with_view(
        "engine",
        json!({
            "hardware": {
                "cpu_cores": hw.cpu_cores,
                "arch": hw.arch,
                "active_provider": hw.active_provider,
                "detected_gpu": hw.detected_gpu,
                "detected_npu": hw.detected_npu,
                "rust_llm_simd": local_llm.simd,
                "rust_llm_threads": local_llm.threads,
            },
            "active_llm": active_llm,
            "local_rust_llm": local_llm,
            "voice": {
                "stt_mode": voice_settings.stt_upstream_mode,
                "local_stt_model": voice_settings.local_stt_model,
                "stt_accelerator": voice_settings.stt_accelerator,
                "finished_speaking": voice_settings.finished_speaking,
                "tts_engine": voice_settings.tts_engine,
                "tts_voice": voice_settings.tts_voice,
                "tts_streaming": voice_settings.tts_streaming,
                "tts_cache_enabled": voice_settings.tts_cache_enabled,
                "tts_cache_max_entries": voice_settings.tts_cache_max_entries,
                "tts_cache_max_mb": voice_settings.tts_cache_max_mb,
                "tts_cache_ttl_s": voice_settings.tts_cache_ttl_s,
                "tts_cache_used_entries": tts_status.cache_entries,
                "tts_cache_used_bytes": tts_status.cache_bytes,
                "tts_cache_hit_rate": tts_status.cache_hit_rate,
            },
            "installed": {
                "stt": stt_installed,
                "tts": tts_installed,
                "llm": llm_installed,
            },
            "last_benchmark_ms": last_bench.map(|b| b.recommendation.estimated_voice_pipeline_ms),
        }),
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutoProfile {
    Turbo,
    Balanced,
    PrivacyLocal,
    LowRam,
    BenchmarkAuto,
}

impl AutoProfile {
    fn parse(raw: Option<&str>) -> Self {
        match raw.unwrap_or("balanced").trim().to_ascii_lowercase().as_str() {
            "turbo" | "fast" | "ultra" => Self::Turbo,
            "privacy_local" | "local" | "offline" | "privacy" => Self::PrivacyLocal,
            "low_ram" | "light" | "pi" | "rpi" => Self::LowRam,
            "benchmark_auto" | "benchmark" | "auto_benchmark" => Self::BenchmarkAuto,
            _ => Self::Balanced,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Turbo => "turbo",
            Self::Balanced => "balanced",
            Self::PrivacyLocal => "privacy_local",
            Self::LowRam => "low_ram",
            Self::BenchmarkAuto => "benchmark_auto",
        }
    }
}

pub fn preview_auto_configure(_state: &AppState, args: &Value) -> Result<Value, String> {
    let profile = AutoProfile::parse(arg_str(args, "profile").ok());
    let hw = detect_hardware(SttAccelerator::Auto);
    let recommended_llm = pick_llm_for_profile(profile, hw.cpu_cores, arg_str(args, "local_llm_model").ok());
    let (cache_entries, cache_mb, eos) = profile_voice_defaults(profile, args);
    Ok(json!({
        "ok": true,
        "errors": [],
        "warnings": [],
        "dry_run": [],
        "plan": {
            "profile": profile.as_str(),
            "eos": eos,
            "tts_cache_max_entries": cache_entries,
            "tts_cache_max_mb": cache_mb,
            "recommended_local_llm": recommended_llm,
            "cpu_cores": hw.cpu_cores,
            "detected_gpu": hw.detected_gpu,
        }
    }))
}

pub async fn apply_auto_configure(state: &AppState, args: &Value) -> Result<Value, String> {
    let profile = AutoProfile::parse(arg_str(args, "profile").ok());
    let download_missing = args.get("download_missing").and_then(Value::as_bool).unwrap_or(false);
    let run_benchmark = args.get("run_benchmark").and_then(Value::as_bool).unwrap_or(profile == AutoProfile::BenchmarkAuto);
    let current_voice = state.voice.settings.get();
    let hw = detect_hardware(SttAccelerator::Auto);
    let target_llm = pick_llm_for_profile(profile, hw.cpu_cores, arg_str(args, "local_llm_model").ok());
    let (cache_entries, cache_mb, eos) = profile_voice_defaults(profile, args);
    let cache_ttl = args.get("tts_cache_ttl_s").and_then(Value::as_u64).unwrap_or(0);

    let mut applied_notes: Vec<String> = Vec::new();
    let mut queued_downloads: Vec<String> = Vec::new();

    // 1. Voice & Configurable LRU Cache patch
    let mut vpatch = VoiceSettingsPatch {
        finished_speaking: Some(eos),
        trailing_silence_s: Some(if matches!(profile, AutoProfile::Turbo) { 0.02 } else { 0.08 }),
        auto_asr_boost: Some(true),
        auto_stt_repair: Some(true),
        asr_boost_full_commands: Some(true),
        tts_streaming: Some(true),
        tts_cache_enabled: Some(true),
        tts_cache_max_entries: Some(cache_entries),
        tts_cache_max_mb: Some(cache_mb),
        tts_cache_ttl_s: Some(cache_ttl),
        stt_accelerator: Some(if hw.detected_gpu.is_some() || hw.detected_npu.is_some() {
            SttAccelerator::Auto
        } else {
            SttAccelerator::Cpu
        }),
        tts_accelerator: Some(SttAccelerator::Auto),
        llm_accelerator: Some(
            arg_str(args, "llm_accelerator").ok().and_then(SttAccelerator::from_str_loose).unwrap_or(SttAccelerator::Auto),
        ),
        ..Default::default()
    };

    if profile == AutoProfile::LowRam {
        vpatch.speaker_model = Some("light".into());
        if state.voice.local_stt.is_model_installed("whisper-base") || download_missing {
            vpatch.local_stt_model = Some("whisper-base".into());
            vpatch.stt_upstream_mode = Some(UpstreamMode::LocalOnnx);
            if download_missing && !state.voice.local_stt.is_model_installed("whisper-base") {
                queue_model_download(state, "whisper-base", &mut queued_downloads);
            }
        }
        if state.voice.tts.piper.is_available() {
            vpatch.tts_engine = Some(TtsEngineKind::Piper);
        }
    } else if profile == AutoProfile::PrivacyLocal {
        vpatch.stt_upstream_mode = Some(UpstreamMode::LocalOnnx);
        let best_stt = ["parakeet-tdt-0.6b-v3", "whisper-small", "whisper-base"]
            .into_iter()
            .find(|k| state.voice.local_stt.is_model_installed(k))
            .unwrap_or("whisper-small");
        vpatch.local_stt_model = Some(best_stt.to_string());
        if state.voice.tts.piper.is_available() {
            vpatch.tts_engine = Some(TtsEngineKind::Piper);
        } else if state.voice.tts.kokoro.is_available(&current_voice.tts_kokoro_dir) {
            vpatch.tts_engine = Some(TtsEngineKind::Kokoro);
        }
        if download_missing && !state.voice.local_stt.is_model_installed(best_stt) {
            queue_model_download(state, best_stt, &mut queued_downloads);
        }
    } else if profile == AutoProfile::Turbo {
        vpatch.tts_speed = Some(1.08);
    }

    let updated_voice = state.voice.settings.update(vpatch)?;
    state.voice.local_stt.clear_cache();
    state.voice.tts.clear_cache();
    state.voice.tts.reconfigure_cache(&updated_voice);
    state.voice.invalidate_asr_boost_cache();
    crate::llm::set_local_llm_accelerator(updated_voice.llm_accelerator);
    applied_notes.push(format!("Voice EOS={eos:?}, LRU Cache={cache_entries} Einträge / {cache_mb} MB"));

    // 2. Built-in Rust GGUF LLM activation (or queued download if requested)
    let active_llm = state.llm.lock().await.clone();
    let local_installed = global_local_llm().installed_keys();
    let explicit_llm = arg_str(args, "local_llm_model").ok().map(str::trim).filter(|s| !s.is_empty());
    let should_use_local = explicit_llm.is_some()
        || profile == AutoProfile::PrivacyLocal
        || active_llm.is_none()
        || active_llm.as_ref().is_some_and(|e| e.is_native_local());
    let mut llm_activated: Option<String> = None;

    if should_use_local {
        let valid_target = crate::voice::models::find_spec(target_llm).is_some_and(|s| s.role == "llm");
        let ready_key = if local_installed.iter().any(|k| k == target_llm) {
            Some(target_llm.to_string())
        } else if explicit_llm.is_none() {
            local_installed.first().cloned()
        } else {
            None
        };
        if let Some(key) = ready_key {
            if let Ok(ep) = build_local_endpoint(&key) {
                if crate::io::llm::save_endpoint(&state.data_dir, &ep).is_ok() {
                    *state.llm.lock().await = Some(ep);
                    llm_activated = Some(key.clone());
                    applied_notes.push(format!("Klar Rust LLM aktiviert: {key} (No-Think)"));
                }
            }
        } else if download_missing && valid_target {
            queue_model_download(state, target_llm, &mut queued_downloads);
            if let Ok(ep) = build_local_endpoint(target_llm) {
                if crate::io::llm::save_endpoint(&state.data_dir, &ep).is_ok() {
                    *state.llm.lock().await = Some(ep);
                    llm_activated = Some(target_llm.to_string());
                    applied_notes.push(format!("Download gestartet & Klar Rust LLM vorkonfiguriert: {target_llm}"));
                }
            }
        }
    }

    // 3. Engine settings (refine_speech on status when an LLM is ready/configured, satellite_followup, safety)
    let has_llm_now = state.llm.lock().await.is_some();
    let engine_patch = json!({
        "confirm_risky_actions": true,
        "satellite_followup": true,
        "refine_speech": has_llm_now && profile != AutoProfile::LowRam,
        "refine_bands": if has_llm_now && profile != AutoProfile::LowRam { json!(["status"]) } else { json!([]) },
    });
    if super::settings::apply_engine(state, &engine_patch).await.is_ok() {
        applied_notes.push(if has_llm_now && profile != AutoProfile::LowRam {
            "Engine: Status-Veredelung aktiv · Sicherheits-Rückfrage an".into()
        } else {
            "Engine: Deterministische NLU (<2 ms) · Sicherheits-Rückfrage an".into()
        });
    }

    // 4. Optional live hardware benchmark (STT + TTS + LLM) with auto-apply
    let mut benchmark_summary = Value::Null;
    if run_benchmark {
        let ep_now = state.llm.lock().await.clone();
        if let Ok(report) =
            run_auto_benchmark_full(&state.voice, true, true, true, ep_now.as_ref(), true, Some(&updated_voice.default_language)).await
        {
            if report.recommendation.llm_provider.as_deref() == Some("local") {
                if let Some(model_key) = report.recommendation.llm_model.as_deref() {
                    if let Ok(ep) = build_local_endpoint(model_key) {
                        let mut llm_guard = state.llm.lock().await;
                        if llm_guard.as_ref().is_none_or(|cur| cur.is_native_local())
                            && crate::io::llm::save_endpoint(&state.data_dir, &ep).is_ok()
                        {
                            *llm_guard = Some(ep);
                            llm_activated = Some(model_key.to_string());
                        }
                    }
                }
            }
            benchmark_summary = json!({
                "estimated_voice_pipeline_ms": report.recommendation.estimated_voice_pipeline_ms,
                "stt_reason": report.recommendation.stt_reason,
                "tts_reason": report.recommendation.tts_reason,
                "llm_reason": report.recommendation.llm_reason,
            });
            applied_notes.push(format!("Auto-Benchmark angewendet (~{} ms)", report.recommendation.estimated_voice_pipeline_ms));
        }
    }

    Ok(with_view(
        "engine",
        json!({
            "saved": true,
            "profile": profile.as_str(),
            "applied": applied_notes,
            "llm_activated": llm_activated,
            "queued_downloads": queued_downloads,
            "benchmark": benchmark_summary,
            "voice_settings": state.voice.settings.get().redacted(),
        }),
    ))
}

fn pick_llm_for_profile(profile: AutoProfile, cores: usize, explicit: Option<&str>) -> &str {
    if let Some(m) = explicit.filter(|s| !s.trim().is_empty()) {
        return m;
    }
    let has_accel_ep = crate::voice::accel::has_dynamic_gpu_ep() || crate::voice::accel::has_npu_ep();
    match profile {
        AutoProfile::LowRam => {
            if has_accel_ep {
                "smollm2-360m-onnx"
            } else {
                "smollm2-360m-q4"
            }
        }
        AutoProfile::Turbo => {
            if has_accel_ep {
                "qwen3-0.6b-onnx"
            } else {
                "qwen3-0.6b-q4"
            }
        }
        AutoProfile::PrivacyLocal | AutoProfile::Balanced | AutoProfile::BenchmarkAuto => {
            if has_accel_ep {
                "qwen3-0.6b-onnx"
            } else if cores <= 4 {
                "qwen2.5-0.5b-q4"
            } else {
                DEFAULT_LOCAL_LLM_MODEL
            }
        }
    }
}

fn profile_voice_defaults(profile: AutoProfile, args: &Value) -> (usize, usize, EosMode) {
    let (def_entries, def_mb, eos) = match profile {
        AutoProfile::Turbo => (256, 64, EosMode::Turbo),
        AutoProfile::Balanced | AutoProfile::BenchmarkAuto => (192, 48, EosMode::Fast),
        AutoProfile::PrivacyLocal => (256, 64, EosMode::Fast),
        AutoProfile::LowRam => (64, 16, EosMode::Default),
    };
    let entries = args.get("tts_cache_max_entries").and_then(Value::as_u64).map(|v| v as usize).unwrap_or(def_entries).clamp(16, 2048);
    let mb = args.get("tts_cache_max_mb").and_then(Value::as_u64).map(|v| v as usize).unwrap_or(def_mb).clamp(4, 512);
    (entries, mb, eos)
}

fn queue_model_download(state: &AppState, key: &str, queued: &mut Vec<String>) {
    if crate::voice::models::find_spec(key).is_none() || state.voice.models.is_model_ready(key) || state.voice.models.is_downloading(key) {
        return;
    }
    let id = key.to_string();
    state.voice.models.mark_queued(std::slice::from_ref(&id));
    queued.push(id.clone());
    let voice = Arc::clone(&state.voice);
    tokio::spawn(async move {
        if voice.models.download(&id).await.is_ok() {
            let v = Arc::clone(&voice);
            let _ = tokio::task::spawn_blocking(move || v.reload_models()).await;
        }
    });
}
