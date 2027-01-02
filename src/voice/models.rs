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

pub use crate::voice::model_manifest::{find_spec, BundleFile, ModelSpec, MODEL_SPECS};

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
        // Clone progress snapshot up front so SHA-256 disk checks never hold self.progress across I/O.
        let prog = self.progress.read().clone();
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
        if let Err(e) = fs::create_dir_all(&dir) {
            let msg = format!("failed creating model bundle dir {}: {e}", dir.display());
            self.fail_progress(spec.key, 0, None, &msg);
            return Err(msg);
        }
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
        let Some(url) = self.resolved_url(spec) else {
            let msg = format!("No direct URL configured for {} — upload the .onnx file or set KLAR_VOICE_MODEL_BASE_URL", spec.filename);
            self.fail_progress(spec.key, 0, None, &msg);
            return Err(msg);
        };
        if let Err(e) = fs::create_dir_all(&self.models_dir) {
            let msg = format!("failed creating models dir: {e}");
            self.fail_progress(spec.key, 0, None, &msg);
            return Err(msg);
        }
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
        if let Ok(meta) = fs::metadata(&dest) {
            if let Ok(modified) = meta.modified() {
                self.verified_cache.write().insert(spec.key, (meta.len(), modified, true));
            }
        } else {
            self.verified_cache.write().remove(spec.key);
        }
        self.progress.write().remove(spec.key);
        self.events.emit("model_ready", json!({ "key": spec.key, "filename": spec.filename, "size_bytes": done }));
        self.events.push_log("info", "models", format!("Downloaded & verified {} ({:.1} MB)", spec.filename, done as f64 / 1_048_576.0));
        Ok(dest)
    }

    pub fn save_uploaded(&self, key: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let spec = find_spec(key).ok_or_else(|| format!("unknown model '{key}'"))?;
        if self.active_downloads.lock().contains(spec.key) {
            return Err(format!("model '{}' is currently downloading — wait until it finishes", spec.key));
        }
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
        if self.active_downloads.lock().contains(spec.key) {
            return Err(format!("cannot delete '{}' while download is in progress", spec.key));
        }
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
