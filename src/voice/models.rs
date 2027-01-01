//! ONNX model manifest, SHA-256 verification, and on-demand streaming downloader (single-file & STT bundles).

use crate::voice::events::VoiceEventHub;
use futures_util::StreamExt;
use parking_lot::{Mutex, RwLock};
use reqwest::Client;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use uuid::Uuid;

#[derive(Debug, Clone, Copy)]
pub struct BundleFile {
    pub local_name: &'static str,
    pub url: &'static str,
    pub approx_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct ModelSpec {
    pub key: &'static str,
    pub filename: &'static str,
    pub title: &'static str,
    pub role: &'static str,   // "vad" | "speaker" | "isolator" | "stt" | "tts"
    pub family: &'static str, // "vad" | "speaker" | "isolator" | "whisper" | "parakeet_tdt" | "cohere_asr" | "kokoro"
    pub languages: &'static str,
    pub recommended: bool,
    pub license: &'static str,
    pub project_url: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub approx_mb: f32,
    pub bundle_files: &'static [BundleFile],
}

const WHISPER_BASE_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "encoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/onnx/encoder_model_int8.onnx",
        approx_bytes: 23_173_000,
    },
    BundleFile {
        local_name: "encoder_model_fp16.onnx",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/onnx/encoder_model_fp16.onnx",
        approx_bytes: 41_500_000,
    },
    BundleFile {
        local_name: "decoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/onnx/decoder_model_int8.onnx",
        approx_bytes: 53_267_000,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/tokenizer.json",
        approx_bytes: 2_500_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/config.json",
        approx_bytes: 4_000,
    },
];

const WHISPER_SMALL_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "encoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/onnx/encoder_model_int8.onnx",
        approx_bytes: 92_274_000,
    },
    BundleFile {
        local_name: "encoder_model_fp16.onnx",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/onnx/encoder_model_fp16.onnx",
        approx_bytes: 176_800_000,
    },
    BundleFile {
        local_name: "decoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/onnx/decoder_model_int8.onnx",
        approx_bytes: 156_028_000,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/tokenizer.json",
        approx_bytes: 2_500_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/config.json",
        approx_bytes: 4_000,
    },
];

const PARAKEET_TDT_V3_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "nemo128.onnx",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/nemo128.onnx",
        approx_bytes: 140_000,
    },
    BundleFile {
        local_name: "encoder-model.int8.onnx",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/encoder-model.int8.onnx",
        approx_bytes: 636_380_000,
    },
    BundleFile {
        local_name: "decoder_joint-model.int8.onnx",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/decoder_joint-model.int8.onnx",
        approx_bytes: 23_590_000,
    },
    BundleFile {
        local_name: "vocab.txt",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/vocab.txt",
        approx_bytes: 100_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/config.json",
        approx_bytes: 1_000,
    },
];

const WHISPER_LARGE_TURBO_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "encoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo/resolve/main/onnx/encoder_model_int8.onnx",
        approx_bytes: 644_874_000,
    },
    BundleFile {
        local_name: "decoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo/resolve/main/onnx/decoder_model_int8.onnx",
        approx_bytes: 439_668_000,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo/resolve/main/tokenizer.json",
        approx_bytes: 2_500_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo/resolve/main/config.json",
        approx_bytes: 4_000,
    },
];

const COHERE_TRANSCRIBE_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "encoder_model_q4.onnx",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/onnx/encoder_model_q4.onnx",
        approx_bytes: 1_360_000,
    },
    BundleFile {
        local_name: "encoder_model_q4.onnx_data",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/onnx/encoder_model_q4.onnx_data",
        approx_bytes: 2_016_000_000,
    },
    BundleFile {
        local_name: "decoder_model_merged_q4.onnx",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/onnx/decoder_model_merged_q4.onnx",
        approx_bytes: 210_000,
    },
    BundleFile {
        local_name: "decoder_model_merged_q4.onnx_data",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/onnx/decoder_model_merged_q4.onnx_data",
        approx_bytes: 108_840_000,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/tokenizer.json",
        approx_bytes: 1_150_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/config.json",
        approx_bytes: 6_000,
    },
];

