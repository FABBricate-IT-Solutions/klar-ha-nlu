//! HTTP streaming transport for OpenAI / audio.cpp / qwentts.cpp TTS endpoints.
//! Handles raw PCM streams (`stream_format: "audio"`), RIFF/WAV stripping, and incremental
//! OpenAI SSE base64 audio decoding (`text/event-stream` `speech.audio.delta`), plus upstream probing.

use crate::voice::tts::{TtsAudioChunk, TtsEngineKind, DEFAULT_TTS_SAMPLE_RATE};
use crate::voice::tts_voices::{base64_decode, capabilities_for};
use futures_util::StreamExt;
use parking_lot::Mutex;
use reqwest::Client;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub struct OpenAiTtsRequest<'a> {
    pub base_url: &'a str,
    pub api_key: &'a str,
    pub engine: TtsEngineKind,
    pub is_dedicated_qwen: bool,
    pub model: &'a str,
    pub voice: &'a str,
    pub input: &'a str,
    pub language: &'a str,
    pub speed: f32,
    pub stream: bool,
    pub instruct: Option<&'a str>,
    pub ref_audio_b64: Option<&'a str>,
    pub ref_text: Option<&'a str>,
    pub saved_label: Option<&'a str>,
}

/// Register a cloned WAV voice once on a `qwentts.cpp` server (`POST /v1/audio/voices`).
async fn ensure_qwen_voice_registered(
    http: &Client,
    registered: &Mutex<HashSet<String>>,
    base_url: &str,
    api_key: &str,
    reg_name: &str,
    wav_b64: &str,
    ref_text: Option<&str>,
) -> Option<String> {
    let key = format!("{base_url}|{reg_name}");
    if registered.lock().contains(&key) {
        return Some(reg_name.to_string());
    }
    let url = format!("{base_url}/audio/voices");
    let mut body = json!({ "name": reg_name, "wav_b64": wav_b64 });
    if let Some(rt) = ref_text.filter(|s| !s.trim().is_empty()) {
        body["ref_text"] = json!(rt);
    }
    let mut req = http.post(&url).json(&body);
    if !api_key.trim().is_empty() {
        req = req.bearer_auth(api_key.trim());
    }
    let Ok(resp) = req.send().await else {
        return None;
    };
    if resp.status().is_success() {
        registered.lock().insert(key);
        return Some(reg_name.to_string());
    }
    None
}

