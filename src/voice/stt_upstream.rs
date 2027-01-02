//! Pluggable pure-Rust upstream STT backends with optional Klar NLU ASR entity prompt boost.

use crate::voice::audio::{encode_wav_bytes, f32_to_pcm16};
use crate::voice::config::{validate_ha_stt_entity, UpstreamMode, VoiceSettings, SAMPLE_RATE};
use crate::voice::ha_bridge::FallbackHaCreds;
use crate::voice::local_stt::LocalSttEngine;
use parking_lot::RwLock;
use reqwest::{multipart, Client};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tracing::warn;

/// Hard framing limits for Wyoming STT TCP streams to prevent OOM DoS.
pub const MAX_WYOMING_LINE: usize = 16 * 1024;
pub const MAX_WYOMING_DATA: usize = 256 * 1024;
pub const MAX_WYOMING_PAYLOAD: usize = 4 * 1024 * 1024;
const UPSTREAM_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const UPSTREAM_WYOMING_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Debug, Clone)]
pub struct SttResult {
    pub text: String,
    pub elapsed_ms: u64,
    pub backend: String,
}

/// Speculative real-time HTTP chunked STT stream to `audio.cpp` `/v1/audio/transcriptions/live`.
/// Streams PCM16 audio chunks DURING speech so post-EOS finalization finishes in ~20-40 ms!
pub struct LiveSttStream {
    tx: Option<tokio::sync::mpsc::Sender<Result<Vec<u8>, std::io::Error>>>,
    task: Option<tokio::task::JoinHandle<Result<String, String>>>,
    dropped_chunks: usize,
}

impl LiveSttStream {
    /// Non-blocking push of 16 kHz mono f32 samples into the open chunked HTTP request.
    pub fn push_audio(&mut self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        let Some(ref tx) = self.tx else {
            return;
        };
        let pcm = f32_to_pcm16(samples);
        for chunk in pcm.chunks(4096) {
            if tx.try_send(Ok(chunk.to_vec())).is_err() {
                self.dropped_chunks += 1;
                break;
            }
        }
    }

    /// Close the HTTP stream cleanly at EOS and await the already-computed transcript (measuring post-EOS latency).
    pub async fn finish(mut self) -> Result<SttResult, String> {
        let t0 = Instant::now();
        self.tx.take(); // Drops sender -> closes chunked HTTP body (`0\r\n\r\n`) immediately!
        let Some(task) = self.task.take() else {
            return Err("live STT stream already consumed".to_string());
        };
        if self.dropped_chunks > 0 {
            task.abort();
            return Err(format!("live STT stream backpressured ({} chunks dropped)", self.dropped_chunks));
        }
        let text = timeout(Duration::from_secs(12), task)
            .await
            .map_err(|_| "audiocpp_live finish timeout".to_string())?
            .map_err(|e| format!("audiocpp_live task join error: {e}"))??;
        Ok(SttResult {
            text: text.trim().to_string(),
            elapsed_ms: t0.elapsed().as_millis() as u64,
            backend: "audiocpp_live_stream".to_string(),
        })
    }

