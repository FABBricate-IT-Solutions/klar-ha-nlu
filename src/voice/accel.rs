//! Hardware accelerator detection & ONNX Runtime Execution Provider routing (CPU / GPU / NPU / Hybrid).

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SttAccelerator {
    #[default]
    Auto,
    Cpu,
    Gpu,
    Npu,
    Hybrid,
}

impl SttAccelerator {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
            Self::Npu => "npu",
            Self::Hybrid => "hybrid",
        }
    }

    pub fn from_str_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "cpu" => Some(Self::Cpu),
            "gpu" | "cuda" | "rocm" | "migraphx" | "directml" | "metal" | "webgpu" => Some(Self::Gpu),
            "npu" | "openvino" | "vitis" | "xdna" | "qnn" | "coreml" | "ane" => Some(Self::Npu),
            "hybrid" | "mixed" => Some(Self::Hybrid),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionRole {
    /// Fixed-shape encoder (e.g. Whisper `[1, 80|128, 3000]`) — safe and fast on static graph compilers like MIGraphX.
    StaticEncoder,
    /// Dynamic-shape encoder (e.g. Parakeet TDT `[1, 128, T]`, Cohere ASR) — uses CUDA/ROCm/WebGPU/DirectML/CoreML/NPU or multi-core CPU (skips MIGraphX JIT recompile stalls).
    Encoder,
    /// Autoregressive token-by-token decoder — optimized for low-latency sequential execution (2T in Hybrid mode).
    Decoder,
    /// Lightweight streaming audio models (Silero VAD, ReDimNet2 speaker, Mel preprocessor).
    Audio,
    /// Heavy dynamic-shape TTS vocoder (Kokoro-82M ISTFTNet) — multi-core CPU or non-JIT-recompiling GPU/NPU EP.
    Tts,
}

#[derive(Debug, Clone, Serialize)]
pub struct HardwareCapabilities {
    pub arch: String,
    pub os: String,
    pub cpu_cores: usize,
    pub onnx_compiled: bool,
    pub detected_gpu: Option<String>,
    pub detected_gpus: Vec<String>,
    pub gpu_vendors: Vec<String>,
    pub detected_npu: Option<String>,
    pub compiled_providers: Vec<String>,
    pub selected_mode: SttAccelerator,
    pub active_provider: String,
    pub hybrid_plan: Option<String>,
    pub supported_modes: Vec<&'static str>,
}

/// Probe actual runtime-available ONNX Runtime Execution Providers (ensuring ORT is initialized first).
pub fn available_runtime_providers() -> Vec<String> {
    #[allow(unused_mut)]
    let mut out = vec!["cpu".to_string()];

    #[cfg(feature = "voice-onnx")]
    {
        #[allow(unused_imports)]
        use ort::ep::ExecutionProvider;
        let _ = crate::voice::vad::shared_ort_env();

        #[cfg(any(feature = "voice-migraphx", feature = "voice-dynamic"))]
        if ort::ep::MIGraphX::is_available().unwrap_or(false) {
            out.push("migraphx".to_string());
        }
        #[cfg(any(feature = "voice-rocm", feature = "voice-dynamic"))]
        if ort::ep::ROCm::is_available().unwrap_or(false) {
            out.push("rocm".to_string());
        }
        #[cfg(any(feature = "voice-cuda", feature = "voice-dynamic"))]
        if ort::ep::CUDA::is_available().unwrap_or(false) {
            out.push("cuda".to_string());
        }
        #[cfg(any(feature = "voice-webgpu", feature = "voice-dynamic"))]
        if ort::ep::WebGPU::is_available().unwrap_or(false) {
            out.push("webgpu".to_string());
        }
        #[cfg(any(feature = "voice-directml", feature = "voice-dynamic"))]
        if ort::ep::DirectML::is_available().unwrap_or(false) {
            out.push("directml".to_string());
        }
        #[cfg(any(feature = "voice-coreml", feature = "voice-dynamic"))]
        if ort::ep::CoreML::is_available().unwrap_or(false) {
            out.push("coreml".to_string());
        }
        #[cfg(any(feature = "voice-vitis", feature = "voice-dynamic"))]
        if ort::ep::Vitis::is_available().unwrap_or(false) {
            out.push("vitis".to_string());
        }
        #[cfg(any(feature = "voice-openvino", feature = "voice-dynamic"))]
        if ort::ep::OpenVINO::is_available().unwrap_or(false) {
            out.push("openvino".to_string());
        }
        #[cfg(any(feature = "voice-qnn", feature = "voice-dynamic"))]
        if ort::ep::QNN::is_available().unwrap_or(false) {
            out.push("qnn".to_string());
        }
        #[cfg(any(feature = "voice-onednn", feature = "voice-dynamic"))]
        if ort::ep::OneDNN::is_available().unwrap_or(false) {
            out.push("onednn".to_string());
        }
    }

    out
}

