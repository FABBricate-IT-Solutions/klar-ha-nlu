//! Pure-Rust VoxLock v2 Target Speaker Extraction (TSE) engine (Apache-2.0, arbazsiddiqui/voxlock).

use crate::voice::config::SAMPLE_RATE;
use std::path::Path;
use std::sync::Arc;

#[cfg(feature = "voice-onnx")]
use crate::voice::vad::shared_ort_env;
#[cfg(feature = "voice-onnx")]
use ort::session::{builder::GraphOptimizationLevel, Session};
#[cfg(feature = "voice-onnx")]
use ort::value::Tensor;
#[cfg(feature = "voice-onnx")]
use parking_lot::{Mutex, RwLock};
#[cfg(feature = "voice-onnx")]
use std::collections::HashMap;
#[cfg(feature = "voice-onnx")]
use std::f32::consts::PI;
#[cfg(feature = "voice-onnx")]
use std::time::Instant;
#[cfg(feature = "voice-onnx")]
use tracing::{info, warn};

pub const VOXLOCK_ENROLL_FILENAME: &str = "voxlock_enroll.onnx";
pub const VOXLOCK_CHUNK_INT8_FILENAME: &str = "voxlock_chunk_int8.onnx";
pub const VOXLOCK_CHUNK_FP32_FILENAME: &str = "voxlock_chunk.onnx";

const SR: usize = SAMPLE_RATE as usize; // 16_000
pub const VOXLOCK_SAMPLE_SAMPLES: usize = 3 * SR; // 48_000 (3.0 s)

#[cfg(feature = "voice-onnx")]
const HOP: usize = 128;
#[cfg(feature = "voice-onnx")]
const NFFT: usize = 512;
#[cfg(feature = "voice-onnx")]
const PAD: usize = 256;
#[cfg(feature = "voice-onnx")]
const GAIN: f32 = -0.5;
#[cfg(feature = "voice-onnx")]
const FRAMES_PER_RUN: usize = 100;

#[derive(Debug, Clone)]
pub struct OwnedTensor {
    pub name: String,
    pub shape: Vec<usize>,
    pub data: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct VoxLockEnrollment {
    pub tensors: Vec<OwnedTensor>,
    pub enroll_ms: u64,
}

/// Extract the loudest `sec` seconds within the first `within` seconds (10 ms energy frames).
pub fn loud_sample(mix: &[f32], sec: f32, within: f32) -> Vec<f32> {
    let target_len = (sec * SR as f32).round() as usize;
    let limit = ((within * SR as f32).round() as usize).min(mix.len());
    let seg = &mix[..limit];
    let frame = 160usize; // 10 ms @ 16 kHz
    let n = seg.len() / frame;
    let w = (sec * 100.0).round() as usize;
    if n <= w || w == 0 {
        return seg[..seg.len().min(target_len)].to_vec();
    }

    let mut energies = Vec::with_capacity(n);
    for i in 0..n {
        let s = i * frame;
        let mean_sq = seg[s..s + frame].iter().map(|&x| x * x).sum::<f32>() / frame as f32;
        energies.push(mean_sq);
    }

    let mut sum: f32 = energies[..w].iter().sum();
    let mut best_sum = sum;
    let mut best_idx = 0usize;
    for i in w..n {
        sum += energies[i] - energies[i - w];
        if sum > best_sum {
            best_sum = sum;
            best_idx = i + 1 - w;
        }
    }
    let start = best_idx * frame;
    let end = (start + target_len).min(seg.len());
    seg[start..end].to_vec()
}

/// Return an exact 3.0 s (`48_000` samples) voice reference for `voxlock_enroll.onnx`.
pub fn fit_sample(sample: &[f32]) -> Result<Vec<f32>, String> {
    if sample.len() < VOXLOCK_SAMPLE_SAMPLES {
        return Err(format!("VoxLock requires at least 3.0 s of voice audio (got {:.2} s)", sample.len() as f32 / SR as f32));
    }
    if sample.len() == VOXLOCK_SAMPLE_SAMPLES {
        return Ok(sample.to_vec());
    }
    let mut best = loud_sample(sample, 3.0, 30.0);
    best.resize(VOXLOCK_SAMPLE_SAMPLES, 0.0);
    Ok(best)
}

#[cfg(feature = "voice-onnx")]
fn squared_hann_window() -> [f32; NFFT] {
    let mut win2 = [0.0_f32; NFFT];
    for (i, slot) in win2.iter_mut().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * PI * i as f32 / NFFT as f32).cos();
        *slot = w * w;
    }
    win2
}

