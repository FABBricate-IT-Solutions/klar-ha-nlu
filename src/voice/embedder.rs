//! ReDimNet2 ONNX speaker embedding engine (MIT, PalabraAI/redimnet2).

use crate::voice::config::{SpeakerModelKey, SpeakerModelSpec};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

#[cfg(feature = "voice-onnx")]
use crate::voice::accel::{build_ort_session_builder, SessionRole, SttAccelerator};
#[cfg(feature = "voice-onnx")]
use crate::voice::config::SAMPLE_RATE;
#[cfg(feature = "voice-onnx")]
use crate::voice::scoring::l2_normalize;
#[cfg(feature = "voice-onnx")]
use crate::voice::vad::shared_ort_env;
#[cfg(feature = "voice-onnx")]
use ort::session::Session;
#[cfg(feature = "voice-onnx")]
use ort::value::Tensor;
#[cfg(feature = "voice-onnx")]
use parking_lot::Mutex;
#[cfg(feature = "voice-onnx")]
use std::path::Path;
#[cfg(feature = "voice-onnx")]
use std::time::Instant;
#[cfg(feature = "voice-onnx")]
use tracing::{info, warn};

#[cfg(feature = "voice-onnx")]
const MIN_EMBED_SAMPLES: usize = (SAMPLE_RATE as usize) / 10; // 100 ms

pub trait SpeakerEmbedder: Send + Sync {
    fn spec(&self) -> SpeakerModelSpec;
    fn last_inference_ms(&self) -> f32;
    fn embed(&self, audio: &[f32]) -> Result<Vec<f32>, String>;
}

#[cfg(feature = "voice-onnx")]
pub struct OnnxSpeakerEmbedder {
    spec: SpeakerModelSpec,
    input_name: String,
    session: Mutex<Session>,
    last_ms: Mutex<f32>,
}

#[cfg(feature = "voice-onnx")]
impl OnnxSpeakerEmbedder {
    pub fn load(spec: SpeakerModelSpec, path: &Path, threads: usize) -> Result<Self, String> {
        let env = shared_ort_env()?;
        let session = build_ort_session_builder(env, SttAccelerator::Auto, threads.max(1), SessionRole::Audio)?
            .commit_from_file(path)
            .map_err(|e| format!("failed to load speaker model {}: {e}", path.display()))?;
        let input_name = session.inputs().first().map(|i| i.name().to_string()).unwrap_or_else(|| "waveform".to_string());

        let embedder = Self { spec, input_name, session: Mutex::new(session), last_ms: Mutex::new(0.0) };
        let _ = embedder.embed(&vec![0.0_f32; SAMPLE_RATE as usize]);
        info!("Loaded speaker model {} ({}) — warmup {:.1} ms", spec.key.as_str(), path.display(), embedder.last_inference_ms());
        Ok(embedder)
    }
}

#[cfg(feature = "voice-onnx")]
impl SpeakerEmbedder for OnnxSpeakerEmbedder {
    fn spec(&self) -> SpeakerModelSpec {
        self.spec
    }

    fn last_inference_ms(&self) -> f32 {
        *self.last_ms.lock()
    }

    fn embed(&self, audio: &[f32]) -> Result<Vec<f32>, String> {
        let data: Vec<f32> = if audio.len() < MIN_EMBED_SAMPLES {
            let mut padded = vec![0.0_f32; MIN_EMBED_SAMPLES];
            padded[..audio.len()].copy_from_slice(audio);
            padded
        } else {
            audio.to_vec()
        };
        let tensor = Tensor::from_array(([1usize, data.len()], data)).map_err(|e| format!("ort tensor error: {e}"))?;

        let t0 = Instant::now();
        let mut sess = self.session.lock();
        let outputs = sess.run(ort::inputs![self.input_name.as_str() => tensor]).map_err(|e| format!("ort run error: {e}"))?;
        let elapsed_ms = t0.elapsed().as_secs_f32() * 1000.0;
        *self.last_ms.lock() = elapsed_ms;

        let (_, slice) = outputs[0].try_extract_tensor::<f32>().map_err(|e| format!("ort output extract error: {e}"))?;
        Ok(l2_normalize(slice))
    }
}