/// Detect ALL GPUs present on the host (supports NVIDIA CUDA, AMD ROCm/MIGraphX, Intel, Apple Metal, DirectML — including dual-GPU hosts).
pub fn detect_gpu_devices() -> (Vec<String>, Vec<String>) {
    let mut gpus: Vec<String> = Vec::new();
    let mut vendors: Vec<String> = Vec::new();

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        gpus.push("Apple Silicon Metal GPU".to_string());
        vendors.push("apple".to_string());
    }

    #[cfg(target_os = "linux")]
    {
        let mut has_nvidia =
            Path::new("/dev/nvidia0").exists() || Path::new("/dev/nvidiactl").exists() || Path::new("/proc/driver/nvidia/version").exists();
        let mut has_amd = Path::new("/dev/kfd").exists();
        let mut has_intel = false;

        if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let s = name.to_string_lossy();
                if !s.starts_with("card") || s.contains('-') {
                    continue;
                }
                if let Ok(vendor) = std::fs::read_to_string(entry.path().join("device/vendor")) {
                    match vendor.trim().to_ascii_lowercase().as_str() {
                        "0x10de" => has_nvidia = true,
                        "0x1002" => has_amd = true,
                        "0x8086" => has_intel = true,
                        _ => {}
                    }
                }
            }
        }

        if has_nvidia {
            gpus.push("NVIDIA CUDA GPU".to_string());
            vendors.push("nvidia".to_string());
        }
        if has_amd {
            gpus.push("AMD ROCm / MIGraphX GPU".to_string());
            vendors.push("amd".to_string());
        }
        if has_intel {
            gpus.push("Intel iGPU / Arc".to_string());
            vendors.push("intel".to_string());
        } else if gpus.is_empty() && Path::new("/dev/dri/renderD128").exists() {
            gpus.push("DRM / Vulkan GPU".to_string());
            vendors.push("vulkan".to_string());
        }
    }

    #[cfg(target_os = "windows")]
    {
        gpus.push("DirectML GPU".to_string());
        vendors.push("directml".to_string());
    }

    (gpus, vendors)
}

pub fn detect_gpu_device() -> Option<String> {
    let (gpus, _) = detect_gpu_devices();
    (!gpus.is_empty()).then(|| gpus.join(" + "))
}

pub fn detect_npu_device() -> Option<String> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        return Some("Apple Neural Engine (CoreML)".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        if Path::new("/dev/accel/accel0").exists() {
            return Some("Linux Accel NPU (AMD XDNA / Intel)".to_string());
        }
        if Path::new("/dev/rknpu").exists() {
            return Some("Rockchip NPU".to_string());
        }
    }
    None
}

