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
            "gpu" | "cuda" | "rocm" | "directml" | "metal" => Some(Self::Gpu),
            "npu" | "openvino" | "qnn" | "coreml" | "ane" => Some(Self::Npu),
            "hybrid" | "mixed" => Some(Self::Hybrid),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionRole {
    Encoder,
    Decoder,
    Audio,
}

#[derive(Debug, Clone, Serialize)]
pub struct HardwareCapabilities {
    pub arch: String,
    pub os: String,
    pub cpu_cores: usize,
    pub onnx_compiled: bool,
    pub detected_gpu: Option<String>,
    pub detected_npu: Option<String>,
    pub compiled_providers: Vec<String>,
    pub selected_mode: SttAccelerator,
    pub active_provider: String,
    pub hybrid_plan: Option<String>,
    pub supported_modes: Vec<&'static str>,
}

pub fn compiled_providers() -> Vec<String> {
    #[allow(unused_mut)]
    let mut out = vec!["cpu".to_string()];
    #[cfg(feature = "voice-cuda")]
    out.push("cuda".to_string());
    #[cfg(feature = "voice-rocm")]
    out.push("rocm".to_string());
    #[cfg(feature = "voice-directml")]
    out.push("directml".to_string());
    #[cfg(feature = "voice-coreml")]
    out.push("coreml".to_string());
    #[cfg(feature = "voice-openvino")]
    out.push("openvino".to_string());
    #[cfg(feature = "voice-qnn")]
    out.push("qnn".to_string());
    out
}

pub fn detect_gpu_device() -> Option<String> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        return Some("Apple Silicon Metal GPU".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        if Path::new("/dev/nvidia0").exists() || Path::new("/proc/driver/nvidia/version").exists() {
            return Some("NVIDIA CUDA GPU".to_string());
        }
        if Path::new("/dev/kfd").exists() {
            return Some("AMD ROCm GPU".to_string());
        }
        if Path::new("/dev/dri/renderD128").exists() {
            return Some("DRM/Vulkan iGPU".to_string());
        }
    }
    #[cfg(target_os = "windows")]
    {
        return Some("DirectML GPU".to_string());
    }
    None
}

pub fn detect_npu_device() -> Option<String> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        return Some("Apple Neural Engine (CoreML)".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        if Path::new("/dev/accel/accel0").exists() {
            return Some("Linux Accel NPU (Intel/AMD XDNA)".to_string());
        }
        if Path::new("/dev/rknpu").exists() {
            return Some("Rockchip NPU".to_string());
        }
    }
    None
}

pub fn detect_hardware(selected_mode: SttAccelerator) -> HardwareCapabilities {
    let cpu_cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    let detected_gpu = detect_gpu_device();
    let detected_npu = detect_npu_device();
    let compiled = compiled_providers();

    let has_gpu_ep = compiled.iter().any(|p| matches!(p.as_str(), "cuda" | "rocm" | "directml" | "coreml"));
    let has_npu_ep = compiled.iter().any(|p| matches!(p.as_str(), "openvino" | "coreml" | "qnn"));

    let (active_provider, hybrid_plan) = match selected_mode {
        SttAccelerator::Cpu => ("CPU (ONNX INT8/Q4)".to_string(), None),
        SttAccelerator::Gpu => {
            if has_gpu_ep && detected_gpu.is_some() {
                (format!("GPU ({})", detected_gpu.as_deref().unwrap_or("EP")), None)
            } else if detected_gpu.is_some() {
                ("CPU fallback (GPU detected, CPU binary)".to_string(), None)
            } else {
                ("CPU fallback (no GPU device)".to_string(), None)
            }
        }
        SttAccelerator::Npu => {
            if has_npu_ep && detected_npu.is_some() {
                (format!("NPU ({})", detected_npu.as_deref().unwrap_or("EP")), None)
            } else if detected_npu.is_some() {
                ("CPU fallback (NPU detected, CPU binary)".to_string(), None)
            } else {
                ("CPU fallback (no NPU device)".to_string(), None)
            }
        }
        SttAccelerator::Hybrid => {
            let enc = if has_gpu_ep && detected_gpu.is_some() {
                "GPU"
            } else if has_npu_ep && detected_npu.is_some() {
                "NPU"
            } else {
                "CPU (high-thread)"
            };
            let dec = if has_npu_ep && detected_npu.is_some() { "NPU" } else { "CPU (low-latency)" };
            let plan = format!("Encoder → {enc} · Decoder → {dec}");
            let active = if enc != "CPU (high-thread)" || dec != "CPU (low-latency)" {
                format!("Hybrid ({enc} + {dec})")
            } else {
                "Hybrid (CPU split-thread)".to_string()
            };
            (active, Some(plan))
        }
        SttAccelerator::Auto => {
            if has_gpu_ep && detected_gpu.is_some() {
                (format!("Auto → GPU ({})", detected_gpu.as_deref().unwrap_or("EP")), None)
            } else if has_npu_ep && detected_npu.is_some() {
                (format!("Auto → NPU ({})", detected_npu.as_deref().unwrap_or("EP")), None)
            } else {
                (format!("Auto → CPU ({cpu_cores} cores)"), None)
            }
        }
    };

    HardwareCapabilities {
        arch: std::env::consts::ARCH.to_string(),
        os: std::env::consts::OS.to_string(),
        cpu_cores,
        onnx_compiled: cfg!(feature = "voice-onnx"),
        detected_gpu,
        detected_npu,
        compiled_providers: compiled,
        selected_mode,
        active_provider,
        hybrid_plan,
        supported_modes: vec!["auto", "cpu", "gpu", "npu", "hybrid"],
    }
}

