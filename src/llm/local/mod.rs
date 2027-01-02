//! In-process Native Rust Local LLM Runtime supporting:
//! - Pure-Rust GGUF (`Q4_K`, `Q5_K`, `Q6_K`, `Q4_0`, `Q8_0`, `F16`) with persistent lock-free worker pool + System-Prompt KV Prefix Cache
//! - ONNX Runtime (`ort`) GPU / NPU / Hybrid / CPU Execution Providers (CUDA, ROCm, DirectML, CoreML, WebGPU, AMD XDNA VitisAI, OpenVINO, QNN)

pub mod gemma4;
pub mod gguf;
pub mod model;
pub mod onnx_llm;
pub mod pool;
pub mod quant;
pub mod tokenizer;

use crate::llm::think::{strip_think_tags, ThinkStreamFilter};
use crate::llm::types::{ChatMessage, ChatRequest, CompletionTurn, LlmError, TokenUsage};
use crate::voice::accel::{detect_hardware, has_dynamic_gpu_ep, has_npu_ep, SttAccelerator};
use crate::voice::models::{find_spec, MODEL_SPECS};
use gemma4::{Gemma4KvSession, Gemma4Model};
use gguf::GgufFile;
use model::{GenerateParams, KvSession, LocalTransformer};
#[cfg(feature = "voice-onnx")]
use onnx_llm::OnnxLlmSession;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

pub const LOCAL_LLM_BASE_URL: &str = "local://klar-rust";
pub const DEFAULT_LOCAL_LLM_MODEL: &str = "qwen3-0.6b-q4";

enum LoadedBackend {
    Gguf(Box<(LocalTransformer, KvSession)>),
    Gemma4(Box<(Gemma4Model, Gemma4KvSession)>),
    #[cfg(feature = "voice-onnx")]
    Onnx(Box<OnnxLlmSession>),
}