pub fn detect_hardware(selected_mode: SttAccelerator) -> HardwareCapabilities {
    let cpu_cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    let (detected_gpus, gpu_vendors) = detect_gpu_devices();
    let detected_gpu = (!detected_gpus.is_empty()).then(|| detected_gpus.join(" + "));
    let detected_npu = detect_npu_device();
    let runtime_eps = available_runtime_providers();

    let gpu_ep =
        runtime_eps.iter().find(|p| matches!(p.as_str(), "cuda" | "migraphx" | "rocm" | "webgpu" | "directml" | "coreml")).cloned();
    let npu_ep = runtime_eps.iter().find(|p| matches!(p.as_str(), "vitis" | "openvino" | "qnn" | "coreml")).cloned();
    let has_onednn = runtime_eps.iter().any(|p| p == "onednn");
    let cpu_label = if has_onednn { "OneDNN + CPU" } else { "CPU (ONNX INT8/Q4)" };

    let (active_provider, hybrid_plan) = match selected_mode {
        SttAccelerator::Cpu => (cpu_label.to_string(), None),
        SttAccelerator::Gpu => {
            if let Some(ep) = &gpu_ep {
                (format!("GPU ({})", ep.to_uppercase()), None)
            } else if detected_gpu.is_some() {
                (format!("{cpu_label} fallback (build with voice-dynamic/voice-migraphx/voice-cuda for GPU)"), None)
            } else {
                (format!("{cpu_label} fallback (no GPU device)"), None)
            }
        }
        SttAccelerator::Npu => {
            if let Some(ep) = &npu_ep {
                (format!("NPU ({})", ep.to_uppercase()), None)
            } else if detected_npu.is_some() {
                (format!("{cpu_label} fallback (NPU present, no VitisAI/OpenVINO EP in ORT)"), None)
            } else {
                (format!("{cpu_label} fallback (no NPU device)"), None)
            }
        }
        SttAccelerator::Hybrid => {
            let enc = gpu_ep
                .as_ref()
                .map(|e| format!("GPU ({})", e.to_uppercase()))
                .or_else(|| npu_ep.as_ref().map(|e| format!("NPU ({})", e.to_uppercase())))
                .unwrap_or_else(|| format!("{cpu_label} (high-thread)"));
            let dec =
                npu_ep.as_ref().map(|e| format!("NPU ({})", e.to_uppercase())).unwrap_or_else(|| format!("{cpu_label} (low-latency)"));
            let plan = format!("Encoder → {enc} · Decoder → {dec}");
            let active = if gpu_ep.is_some() || npu_ep.is_some() {
                format!("Hybrid ({enc} + {dec})")
            } else {
                format!("Hybrid ({cpu_label} split-thread)")
            };
            (active, Some(plan))
        }
        SttAccelerator::Auto => {
            if let Some(ep) = &gpu_ep {
                (format!("Auto → GPU ({})", ep.to_uppercase()), None)
            } else if let Some(ep) = &npu_ep {
                (format!("Auto → NPU ({})", ep.to_uppercase()), None)
            } else {
                (format!("Auto → {cpu_label} ({cpu_cores} cores)"), None)
            }
        }
    };

    HardwareCapabilities {
        arch: std::env::consts::ARCH.to_string(),
        os: std::env::consts::OS.to_string(),
        cpu_cores,
        onnx_compiled: cfg!(feature = "voice-onnx"),
        detected_gpu,
        detected_gpus,
        gpu_vendors,
        detected_npu,
        compiled_providers: runtime_eps,
        selected_mode,
        active_provider,
        hybrid_plan,
        supported_modes: vec!["auto", "cpu", "gpu", "npu", "hybrid"],
    }
}

pub fn has_gpu_ep() -> bool {
    available_runtime_providers().iter().any(|p| matches!(p.as_str(), "cuda" | "migraphx" | "rocm" | "webgpu" | "directml" | "coreml"))
}

/// GPU Execution Providers that handle dynamic input shapes without per-shape hiprtc JIT stalls.
pub fn has_dynamic_gpu_ep() -> bool {
    available_runtime_providers().iter().any(|p| matches!(p.as_str(), "cuda" | "rocm" | "webgpu" | "directml" | "coreml"))
}

pub fn has_npu_ep() -> bool {
    available_runtime_providers().iter().any(|p| matches!(p.as_str(), "vitis" | "openvino" | "qnn" | "coreml"))
}