const KOKORO_GERMAN_MARTIN_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "kokoro-martin.onnx",
        url: "https://huggingface.co/Godelaune/Kokoro-82M-ONNX-German-Martin/resolve/main/kokoro-martin.onnx",
        approx_bytes: 325_512_630,
    },
    BundleFile {
        local_name: "voices-martin.npz",
        url: "https://huggingface.co/Godelaune/Kokoro-82M-ONNX-German-Martin/resolve/main/voices-martin.npz",
        approx_bytes: 522_506,
    },
];

const KOKORO_V1_INT8_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "kokoro-v1.0.int8.onnx",
        url: "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/kokoro-v1.0.int8.onnx",
        approx_bytes: 92_361_271,
    },
    BundleFile {
        local_name: "voices-v1.0.bin",
        url: "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/voices-v1.0.bin",
        approx_bytes: 28_214_398,
    },
];

const PIPER_DE_THORSTEN_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "de_DE-thorsten-high.onnx",
        url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/de/de_DE/thorsten/high/de_DE-thorsten-high.onnx",
        approx_bytes: 113_895_201,
    },
    BundleFile {
        local_name: "de_DE-thorsten-high.onnx.json",
        url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/de/de_DE/thorsten/high/de_DE-thorsten-high.onnx.json",
        approx_bytes: 5_000,
    },
];

const PIPER_EN_LESSAC_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "en_US-lessac-medium.onnx",
        url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/medium/en_US-lessac-medium.onnx",
        approx_bytes: 63_201_294,
    },
    BundleFile {
        local_name: "en_US-lessac-medium.onnx.json",
        url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/medium/en_US-lessac-medium.onnx.json",
        approx_bytes: 4_885,
    },
];