struct LoadedModel {
    key: String,
    accel: SttAccelerator,
    provider: String,
    backend: LoadedBackend,
    load_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalLlmModelInfo {
    pub key: String,
    pub title: String,
    pub filename: String,
    pub backend: String, // "gguf" | "onnx"
    pub supports_gpu_npu: bool,
    pub languages: String,
    pub approx_mb: f32,
    pub recommended: bool,
    pub present: bool,
    pub loaded: bool,
    pub license: String,
    pub project_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalLlmStatus {
    pub engine: String,
    pub threads: usize,
    pub simd: String,
    pub accelerator: SttAccelerator,
    pub active_provider: String,
    pub detected_gpu: Option<String>,
    pub detected_npu: Option<String>,
    pub hybrid_plan: Option<String>,
    pub loaded_model: Option<String>,
    pub load_ms: Option<u64>,
    pub kv_prefix_tokens: usize,
    pub models: Vec<LocalLlmModelInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalLlmBenchSample {
    pub model: String,
    pub title: String,
    pub backend: String,
    pub accelerator: SttAccelerator,
    pub provider: String,
    pub device_class: String, // "gpu" | "npu" | "hybrid" | "cpu"
    pub cold_ms: u64,
    pub ttft_ms: u64,
    pub total_ms: u64,
    pub tok_per_s: f32,
    pub cached_prefix_tokens: usize,
    pub sample_reply: String,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct LoadedMeta {
    key: Option<String>,
    provider: Option<String>,
    load_ms: Option<u64>,
    kv_prefix_tokens: usize,
}

pub struct LocalLlmRuntime {
    models_dir: Mutex<PathBuf>,
    accelerator: Mutex<SttAccelerator>,
    threads: usize,
    loaded: Mutex<Option<LoadedModel>>,
    /// Lock-free / short-lived metadata mirror so `status()` never stalls Tokio workers during generation.
    meta: RwLock<LoadedMeta>,
}

static GLOBAL_LOCAL_LLM: OnceLock<Arc<LocalLlmRuntime>> = OnceLock::new();

pub fn global_local_llm() -> Arc<LocalLlmRuntime> {
    Arc::clone(GLOBAL_LOCAL_LLM.get_or_init(|| {
        let dir = std::env::var("KLAR_DATA_DIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(".")).join("voice").join("models");
        Arc::new(LocalLlmRuntime::new(dir))
    }))
}

pub fn register_models_dir(models_dir: PathBuf) {
    let rt = global_local_llm();
    *rt.models_dir.lock() = models_dir;
}

pub fn set_local_llm_accelerator(accel: SttAccelerator) {
    global_local_llm().set_accelerator(accel);
}

impl LocalLlmRuntime {
    pub fn new(models_dir: PathBuf) -> Self {
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let threads = cores.clamp(1, 8);
        Self {
            models_dir: Mutex::new(models_dir),
            accelerator: Mutex::new(SttAccelerator::Auto),
            threads,
            loaded: Mutex::new(None),
            meta: RwLock::new(LoadedMeta::default()),
        }
    }

    pub fn models_dir(&self) -> PathBuf {
        self.models_dir.lock().clone()
    }

    pub fn accelerator(&self) -> SttAccelerator {
        *self.accelerator.lock()
    }

    pub fn set_accelerator(&self, accel: SttAccelerator) {
        let mut guard = self.accelerator.lock();
        if *guard != accel {
            *guard = accel;
            drop(guard);
            if let Some(mut loaded) = self.loaded.try_lock() {
                *loaded = None;
                *self.meta.write() = LoadedMeta::default();
            }
        }
    }

    pub fn simd_label() -> &'static str {
        #[cfg(target_arch = "x86_64")]
        {
            if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
                return "AVX2+FMA";
            }
            "SSE2"
        }
        #[cfg(target_arch = "aarch64")]
        {
            "NEON"
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            "Scalar"
        }
    }

    pub fn is_model_installed(&self, key: &str) -> bool {
        let Some(spec) = find_spec(key).filter(|s| s.role == "llm") else {
            return false;
        };
        let dir = self.models_dir();
        if spec.bundle_files.is_empty() {
            dir.join(spec.filename).is_file()
        } else {
            let bdir = dir.join(spec.key);
            spec.bundle_files.iter().all(|bf| bdir.join(bf.local_name).is_file())
        }
    }

    pub fn resolve_model_path(&self, model_key: &str) -> Result<(String, PathBuf, bool), String> {
        let dir = self.models_dir();
        let trimmed = model_key.trim();
        if let Some(spec) = find_spec(trimmed).filter(|s| s.role == "llm") {
            let is_onnx = spec.family == "onnx_llm";
            if is_onnx {
                let bdir = dir.join(spec.key);
                if spec.bundle_files.iter().all(|bf| bdir.join(bf.local_name).is_file()) {
                    return Ok((spec.key.to_string(), bdir, true));
                }
            } else {
                let path = dir.join(spec.filename);
                if path.is_file() {
                    return Ok((spec.key.to_string(), path, false));
                }
            }
            return Err(format!("Local Rust LLM model '{}' is not downloaded yet ({})", spec.title, spec.key));
        }
        if !trimmed.contains('/') && !trimmed.contains('\\') && !trimmed.contains("..") && trimmed.ends_with(".gguf") {
            let path = dir.join(trimmed);
            if path.is_file() {
                return Ok((trimmed.to_string(), path, false));
            }
        }
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            if let Some(best) = self.first_installed_key() {
                return self.resolve_model_path(&best);
            }
        }
        Err(format!("Local Rust LLM model '{trimmed}' is not installed — download a compact GGUF or ONNX model in Settings"))
    }

    pub fn first_installed_key(&self) -> Option<String> {
        let want_accel_onnx = matches!(self.accelerator(), SttAccelerator::Gpu | SttAccelerator::Npu | SttAccelerator::Hybrid)
            || (self.accelerator() == SttAccelerator::Auto && (has_dynamic_gpu_ep() || has_npu_ep()));
        if want_accel_onnx {
            for spec in MODEL_SPECS.iter().filter(|s| s.role == "llm" && s.family == "onnx_llm") {
                if self.is_model_installed(spec.key) {
                    return Some(spec.key.to_string());
                }
            }
        }
        for spec in MODEL_SPECS.iter().filter(|s| s.role == "llm" && s.recommended) {
            if self.is_model_installed(spec.key) {
                return Some(spec.key.to_string());
            }
        }
        for spec in MODEL_SPECS.iter().filter(|s| s.role == "llm") {
            if self.is_model_installed(spec.key) {
                return Some(spec.key.to_string());
            }
        }
        None
    }

    pub fn installed_keys(&self) -> Vec<String> {
        MODEL_SPECS.iter().filter(|s| s.role == "llm" && self.is_model_installed(s.key)).map(|s| s.key.to_string()).collect()
    }

    pub fn status(&self) -> LocalLlmStatus {
        let accel = self.accelerator();
        let hw = detect_hardware(accel);
        let meta = self.meta.read().clone();
        let loaded_key = meta.key;
        let load_ms = meta.load_ms;
        let active_provider = meta.provider.unwrap_or_else(|| hw.active_provider.clone());
        let kv_prefix_tokens = meta.kv_prefix_tokens;
        let models = MODEL_SPECS
            .iter()
            .filter(|s| s.role == "llm")
            .map(|s| {
                let is_onnx = s.family == "onnx_llm";
                LocalLlmModelInfo {
                    key: s.key.to_string(),
                    title: s.title.to_string(),
                    filename: s.filename.to_string(),
                    backend: if is_onnx { "onnx".into() } else { "gguf".into() },
                    supports_gpu_npu: is_onnx,
                    languages: s.languages.to_string(),
                    approx_mb: s.approx_mb,
                    recommended: s.recommended,
                    present: self.is_model_installed(s.key),
                    loaded: loaded_key.as_deref() == Some(s.key),
                    license: s.license.to_string(),
                    project_url: s.project_url.to_string(),
                }
            })
            .collect();
        let hybrid_plan = hw.hybrid_plan.or_else(|| {
            (accel == SttAccelerator::Hybrid)
                .then(|| "Prefill → GPU/NPU (parallel prompt) · Decode → NPU/CPU (low-latency token loop)".to_string())
        });
        LocalLlmStatus {
            engine: format!("Klar Native Rust LLM ({}, {} threads)", Self::simd_label(), self.threads),
            threads: self.threads,
            simd: Self::simd_label().to_string(),
            accelerator: accel,
            active_provider,
            detected_gpu: hw.detected_gpu,
            detected_npu: hw.detected_npu,
            hybrid_plan,
            loaded_model: loaded_key,
            load_ms,
            kv_prefix_tokens,
            models,
        }
    }

    pub fn unload(&self) {
        *self.loaded.lock() = None;
        *self.meta.write() = LoadedMeta::default();
    }

    fn sync_meta(&self, loaded: &LoadedModel) {
        let kv_prefix_tokens = match &loaded.backend {
            LoadedBackend::Gguf(pair) => pair.1.cached_len(),
            LoadedBackend::Gemma4(pair) => pair.1.cached_len(),
            #[cfg(feature = "voice-onnx")]
            LoadedBackend::Onnx(_) => 0,
        };
        *self.meta.write() = LoadedMeta {
            key: Some(loaded.key.clone()),
            provider: Some(loaded.provider.clone()),
            load_ms: Some(loaded.load_ms),
            kv_prefix_tokens,
        };
    }

    fn ensure_loaded<'a>(
        &self,
        guard: &'a mut Option<LoadedModel>,
        key: &str,
        path: &Path,
        is_onnx: bool,
        accel: SttAccelerator,
        strict: bool,
    ) -> Result<&'a mut LoadedModel, String> {
        let reload = guard.as_ref().is_none_or(|m| m.key != key || (is_onnx && m.accel != accel));
        if reload {
            let t0 = Instant::now();
            let (backend, provider) = if is_onnx {
                #[cfg(feature = "voice-onnx")]
                {
                    let sess = OnnxLlmSession::load(path, accel, self.threads, strict)?;
                    let prov = sess.active_provider.clone();
                    (LoadedBackend::Onnx(Box::new(sess)), prov)
                }
                #[cfg(not(feature = "voice-onnx"))]
                {
                    let _ = (path, accel, strict);
                    return Err("Binary compiled without voice-onnx feature (cannot load ONNX GPU/NPU LLM)".into());
                }
            } else {
                let gguf = GgufFile::load(path)?;
                let is_gemma4 = gguf.meta_str("general.architecture").is_some_and(|a| a.eq_ignore_ascii_case("gemma4"));
                let prov = format!("Pure-Rust GGUF CPU ({}, {}T)", Self::simd_label(), self.threads);
                if is_gemma4 {
                    let model = Gemma4Model::from_gguf(gguf, self.threads)?;
                    let session = model.new_session();
                    (LoadedBackend::Gemma4(Box::new((model, session))), prov)
                } else {
                    let transformer = LocalTransformer::from_gguf(gguf, self.threads)?;
                    let session = transformer.new_session();
                    (LoadedBackend::Gguf(Box::new((transformer, session))), prov)
                }
            };
            let load_ms = t0.elapsed().as_millis() as u64;
            tracing::info!(model = key, is_onnx, accel = accel.as_str(), provider = %provider, load_ms, "Loaded native local LLM");
            *guard = Some(LoadedModel { key: key.to_string(), accel, provider, backend, load_ms });
            if let Some(m) = guard.as_ref() {
                self.sync_meta(m);
            }
        }
        guard.as_mut().ok_or_else(|| "local LLM failed to stay loaded".to_string())
    }