#[cfg(feature = "voice-onnx")]
pub fn build_ort_session_builder(
    env: &ort::environment::Environment,
    accel: SttAccelerator,
    threads: usize,
    role: SessionRole,
) -> Result<ort::session::builder::SessionBuilder, String> {
    use ort::session::builder::GraphOptimizationLevel;

    let t = threads.clamp(1, 8);
    let intra = match (accel, role) {
        (SttAccelerator::Hybrid, SessionRole::StaticEncoder | SessionRole::Encoder | SessionRole::Tts) => t.max(2),
        (SttAccelerator::Hybrid, SessionRole::Decoder) => t.clamp(1, 2),
        (_, SessionRole::Tts) => t.max(2),
        (_, SessionRole::Audio) => t.clamp(1, 2),
        _ => t,
    };

    let make_base = || -> Result<ort::session::builder::SessionBuilder, String> {
        ort::session::Session::builder(env)
            .map_err(|e| format!("ort builder error: {e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| format!("ort opt level error: {e}"))?
            .with_intra_threads(intra)
            .map_err(|e| format!("ort intra_threads error: {e}"))?
            .with_inter_threads(1)
            .map_err(|e| format!("ort inter_threads error: {e}"))
    };

    let mut builder = make_base()?;
    let providers = execution_providers_for(accel, role);
    if !providers.is_empty() {
        match builder.with_execution_providers(providers) {
            Ok(b) => builder = b,
            Err(_) => {
                // Safe zero-crash fallback if a dynamic host EP (e.g. missing libdnnl.so.3) rejects registration.
                builder = make_base()?
                    .with_execution_providers([ort::ep::CPU::default().build()])
                    .map_err(|e| format!("ort cpu fallback provider error: {e}"))?;
            }
        }
    }
    Ok(builder)
}

#[cfg(feature = "voice-onnx")]
fn execution_providers_for(accel: SttAccelerator, role: SessionRole) -> Vec<ort::ep::ExecutionProviderDispatch> {
    #[allow(unused_imports)]
    use ort::ep::ExecutionProvider;

    let mut eps: Vec<ort::ep::ExecutionProviderDispatch> = Vec::new();
    let want_gpu = matches!(
        (accel, role),
        (SttAccelerator::Auto | SttAccelerator::Gpu, _)
            | (SttAccelerator::Hybrid, SessionRole::StaticEncoder | SessionRole::Encoder | SessionRole::Tts)
    );
    let want_npu = matches!(
        (accel, role),
        (SttAccelerator::Auto | SttAccelerator::Npu, _) | (SttAccelerator::Hybrid, SessionRole::Decoder | SessionRole::Audio)
    );

    // Priority matches `detect_hardware`: GPU first (except explicit Npu mode, or Hybrid Decoder/Audio), then NPU, then CPU.
    if want_gpu {
        // MIGraphX compiles graphs per input shape via hiprtc: blazing fast (~4.6 ms) on fixed-shape Whisper
        // encoders (`StaticEncoder`), whereas dynamic-shape Parakeet/Cohere/Kokoro would stall on JIT recompiles.
        #[cfg(any(feature = "voice-migraphx", feature = "voice-dynamic"))]
        if role == SessionRole::StaticEncoder && ort::ep::MIGraphX::is_available().unwrap_or(false) {
            eps.push(ort::ep::MIGraphX::default().with_device_id(0).with_fp16(true).build());
        }
        #[cfg(any(feature = "voice-cuda", feature = "voice-dynamic"))]
        if ort::ep::CUDA::is_available().unwrap_or(false) {
            eps.push(ort::ep::CUDA::default().build());
        }
        #[cfg(any(feature = "voice-rocm", feature = "voice-dynamic"))]
        if ort::ep::ROCm::is_available().unwrap_or(false) {
            eps.push(ort::ep::ROCm::default().build());
        }
        #[cfg(any(feature = "voice-webgpu", feature = "voice-dynamic"))]
        if ort::ep::WebGPU::is_available().unwrap_or(false) {
            eps.push(ort::ep::WebGPU::default().build());
        }
        #[cfg(any(feature = "voice-directml", feature = "voice-dynamic"))]
        if ort::ep::DirectML::is_available().unwrap_or(false) {
            eps.push(ort::ep::DirectML::default().build());
        }
        #[cfg(any(feature = "voice-coreml", feature = "voice-dynamic"))]
        if ort::ep::CoreML::is_available().unwrap_or(false) {
            eps.push(ort::ep::CoreML::default().build());
        }
    }

    if want_npu {
        #[cfg(any(feature = "voice-vitis", feature = "voice-dynamic"))]
        if ort::ep::Vitis::is_available().unwrap_or(false) {
            eps.push(ort::ep::Vitis::default().build());
        }
        #[cfg(any(feature = "voice-openvino", feature = "voice-dynamic"))]
        if ort::ep::OpenVINO::is_available().unwrap_or(false) {
            eps.push(ort::ep::OpenVINO::default().with_device_type("NPU").build());
        }
        #[cfg(any(feature = "voice-qnn", feature = "voice-dynamic"))]
        if ort::ep::QNN::is_available().unwrap_or(false) {
            eps.push(ort::ep::QNN::default().build());
        }
        #[cfg(any(feature = "voice-coreml", feature = "voice-dynamic"))]
        if !want_gpu && ort::ep::CoreML::is_available().unwrap_or(false) {
            eps.push(ort::ep::CoreML::default().build());
        }
    }

    // Always append CPU as final safe fallback so session creation never crashes on missing drivers.
    eps.push(ort::ep::CPU::default().build());
    eps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerator_roundtrip_and_hardware_probe() {
        for mode in [SttAccelerator::Auto, SttAccelerator::Cpu, SttAccelerator::Gpu, SttAccelerator::Npu, SttAccelerator::Hybrid] {
            let s = serde_json::to_string(&mode).unwrap();
            let parsed: SttAccelerator = serde_json::from_str(&s).unwrap();
            assert_eq!(parsed, mode);
            let hw = detect_hardware(mode);
            assert!(hw.cpu_cores >= 1);
            assert!(!hw.active_provider.is_empty());
            assert_eq!(hw.supported_modes.len(), 5);
        }
        assert!(detect_hardware(SttAccelerator::Hybrid).hybrid_plan.is_some());
    }
}