pub async fn stream_openai_speech(
    http: &Client,
    qwen_registered: &Mutex<HashSet<String>>,
    r: OpenAiTtsRequest<'_>,
    tx: &mpsc::Sender<TtsAudioChunk>,
    acc_pcm: &mut Vec<u8>,
    t0: Instant,
) -> Result<(u32, Option<u64>), String> {
    let url = if r.base_url.ends_with("/audio/speech") { r.base_url.to_string() } else { format!("{}/audio/speech", r.base_url) };
    let fmt = if r.stream { "pcm" } else { "wav" };
    let caps = capabilities_for(r.engine, r.model);
    let mut body = json!({
        "model": r.model,
        "input": r.input,
        "language": r.language,
        "response_format": fmt,
        "stream": r.stream,
    });

    // Request raw binary PCM stream (`stream_format: "audio"`) on audio.cpp servers instead of SSE base64 overhead.
    // We STILL decode `text/event-stream` SSE transparently below if any server ignores `stream_format` or defaults to SSE.
    if r.stream && !r.is_dedicated_qwen {
        body["stream_format"] = json!("audio");
    }

    // Attach Voice Cloning conditioning when supplied and supported by the active model.
    let mut clone_registered_qwen = false;
    if let Some(wav_b64) = r.ref_audio_b64.filter(|s| !s.is_empty()) {
        if !caps.supports_voice_cloning {
            return Err(format!("model '{}' does not support voice cloning", r.model));
        }
        if r.is_dedicated_qwen {
            let reg_name = r
                .saved_label
                .map(|s| s.strip_prefix("saved:").unwrap_or(s).to_string())
                .unwrap_or_else(|| format!("klar_clone_{}", &style_cache_fingerprint(None, Some(wav_b64), r.ref_text)[..8]));
            if let Some(name) =
                ensure_qwen_voice_registered(http, qwen_registered, r.base_url, r.api_key, &reg_name, wav_b64, r.ref_text).await
            {
                body["voice"] = json!(name);
                clone_registered_qwen = true;
            }
        }
        if !clone_registered_qwen {
            body["voice_ref"] = json!({ "type": "base64", "data": wav_b64 });
            if let Some(rt) = r.ref_text.filter(|s| !s.trim().is_empty()) {
                body["reference_text"] = json!(rt);
            }
        }
    } else if !r.voice.trim().is_empty() && !r.voice.starts_with("saved:") {
        body["voice"] = json!(r.voice);
    }

    // Attach Voice Design instruction ONLY when the model supports it (sending `instructions` to NeuTTS-Mini yields 0 bytes).
    if let Some(inst) = r.instruct.filter(|s| !s.trim().is_empty()) {
        if !caps.supports_voice_design {
            return Err(format!("model '{}' does not support voice design (use QwenTTS / Qwen3-TTS or an instruct model)", r.model));
        }
        body["instructions"] = json!(inst);
    }

    if (r.speed - 1.0).abs() > 0.01 && caps.supports_speed {
        body["speed"] = json!(r.speed);
    }

    let mut req = http.post(&url).json(&body);
    if !r.api_key.trim().is_empty() {
        req = req.bearer_auth(r.api_key.trim());
    }
    let mut resp = req.send().await.map_err(|e| format!("TTS HTTP request to {url} failed: {e}"))?;
    if resp.status().as_u16() == 400 && (body.get("speed").is_some() || body.get("stream_format").is_some()) {
        if let Some(m) = body.as_object_mut() {
            m.remove("speed");
            m.remove("stream_format");
        }
        let mut retry = http.post(&url).json(&body);
        if !r.api_key.trim().is_empty() {
            retry = retry.bearer_auth(r.api_key.trim());
        }
        resp = retry.send().await.map_err(|e| format!("TTS HTTP retry to {url} failed: {e}"))?;
    }
    if !resp.status().is_success() {
        let status = resp.status();
        let err = resp.text().await.unwrap_or_default();
        return Err(format!("TTS HTTP {status} from {url}: {err}"));
    }

    let content_type = resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if content_type.contains("application/json") {
        let err = resp.text().await.unwrap_or_default();
        return Err(format!("TTS endpoint returned JSON instead of audio: {err}"));
    }

    let mut sr = DEFAULT_TTS_SAMPLE_RATE;
    if let Some(h) = resp.headers().get("x-sample-rate").and_then(|v| v.to_str().ok()).and_then(|s| s.parse::<u32>().ok()) {
        sr = h;
    }
    let mut ttfb_ms: Option<u64> = None;

    if r.stream || content_type.contains("text/event-stream") {
        let mut body_stream = resp.bytes_stream();
        let mut is_sse = content_type.contains("text/event-stream");
        let mut sse_parser = SseAudioParser::new();
        let mut pending_byte: Option<u8> = None;
        let mut first_audio_chunk = true;
        let mut sniffed = is_sse;

        while let Some(item) = body_stream.next().await {
            let bytes = item.map_err(|e| format!("TTS stream error: {e}"))?;
            if bytes.is_empty() {
                continue;
            }
            if !sniffed {
                sniffed = true;
                let trimmed: Vec<u8> = bytes.as_ref().iter().copied().skip_while(|b| b.is_ascii_whitespace()).take(6).collect();
                if trimmed.starts_with(b"data:") || trimmed.starts_with(b"event:") {
                    is_sse = true;
                }
            }
            if is_sse {
                for decoded in sse_parser.push(bytes.as_ref()) {
                    emit_aligned_pcm(&decoded, &mut first_audio_chunk, &mut sr, &mut pending_byte, &mut ttfb_ms, acc_pcm, tx, t0).await;
                }
            } else {
                emit_aligned_pcm(bytes.as_ref(), &mut first_audio_chunk, &mut sr, &mut pending_byte, &mut ttfb_ms, acc_pcm, tx, t0).await;
            }
        }
        if is_sse {
            for decoded in sse_parser.finish() {
                emit_aligned_pcm(&decoded, &mut first_audio_chunk, &mut sr, &mut pending_byte, &mut ttfb_ms, acc_pcm, tx, t0).await;
            }
        }
        return Ok((sr, ttfb_ms));
    }

    let raw = resp.bytes().await.map_err(|e| format!("TTS response body read failed: {e}"))?;
    let pcm_slice = if let Some((wav_sr, offset)) = detect_wav_header(&raw) {
        sr = wav_sr;
        &raw[offset..]
    } else {
        &raw[..]
    };
    let even_len = pcm_slice.len() - (pcm_slice.len() % 2);
    if even_len > 0 {
        ttfb_ms = Some(t0.elapsed().as_millis() as u64);
        acc_pcm.extend_from_slice(&pcm_slice[..even_len]);
        for chunk in pcm_slice[..even_len].chunks(8192) {
            let _ = tx.send(TtsAudioChunk { pcm16: chunk.to_vec(), sample_rate: sr }).await;
        }
    }
    Ok((sr, ttfb_ms))
}