    pub fn complete_sync<F>(
        &self,
        model_key: &str,
        enable_thinking: bool,
        request: &ChatRequest,
        mut on_delta: F,
    ) -> Result<CompletionTurn, LlmError>
    where
        F: FnMut(&str) -> bool,
    {
        let (key, path, is_onnx) = self.resolve_model_path(model_key).map_err(|e| {
            tracing::warn!("local LLM unavailable: {e}");
            LlmError::Transport
        })?;
        let accel = self.accelerator();
        let mut guard = self.loaded.lock();
        let loaded = self.ensure_loaded(&mut guard, &key, &path, is_onnx, accel, false).map_err(|e| {
            tracing::warn!("local LLM load failed: {e}");
            LlmError::Response
        })?;

        let params = GenerateParams {
            max_tokens: usize::try_from(request.max_tokens.unwrap_or(160)).unwrap_or(160).clamp(8, 512),
            temperature: request.temperature.unwrap_or(0.2),
            top_k: 40,
            top_p: 0.9,
            repeat_penalty: 1.08,
        };

        let mut think_filter = (!enable_thinking).then(ThinkStreamFilter::new);
        let mut filtered_delta = |raw_chunk: &str| -> bool {
            if let Some(filter) = think_filter.as_mut() {
                let safe = filter.push(raw_chunk);
                if safe.is_empty() {
                    true
                } else {
                    on_delta(&safe)
                }
            } else {
                on_delta(raw_chunk)
            }
        };

        let out = match &mut loaded.backend {
            LoadedBackend::Gguf(pair) => {
                let (transformer, session) = &mut **pair;
                let prompt = transformer.tokenizer.format_chatml(&request.messages, enable_thinking);
                let prompt_tokens = transformer.tokenizer.encode(&prompt);
                transformer.generate(session, &prompt_tokens, &params, &mut filtered_delta)
            }
            LoadedBackend::Gemma4(pair) => {
                let (model, session) = &mut **pair;
                let prompt = model.tokenizer.format_chatml(&request.messages, enable_thinking);
                let prompt_tokens = model.tokenizer.encode(&prompt);
                model.generate(session, &prompt_tokens, &params, &mut filtered_delta)
            }
            #[cfg(feature = "voice-onnx")]
            LoadedBackend::Onnx(sess) => sess.generate(&request.messages, enable_thinking, &params, &mut filtered_delta),
        }
        .map_err(|e| {
            tracing::warn!("local LLM generation failed: {e}");
            LlmError::Response
        })?;
        self.sync_meta(loaded);
        if let Some(filter) = think_filter.as_mut() {
            let tail = filter.finish();
            if !tail.is_empty() {
                let _ = on_delta(&tail);
            }
        }

        let (text, leaked_think_tag) = if enable_thinking { (out.text, false) } else { strip_think_tags(&out.text) };
        let clean = text.trim().to_string();
        if clean.is_empty() {
            return Err(if leaked_think_tag { LlmError::ThinkingTrap } else { LlmError::Response });
        }
        Ok(CompletionTurn {
            text: clean,
            tool_calls: Vec::new(),
            usage: Some(TokenUsage {
                prompt_tokens: Some(out.prompt_tokens as u64),
                completion_tokens: Some(out.completion_tokens as u64),
                total_tokens: Some((out.prompt_tokens + out.completion_tokens) as u64),
            }),
            leaked_think_tag,
        })
    }