#[cfg(feature = "voice-onnx")]
pub fn build_ort_session_builder(
    env: &ort::environment::Environment,
    accel: SttAccelerator,
    threads: usize,
    role: SessionRole,
) -> Result<ort::session::builder::SessionBuilder, String> {
    use ort::session::builder::GraphOptimizationLevel;

    let intra = match (accel, role) {
        (SttAccelerator::Hybrid, SessionRole::Encoder) => threads.max(2),
        (SttAccelerator::Hybrid, SessionRole::Decoder) => (threads / 2).clamp(1, 4),
        (_, SessionRole::Audio) => threads.clamp(1, 2),
        _ => threads.max(1),
    };

    let mut builder = ort::session::Session::builder(env)
        .map_err(|e| format!("ort builder error: {e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| format!("ort opt level error: {e}"))?
        .with_intra_threads(intra)
        .map_err(|e| format!("ort intra_threads error: {e}"))?;

    let providers = execution_providers_for(accel, role);
    if !providers.is_empty() {
        builder = builder
            .with_execution_providers(providers)
            .map_err(|e| format!("ort execution provider error: {e}"))?;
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
        (SttAccelerator::Auto | SttAccelerator::Gpu, _) | (SttAccelerator::Hybrid, SessionRole::Encoder)
    );
    let want_npu = matches!(
        (accel, role),
        (SttAccelerator::Auto | SttAccelerator::Npu, _)
            | (SttAccelerator::Hybrid, SessionRole::Decoder | SessionRole::Audio)
    );

    if want_npu {
        #[cfg(feature = "voice-openvino")]
        {
            if ort::ep::OpenVINO::is_available().unwrap_or(false) {
                eps.push(ort::ep::OpenVINO::default().with_device_type("NPU").build());
            }
        }
        #[cfg(feature = "voice-qnn")]
        {
            if ort::ep::QNN::is_available().unwrap_or(false) {
                eps.push(ort::ep::QNN::default().build());
            }
        }
        #[cfg(feature = "voice-coreml")]
        {
            if ort::ep::CoreML::is_available().unwrap_or(false) {
                eps.push(ort::ep::CoreML::default().build());
            }
        }
    }

    if want_gpu {
        #[cfg(feature = "voice-cuda")]
        {
            if ort::ep::CUDA::is_available().unwrap_or(false) {
                eps.push(ort::ep::CUDA::default().build());
            }
        }
        #[cfg(feature = "voice-rocm")]
        {
            if ort::ep::ROCm::is_available().unwrap_or(false) {
                eps.push(ort::ep::ROCm::default().build());
            }
        }
        #[cfg(feature = "voice-directml")]
        {
            if ort::ep::DirectML::is_available().unwrap_or(false) {
                eps.push(ort::ep::DirectML::default().build());
            }
        }
        #[cfg(feature = "voice-coreml")]
        {
            if !want_npu && ort::ep::CoreML::is_available().unwrap_or(false) {
                eps.push(ort::ep::CoreML::default().build());
            }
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
        for mode in [
            SttAccelerator::Auto,
            SttAccelerator::Cpu,
            SttAccelerator::Gpu,
            SttAccelerator::Npu,
            SttAccelerator::Hybrid,
        ] {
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