/// Probe available models from the configured OpenAI/audio.cpp server (`GET /v1/models`).
pub async fn probe_upstream_models(http: &Client, base_url: &str) -> Vec<String> {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Vec::new();
    }
    let Ok(resp) = http.get(format!("{base}/models")).timeout(Duration::from_secs(3)).send().await else {
        return Vec::new();
    };
    let Ok(v) = resp.json::<Value>().await else {
        return Vec::new();
    };
    v.get("data")
        .and_then(|d| d.as_array())
        .map(|arr| arr.iter().filter_map(|m| m.get("id").and_then(|x| x.as_str()).map(String::from)).collect())
        .unwrap_or_default()
}

/// Probe built-in and server-configured voices (`GET /v1/audio/voices?model=<id>`).
pub async fn probe_upstream_voices(http: &Client, base_url: &str, model: Option<&str>) -> Vec<String> {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Vec::new();
    }
    let url = match model.map(str::trim).filter(|s| !s.is_empty()) {
        Some(m) => format!("{base}/audio/voices?model={m}"),
        None => format!("{base}/audio/voices"),
    };
    let Ok(resp) = http.get(url).timeout(Duration::from_secs(3)).send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(v) = resp.json::<Value>().await else {
        return Vec::new();
    };
    v.get("voices")
        .and_then(|d| d.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
async fn emit_aligned_pcm(
    raw: &[u8],
    first_chunk: &mut bool,
    sr: &mut u32,
    pending_byte: &mut Option<u8>,
    ttfb_ms: &mut Option<u64>,
    acc_pcm: &mut Vec<u8>,
    tx: &mpsc::Sender<TtsAudioChunk>,
    t0: Instant,
) {
    let mut slice = raw;
    if *first_chunk {
        *first_chunk = false;
        if let Some((wav_sr, offset)) = detect_wav_header(slice) {
            *sr = wav_sr;
            slice = &slice[offset..];
        }
    }
    if slice.is_empty() {
        return;
    }
    let mut aligned = Vec::with_capacity(slice.len() + 1);
    if let Some(b) = pending_byte.take() {
        aligned.push(b);
    }
    aligned.extend_from_slice(slice);
    if aligned.len() % 2 == 1 {
        *pending_byte = aligned.pop();
    }
    if !aligned.is_empty() {
        if ttfb_ms.is_none() {
            *ttfb_ms = Some(t0.elapsed().as_millis() as u64);
        }
        acc_pcm.extend_from_slice(&aligned);
        let _ = tx.send(TtsAudioChunk { pcm16: aligned, sample_rate: *sr }).await;
    }
}

/// Incremental OpenAI/audio.cpp SSE parser extracting base64 PCM audio from `data: {"type":"speech.audio.delta","audio":"..."}`.
#[derive(Default)]
pub struct SseAudioParser {
    buf: Vec<u8>,
}

impl SseAudioParser {
    pub fn new() -> Self {
        Self { buf: Vec::with_capacity(4096) }
    }

    pub fn push(&mut self, chunk: &[u8]) -> Vec<Vec<u8>> {
        self.buf.extend_from_slice(chunk);
        let mut out = Vec::new();
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line_bytes: Vec<u8> = self.buf.drain(..=pos).collect();
            if let Some(pcm) = parse_sse_audio_line(&line_bytes) {
                out.push(pcm);
            }
        }
        out
    }

    pub fn finish(&mut self) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        if !self.buf.is_empty() {
            let rem = std::mem::take(&mut self.buf);
            if let Some(pcm) = parse_sse_audio_line(&rem) {
                out.push(pcm);
            }
        }
        out
    }
}