    pub fn benchmark_model(&self, model_key: &str, language: &str) -> LocalLlmBenchSample {
        self.benchmark_model_with_accel(model_key, self.accelerator(), language, false)
    }

    /// Real refinement micro-benchmark for any GGUF or ONNX (CPU / GPU / NPU / Hybrid) model.
    pub fn benchmark_model_with_accel(&self, model_key: &str, accel: SttAccelerator, language: &str, strict: bool) -> LocalLlmBenchSample {
        let (key, path, resolved_onnx) = match self.resolve_model_path(model_key) {
            Ok(tuple) => tuple,
            Err(err) => {
                let spec = find_spec(model_key);
                let title = spec.map(|s| s.title.to_string()).unwrap_or_else(|| model_key.to_string());
                let is_onnx = spec.is_some_and(|s| s.family == "onnx_llm");
                let dev_class = if !is_onnx { "cpu" } else { accel.as_str() };
                return LocalLlmBenchSample {
                    model: model_key.to_string(),
                    title,
                    backend: if is_onnx { "onnx" } else { "gguf" }.into(),
                    accelerator: accel,
                    provider: "Unavailable".into(),
                    device_class: dev_class.into(),
                    cold_ms: 0,
                    ttft_ms: 0,
                    total_ms: 0,
                    tok_per_s: 0.0,
                    cached_prefix_tokens: 0,
                    sample_reply: String::new(),
                    ok: false,
                    error: Some(err),
                };
            }
        };
        let spec = find_spec(&key);
        let title = spec.map(|s| s.title.to_string()).unwrap_or_else(|| key.clone());
        let backend_name = if resolved_onnx { "onnx" } else { "gguf" }.to_string();
        let dev_class = if !resolved_onnx {
            "cpu"
        } else {
            match accel {
                SttAccelerator::Gpu => "gpu",
                SttAccelerator::Npu => "npu",
                SttAccelerator::Hybrid => "hybrid",
                _ => "cpu",
            }
        }
        .to_string();

        let mut guard = self.loaded.lock();
        let t_cold = Instant::now();
        let loaded = match self.ensure_loaded(&mut guard, &key, &path, resolved_onnx, accel, strict) {
            Ok(m) => m,
            Err(err) => {
                return LocalLlmBenchSample {
                    model: key,
                    title,
                    backend: backend_name,
                    accelerator: accel,
                    provider: format!("{} unavailable", dev_class.to_uppercase()),
                    device_class: dev_class,
                    cold_ms: t_cold.elapsed().as_millis() as u64,
                    ttft_ms: 0,
                    total_ms: 0,
                    tok_per_s: 0.0,
                    cached_prefix_tokens: 0,
                    sample_reply: String::new(),
                    ok: false,
                    error: Some(err),
                };
            }
        };
        let cold_ms = t_cold.elapsed().as_millis() as u64;
        let provider = loaded.provider.clone();

        let is_de = language.to_ascii_lowercase().starts_with("de");
        let sys = if is_de {
            "Formuliere die Smart-Home-Antwort kurz und natürlich in einem Satz um. Behalte alle Fakten exakt bei."
        } else {
            "Rephrase the smart-home reply briefly and naturally in one sentence. Keep all facts exact."
        };
        let user1 = if is_de { "Fakt: Licht im Wohnzimmer ist eingeschaltet." } else { "Fact: Living room light is turned on." };
        let user2 =
            if is_de { "Fakt: Heizung im Wohnzimmer steht auf 21 Grad." } else { "Fact: Living room heating is set to 21 degrees." };
        let msgs1 = [ChatMessage::new("system", sys), ChatMessage::new("user", user1)];
        let msgs2 = [ChatMessage::new("system", sys), ChatMessage::new("user", user2)];
        let params = GenerateParams { max_tokens: 24, temperature: 0.0, top_k: 20, top_p: 0.9, repeat_penalty: 1.05 };

        let gen_res = match &mut loaded.backend {
            LoadedBackend::Gguf(pair) => {
                let (transformer, session) = &mut **pair;
                let t1 = transformer.tokenizer.encode(&transformer.tokenizer.format_chatml(&msgs1, false));
                let _ = transformer.generate(session, &t1, &params, |_| true);
                let t2 = transformer.tokenizer.encode(&transformer.tokenizer.format_chatml(&msgs2, false));
                transformer.generate(session, &t2, &params, |_| true)
            }
            LoadedBackend::Gemma4(pair) => {
                let (model, session) = &mut **pair;
                let t1 = model.tokenizer.encode(&model.tokenizer.format_chatml(&msgs1, false));
                let _ = model.generate(session, &t1, &params, |_| true);
                let t2 = model.tokenizer.encode(&model.tokenizer.format_chatml(&msgs2, false));
                model.generate(session, &t2, &params, |_| true)
            }
            #[cfg(feature = "voice-onnx")]
            LoadedBackend::Onnx(sess) => {
                let _ = sess.generate(&msgs1, false, &params, |_| true);
                sess.generate(&msgs2, false, &params, |_| true)
            }
        };

        match gen_res {
            Ok(out) => {
                let (clean, _) = strip_think_tags(&out.text);
                LocalLlmBenchSample {
                    model: key,
                    title,
                    backend: backend_name,
                    accelerator: accel,
                    provider,
                    device_class: dev_class,
                    cold_ms,
                    ttft_ms: out.ttft_ms,
                    total_ms: out.total_ms,
                    tok_per_s: out.tok_per_s,
                    cached_prefix_tokens: out.cached_prefix_tokens,
                    sample_reply: clean.trim().to_string(),
                    ok: !clean.trim().is_empty(),
                    error: None,
                }
            }
            Err(err) => LocalLlmBenchSample {
                model: key,
                title,
                backend: backend_name,
                accelerator: accel,
                provider,
                device_class: dev_class,
                cold_ms,
                ttft_ms: 0,
                total_ms: 0,
                tok_per_s: 0.0,
                cached_prefix_tokens: 0,
                sample_reply: String::new(),
                ok: false,
                error: Some(err),
            },
        }
    }
}