pub const MODEL_SPECS: &[ModelSpec] = &[
    ModelSpec {
        key: "silero_vad",
        filename: "silero_vad.onnx",
        title: "Silero VAD v5",
        role: "vad",
        family: "vad",
        languages: "Universal",
        recommended: true,
        license: "MIT",
        project_url: "https://github.com/snakers4/silero-vad",
        url: "https://github.com/snakers4/silero-vad/raw/v5.1.2/src/silero_vad/data/silero_vad.onnx",
        sha256: "2623a2953f6ff3d2c1e61740c6cdb7168133479b267dfef114a4a3cc5bdd788f",
        approx_mb: 2.2,
        bundle_files: &[],
    },
    ModelSpec {
        key: "accurate",
        filename: "redimnet2_b3_multi.onnx",
        title: "ReDimNet2 B3 Multilingual (Accurate)",
        role: "speaker",
        family: "speaker",
        languages: "Multilingual",
        recommended: true,
        license: "MIT",
        project_url: "https://github.com/IDRnD/ReDimNet",
        url: "",
        sha256: "55525c06fc909f8949b6e34783ab8d69a27c840ff43ff7dc525f9a2c05c7cb72",
        approx_mb: 18.5,
        bundle_files: &[],
    },
    ModelSpec {
        key: "light",
        filename: "redimnet2_b1.onnx",
        title: "ReDimNet2 B1 (Light)",
        role: "speaker",
        family: "speaker",
        languages: "Multilingual",
        recommended: false,
        license: "MIT",
        project_url: "https://github.com/IDRnD/ReDimNet",
        url: "",
        sha256: "6f437da49968616513e2432c0e6d86d8c50c524d2b51cfab8b42b2b6e6b41c44",
        approx_mb: 9.5,
        bundle_files: &[],
    },
    ModelSpec {
        key: "voxlock_enroll",
        filename: "voxlock_enroll.onnx",
        title: "VoxLock v2 Enroll",
        role: "isolator",
        family: "isolator",
        languages: "Universal",
        recommended: true,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/arbazsiddiqui/voxlock",
        url: "https://huggingface.co/arbazsiddiqui/voxlock/resolve/2413b292bc2c337bfc19a9802aaf3e011e68e9c4/onnx/v2/enroll.onnx",
        sha256: "81f305c9b7a32f13d1401f53bb4c6301826a607c9e807e60912f36ef1b9fae29",
        approx_mb: 20.0,
        bundle_files: &[],
    },
    ModelSpec {
        key: "voxlock_chunk",
        filename: "voxlock_chunk_int8.onnx",
        title: "VoxLock v2 Isolator INT8",
        role: "isolator",
        family: "isolator",
        languages: "Universal",
        recommended: true,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/arbazsiddiqui/voxlock",
        url: "https://huggingface.co/arbazsiddiqui/voxlock/resolve/2413b292bc2c337bfc19a9802aaf3e011e68e9c4/onnx/v2/chunk_int8.onnx",
        sha256: "c50ffdc8d723fd4f91cb08889f3d0143491f95967b705f35c444a0b4afe88172",
        approx_mb: 53.9,
        bundle_files: &[],
    },
    // --- Local ONNX STT Models (Zero External Server Required) ---
    ModelSpec {
        key: "whisper-base",
        filename: "whisper-base/",
        title: "Whisper Base INT8",
        role: "stt",
        family: "whisper",
        languages: "99 languages · Ultra-fast",
        recommended: false,
        license: "MIT",
        project_url: "https://huggingface.co/onnx-community/whisper-base",
        url: "",
        sha256: "",
        approx_mb: 75.3,
        bundle_files: WHISPER_BASE_FILES,
    },
    ModelSpec {
        key: "whisper-small",
        filename: "whisper-small/",
        title: "Whisper Small INT8",
        role: "stt",
        family: "whisper",
        languages: "99 languages · Balanced",
        recommended: true,
        license: "MIT",
        project_url: "https://huggingface.co/onnx-community/whisper-small",
        url: "",
        sha256: "",
        approx_mb: 239.2,
        bundle_files: WHISPER_SMALL_FILES,
    },
    ModelSpec {
        key: "parakeet-tdt-0.6b-v3",
        filename: "parakeet-tdt-0.6b-v3/",
        title: "NVIDIA Parakeet TDT 0.6B v3 INT8",
        role: "stt",
        family: "parakeet_tdt",
        languages: "25 EU languages (DE/EN/FR/ES/…)",
        recommended: true,
        license: "CC-BY-4.0",
        project_url: "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3",
        url: "",
        sha256: "",
        approx_mb: 629.5,
        bundle_files: PARAKEET_TDT_V3_FILES,
    },
    ModelSpec {
        key: "whisper-large-v3-turbo",
        filename: "whisper-large-v3-turbo/",
        title: "Whisper Large v3 Turbo INT8",
        role: "stt",
        family: "whisper",
        languages: "99 languages · Studio",
        recommended: false,
        license: "MIT",
        project_url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo",
        url: "",
        sha256: "",
        approx_mb: 1036.7,
        bundle_files: WHISPER_LARGE_TURBO_FILES,
    },
    ModelSpec {
        key: "cohere-transcribe-03-2026",
        filename: "cohere-transcribe-03-2026/",
        title: "Cohere Transcribe 03-2026 Q4",
        role: "stt",
        family: "cohere_asr",
        languages: "14 languages (DE/EN/FR/ES/…)",
        recommended: false,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/CohereLabs/cohere-transcribe-03-2026",
        url: "",
        sha256: "",
        approx_mb: 2029.0,
        bundle_files: COHERE_TRANSCRIBE_FILES,
    },
    // --- Local ONNX TTS Models (Zero External Server Required) ---
    ModelSpec {
        key: "kokoro-german-martin",
        filename: "kokoro-german-martin/",
        title: "Kokoro 82M ONNX (German Martin)",
        role: "tts",
        family: "kokoro",
        languages: "DE / EN · Native ONNX",
        recommended: true,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/Godelaune/Kokoro-82M-ONNX-German-Martin",
        url: "",
        sha256: "",
        approx_mb: 311.0,
        bundle_files: KOKORO_GERMAN_MARTIN_FILES,
    },
    ModelSpec {
        key: "kokoro-v1-int8",
        filename: "kokoro-v1-int8/",
        title: "Kokoro 82M v1.0 INT8 ONNX (54 Voices)",
        role: "tts",
        family: "kokoro",
        languages: "EN / FR / ES / IT / PT / JA / ZH · INT8",
        recommended: false,
        license: "Apache-2.0",
        project_url: "https://github.com/thewh1teagle/kokoro-onnx",
        url: "",
        sha256: "",
        approx_mb: 115.0,
        bundle_files: KOKORO_V1_INT8_FILES,
    },
    ModelSpec {
        key: "piper-de-thorsten",
        filename: "piper-de-thorsten/",
        title: "Piper VITS ONNX (DE Thorsten High)",
        role: "tts",
        family: "piper",
        languages: "DE · Ultra-fast CPU ONNX",
        recommended: true,
        license: "CC0-1.0",
        project_url: "https://huggingface.co/rhasspy/piper-voices",
        url: "",
        sha256: "",
        approx_mb: 108.6,
        bundle_files: PIPER_DE_THORSTEN_FILES,
    },
    ModelSpec {
        key: "piper-en-lessac",
        filename: "piper-en-lessac/",
        title: "Piper VITS ONNX (EN Lessac Medium)",
        role: "tts",
        family: "piper",
        languages: "EN · Ultra-fast CPU ONNX",
        recommended: false,
        license: "MIT",
        project_url: "https://huggingface.co/rhasspy/piper-voices",
        url: "",
        sha256: "",
        approx_mb: 60.3,
        bundle_files: PIPER_EN_LESSAC_FILES,
    },
];

