//! LLM Refinement Auto-Benchmark across built-in Pure-Rust GGUF (CPU),
//! ONNX LLM (CPU / GPU / NPU / Hybrid), and configured external LLM endpoints.

use crate::llm::{chat_turn, global_local_llm, ChatMessage, ChatRequest, LlmEndpoint, LlmProviderKind};
use crate::voice::accel::{detect_hardware, has_dynamic_gpu_ep, has_npu_ep, SttAccelerator};
use crate::voice::models::find_spec;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmBenchCandidate {
    pub id: String,
    pub provider: String,
    pub model: String,
    pub title: String,
    #[serde(default)]
    pub backend: String, // "gguf" | "onnx" | "remote"
    #[serde(default)]
    pub accelerator: Option<SttAccelerator>,
    #[serde(default)]
    pub engine_provider: String,
    pub device_class: String, // "gpu" | "npu" | "hybrid" | "cpu" | "local-http" | "cloud"
    pub cold_ms: u64,
    pub ttft_ms: u64,
    pub total_ms: u64,
    pub tok_per_s: f32,
    #[serde(default)]
    pub cached_prefix_tokens: usize,
    pub ok: bool,
    pub sample_reply: String,
    pub error: Option<String>,
}

pub async fn bench_all_llm(active_endpoint: Option<&LlmEndpoint>, lang: &str) -> Vec<LlmBenchCandidate> {
    let mut out = Vec::new();
    let gpu_ep_ready = has_dynamic_gpu_ep();
    let npu_ep_ready = has_npu_ep();
    let hw_auto = detect_hardware(SttAccelerator::Auto);

    // 1. Benchmark all installed built-in Pure-Rust GGUF (CPU) and ONNX (CPU / Hybrid / GPU / NPU) LLM models.
    let local_keys = global_local_llm().installed_keys();
    for key in local_keys {
        let is_onnx = find_spec(&key).is_some_and(|s| s.family == "onnx_llm");
        let accels: Vec<(SttAccelerator, Option<String>)> = if is_onnx {
            vec![
                (SttAccelerator::Cpu, None),
                (
                    SttAccelerator::Hybrid,
                    (!gpu_ep_ready && !npu_ep_ready)
                        .then(|| "Hybrid requires a dynamic GPU or NPU ONNX Execution Provider alongside CPU".to_string()),
                ),
                (
                    SttAccelerator::Gpu,
                    (!gpu_ep_ready).then(|| {
                        hw_auto
                            .detected_gpu
                            .as_ref()
                            .map(|g| format!("{g} detected — build with voice-dynamic + ORT_DYLIB_PATH for ONNX GPU EP"))
                            .unwrap_or_else(|| "No GPU device detected".to_string())
                    }),
                ),
                (
                    SttAccelerator::Npu,
                    (!npu_ep_ready).then(|| {
                        hw_auto
                            .detected_npu
                            .as_ref()
                            .map(|n| format!("{n} detected — requires VitisAI / OpenVINO ORT Execution Provider"))
                            .unwrap_or_else(|| "No NPU device detected".to_string())
                    }),
                ),
            ]
        } else {
            vec![(SttAccelerator::Cpu, None)]
        };

        for (accel, unavail) in accels {
            let dev_class = if !is_onnx {
                "cpu"
            } else {
                match accel {
                    SttAccelerator::Gpu => "gpu",
                    SttAccelerator::Npu => "npu",
                    SttAccelerator::Hybrid => "hybrid",
                    _ => "cpu",
                }
            };
            if let Some(reason) = unavail {
                let title = find_spec(&key).map(|s| s.title.to_string()).unwrap_or_else(|| key.clone());
                out.push(LlmBenchCandidate {
                    id: format!("local:{key}:{}", accel.as_str()),
                    provider: "local".to_string(),
                    model: key.clone(),
                    title,
                    backend: "onnx".to_string(),
                    accelerator: Some(accel),
                    engine_provider: format!("{} unavailable", dev_class.to_uppercase()),
                    device_class: dev_class.to_string(),
                    cold_ms: 0,
                    ttft_ms: 0,
                    total_ms: 0,
                    tok_per_s: 0.0,
                    cached_prefix_tokens: 0,
                    ok: false,
                    sample_reply: String::new(),
                    error: Some(reason),
                });
                continue;
            }

            let k = key.clone();
            let l = lang.to_string();
            let sample = tokio::time::timeout(
                std::time::Duration::from_secs(35),
                tokio::task::spawn_blocking(move || global_local_llm().benchmark_model_with_accel(&k, accel, &l, true)),
            )
            .await;

            match sample {
                Ok(Ok(s)) => {
                    out.push(LlmBenchCandidate {
                        id: format!("local:{}:{}", s.model, accel.as_str()),
                        provider: "local".to_string(),
                        model: s.model,
                        title: s.title,
                        backend: s.backend,
                        accelerator: Some(s.accelerator),
                        engine_provider: s.provider,
                        device_class: s.device_class,
                        cold_ms: s.cold_ms,
                        ttft_ms: s.ttft_ms,
                        total_ms: s.total_ms,
                        tok_per_s: (s.tok_per_s * 10.0).round() / 10.0,
                        cached_prefix_tokens: s.cached_prefix_tokens,
                        ok: s.ok,
                        sample_reply: s.sample_reply,
                        error: s.error,
                    });
                }
                _ => {
                    let title = find_spec(&key).map(|s| s.title.to_string()).unwrap_or_else(|| key.clone());
                    out.push(LlmBenchCandidate {
                        id: format!("local:{key}:{}", accel.as_str()),
                        provider: "local".to_string(),
                        model: key.clone(),
                        title,
                        backend: if is_onnx { "onnx" } else { "gguf" }.to_string(),
                        accelerator: Some(accel),
                        engine_provider: format!("{} timeout", dev_class.to_uppercase()),
                        device_class: dev_class.to_string(),
                        cold_ms: 0,
                        ttft_ms: 0,
                        total_ms: 35_000,
                        tok_per_s: 0.0,
                        cached_prefix_tokens: 0,
                        ok: false,
                        sample_reply: String::new(),
                        error: Some("Benchmark timed out after 35s".to_string()),
                    });
                }
            }
        }
    }

    // 2. Also benchmark any configured external LLM endpoint apples-to-apples!
    if let Some(ep) = active_endpoint.filter(|e| !e.is_native_local()) {
        let is_de = lang.to_ascii_lowercase().starts_with("de");
        let sys = if is_de {
            "Formuliere die Smart-Home-Antwort kurz und natürlich in einem Satz um. Behalte alle Fakten exakt bei."
        } else {
            "Rephrase the smart-home reply briefly and naturally in one sentence. Keep all facts exact."
        };
        let usr = if is_de { "Fakt: Heizung im Wohnzimmer steht auf 21 Grad." } else { "Fact: Living room heating is set to 21 degrees." };
        let req = ChatRequest {
            messages: vec![ChatMessage::new("system", sys), ChatMessage::new("user", usr)],
            stream: Some(false),
            temperature: Some(0.0),
            max_tokens: Some(32),
            tools: None,
            tool_choice: None,
            kv_slot: Some("bench:llm".into()),
        };
        let t0 = Instant::now();
        let res = tokio::time::timeout(std::time::Duration::from_secs(15), chat_turn(ep, req)).await;
        let total_ms = t0.elapsed().as_millis() as u64;
        let dev = if ep.is_local() { "local-http" } else { "cloud" };
        match res {
            Ok(Ok(turn)) => {
                let comp = turn.usage.and_then(|u| u.completion_tokens).unwrap_or(12).max(1) as f32;
                let tps = ((comp * 1000.0) / (total_ms.max(1) as f32) * 10.0).round() / 10.0;
                out.push(LlmBenchCandidate {
                    id: format!("{}:{}", ep.provider.as_str(), ep.model),
                    provider: ep.provider.as_str().to_string(),
                    model: ep.model.clone(),
                    title: format!("{} ({})", ep.model, ep.provider.as_str()),
                    backend: "remote".to_string(),
                    accelerator: None,
                    engine_provider: ep.provider.as_str().to_string(),
                    device_class: dev.to_string(),
                    cold_ms: total_ms,
                    ttft_ms: total_ms,
                    total_ms,
                    tok_per_s: tps,
                    cached_prefix_tokens: 0,
                    ok: !turn.text.trim().is_empty(),
                    sample_reply: turn.text.trim().to_string(),
                    error: None,
                });
            }
            Ok(Err(err)) => {
                out.push(LlmBenchCandidate {
                    id: format!("{}:{}", ep.provider.as_str(), ep.model),
                    provider: ep.provider.as_str().to_string(),
                    model: ep.model.clone(),
                    title: format!("{} ({})", ep.model, ep.provider.as_str()),
                    backend: "remote".to_string(),
                    accelerator: None,
                    engine_provider: ep.provider.as_str().to_string(),
                    device_class: dev.to_string(),
                    cold_ms: total_ms,
                    ttft_ms: 0,
                    total_ms,
                    tok_per_s: 0.0,
                    cached_prefix_tokens: 0,
                    ok: false,
                    sample_reply: String::new(),
                    error: Some(err.to_string()),
                });
            }
            Err(_) => {
                out.push(LlmBenchCandidate {
                    id: format!("{}:{}", ep.provider.as_str(), ep.model),
                    provider: ep.provider.as_str().to_string(),
                    model: ep.model.clone(),
                    title: format!("{} ({})", ep.model, ep.provider.as_str()),
                    backend: "remote".to_string(),
                    accelerator: None,
                    engine_provider: ep.provider.as_str().to_string(),
                    device_class: dev.to_string(),
                    cold_ms: 15_000,
                    ttft_ms: 0,
                    total_ms: 15_000,
                    tok_per_s: 0.0,
                    cached_prefix_tokens: 0,
                    ok: false,
                    sample_reply: String::new(),
                    error: Some("LLM refinement benchmark timed out (>15s)".to_string()),
                });
            }
        }
    }

    out.sort_by(|a, b| b.ok.cmp(&a.ok).then_with(|| a.total_ms.cmp(&b.total_ms)));
    out
}

pub fn build_local_endpoint(model_key: &str) -> Result<LlmEndpoint, String> {
    LlmEndpoint::from_parts(crate::llm::LOCAL_LLM_BASE_URL, "", model_key)
        .map(|ep| ep.with_provider(LlmProviderKind::Local).with_thinking(false))
        .map_err(|e| e.to_string())
}