pub async fn complete_local_turn(endpoint_model: &str, enable_thinking: bool, request: ChatRequest) -> Result<CompletionTurn, LlmError> {
    let model = endpoint_model.to_string();
    tokio::task::spawn_blocking(move || global_local_llm().complete_sync(&model, enable_thinking, &request, |_| true))
        .await
        .map_err(|_| LlmError::Transport)?
}

pub async fn stream_local_turn<F>(
    endpoint_model: &str,
    enable_thinking: bool,
    request: ChatRequest,
    mut on_delta: F,
) -> Result<CompletionTurn, LlmError>
where
    F: FnMut(&str) -> bool,
{
    let model = endpoint_model.to_string();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let handle = tokio::task::spawn_blocking(move || {
        global_local_llm().complete_sync(&model, enable_thinking, &request, |delta| tx.send(delta.to_string()).is_ok())
    });
    while let Some(chunk) = rx.recv().await {
        if !on_delta(&chunk) {
            break;
        }
    }
    // Drop receiver immediately so `tx.send()` returns Err inside spawn_blocking and aborts generation!
    drop(rx);
    handle.await.map_err(|_| LlmError::Transport)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_llm_status_lists_curated_gguf_and_onnx_gpu_npu_models() {
        let dir = tempfile::tempdir().unwrap();
        let rt = LocalLlmRuntime::new(dir.path().to_path_buf());
        let st = rt.status();
        assert!(st.models.iter().any(|m| m.key == "qwen3-0.6b-q4" && m.backend == "gguf" && m.recommended));
        assert!(st.models.iter().any(|m| m.key == "qwen2.5-0.5b-q4" && m.backend == "gguf"));
        assert!(st.models.iter().any(|m| m.key == "smollm2-360m-q4" && m.backend == "gguf"));
        assert!(st.models.iter().any(|m| m.key == "qwen3-0.6b-onnx" && m.backend == "onnx" && m.supports_gpu_npu));
        assert!(st.models.iter().any(|m| m.key == "qwen2.5-0.5b-onnx" && m.backend == "onnx" && m.supports_gpu_npu));
        assert!(st.models.iter().any(|m| m.key == "smollm2-360m-onnx" && m.backend == "onnx" && m.supports_gpu_npu));
        assert!(st.loaded_model.is_none());
    }

    #[test]
    #[ignore = "live smoke test against downloaded Qwen3-0.6B-Q4_K_M.gguf in /tmp/opencode/rust-llm-bench"]
    fn live_rust_llm_qwen3_smoke() {
        let dir = PathBuf::from("/tmp/opencode/rust-llm-bench");
        let rt = LocalLlmRuntime::new(dir);
        let sample = rt.benchmark_model("qwen3-0.6b-q4", "de");
        println!("LIVE BENCH RESULT: {sample:#?}");
        assert!(sample.ok, "benchmark failed: {:?}", sample.error);
        assert!(!sample.sample_reply.is_empty());
        assert!(sample.cached_prefix_tokens > 0, "expected KV prefix reuse on second turn");
    }
}