pub fn find_spec(key_or_filename: &str) -> Option<&'static ModelSpec> {
    MODEL_SPECS.iter().find(|m| m.key == key_or_filename || m.filename == key_or_filename)
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub downloading: bool,
    pub stage: String,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub speed_bps: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelStatus {
    pub key: String,
    pub filename: String,
    pub title: String,
    pub role: String,
    pub family: String,
    pub languages: String,
    pub recommended: bool,
    pub license: String,
    pub project_url: String,
    pub approx_mb: f32,
    pub present: bool,
    pub size_bytes: u64,
    pub verified: bool,
    pub downloadable: bool,
    pub progress: Option<DownloadProgress>,
}

struct ActiveDownloadGuard<'a> {
    set: &'a Mutex<HashSet<&'static str>>,
    key: &'static str,
}

impl Drop for ActiveDownloadGuard<'_> {
    fn drop(&mut self) {
        self.set.lock().remove(self.key);
    }
}

pub struct ModelManager {
    models_dir: PathBuf,
    http: Client,
    progress: RwLock<HashMap<String, DownloadProgress>>,
    active_downloads: Mutex<HashSet<&'static str>>,
    verified_cache: RwLock<HashMap<&'static str, (u64, SystemTime, bool)>>,
    events: Arc<VoiceEventHub>,
}

impl ModelManager {
    pub fn new(models_dir: PathBuf, events: Arc<VoiceEventHub>) -> Self {
        let _ = fs::create_dir_all(&models_dir);
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .read_timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            models_dir,
            http,
            progress: RwLock::new(HashMap::new()),
            active_downloads: Mutex::new(HashSet::new()),
            verified_cache: RwLock::new(HashMap::new()),
            events,
        }
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    pub fn bundle_dir(&self, key: &str) -> PathBuf {
        self.models_dir.join(key)
    }

    pub fn is_downloading(&self, key: &str) -> bool {
        find_spec(key).is_some_and(|spec| self.active_downloads.lock().contains(spec.key))
    }

    pub fn is_model_ready(&self, key: &str) -> bool {
        let Some(spec) = find_spec(key) else {
            return false;
        };
        if spec.bundle_files.is_empty() {
            fs::metadata(self.models_dir.join(spec.filename)).is_ok_and(|m| m.is_file() && m.len() > 0)
        } else {
            let dir = self.bundle_dir(spec.key);
            spec.bundle_files.iter().all(|f| fs::metadata(dir.join(f.local_name)).is_ok_and(|m| m.is_file() && m.len() > 0))
        }
    }

