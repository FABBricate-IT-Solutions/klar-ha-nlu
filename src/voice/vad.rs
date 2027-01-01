//! Voice Activity Detection via Silero VAD v5 ONNX (MIT) with pure-Rust RMS fallback.

use crate::voice::config::FRAME_SAMPLES;
use std::path::Path;
use std::sync::Arc;
use tracing::warn;

#[cfg(feature = "voice-onnx")]
use crate::voice::config::{SAMPLE_RATE, VAD_FILENAME};
#[cfg(feature = "voice-onnx")]
use ort::environment::Environment;
#[cfg(feature = "voice-onnx")]
use ort::session::{builder::GraphOptimizationLevel, Session};
#[cfg(feature = "voice-onnx")]
use ort::value::Tensor;
#[cfg(feature = "voice-onnx")]
use parking_lot::Mutex;
#[cfg(feature = "voice-onnx")]
use std::sync::OnceLock;
#[cfg(feature = "voice-onnx")]
use tracing::info;

#[cfg(feature = "voice-onnx")]
static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

#[cfg(all(feature = "voice-onnx", feature = "voice-dynamic"))]
fn resolve_ort_dylib_path() -> Option<String> {
    if let Ok(p) = std::env::var("ORT_DYLIB_PATH") {
        let t = p.trim();
        if !t.is_empty() && Path::new(t).is_file() {
            return Some(t.to_string());
        }
    }
    let static_candidates = [
        "/opt/ort/libonnxruntime.so",
        "/usr/lib/libonnxruntime.so",
        "/usr/local/lib/libonnxruntime.so",
        "/usr/lib/x86_64-linux-gnu/libonnxruntime.so",
        "/usr/lib/aarch64-linux-gnu/libonnxruntime.so",
        "/opt/rocm/lib/libonnxruntime.so",
        "/usr/local/cuda/lib64/libonnxruntime.so",
    ];
    for c in static_candidates {
        if Path::new(c).is_file() {
            return Some(c.to_string());
        }
    }
    if let Ok(entries) = std::fs::read_dir("/opt/ort") {
        for f in entries.flatten() {
            let name = f.file_name();
            if name.to_string_lossy().starts_with("libonnxruntime.so") && f.path().is_file() {
                return Some(f.path().display().to_string());
            }
        }
    }
    // Check Python site-packages onnxruntime capi (covers both NVIDIA onnxruntime-gpu and AMD onnxruntime-rocm).
    for base in ["/usr/lib", "/usr/local/lib"] {
        if let Ok(entries) = std::fs::read_dir(base) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let s = name.to_string_lossy();
                if s.starts_with("python3") {
                    for sub in ["site-packages/onnxruntime/capi", "dist-packages/onnxruntime/capi"] {
                        let capi = entry.path().join(sub);
                        if let Ok(files) = std::fs::read_dir(&capi) {
                            for f in files.flatten() {
                                let fname = f.file_name();
                                let fs = fname.to_string_lossy();
                                if fs.starts_with("libonnxruntime.so") && f.path().is_file() {
                                    return Some(f.path().display().to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(feature = "voice-onnx")]
pub(crate) fn shared_ort_env() -> Result<&'static Environment, String> {
    ORT_ENV
        .get_or_init(|| {
            #[cfg(feature = "voice-dynamic")]
            {
                if let Some(dylib) = resolve_ort_dylib_path() {
                    if std::env::var_os("ORT_MIGRAPHX_MODEL_CACHE_PATH").is_none() {
                        let base = std::env::var_os("XDG_CACHE_HOME")
                            .map(std::path::PathBuf::from)
                            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")));
                        if let Some(cache_dir) = base.map(|b| b.join("klar-migraphx")) {
                            if std::fs::create_dir_all(&cache_dir).is_ok() {
                                std::env::set_var("ORT_MIGRAPHX_MODEL_CACHE_PATH", &cache_dir);
                            }
                        }
                    }
                    info!("Initializing ONNX Runtime dynamically from {dylib}");
                    return ort::init_from(&dylib)
                        .map_err(|e| format!("ort dylib init ({dylib}) error: {e}"))?
                        .with_name("klar-voice")
                        .build()
                        .map_err(|e| format!("ort environment build error: {e}"));
                }
            }
            ort::init().with_name("klar-voice").build().map_err(|e| format!("ort environment init error: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(feature = "voice-onnx")]
const SILERO_CONTEXT: usize = 64;
#[cfg(feature = "voice-onnx")]
const SILERO_STATE_LEN: usize = 2 * 128;

pub trait VadStream: Send {
    fn reset(&mut self);
    fn feed(&mut self, audio: &[f32]) -> Vec<f32>;
}

pub trait VadModel: Send + Sync {
    fn backend_name(&self) -> &'static str;
    fn stream(&self) -> Box<dyn VadStream>;
}

#[cfg(feature = "voice-onnx")]
pub struct SileroVadModel {
    session: Arc<Mutex<Session>>,
}

#[cfg(feature = "voice-onnx")]
impl SileroVadModel {
    pub fn load(path: &Path, threads: usize) -> Result<Self, String> {
        let env = shared_ort_env()?;
        let session = Session::builder(env)
            .map_err(|e| format!("ort builder error: {e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| format!("ort opt level error: {e}"))?
            .with_intra_threads(threads.clamp(1, 2))
            .map_err(|e| format!("ort intra_threads error: {e}"))?
            .commit_from_file(path)
            .map_err(|e| format!("failed to load Silero VAD {}: {e}", path.display()))?;
        info!("Loaded Silero VAD ONNX from {}", path.display());
        Ok(Self { session: Arc::new(Mutex::new(session)) })
    }
}

#[cfg(feature = "voice-onnx")]
impl VadModel for SileroVadModel {
    fn backend_name(&self) -> &'static str {
        "silero_onnx"
    }

    fn stream(&self) -> Box<dyn VadStream> {
        Box::new(SileroVadStream {
            session: Arc::clone(&self.session),
            state: vec![0.0_f32; SILERO_STATE_LEN],
            context: [0.0_f32; SILERO_CONTEXT],
            pending: Vec::new(),
        })
    }
}

#[cfg(feature = "voice-onnx")]
struct SileroVadStream {
    session: Arc<Mutex<Session>>,
    state: Vec<f32>,
    context: [f32; SILERO_CONTEXT],
    pending: Vec<f32>,
}

#[cfg(feature = "voice-onnx")]
impl VadStream for SileroVadStream {
    fn reset(&mut self) {
        self.state.fill(0.0);
        self.context.fill(0.0);
        self.pending.clear();
    }

    fn feed(&mut self, audio: &[f32]) -> Vec<f32> {
        if audio.is_empty() {
            return Vec::new();
        }
        self.pending.extend_from_slice(audio);
        let mut probs = Vec::new();
        let mut offset = 0;

        while offset + FRAME_SAMPLES <= self.pending.len() {
            let frame = &self.pending[offset..offset + FRAME_SAMPLES];
            offset += FRAME_SAMPLES;

            let mut inp = Vec::with_capacity(SILERO_CONTEXT + FRAME_SAMPLES);
            inp.extend_from_slice(&self.context);
            inp.extend_from_slice(frame);
            self.context.copy_from_slice(&frame[FRAME_SAMPLES - SILERO_CONTEXT..]);

            probs.push(self.run_frame(inp));
        }

        if offset > 0 {
            self.pending.drain(..offset);
        }
        probs
    }
}

#[cfg(feature = "voice-onnx")]
impl SileroVadStream {
    fn run_frame(&mut self, inp: Vec<f32>) -> f32 {
        let input_tensor = match Tensor::from_array(([1usize, inp.len()], inp)) {
            Ok(t) => t,
            Err(_) => return 0.0,
        };
        let state_tensor = match Tensor::from_array(([2usize, 1, 128], self.state.clone())) {
            Ok(t) => t,
            Err(_) => return 0.0,
        };
        let sr_tensor = match Tensor::from_array(([1usize; 0], vec![SAMPLE_RATE as i64])) {
            Ok(t) => t,
            Err(_) => return 0.0,
        };

        let mut sess = self.session.lock();
        let outputs = match sess.run(ort::inputs![
            "input" => input_tensor,
            "state" => state_tensor,
            "sr" => sr_tensor,
        ]) {
            Ok(o) => o,
            Err(_) => return 0.0,
        };

        let prob = outputs["output"].try_extract_tensor::<f32>().ok().and_then(|(_, slice)| slice.first().copied()).unwrap_or(0.0);

        if let Ok((_, next_state)) = outputs["stateN"].try_extract_tensor::<f32>() {
            if next_state.len() == self.state.len() {
                self.state.copy_from_slice(next_state);
            }
        }
        prob
    }
}

/// Lightweight RMS-based fallback VAD when `silero_vad.onnx` is not present or ONNX is disabled.
pub struct EnergyVadModel {
    threshold_rms: f32,
}

impl EnergyVadModel {
    pub fn new(threshold_rms: f32) -> Self {
        Self { threshold_rms }
    }
}

impl VadModel for EnergyVadModel {
    fn backend_name(&self) -> &'static str {
        "energy_fallback"
    }

    fn stream(&self) -> Box<dyn VadStream> {
        Box::new(EnergyVadStream { threshold_rms: self.threshold_rms, pending: Vec::new() })
    }
}

struct EnergyVadStream {
    threshold_rms: f32,
    pending: Vec<f32>,
}

impl VadStream for EnergyVadStream {
    fn reset(&mut self) {
        self.pending.clear();
    }

    fn feed(&mut self, audio: &[f32]) -> Vec<f32> {
        if audio.is_empty() {
            return Vec::new();
        }
        self.pending.extend_from_slice(audio);
        let mut probs = Vec::new();
        let mut offset = 0;
        while offset + FRAME_SAMPLES <= self.pending.len() {
            let frame = &self.pending[offset..offset + FRAME_SAMPLES];
            offset += FRAME_SAMPLES;
            let rms = (frame.iter().map(|&x| x * x).sum::<f32>() / FRAME_SAMPLES as f32).sqrt();
            let p = (rms / (self.threshold_rms * 2.0).max(1e-6)).min(1.0);
            probs.push(p);
        }
        if offset > 0 {
            self.pending.drain(..offset);
        }
        probs
    }
}

pub fn load_vad_model(models_dir: &Path, threads: usize) -> Arc<dyn VadModel> {
    #[cfg(feature = "voice-onnx")]
    {
        let path = models_dir.join(VAD_FILENAME);
        if path.is_file() {
            match SileroVadModel::load(&path, threads) {
                Ok(model) => return Arc::new(model),
                Err(err) => warn!("Silero VAD load failed ({err}) — falling back to energy VAD"),
            }
        } else {
            warn!("{} not found in {} — falling back to energy VAD", VAD_FILENAME, models_dir.display());
        }
    }
    #[cfg(not(feature = "voice-onnx"))]
    {
        let _ = (models_dir, threads);
        warn!("Built without voice-onnx feature — using energy fallback VAD");
    }
    Arc::new(EnergyVadModel::new(0.015))
}

/// Compute a per-sample boolean speech mask with hysteresis & hangover padding.
pub fn speech_mask(vad: &dyn VadModel, audio: &[f32], threshold: f32, release: f32, pad_frames: usize) -> Vec<bool> {
    if audio.is_empty() {
        return Vec::new();
    }
    let mut stream = vad.stream();
    let probs = stream.feed(audio);
    let mut active = false;
    let mut flags = Vec::with_capacity(probs.len());
    for p in probs {
        active = p >= threshold || (active && p >= release);
        flags.push(active);
    }
    if pad_frames > 0 && !flags.is_empty() {
        let mut padded = flags.clone();
        for (i, &flag) in flags.iter().enumerate() {
            if flag {
                let lo = i.saturating_sub(pad_frames);
                let hi = (i + pad_frames + 1).min(flags.len());
                for item in &mut padded[lo..hi] {
                    *item = true;
                }
            }
        }
        flags = padded;
    }
    let mut mask = vec![false; audio.len()];
    for (idx, flag) in flags.into_iter().enumerate() {
        if flag {
            let s = idx * FRAME_SAMPLES;
            let e = (s + FRAME_SAMPLES).min(audio.len());
            for m in &mut mask[s..e] {
                *m = true;
            }
        }
    }
    mask
}

/// Extract concatenated speech-only samples using `vad`.
pub fn extract_speech(vad: &dyn VadModel, audio: &[f32]) -> Vec<f32> {
    let mask = speech_mask(vad, audio, 0.50, 0.35, 2);
    audio.iter().zip(mask.iter()).filter_map(|(&s, &keep)| keep.then_some(s)).collect()
}