#[cfg(feature = "voice-onnx")]
pub struct VoxLockIsolator {
    enroll_sess: Mutex<Session>,
    chunk_sess: Mutex<Session>,
    chunk_filename: String,
    state_shape: [usize; 3],
    win2: [f32; NFFT],
    cache: RwLock<HashMap<String, Arc<VoxLockEnrollment>>>,
    last_rtf: Mutex<f32>,
}

#[cfg(feature = "voice-onnx")]
impl VoxLockIsolator {
    pub fn load(models_dir: &Path, threads: usize) -> Result<Self, String> {
        let enroll_path = models_dir.join(VOXLOCK_ENROLL_FILENAME);
        let chunk_int8 = models_dir.join(VOXLOCK_CHUNK_INT8_FILENAME);
        let chunk_fp32 = models_dir.join(VOXLOCK_CHUNK_FP32_FILENAME);
        let (chunk_path, chunk_filename) = if chunk_int8.is_file() {
            (chunk_int8, VOXLOCK_CHUNK_INT8_FILENAME.to_string())
        } else if chunk_fp32.is_file() {
            (chunk_fp32, VOXLOCK_CHUNK_FP32_FILENAME.to_string())
        } else {
            return Err(format!("VoxLock chunk model not found in {}", models_dir.display()));
        };
        if !enroll_path.is_file() {
            return Err(format!("VoxLock enroll model not found at {}", enroll_path.display()));
        }

        let env = shared_ort_env()?;
        let t = threads.max(1);

        let enroll_sess = Session::builder(env)
            .map_err(|e| format!("ort builder error: {e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| format!("ort opt level error: {e}"))?
            .with_intra_threads(t)
            .map_err(|e| format!("ort threads error: {e}"))?
            .commit_from_file(&enroll_path)
            .map_err(|e| format!("failed to load {}: {e}", enroll_path.display()))?;

        let chunk_sess = Session::builder(env)
            .map_err(|e| format!("ort builder error: {e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| format!("ort opt level error: {e}"))?
            .with_intra_threads(t)
            .map_err(|e| format!("ort threads error: {e}"))?
            .commit_from_file(&chunk_path)
            .map_err(|e| format!("failed to load {}: {e}", chunk_path.display()))?;

        let input_names: Vec<String> = chunk_sess.inputs().iter().map(|i| i.name().to_string()).collect();
        if !input_names.iter().any(|n| n == "enroll_n") || !input_names.iter().any(|n| n == "k") || !input_names.iter().any(|n| n == "v") {
            return Err(format!("Expected VoxLock v2 chunk inputs (enroll_n, k, v), got: {input_names:?}"));
        }

        let mut state_shape = [6usize, 32, 256];
        if let Some(h_in) = chunk_sess.inputs().iter().find(|i| i.name() == "h") {
            if let Some(shape) = h_in.dtype().tensor_shape() {
                if shape.len() == 3 && shape.iter().all(|&d| d > 0) {
                    state_shape = [shape[0] as usize, shape[1] as usize, shape[2] as usize];
                }
            }
        }

        info!("Loaded VoxLock v2 Target Speaker Extractor ({chunk_filename}, LSTM state {state_shape:?}, {t} threads)");

        Ok(Self {
            enroll_sess: Mutex::new(enroll_sess),
            chunk_sess: Mutex::new(chunk_sess),
            chunk_filename,
            state_shape,
            win2: squared_hann_window(),
            cache: RwLock::new(HashMap::new()),
            last_rtf: Mutex::new(0.0),
        })
    }

    pub fn try_load(models_dir: &Path, threads: usize) -> Option<Arc<Self>> {
        let enroll_path = models_dir.join(VOXLOCK_ENROLL_FILENAME);
        let has_chunk = models_dir.join(VOXLOCK_CHUNK_INT8_FILENAME).is_file() || models_dir.join(VOXLOCK_CHUNK_FP32_FILENAME).is_file();
        if !enroll_path.is_file() || !has_chunk {
            return None;
        }
        match Self::load(models_dir, threads) {
            Ok(iso) => Some(Arc::new(iso)),
            Err(e) => {
                warn!("VoxLock load failed (falling back to trimming + denoiser): {e}");
                None
            }
        }
    }

    pub fn chunk_filename(&self) -> &str {
        &self.chunk_filename
    }

    pub fn last_rtf(&self) -> f32 {
        *self.last_rtf.lock()
    }

    pub fn invalidate_person(&self, person_id: &str) {
        self.cache.write().remove(person_id);
    }

    pub fn enroll_audio(&self, reference: &[f32]) -> Result<VoxLockEnrollment, String> {
        let fitted = fit_sample(reference)?;
        let tensor = Tensor::from_array(([1usize, fitted.len()], fitted)).map_err(|e| format!("voxlock enroll tensor error: {e}"))?;

        let t0 = Instant::now();
        let mut sess = self.enroll_sess.lock();
        let out_names: Vec<String> = sess.outputs().iter().map(|o| o.name().to_string()).collect();
        let outputs = sess.run(ort::inputs!["enroll" => tensor]).map_err(|e| format!("voxlock enroll run error: {e}"))?;

        let mut owned = Vec::with_capacity(out_names.len());
        for (idx, name) in out_names.into_iter().enumerate() {
            let (shape, slice) = outputs[idx].try_extract_tensor::<f32>().map_err(|e| format!("voxlock enroll extract {name}: {e}"))?;
            owned.push(OwnedTensor { name, shape: shape.iter().map(|&d| d as usize).collect(), data: slice.to_vec() });
        }
        Ok(VoxLockEnrollment { tensors: owned, enroll_ms: t0.elapsed().as_millis() as u64 })
    }

    pub fn get_or_enroll_person<F>(&self, person_id: &str, load_reference: F) -> Result<Arc<VoxLockEnrollment>, String>
    where
        F: FnOnce() -> Result<Vec<f32>, String>,
    {
        if let Some(cached) = self.cache.read().get(person_id) {
            return Ok(Arc::clone(cached));
        }
        let audio = load_reference()?;
        let enrolled = Arc::new(self.enroll_audio(&audio)?);
        self.cache.write().insert(person_id.to_string(), Arc::clone(&enrolled));
        Ok(enrolled)
    }

    pub fn isolate_with_enrollment(&self, audio: &[f32], enrollment: &VoxLockEnrollment) -> Result<(Vec<f32>, u64), String> {
        if audio.len() <= PAD {
            return Ok((audio.to_vec(), 0));
        }
        let t0 = Instant::now();
        let n_in = audio.len();

        let mut buf = Vec::with_capacity(PAD + n_in + PAD + NFFT);
        for i in (1..=PAD).rev() {
            buf.push(audio[i]);
        }
        buf.extend_from_slice(audio);
        let tail_base = buf.len();
        for i in (tail_base - PAD - 1..tail_base - 1).rev() {
            buf.push(buf[i]);
        }
        let total_frames = 1 + (buf.len() - NFFT) / HOP;
        let needed = (total_frames - 1) * HOP + NFFT;
        if buf.len() < needed {
            buf.resize(needed, 0.0);
        }

        let state_len = self.state_shape[0] * self.state_shape[1] * self.state_shape[2];
        let mut h_data = vec![0.0_f32; state_len];
        let mut c_data = vec![0.0_f32; state_len];

        let enroll_n_src = enrollment
            .tensors
            .iter()
            .find(|t| t.name == "enroll_n")
            .or_else(|| enrollment.tensors.first())
            .ok_or_else(|| "missing enroll_n tensor".to_string())?;
        let k_src = enrollment
            .tensors
            .iter()
            .find(|t| t.name == "k")
            .or_else(|| enrollment.tensors.get(1))
            .ok_or_else(|| "missing k tensor".to_string())?;
        let v_src = enrollment
            .tensors
            .iter()
            .find(|t| t.name == "v")
            .or_else(|| enrollment.tensors.get(2))
            .ok_or_else(|| "missing v tensor".to_string())?;

        let enroll_n_tensor = Tensor::from_array((enroll_n_src.shape.clone(), enroll_n_src.data.clone()))
            .map_err(|e| format!("enroll_n tensor error: {e}"))?;
        let k_tensor = Tensor::from_array((k_src.shape.clone(), k_src.data.clone())).map_err(|e| format!("k tensor error: {e}"))?;
        let v_tensor = Tensor::from_array((v_src.shape.clone(), v_src.data.clone())).map_err(|e| format!("v tensor error: {e}"))?;

        let mut ola = vec![0.0_f32; NFFT];
        let mut env = vec![0.0_f32; NFFT];
        let mut dropped = PAD;
        let mut isolated = Vec::with_capacity(n_in + NFFT);
        let mut offset = 0usize;
        let mut sess = self.chunk_sess.lock();

        while buf.len() >= offset + NFFT {
            let remaining_frames = 1 + (buf.len() - offset - NFFT) / HOP;
            let k_frames = remaining_frames.min(FRAMES_PER_RUN);
            let seg_len = (k_frames - 1) * HOP + NFFT;
            let seg = buf[offset..offset + seg_len].to_vec();

            let wav_tensor = Tensor::from_array(([1usize, seg_len], seg)).map_err(|e| format!("wav tensor error: {e}"))?;
            let h_tensor = Tensor::from_array((self.state_shape, h_data)).map_err(|e| format!("h tensor error: {e}"))?;
            let c_tensor = Tensor::from_array((self.state_shape, c_data)).map_err(|e| format!("c tensor error: {e}"))?;

            let outputs = sess
                .run(ort::inputs![
                    "wav" => wav_tensor,
                    "enroll_n" => &enroll_n_tensor,
                    "k" => &k_tensor,
                    "v" => &v_tensor,
                    "h" => h_tensor,
                    "c" => c_tensor,
                ])
                .map_err(|e| format!("voxlock chunk run error: {e}"))?;

            let (_, frames_slice) = outputs[0].try_extract_tensor::<f32>().map_err(|e| format!("voxlock extract frames: {e}"))?;
            let (_, next_h) = outputs[1].try_extract_tensor::<f32>().map_err(|e| format!("voxlock extract h_out: {e}"))?;
            let (_, next_c) = outputs[2].try_extract_tensor::<f32>().map_err(|e| format!("voxlock extract c_out: {e}"))?;
            if frames_slice.len() < k_frames * NFFT {
                return Err(format!("voxlock output too short: got {}, expected at least {}", frames_slice.len(), k_frames * NFFT));
            }
            if next_h.len() != state_len || next_c.len() != state_len {
                return Err(format!("voxlock state shape mismatch: h={} c={} expected={state_len}", next_h.len(), next_c.len()));
            }
            h_data = next_h.to_vec();
            c_data = next_c.to_vec();

            let done = k_frames * HOP;
            ola.resize(done + NFFT, 0.0);
            env.resize(done + NFFT, 0.0);

            for j in 0..k_frames {
                let frame = &frames_slice[j * NFFT..(j + 1) * NFFT];
                let base = j * HOP;
                for m in 0..NFFT {
                    ola[base + m] += frame[m];
                    env[base + m] += self.win2[m];
                }
            }

            let cut = dropped.min(done);
            dropped -= cut;
            for i in cut..done {
                let denom = if env[i] > 1e-11 { env[i] } else { 1.0 };
                isolated.push(((ola[i] / denom) * GAIN).clamp(-1.0, 1.0));
            }
            ola.drain(..done);
            env.drain(..done);
            offset += done;
        }
        drop(sess);

        for i in 0..ola.len() {
            if isolated.len() >= n_in {
                break;
            }
            if dropped > 0 {
                dropped -= 1;
                continue;
            }
            let denom = if env[i] > 1e-11 { env[i] } else { 1.0 };
            isolated.push(((ola[i] / denom) * GAIN).clamp(-1.0, 1.0));
        }
        isolated.truncate(n_in);

        let elapsed_ms = t0.elapsed().as_millis() as u64;
        let audio_s = (n_in as f32 / SR as f32).max(0.01);
        *self.last_rtf.lock() = (elapsed_ms as f32 / 1000.0) / audio_s;
        Ok((isolated, elapsed_ms))
    }

    pub fn isolate_self(&self, audio: &[f32]) -> Result<(Vec<f32>, u64), String> {
        if audio.len() < VOXLOCK_SAMPLE_SAMPLES {
            return Ok((audio.to_vec(), 0));
        }
        let sample = loud_sample(audio, 3.0, 15.0);
        let enr = self.enroll_audio(&sample)?;
        let (out, ms) = self.isolate_with_enrollment(audio, &enr)?;
        Ok((out, ms + enr.enroll_ms))
    }
}

#[cfg(not(feature = "voice-onnx"))]
pub struct VoxLockIsolator;

#[cfg(not(feature = "voice-onnx"))]
impl VoxLockIsolator {
    pub fn try_load(_models_dir: &Path, _threads: usize) -> Option<Arc<Self>> {
        None
    }
    pub fn chunk_filename(&self) -> &str {
        ""
    }
    pub fn last_rtf(&self) -> f32 {
        0.0
    }
    pub fn invalidate_person(&self, _person_id: &str) {}
    pub fn get_or_enroll_person<F>(&self, _person_id: &str, _f: F) -> Result<Arc<VoxLockEnrollment>, String>
    where
        F: FnOnce() -> Result<Vec<f32>, String>,
    {
        Err("voice-onnx feature not enabled".to_string())
    }
    pub fn isolate_with_enrollment(&self, _audio: &[f32], _enr: &VoxLockEnrollment) -> Result<(Vec<f32>, u64), String> {
        Err("voice-onnx feature not enabled".to_string())
    }
    pub fn isolate_self(&self, _audio: &[f32]) -> Result<(Vec<f32>, u64), String> {
        Err("voice-onnx feature not enabled".to_string())
    }
}