    fn resolved_url(&self, spec: &ModelSpec) -> Option<String> {
        if !spec.bundle_files.is_empty() {
            return Some(spec.bundle_files[0].url.to_string());
        }
        if !spec.url.is_empty() {
            return Some(spec.url.to_string());
        }
        if let Ok(base) = std::env::var("KLAR_VOICE_MODEL_BASE_URL") {
            let trimmed = base.trim().trim_end_matches('/');
            if !trimmed.is_empty() {
                return Some(format!("{trimmed}/{}", spec.filename));
            }
        }
        None
    }

    fn is_verified_cached(&self, spec: &ModelSpec, path: &Path, size_bytes: u64, modified: Option<SystemTime>) -> bool {
        if let Some(mtime) = modified {
            if let Some(&(cached_size, cached_mtime, cached_ok)) = self.verified_cache.read().get(spec.key) {
                if cached_size == size_bytes && cached_mtime == mtime {
                    return cached_ok;
                }
            }
        }
        let ok = verify_sha256_quick(path, spec.sha256).unwrap_or(false);
        if let Some(mtime) = modified {
            self.verified_cache.write().insert(spec.key, (size_bytes, mtime, ok));
        }
        ok
    }

    pub fn list(&self) -> Vec<ModelStatus> {
        let prog = self.progress.read();
        MODEL_SPECS
            .iter()
            .map(|spec| {
                let (present, size_bytes, verified) = if spec.bundle_files.is_empty() {
                    let path = self.models_dir.join(spec.filename);
                    let meta = fs::metadata(&path).ok();
                    let p = meta.as_ref().is_some_and(|m| m.is_file() && m.len() > 0);
                    let sz = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                    let modified = meta.as_ref().and_then(|m| m.modified().ok());
                    let v = p && self.is_verified_cached(spec, &path, sz, modified);
                    (p, sz, v)
                } else {
                    let dir = self.bundle_dir(spec.key);
                    let mut all_ok = true;
                    let mut total_sz = 0u64;
                    for bf in spec.bundle_files {
                        match fs::metadata(dir.join(bf.local_name)) {
                            Ok(m) if m.is_file() && m.len() > 0 => total_sz += m.len(),
                            _ => all_ok = false,
                        }
                    }
                    (all_ok, total_sz, all_ok)
                };
                ModelStatus {
                    key: spec.key.to_string(),
                    filename: spec.filename.to_string(),
                    title: spec.title.to_string(),
                    role: spec.role.to_string(),
                    family: spec.family.to_string(),
                    languages: spec.languages.to_string(),
                    recommended: spec.recommended,
                    license: spec.license.to_string(),
                    project_url: spec.project_url.to_string(),
                    approx_mb: spec.approx_mb,
                    present,
                    size_bytes,
                    verified,
                    downloadable: self.resolved_url(spec).is_some(),
                    progress: prog.get(spec.key).cloned(),
                }
            })
            .collect()
    }

    pub fn mark_queued(&self, keys: &[String]) {
        for key in keys {
            if let Some(spec) = find_spec(key) {
                if self.active_downloads.lock().contains(spec.key) {
                    continue;
                }
                self.set_progress(
                    spec.key,
                    DownloadProgress {
                        downloading: true,
                        stage: "queued".to_string(),
                        bytes_done: 0,
                        bytes_total: Some((spec.approx_mb as f64 * 1_048_576.0) as u64),
                        speed_bps: 0,
                        error: None,
                    },
                );
            }
        }
    }

    pub async fn download(&self, key: &str) -> Result<PathBuf, String> {
        let spec = find_spec(key).ok_or_else(|| format!("unknown model '{key}'"))?;
        {
            let mut active = self.active_downloads.lock();
            if !active.insert(spec.key) {
                return Err(format!("download already in progress for {}", spec.filename));
            }
        }
        let _guard = ActiveDownloadGuard { set: &self.active_downloads, key: spec.key };

        if !spec.bundle_files.is_empty() {
            return self.download_bundle(spec).await;
        }
        self.download_single(spec).await
    }

