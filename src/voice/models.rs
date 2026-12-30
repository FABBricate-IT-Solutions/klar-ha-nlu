//! ONNX model manifest, SHA-256 verification, and on-demand streaming downloader.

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
pub struct ModelSpec {
    pub key: &'static str,
    pub filename: &'static str,
    pub title: &'static str,
    pub role: &'static str, // "vad" | "speaker" | "isolator"
    pub license: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub approx_mb: f32,
}

pub const MODEL_SPECS: &[ModelSpec] = &[
    ModelSpec {
        key: "silero_vad",
        filename: "silero_vad.onnx",
        title: "Silero VAD v5",
        role: "vad",
        license: "MIT",
        url: "https://github.com/snakers4/silero-vad/raw/master/src/silero_vad/data/silero_vad.onnx",
        sha256: "2623a2953f6ff3d2c1e61740c6cdb7168133479b267dfef114a4a3cc5bdd788f",
        approx_mb: 2.2,
    },
    ModelSpec {
        key: "accurate",
        filename: "redimnet2_b3_multi.onnx",
        title: "ReDimNet2 B3 Multilingual (Accurate)",
        role: "speaker",
        license: "MIT",
        url: "",
        sha256: "55525c06fc909f8949b6e34783ab8d69a27c840ff43ff7dc525f9a2c05c7cb72",
        approx_mb: 18.5,
    },
    ModelSpec {
        key: "light",
        filename: "redimnet2_b1.onnx",
        title: "ReDimNet2 B1 (Light)",
        role: "speaker",
        license: "MIT",
        url: "",
        sha256: "6f437da49968616513e2432c0e6d86d8c50c524d2b51cfab8b42b2b6e6b41c44",
        approx_mb: 9.5,
    },
    ModelSpec {
        key: "voxlock_enroll",
        filename: "voxlock_enroll.onnx",
        title: "VoxLock v2 Enroll",
        role: "isolator",
        license: "Apache-2.0",
        url: "https://huggingface.co/arbazsiddiqui/voxlock/resolve/2413b292bc2c337bfc19a9802aaf3e011e68e9c4/onnx/v2/enroll.onnx",
        sha256: "81f305c9b7a32f13d1401f53bb4c6301826a607c9e807e60912f36ef1b9fae29",
        approx_mb: 20.0,
    },
    ModelSpec {
        key: "voxlock_chunk",
        filename: "voxlock_chunk_int8.onnx",
        title: "VoxLock v2 Isolator INT8",
        role: "isolator",
        license: "Apache-2.0",
        url: "https://huggingface.co/arbazsiddiqui/voxlock/resolve/2413b292bc2c337bfc19a9802aaf3e011e68e9c4/onnx/v2/chunk_int8.onnx",
        sha256: "c50ffdc8d723fd4f91cb08889f3d0143491f95967b705f35c444a0b4afe88172",
        approx_mb: 53.9,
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
    pub license: String,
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
        let http = Client::builder().timeout(Duration::from_secs(300)).build().unwrap_or_else(|_| Client::new());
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

    pub fn is_downloading(&self, key: &str) -> bool {
        find_spec(key).is_some_and(|spec| self.active_downloads.lock().contains(spec.key))
    }

    fn resolved_url(&self, spec: &ModelSpec) -> Option<String> {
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
                let path = self.models_dir.join(spec.filename);
                let meta = fs::metadata(&path).ok();
                let present = meta.as_ref().is_some_and(|m| m.is_file() && m.len() > 0);
                let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let modified = meta.as_ref().and_then(|m| m.modified().ok());
                let verified = present && self.is_verified_cached(spec, &path, size_bytes, modified);
                ModelStatus {
                    key: spec.key.to_string(),
                    filename: spec.filename.to_string(),
                    title: spec.title.to_string(),
                    role: spec.role.to_string(),
                    license: spec.license.to_string(),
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
        let dest = self.models_dir.join(spec.filename);
        if dest.is_file() {
            fs::remove_file(&dest).map_err(|e| e.to_string())?;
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