fn parse_sse_audio_line(raw: &[u8]) -> Option<Vec<u8>> {
    let line = std::str::from_utf8(raw).ok()?.trim();
    let payload = line.strip_prefix("data:")?.trim();
    if payload.is_empty() || payload == "[DONE]" {
        return None;
    }
    let val: Value = serde_json::from_str(payload).ok()?;
    if val.get("type").and_then(Value::as_str) == Some("speech.audio.done") {
        return None;
    }
    let b64 = val.get("audio").and_then(Value::as_str)?;
    if b64.is_empty() {
        return None;
    }
    base64_decode(b64).ok().filter(|v| !v.is_empty())
}

pub fn style_cache_fingerprint(instruct: Option<&str>, ref_b64: Option<&str>, ref_text: Option<&str>) -> String {
    if instruct.is_none() && ref_b64.is_none() && ref_text.is_none() {
        return "std".to_string();
    }
    let mut h = Sha256::new();
    if let Some(i) = instruct {
        h.update(b"I:");
        h.update(i.as_bytes());
    }
    if let Some(r) = ref_b64 {
        h.update(b"R:");
        h.update(r.as_bytes());
    }
    if let Some(t) = ref_text {
        h.update(b"T:");
        h.update(t.as_bytes());
    }
    let digest = h.finalize();
    format!("{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}", digest[0], digest[1], digest[2], digest[3], digest[4], digest[5])
}

pub fn detect_wav_header(buf: &[u8]) -> Option<(u32, usize)> {
    if buf.len() < 44 || &buf[0..4] != b"RIFF" || &buf[8..12] != b"WAVE" {
        return None;
    }
    let sr = u32::from_le_bytes([buf[24], buf[25], buf[26], buf[27]]).clamp(8_000, 48_000);
    let mut pos = 12usize;
    while pos + 8 <= buf.len() {
        let id = &buf[pos..pos + 4];
        let size = u32::from_le_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize;
        if id == b"data" {
            return Some((sr, pos + 8));
        }
        pos = pos.saturating_add(8).saturating_add(size);
    }
    Some((sr, 44))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::tts_voices::base64_encode;

    #[test]
    fn sse_parser_decodes_split_chunks_without_ascii_noise() {
        let pcm_a: Vec<u8> = vec![1, 0, 2, 0, 255, 255, 10, 0];
        let pcm_b: Vec<u8> = vec![20, 0, 30, 0, 40, 0, 50, 0];
        let stream = format!(
            "data: {{\"type\":\"speech.audio.delta\",\"audio\":\"{}\"}}\n\ndata: {{\"type\":\"speech.audio.delta\",\"audio\":\"{}\"}}\n\ndata: {{\"type\":\"speech.audio.done\"}}\n\ndata: [DONE]\n\n",
            base64_encode(&pcm_a),
            base64_encode(&pcm_b),
        );
        let mut parser = SseAudioParser::new();
        let mut decoded = Vec::new();
        // Feed in awkward 13-byte slices to stress cross-chunk line buffering.
        for slice in stream.as_bytes().chunks(13) {
            for c in parser.push(slice) {
                decoded.extend_from_slice(&c);
            }
        }
        for c in parser.finish() {
            decoded.extend_from_slice(&c);
        }
        let mut expected = pcm_a;
        expected.extend_from_slice(&pcm_b);
        assert_eq!(decoded, expected);
        // Ensure zero raw ASCII "data:" bytes leaked into PCM output.
        assert!(!decoded.windows(5).any(|w| w == b"data:"));
    }
}