pub struct EmbedderManager {
    models_dir: PathBuf,
    #[allow(dead_code)]
    threads: usize,
    cache: RwLock<HashMap<SpeakerModelKey, Arc<dyn SpeakerEmbedder>>>,
}

impl EmbedderManager {
    pub fn new(models_dir: PathBuf, threads: usize) -> Self {
        Self { models_dir, threads: threads.max(1), cache: RwLock::new(HashMap::new()) }
    }

    pub fn with_embedder(key: SpeakerModelKey, embedder: Arc<dyn SpeakerEmbedder>) -> Self {
        let mut map = HashMap::new();
        map.insert(key, embedder);
        Self { models_dir: PathBuf::new(), threads: 1, cache: RwLock::new(map) }
    }

    pub fn clear_cache(&self) {
        self.cache.write().clear();
    }

    pub fn is_available(&self, key: SpeakerModelKey) -> bool {
        let in_cache = self.cache.read().contains_key(&key);
        #[cfg(feature = "voice-onnx")]
        {
            in_cache || self.models_dir.join(key.spec().filename).is_file()
        }
        #[cfg(not(feature = "voice-onnx"))]
        {
            in_cache
        }
    }

    pub fn available_models(&self) -> Vec<SpeakerModelKey> {
        let mut out = Vec::new();
        for key in [SpeakerModelKey::Accurate, SpeakerModelKey::Light] {
            if self.is_available(key) {
                out.push(key);
            }
        }
        out
    }

    pub fn get_cached(&self, requested: SpeakerModelKey) -> Option<Arc<dyn SpeakerEmbedder>> {
        let guard = self.cache.read();
        if let Some(found) = guard.get(&requested) {
            return Some(Arc::clone(found));
        }
        let fallback = match requested {
            SpeakerModelKey::Accurate => SpeakerModelKey::Light,
            SpeakerModelKey::Light => SpeakerModelKey::Accurate,
        };
        guard.get(&fallback).map(Arc::clone)
    }

    pub fn get(&self, requested: SpeakerModelKey) -> Result<Arc<dyn SpeakerEmbedder>, String> {
        if let Some(found) = self.cache.read().get(&requested) {
            return Ok(Arc::clone(found));
        }

        #[cfg(feature = "voice-onnx")]
        {
            let candidates = match requested {
                SpeakerModelKey::Accurate => [SpeakerModelKey::Accurate, SpeakerModelKey::Light],
                SpeakerModelKey::Light => [SpeakerModelKey::Light, SpeakerModelKey::Accurate],
            };
            for key in candidates {
                if let Some(found) = self.cache.read().get(&key) {
                    return Ok(Arc::clone(found));
                }
                let spec = key.spec();
                let path = self.models_dir.join(spec.filename);
                if path.is_file() {
                    if key != requested {
                        warn!("Requested model {} not found; falling back to {}", requested.as_str(), key.as_str());
                    }
                    let loaded: Arc<dyn SpeakerEmbedder> = Arc::new(OnnxSpeakerEmbedder::load(spec, &path, self.threads)?);
                    self.cache.write().insert(key, Arc::clone(&loaded));
                    return Ok(loaded);
                }
            }
            Err(format!("No ReDimNet2 ONNX model found in {}. Download or upload a model under Voice → Engine.", self.models_dir.display()))
        }

        #[cfg(not(feature = "voice-onnx"))]
        {
            let _ = &self.models_dir;
            Err("This binary was built without voice-onnx (musl/Alpine build). Use the Klar NLU Docker/Add-on image for ONNX Voice Match."
                .to_string())
        }
    }
}