    /// Abort the speculative stream (used when speaker is rejected or foreign voice must be excised).
    pub fn abort(mut self) {
        self.tx.take();
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl Drop for LiveSttStream {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

struct InFlightGuard(Arc<AtomicBool>);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Speculative local batch STT job launched during trailing EOS silence so `LocalOnnx`
/// (Parakeet / Whisper / Cohere) runs concurrently with the remaining EOS/VAD silence window.
pub struct SpeculativeSttJob {
    pub speech_end_sample: usize,
    started_at: Instant,
    task: Option<tokio::task::JoinHandle<Result<SttResult, String>>>,
}

impl SpeculativeSttJob {
    /// Await the speculative STT result at EOS, returning `(post_eos_result, overlapped_ms)`.
    /// `post_eos_result.elapsed_ms` is the real remaining wait *after* EOS, while `overlapped_ms`
    /// is the exact amount of STT compute that executed concurrently *before* EOS fired.
    pub async fn finish(mut self) -> Result<(SttResult, u64), String> {
        let eos_t0 = Instant::now();
        let Some(task) = self.task.take() else {
            return Err("speculative STT job already consumed".to_string());
        };
        let res = timeout(Duration::from_secs(12), task)
            .await
            .map_err(|_| "speculative EOS STT timeout".to_string())?
            .map_err(|e| format!("speculative EOS STT join error: {e}"))??;
        let post_eos_ms = eos_t0.elapsed().as_millis() as u64;
        let pre_eos_ms = eos_t0.saturating_duration_since(self.started_at).as_millis() as u64;
        let overlap_ms = res.elapsed_ms.min(pre_eos_ms);
        Ok((SttResult { text: res.text, elapsed_ms: post_eos_ms, backend: format!("{}_eos_pre", res.backend) }, overlap_ms))
    }

    /// Abort the speculative job when the user resumes speaking or VoxLock/rejection invalidates the audio.
    pub fn abort(mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl Drop for SpeculativeSttJob {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

pub struct SttUpstream {
    http: Client,
    local_stt: Option<Arc<LocalSttEngine>>,
    ha_creds: Option<FallbackHaCreds>,
    ha_stt_langs: RwLock<HashMap<String, Vec<String>>>,
    speculative_in_flight: Arc<AtomicBool>,
}

impl Default for SttUpstream {
    fn default() -> Self {
        Self::new()
    }
}

impl SttUpstream {
    pub fn new() -> Self {
        let http = Client::builder()
            .tcp_nodelay(true)
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(8)
            .timeout(Duration::from_secs(45))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            http,
            local_stt: None,
            ha_creds: None,
            ha_stt_langs: RwLock::new(HashMap::new()),
            speculative_in_flight: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn with_local_stt(local_stt: Arc<LocalSttEngine>) -> Self {
        Self::with_backends(local_stt, None)
    }

    pub fn with_backends(local_stt: Arc<LocalSttEngine>, ha_creds: Option<FallbackHaCreds>) -> Self {
        let http = Client::builder()
            .tcp_nodelay(true)
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(8)
            .timeout(Duration::from_secs(45))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            http,
            local_stt: Some(local_stt),
            ha_creds,
            ha_stt_langs: RwLock::new(HashMap::new()),
            speculative_in_flight: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Launch a zero-cost speculative `LocalOnnx` decode during trailing EOS silence so local STT
    /// overlaps with the remaining EOS/VAD silence window instead of waiting sequentially after EOS.
    pub fn start_speculative_eos(
        self: &Arc<Self>,
        settings: VoiceSettings,
        audio: Vec<f32>,
        language: String,
        prompt: Option<String>,
        speech_end_sample: usize,
    ) -> Option<SpeculativeSttJob> {
        if settings.stt_upstream_mode != UpstreamMode::LocalOnnx || audio.is_empty() || self.local_stt.is_none() {
            return None;
        }
        // Only one speculative ONNX job in flight at a time so an aborted mid-pause decode never queues behind itself.
        if self.speculative_in_flight.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
            return None;
        }
        let guard = InFlightGuard(Arc::clone(&self.speculative_in_flight));
        let stt = Arc::clone(self);
        let started_at = Instant::now();
        let task = tokio::spawn(async move {
            let _guard = guard;
            stt.transcribe(&settings, &audio, &language, prompt.as_deref()).await
        });
        Some(SpeculativeSttJob { speech_end_sample, started_at, task: Some(task) })
    }

    /// Open a speculative real-time streaming transcription session for `UpstreamMode::AudiocppLive`.
    pub fn start_live_stream(&self, settings: &VoiceSettings, language: &str, prompt: Option<&str>) -> Option<LiveSttStream> {
        if settings.stt_upstream_mode != UpstreamMode::AudiocppLive {
            return None;
        }
        let base = settings.stt_upstream_url.trim().trim_end_matches('/');
        if base.is_empty() {
            return None;
        }
        let lang = if language.is_empty() { settings.default_language.as_str() } else { language };
        let mut url = format!(
            "{base}/audio/transcriptions/live?model={}&language={}",
            urlencoding_simple(&settings.stt_upstream_model),
            urlencoding_simple(lang)
        );
        if let Some(p) = prompt.filter(|s| !s.trim().is_empty()) {
            url.push_str("&prompt=");
            url.push_str(&urlencoding_simple(p));
        }
        let (tx, rx) = tokio::sync::mpsc::channel::<Result<Vec<u8>, std::io::Error>>(256);
        let stream = futures_util::stream::unfold(rx, |mut r| async move { r.recv().await.map(|item| (item, r)) });
        let mut req = self
            .http
            .post(&url)
            .header("Content-Type", "audio/pcm;rate=16000;channels=1;format=s16le")
            .body(reqwest::Body::wrap_stream(stream));
        if !settings.stt_upstream_api_key.trim().is_empty() {
            req = req.bearer_auth(settings.stt_upstream_api_key.trim());
        }
        let task = tokio::spawn(async move {
            let resp = req.send().await.map_err(|e| format!("audiocpp_live stream failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("audiocpp_live HTTP {}", resp.status()));
            }
            let body = resp.text().await.map_err(|e| format!("audiocpp_live body failed: {e}"))?;
            Ok(parse_sse_or_json_transcript(&body))
        });
        Some(LiveSttStream { tx: Some(tx), task: Some(task), dropped_chunks: 0 })
    }

    pub async fn transcribe(
        &self,
        settings: &VoiceSettings,
        audio: &[f32],
        language: &str,
        prompt: Option<&str>,
    ) -> Result<SttResult, String> {
        if audio.is_empty() {
            return Ok(SttResult { text: String::new(), elapsed_ms: 0, backend: "empty".to_string() });
        }
        let t0 = Instant::now();
        let lang = if language.is_empty() { settings.default_language.as_str() } else { language };

        let (text, backend) = match settings.stt_upstream_mode {
            UpstreamMode::LocalOnnx => {
                let engine = self.local_stt.as_ref().ok_or_else(|| "Local ONNX STT engine is not initialized".to_string())?;
                let engine_arc = Arc::clone(engine);
                let model_key = settings.local_stt_model.clone();
                let accel = settings.stt_accelerator;
                let samples = audio.to_vec();
                let lang_owned = lang.to_string();
                let prompt_owned = prompt.map(str::to_string);
                let t = tokio::task::spawn_blocking(move || {
                    engine_arc.transcribe_with_prompt(&model_key, accel, &samples, &lang_owned, prompt_owned.as_deref())
                })
                .await
                .map_err(|e| format!("local_onnx join error: {e}"))??;
                (t, format!("local_onnx:{}:{}", settings.local_stt_model, accel.as_str()))
            }
            UpstreamMode::AudiocppLive => match self.transcribe_audiocpp_live(settings, audio, lang, prompt).await {
                Ok(t) => (t, "audiocpp_live".to_string()),
                Err(e) => {
                    warn!("audiocpp_live failed ({e}), falling back to openai_http");
                    let t = self.transcribe_openai_http(settings, audio, lang, prompt).await?;
                    (t, "openai_http_fallback".to_string())
                }
            },
            UpstreamMode::OpenaiHttp => {
                let t = self.transcribe_openai_http(settings, audio, lang, prompt).await?;
                (t, "openai_http".to_string())
            }
            UpstreamMode::Wyoming => {
                let t = self.transcribe_wyoming(settings, audio, lang).await?;
                (t, "wyoming".to_string())
            }
            UpstreamMode::HaStt => {
                let t = self.transcribe_ha_stt(settings, audio, lang).await?;
                (t, format!("ha_stt:{}", settings.stt_upstream_ha_entity.trim()))
            }
        };

        Ok(SttResult { text: text.trim().to_string(), elapsed_ms: t0.elapsed().as_millis() as u64, backend })
    }

    async fn transcribe_audiocpp_live(
        &self,
        settings: &VoiceSettings,
        audio: &[f32],
        language: &str,
        prompt: Option<&str>,
    ) -> Result<String, String> {
        let base = settings.stt_upstream_url.trim_end_matches('/');
        let mut url = format!(
            "{base}/audio/transcriptions/live?model={}&language={}",
            urlencoding_simple(&settings.stt_upstream_model),
            urlencoding_simple(language)
        );
        if let Some(p) = prompt.filter(|s| !s.trim().is_empty()) {
            url.push_str("&prompt=");
            url.push_str(&urlencoding_simple(p));
        }
        let pcm = f32_to_pcm16(audio);
        // audio.cpp `/v1/audio/transcriptions/live` strictly requires `Transfer-Encoding: chunked`
        // (an incrementally delivered stream body without a fixed Content-Length).
        let chunks: Vec<Result<Vec<u8>, std::io::Error>> = pcm.chunks(4096).map(|c| Ok(c.to_vec())).collect();
        let body = reqwest::Body::wrap_stream(futures_util::stream::iter(chunks));
        let mut req = self.http.post(&url).header("Content-Type", "audio/pcm;rate=16000;channels=1;format=s16le").body(body);
        if !settings.stt_upstream_api_key.trim().is_empty() {
            req = req.bearer_auth(settings.stt_upstream_api_key.trim());
        }
        let resp = req.send().await.map_err(|e| format!("audiocpp_live request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("audiocpp_live HTTP {}", resp.status()));
        }
        let body = resp.text().await.map_err(|e| format!("audiocpp_live body failed: {e}"))?;
        Ok(parse_sse_or_json_transcript(&body))
    }

    async fn transcribe_openai_http(
        &self,
        settings: &VoiceSettings,
        audio: &[f32],
        language: &str,
        prompt: Option<&str>,
    ) -> Result<String, String> {
        let base = settings.stt_upstream_url.trim_end_matches('/');
        let url = format!("{base}/audio/transcriptions");
        let wav = encode_wav_bytes(audio, SAMPLE_RATE)?;

        let file_part = multipart::Part::bytes(wav).file_name("speech.wav").mime_str("audio/wav").map_err(|e| e.to_string())?;
        let mut form = multipart::Form::new().part("file", file_part).text("model", settings.stt_upstream_model.clone());
        if !language.is_empty() {
            form = form.text("language", language.to_string());
        }
        if let Some(p) = prompt.filter(|s| !s.trim().is_empty()) {
            form = form.text("prompt", p.to_string());
        }

        let mut req = self.http.post(&url).multipart(form);
        if !settings.stt_upstream_api_key.trim().is_empty() {
            req = req.bearer_auth(settings.stt_upstream_api_key.trim());
        }
        let resp = req.send().await.map_err(|e| format!("openai_http request failed: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let err_txt = resp.text().await.unwrap_or_default();
            return Err(format!("openai_http HTTP {status}: {err_txt}"));
        }
        let body = resp.text().await.map_err(|e| format!("openai_http read failed: {e}"))?;
        Ok(parse_sse_or_json_transcript(&body))
    }

    async fn transcribe_wyoming(&self, settings: &VoiceSettings, audio: &[f32], language: &str) -> Result<String, String> {
        let addr = format!("{}:{}", settings.stt_upstream_wyoming_host.trim(), settings.stt_upstream_wyoming_port);
        let stream = timeout(UPSTREAM_CONNECT_TIMEOUT, TcpStream::connect(&addr))
            .await
            .map_err(|_| format!("upstream wyoming connect {addr} timed out"))?
            .map_err(|e| format!("upstream wyoming connect {addr} failed: {e}"))?;
        let (read_half, mut write_half) = stream.into_split();

        let tx_rx = async {
            let transcribe_data = if language.is_empty() { json!({}) } else { json!({"language": language}) };
            write_wyoming_event(&mut write_half, "transcribe", Some(&transcribe_data), None).await?;
            write_wyoming_event(&mut write_half, "audio-start", Some(&json!({"rate": SAMPLE_RATE, "width": 2, "channels": 1})), None)
                .await?;

            let pcm = f32_to_pcm16(audio);
            for chunk in pcm.chunks(4096) {
                write_wyoming_event(
                    &mut write_half,
                    "audio-chunk",
                    Some(&json!({"rate": SAMPLE_RATE, "width": 2, "channels": 1})),
                    Some(chunk),
                )
                .await?;
            }
            write_wyoming_event(&mut write_half, "audio-stop", None, None).await?;
            let _ = write_half.flush().await;

            let mut reader = BufReader::new(read_half);
            let mut final_text = String::new();
            while let Some((ev_type, data, _payload)) = read_wyoming_event(&mut reader).await? {
                match ev_type.as_str() {
                    "transcript" => {
                        if let Some(t) = data.get("text").and_then(|v| v.as_str()) {
                            final_text = t.to_string();
                        }
                        break;
                    }
                    "transcript-chunk" => {
                        if let Some(t) = data.get("text").and_then(|v| v.as_str()) {
                            final_text.push_str(t);
                        }
                    }
                    "transcript-stop" => break,
                    _ => {}
                }
            }
            Ok::<String, String>(final_text)
        };
        timeout(UPSTREAM_WYOMING_TIMEOUT, tx_rx).await.map_err(|_| format!("upstream wyoming {addr} timed out"))?
    }

    fn resolve_ha_credentials(&self, settings: &VoiceSettings) -> Option<(String, String)> {
        let url = settings.ha_url.trim().trim_end_matches('/').to_string();
        let token = settings.ha_token.trim().to_string();
        if !url.is_empty() && !token.is_empty() {
            return Some((url, token));
        }
        self.ha_creds
            .as_ref()
            .and_then(|f| f())
            .map(|(u, t)| (u.trim().trim_end_matches('/').to_string(), t.trim().to_string()))
            .filter(|(u, t)| !u.is_empty() && !t.is_empty())
    }

    async fn ha_stt_supported_languages(&self, base_url: &str, token: &str, entity_id: &str) -> Vec<String> {
        let cache_key = format!("{base_url}|{entity_id}");
        if let Some(langs) = self.ha_stt_langs.read().get(&cache_key).cloned() {
            return langs;
        }
        let Ok(resp) = self.http.get(format!("{base_url}/api/stt/{entity_id}")).bearer_auth(token).send().await else {
            return Vec::new();
        };
        if !resp.status().is_success() {
            return Vec::new();
        }
        let langs: Vec<String> = resp
            .json::<Value>()
            .await
            .ok()
            .and_then(|v| v.get("languages").and_then(|a| a.as_array()).cloned())
            .map(|arr| arr.into_iter().filter_map(|v| v.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if !langs.is_empty() {
            self.ha_stt_langs.write().insert(cache_key, langs.clone());
        }
        langs
    }

    async fn transcribe_ha_stt(&self, settings: &VoiceSettings, audio: &[f32], language: &str) -> Result<String, String> {
        let entity_id = validate_ha_stt_entity(&settings.stt_upstream_ha_entity)?;
        if entity_id.is_empty() {
            return Err("No Home Assistant STT entity selected (configure under Settings → Klar Voice)".to_string());
        }
        let (base_url, token) =
            self.resolve_ha_credentials(settings).ok_or_else(|| "Home Assistant URL / Token not configured for ha_stt".to_string())?;
        let supported = self.ha_stt_supported_languages(&base_url, &token, &entity_id).await;
        let resolved_lang = match_ha_stt_language(language, &supported);
        let speech_header = format!("format=wav; codec=pcm; bit_rate=16; sample_rate={SAMPLE_RATE}; channel=1; language={resolved_lang}");
        let pcm = f32_to_pcm16(audio);
        let resp = self
            .http
            .post(format!("{base_url}/api/stt/{entity_id}"))
            .bearer_auth(&token)
            .header("Content-Type", format!("audio/wav; codecs=audio/pcm; samplerate={SAMPLE_RATE}"))
            .header("X-Speech-Content", speech_header)
            .body(pcm)
            .send()
            .await
            .map_err(|e| format!("ha_stt ({entity_id}) request failed: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            if status.as_u16() == 415 {
                self.ha_stt_langs.write().remove(&format!("{base_url}|{entity_id}"));
            }
            let err_txt = resp.text().await.unwrap_or_default();
            return Err(format!("ha_stt ({entity_id}) HTTP {status}: {err_txt}"));
        }
        let payload: Value = resp.json().await.map_err(|e| format!("ha_stt ({entity_id}) invalid JSON response: {e}"))?;
        if payload.get("result").and_then(|v| v.as_str()) == Some("error") {
            return Err(format!("ha_stt ({entity_id}) returned error status"));
        }
        Ok(payload.get("text").and_then(|v| v.as_str()).unwrap_or_default().to_string())
    }
}

pub async fn write_wyoming_event<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    event_type: &str,
    data: Option<&Value>,
    payload: Option<&[u8]>,
) -> Result<(), String> {
    let data_bytes = match data {
        Some(v) if !v.is_null() && v.as_object().map(|o| !o.is_empty()).unwrap_or(true) => {
            serde_json::to_vec(v).map_err(|e| e.to_string())?
        }
        _ => Vec::new(),
    };
    let payload_len = payload.map(|p| p.len()).unwrap_or(0);
    let mut header = serde_json::Map::new();
    header.insert("type".to_string(), json!(event_type));
    header.insert("version".to_string(), json!("1.5.2"));
    if !data_bytes.is_empty() {
        header.insert("data_length".to_string(), json!(data_bytes.len()));
    }
    if payload_len > 0 {
        header.insert("payload_length".to_string(), json!(payload_len));
    }
    let mut line = serde_json::to_vec(&Value::Object(header)).map_err(|e| e.to_string())?;
    line.push(b'\n');

    writer.write_all(&line).await.map_err(|e| format!("wyoming write header: {e}"))?;
    if !data_bytes.is_empty() {
        writer.write_all(&data_bytes).await.map_err(|e| format!("wyoming write data: {e}"))?;
    }
    if let Some(p) = payload {
        if !p.is_empty() {
            writer.write_all(p).await.map_err(|e| format!("wyoming write payload: {e}"))?;
        }
    }
    Ok(())
}

async fn read_capped_line<R: AsyncBufReadExt + Unpin>(reader: &mut R) -> Result<Option<String>, String> {
    let mut buf = Vec::new();
    loop {
        let data = reader.fill_buf().await.map_err(|e| format!("wyoming read line: {e}"))?;
        if data.is_empty() {
            return if buf.is_empty() { Ok(None) } else { Ok(Some(String::from_utf8_lossy(&buf).into_owned())) };
        }
        if let Some(pos) = data.iter().position(|&b| b == b'\n') {
            buf.extend_from_slice(&data[..=pos]);
            reader.consume(pos + 1);
            break;
        }
        let n = data.len();
        buf.extend_from_slice(data);
        reader.consume(n);
        if buf.len() > MAX_WYOMING_LINE {
            return Err(format!("wyoming header line exceeds {MAX_WYOMING_LINE} bytes"));
        }
    }
    if buf.len() > MAX_WYOMING_LINE {
        return Err(format!("wyoming header line exceeds {MAX_WYOMING_LINE} bytes"));
    }
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

pub async fn read_wyoming_event<R: AsyncBufReadExt + Unpin>(reader: &mut R) -> Result<Option<(String, Value, Vec<u8>)>, String> {
    let Some(line) = read_capped_line(reader).await? else {
        return Ok(None);
    };
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let header: Value = serde_json::from_str(trimmed).map_err(|e| format!("invalid wyoming header json: {e}"))?;
    let ev_type = header.get("type").and_then(|v| v.as_str()).ok_or_else(|| "missing wyoming event type".to_string())?.to_string();

    let data_len = header.get("data_length").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let payload_len = header.get("payload_length").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    if data_len > MAX_WYOMING_DATA {
        return Err(format!("wyoming data_length {data_len} exceeds limit {MAX_WYOMING_DATA}"));
    }
    if payload_len > MAX_WYOMING_PAYLOAD {
        return Err(format!("wyoming payload_length {payload_len} exceeds limit {MAX_WYOMING_PAYLOAD}"));
    }

    let mut data = header.get("data").cloned().unwrap_or_else(|| json!({}));
    if data_len > 0 {
        let mut buf = vec![0u8; data_len];
        reader.read_exact(&mut buf).await.map_err(|e| format!("wyoming read data ({data_len}B): {e}"))?;
        data = serde_json::from_slice(&buf).map_err(|e| format!("invalid wyoming data json: {e}"))?;
    }

    let mut payload = Vec::new();
    if payload_len > 0 {
        payload.resize(payload_len, 0);
        reader.read_exact(&mut payload).await.map_err(|e| format!("wyoming read payload ({payload_len}B): {e}"))?;
    }

    Ok(Some((ev_type, data, payload)))
}

fn parse_sse_or_json_transcript(body: &str) -> String {
    let trimmed = body.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        if let Some(t) = v.get("text").and_then(|x| x.as_str()) {
            return t.trim().to_string();
        }
    }
    let mut saw_sse = false;
    let mut final_text = String::new();
    let mut delta_acc = String::new();
    for line in body.lines() {
        let Some(rest) = line.trim().strip_prefix("data:") else {
            continue;
        };
        saw_sse = true;
        let payload = rest.trim();
        if payload == "[DONE]" || payload.is_empty() {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(payload) {
            if let Some(t) = v.get("text").and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                final_text = t.to_string();
            } else if let Some(d) = v.get("delta").and_then(|x| x.as_str()) {
                delta_acc.push_str(d);
            }
        }
    }
    if !final_text.is_empty() {
        final_text
    } else if !delta_acc.trim().is_empty() {
        delta_acc.trim().to_string()
    } else if saw_sse || trimmed.starts_with("data:") {
        String::new()
    } else {
        trimmed.to_string()
    }
}

fn urlencoding_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn match_ha_stt_language(requested: &str, supported: &[String]) -> String {
    let req = requested.trim();
    let req_norm = req.replace('_', "-").to_ascii_lowercase();
    if !supported.is_empty() {
        if let Some(hit) = supported.iter().find(|s| s.replace('_', "-").to_ascii_lowercase() == req_norm) {
            return hit.clone();
        }
        let primary = req_norm.split('-').next().unwrap_or("");
        if !primary.is_empty() {
            if let Some(preferred) = default_region_for(primary) {
                if let Some(hit) = supported.iter().find(|s| s.replace('_', "-").eq_ignore_ascii_case(preferred)) {
                    return hit.clone();
                }
            }
            if let Some(hit) = supported.iter().find(|s| s.replace('_', "-").to_ascii_lowercase().starts_with(&format!("{primary}-"))) {
                return hit.clone();
            }
            if let Some(hit) = supported.iter().find(|s| s.eq_ignore_ascii_case(primary)) {
                return hit.clone();
            }
        }
        return supported[0].clone();
    }
    if req.is_empty() {
        return "en-US".to_string();
    }
    if req.contains('-') || req.contains('_') {
        req.to_string()
    } else {
        default_region_for(&req_norm).unwrap_or(req).to_string()
    }
}

fn default_region_for(primary: &str) -> Option<&'static str> {
    Some(match primary {
        "de" => "de-DE",
        "en" => "en-US",
        "fr" => "fr-FR",
        "es" => "es-ES",
        "it" => "it-IT",
        "nl" => "nl-NL",
        "pt" => "pt-PT",
        "pl" => "pl-PL",
        "sv" => "sv-SE",
        "da" => "da-DK",
        "nb" | "no" => "nb-NO",
        "fi" => "fi-FI",
        "cs" => "cs-CZ",
        "uk" => "uk-UA",
        "tr" => "tr-TR",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_ha_stt_language_maps_short_codes_to_cloud_regions() {
        let cloud = vec!["de-AT".into(), "de-CH".into(), "de-DE".into(), "en-GB".into(), "en-US".into()];
        assert_eq!(match_ha_stt_language("de", &cloud), "de-DE");
        assert_eq!(match_ha_stt_language("de-AT", &cloud), "de-AT");
        assert_eq!(match_ha_stt_language("en", &cloud), "en-US");
        assert_eq!(match_ha_stt_language("de", &[]), "de-DE");
    }

    #[test]
    fn sse_transcript_keeps_partial_when_done_text_is_empty_and_never_leaks_raw_sse() {
        let sse = "data: {\"type\":\"transcript.text.partial\",\"text\":\"Ja.\"}\n\
                   data: {\"type\":\"transcript.text.done\",\"text\":\"\",\"timing\":{\"ttft_ms\":420.795}}\n\
                   data: [DONE]\n";
        assert_eq!(parse_sse_or_json_transcript(sse), "Ja.");

        let empty_sse = "data: {\"type\":\"transcript.text.done\",\"text\":\"\"}\ndata: [DONE]\n";
        assert_eq!(parse_sse_or_json_transcript(empty_sse), "");
    }
}
