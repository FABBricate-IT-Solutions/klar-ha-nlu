//! Pluggable pure-Rust upstream STT backends with optional Klar NLU ASR entity prompt boost.

use crate::voice::audio::{encode_wav_bytes, f32_to_pcm16};
use crate::voice::config::{UpstreamMode, VoiceSettings, SAMPLE_RATE};
use crate::voice::local_stt::LocalSttEngine;
use reqwest::{multipart, Client};
use serde_json::{json, Value};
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

pub struct SttUpstream {
    http: Client,
    local_stt: Option<Arc<LocalSttEngine>>,
}

impl Default for SttUpstream {
    fn default() -> Self {
        Self::new()
    }
}

impl SttUpstream {
    pub fn new() -> Self {
        let http = Client::builder().timeout(Duration::from_secs(45)).build().unwrap_or_else(|_| Client::new());
        Self { http, local_stt: None }
    }

    pub fn with_local_stt(local_stt: Arc<LocalSttEngine>) -> Self {
        let http = Client::builder().timeout(Duration::from_secs(45)).build().unwrap_or_else(|_| Client::new());
        Self { http, local_stt: Some(local_stt) }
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
                let engine = self
                    .local_stt
                    .as_ref()
                    .ok_or_else(|| "Local ONNX STT engine is not initialized".to_string())?;
                let engine_arc = Arc::clone(engine);
                let model_key = settings.local_stt_model.clone();
                let accel = settings.stt_accelerator;
                let samples = audio.to_vec();
                let lang_owned = lang.to_string();
                let t = tokio::task::spawn_blocking(move || engine_arc.transcribe(&model_key, accel, &samples, &lang_owned))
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
        let mut req = self.http.post(&url).header("Content-Type", "audio/pcm;rate=16000;channels=1;format=s16le").body(pcm);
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
            return t.to_string();
        }
    }
    let mut final_text = String::new();
    let mut delta_acc = String::new();
    for line in body.lines() {
        let Some(rest) = line.trim().strip_prefix("data:") else {
            continue;
        };
        let payload = rest.trim();
        if payload == "[DONE]" || payload.is_empty() {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(payload) {
            if let Some(t) = v.get("text").and_then(|x| x.as_str()) {
                final_text = t.to_string();
            } else if let Some(d) = v.get("delta").and_then(|x| x.as_str()) {
                delta_acc.push_str(d);
            }
        }
    }
    if !final_text.is_empty() {
        final_text
    } else if !delta_acc.is_empty() {
        delta_acc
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