    async fn download_bundle(&self, spec: &'static ModelSpec) -> Result<PathBuf, String> {
        let dir = self.bundle_dir(spec.key);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let approx_total: u64 = spec.bundle_files.iter().map(|f| f.approx_bytes).sum();
        let started_at = Instant::now();
        let mut cumulative_done: u64 = 0;

        self.set_progress(
            spec.key,
            DownloadProgress {
                downloading: true,
                stage: "connecting".to_string(),
                bytes_done: 0,
                bytes_total: Some(approx_total),
                speed_bps: 0,
                error: None,
            },
        );

        for bf in spec.bundle_files {
            let dest = dir.join(bf.local_name);
            let tmp = dir.join(format!("{}.{}.part", bf.local_name, Uuid::new_v4().simple()));

            let resp = match self.http.get(bf.url).send().await {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    let msg = format!("download HTTP {} for {}/{}", r.status(), spec.key, bf.local_name);
                    self.fail_progress(spec.key, cumulative_done, Some(approx_total), &msg);
                    return Err(msg);
                }
                Err(e) => {
                    let msg = format!("download failed for {}/{}: {e}", spec.key, bf.local_name);
                    self.fail_progress(spec.key, cumulative_done, Some(approx_total), &msg);
                    return Err(msg);
                }
            };

            let mut file = match File::create(&tmp) {
                Ok(f) => f,
                Err(e) => {
                    let msg = format!("failed creating temp file for {}: {e}", bf.local_name);
                    self.fail_progress(spec.key, cumulative_done, Some(approx_total), &msg);
                    return Err(msg);
                }
            };

            let mut stream = resp.bytes_stream();
            let mut last_emit_bytes = cumulative_done;
            let mut last_emit_at = Instant::now();

            while let Some(chunk_res) = stream.next().await {
                let chunk = match chunk_res {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = fs::remove_file(&tmp);
                        let msg = format!("download stream error ({}): {e}", bf.local_name);
                        self.fail_progress(spec.key, cumulative_done, Some(approx_total), &msg);
                        return Err(msg);
                    }
                };
                if let Err(e) = file.write_all(&chunk) {
                    let _ = fs::remove_file(&tmp);
                    let msg = format!("write error for {}: {e}", bf.local_name);
                    self.fail_progress(spec.key, cumulative_done, Some(approx_total), &msg);
                    return Err(msg);
                }
                cumulative_done += chunk.len() as u64;
                let now = Instant::now();
                if cumulative_done.saturating_sub(last_emit_bytes) >= 256 * 1024
                    || now.duration_since(last_emit_at) >= Duration::from_millis(180)
                {
                    last_emit_bytes = cumulative_done;
                    last_emit_at = now;
                    let elapsed_s = now.duration_since(started_at).as_secs_f64().max(0.05);
                    let speed_bps = (cumulative_done as f64 / elapsed_s) as u64;
                    self.set_progress(
                        spec.key,
                        DownloadProgress {
                            downloading: true,
                            stage: "downloading".to_string(),
                            bytes_done: cumulative_done,
                            bytes_total: Some(approx_total.max(cumulative_done)),
                            speed_bps,
                            error: None,
                        },
                    );
                }
            }
            if let Err(e) = file.flush() {
                let _ = fs::remove_file(&tmp);
                let msg = format!("flush error for {}: {e}", bf.local_name);
                self.fail_progress(spec.key, cumulative_done, Some(approx_total), &msg);
                return Err(msg);
            }
            drop(file);
            if let Err(e) = fs::rename(&tmp, &dest) {
                let _ = fs::remove_file(&tmp);
                let msg = format!("failed finalizing {}: {e}", bf.local_name);
                self.fail_progress(spec.key, cumulative_done, Some(approx_total), &msg);
                return Err(msg);
            }
        }

        self.progress.write().remove(spec.key);
        self.events.emit("model_ready", json!({ "key": spec.key, "filename": spec.filename, "size_bytes": cumulative_done }));
        self.events.push_log(
            "info",
            "models",
            format!("Downloaded STT model {} ({:.1} MB)", spec.title, cumulative_done as f64 / 1_048_576.0),
        );
        Ok(dir)
    }

    async fn download_single(&self, spec: &'static ModelSpec) -> Result<PathBuf, String> {
        let url = self.resolved_url(spec).ok_or_else(|| {
            format!("No direct URL configured for {} — upload the .onnx file or set KLAR_VOICE_MODEL_BASE_URL", spec.filename)
        })?;
        fs::create_dir_all(&self.models_dir).map_err(|e| e.to_string())?;
        let dest = self.models_dir.join(spec.filename);
        let tmp = self.models_dir.join(format!("{}.{}.part", spec.filename, Uuid::new_v4().simple()));
        let approx_bytes = (spec.approx_mb as f64 * 1_048_576.0) as u64;

        self.set_progress(
            spec.key,
            DownloadProgress {
                downloading: true,
                stage: "connecting".to_string(),
                bytes_done: 0,
                bytes_total: Some(approx_bytes),
                speed_bps: 0,
                error: None,
            },
        );
        let resp = match self.http.get(&url).send().await {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                let msg = format!("download HTTP {} for {}", r.status(), spec.filename);
                self.fail_progress(spec.key, 0, Some(approx_bytes), &msg);
                return Err(msg);
            }
            Err(e) => {
                let msg = format!("download failed for {}: {e}", spec.filename);
                self.fail_progress(spec.key, 0, Some(approx_bytes), &msg);
                return Err(msg);
            }
        };

        let total = resp.content_length().or(Some(approx_bytes));
        let mut file = match File::create(&tmp) {
            Ok(f) => f,
            Err(e) => {
                let msg = format!("failed creating temp file for {}: {e}", spec.filename);
                self.fail_progress(spec.key, 0, total, &msg);
                return Err(msg);
            }
        };
        let mut hasher = Sha256::new();
        let mut done: u64 = 0;
        let mut last_emit_bytes: u64 = 0;
        let started_at = Instant::now();
        let mut last_emit_at = started_at;
        let mut stream = resp.bytes_stream();

        self.set_progress(
            spec.key,
            DownloadProgress {
                downloading: true,
                stage: "downloading".to_string(),
                bytes_done: 0,
                bytes_total: total,
                speed_bps: 0,
                error: None,
            },
        );

        while let Some(chunk_res) = stream.next().await {
            let chunk = match chunk_res {
                Ok(c) => c,
                Err(e) => {
                    let _ = fs::remove_file(&tmp);
                    let msg = format!("download stream error: {e}");
                    self.fail_progress(spec.key, done, total, &msg);
                    return Err(msg);
                }
            };
            if let Err(e) = file.write_all(&chunk) {
                let _ = fs::remove_file(&tmp);
                let msg = format!("write error for {}: {e}", spec.filename);
                self.fail_progress(spec.key, done, total, &msg);
                return Err(msg);
            }
            hasher.update(&chunk);
            done += chunk.len() as u64;
            let now = Instant::now();
            if done.saturating_sub(last_emit_bytes) >= 128 * 1024 || now.duration_since(last_emit_at) >= Duration::from_millis(150) {
                last_emit_bytes = done;
                last_emit_at = now;
                let elapsed_s = now.duration_since(started_at).as_secs_f64().max(0.05);
                let speed_bps = (done as f64 / elapsed_s) as u64;
                self.set_progress(
                    spec.key,
                    DownloadProgress {
                        downloading: true,
                        stage: "downloading".to_string(),
                        bytes_done: done,
                        bytes_total: total,
                        speed_bps,
                        error: None,
                    },
                );
            }
        }
        if let Err(e) = file.flush() {
            let _ = fs::remove_file(&tmp);
            let msg = format!("flush error for {}: {e}", spec.filename);
            self.fail_progress(spec.key, done, total, &msg);
            return Err(msg);
        }
        drop(file);

        let elapsed_s = started_at.elapsed().as_secs_f64().max(0.05);
        let speed_bps = (done as f64 / elapsed_s) as u64;
        self.set_progress(
            spec.key,
            DownloadProgress {
                downloading: true,
                stage: "verifying".to_string(),
                bytes_done: done,
                bytes_total: Some(done),
                speed_bps,
                error: None,
            },
        );

        let digest = hex_lower(&hasher.finalize());
        if !spec.sha256.is_empty() && digest != spec.sha256 {
            let _ = fs::remove_file(&tmp);
            let msg = format!("SHA-256 mismatch for {} (expected {}, got {digest})", spec.filename, spec.sha256);
            self.fail_progress(spec.key, done, total, &msg);
            return Err(msg);
        }

        if let Err(e) = fs::rename(&tmp, &dest) {
            let _ = fs::remove_file(&tmp);
            let msg = format!("failed finalizing {}: {e}", spec.filename);
            self.fail_progress(spec.key, done, total, &msg);
            return Err(msg);
        }
        self.verified_cache.write().remove(spec.key);
        self.progress.write().remove(spec.key);
        self.events.emit("model_ready", json!({ "key": spec.key, "filename": spec.filename, "size_bytes": done }));
        self.events.push_log("info", "models", format!("Downloaded & verified {} ({:.1} MB)", spec.filename, done as f64 / 1_048_576.0));
        Ok(dest)
    }

    pub fn save_uploaded(&self, key: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let spec = find_spec(key).ok_or_else(|| format!("unknown model '{key}'"))?;
        if !spec.bundle_files.is_empty() {
            return Err(format!("{} is a multi-file STT bundle — use one-click download instead", spec.title));
        }
        if bytes.len() < 1024 {
            return Err("uploaded file is too small to be a valid ONNX model".to_string());
        }
        fs::create_dir_all(&self.models_dir).map_err(|e| e.to_string())?;
        let dest = self.models_dir.join(spec.filename);
        let tmp = self.models_dir.join(format!("{}.{}.part", spec.filename, Uuid::new_v4().simple()));
        fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
        self.verified_cache.write().remove(spec.key);
        self.progress.write().remove(spec.key);
        self.events.emit("model_ready", json!({ "key": spec.key, "filename": spec.filename, "size_bytes": bytes.len() }));
        Ok(dest)
    }

    pub fn delete(&self, key: &str) -> Result<(), String> {
        let spec = find_spec(key).ok_or_else(|| format!("unknown model '{key}'"))?;
        if spec.bundle_files.is_empty() {
            let dest = self.models_dir.join(spec.filename);
            if dest.is_file() {
                fs::remove_file(&dest).map_err(|e| e.to_string())?;
            }
        } else {
            let dir = self.bundle_dir(spec.key);
            if dir.is_dir() {
                fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
            }
        }
        self.verified_cache.write().remove(spec.key);
        self.progress.write().remove(spec.key);
        self.events.emit("model_deleted", json!({ "key": spec.key, "filename": spec.filename }));
        Ok(())
    }

    fn fail_progress(&self, key: &str, bytes_done: u64, bytes_total: Option<u64>, msg: &str) {
        self.set_progress(
            key,
            DownloadProgress {
                downloading: false,
                stage: "error".to_string(),
                bytes_done,
                bytes_total,
                speed_bps: 0,
                error: Some(msg.to_string()),
            },
        );
        self.events.push_log("error", "models", msg.to_string());
    }

    fn set_progress(&self, key: &str, prog: DownloadProgress) {
        self.progress.write().insert(key.to_string(), prog.clone());
        self.events.emit("model_progress", json!({ "key": key, "progress": prog }));
    }
}

fn verify_sha256_quick(path: &Path, expected: &str) -> Result<bool, String> {
    if expected.is_empty() {
        return Ok(true);
    }
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex_lower(&hasher.finalize()) == expected)
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}
