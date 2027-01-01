//! Native Pure-Rust Wyoming TTS Server for Home Assistant Assist Pipelines.
//! Streams audio chunks immediately as they arrive from Kokoro ONNX, NeuTTS-Mini, MingTTS, or QwenTTS.

use crate::voice::stt_upstream::{read_wyoming_event, write_wyoming_event};
use crate::voice::tts::{TtsAudioChunk, TtsEngineKind, DEFAULT_TTS_SAMPLE_RATE};
use crate::voice::VoiceRuntime;
use serde_json::json;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;
use tracing::{debug, info, warn};

const MAX_TTS_CONNS: usize = 32;
const TTS_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const TTS_WRITE_TIMEOUT: Duration = Duration::from_secs(10);

struct TtsInflightGuard(Arc<AtomicUsize>);

impl Drop for TtsInflightGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub async fn serve_wyoming_tts(addr: SocketAddr, rt: Arc<VoiceRuntime>, shutdown: watch::Receiver<bool>) -> Result<(), String> {
    let listener = TcpListener::bind(addr).await.map_err(|e| format!("Wyoming TTS bind {addr} failed: {e}"))?;
    serve_wyoming_tts_listener(listener, rt, shutdown).await
}

pub async fn serve_wyoming_tts_listener(
    listener: TcpListener,
    rt: Arc<VoiceRuntime>,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), String> {
    let local_addr = listener.local_addr().map_err(|e| e.to_string())?;
    *rt.wyoming_tts_addr.write() = Some(local_addr.to_string());
    rt.wyoming_tts_up.store(true, Ordering::Relaxed);
    info!("Klar Voice Wyoming TTS server listening on tcp://{local_addr}");
    rt.events.push_log("info", "wyoming_tts", format!("Wyoming TTS server listening on tcp://{local_addr}"));

    let inflight = Arc::new(AtomicUsize::new(0));
    let (alive, mut all_closed) = mpsc::channel::<()>(1);

    loop {
        let accepted = tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    info!("Wyoming TTS server shutting down");
                    break;
                }
                continue;
            }
            res = listener.accept() => res,
        };
        let (stream, peer) = match accepted {
            Ok(pair) => pair,
            Err(e) => {
                warn!("Wyoming TTS accept error: {e}");
                continue;
            }
        };
        if inflight.load(Ordering::Relaxed) >= MAX_TTS_CONNS {
            drop(stream);
            continue;
        }
        inflight.fetch_add(1, Ordering::Relaxed);
        let rt_clone = Arc::clone(&rt);
        let inflight_clone = Arc::clone(&inflight);
        let alive_clone = alive.clone();
        let stop_clone = shutdown.clone();
        tokio::spawn(async move {
            let _guard = TtsInflightGuard(inflight_clone);
            let _alive = alive_clone;
            if let Err(e) = handle_connection(stream, rt_clone, stop_clone).await {
                debug!("Wyoming TTS connection {peer} ended: {e}");
            }
        });
    }

    drop(listener);
    drop(alive);
    let _ = timeout(Duration::from_secs(2), all_closed.recv()).await;
    rt.wyoming_tts_up.store(false, Ordering::Relaxed);
    Ok(())
}

async fn handle_connection(stream: TcpStream, rt: Arc<VoiceRuntime>, mut stop: watch::Receiver<bool>) -> Result<(), String> {
    let _ = stream.set_nodelay(true);
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    loop {
        if *stop.borrow() {
            break;
        }
        let next_ev = tokio::select! {
            _ = stop.changed() => {
                if *stop.borrow() { break; }
                continue;
            }
            res = timeout(TTS_IDLE_TIMEOUT, read_wyoming_event(&mut reader)) => res,
        };
        let Some((ev_type, data, _payload)) = next_ev.map_err(|_| "wyoming TTS idle timeout".to_string())?? else {
            break;
        };
        match ev_type.as_str() {
            "describe" => {
                let info = describe_tts_payload(&rt);
                timeout(TTS_WRITE_TIMEOUT, async {
                    write_wyoming_event(&mut write_half, "info", Some(&info), None).await?;
                    write_half.flush().await.map_err(|e| e.to_string())
                })
                .await
                .map_err(|_| "wyoming TTS write timeout".to_string())??;
            }
            "ping" => {
                let text = data.get("text").cloned().unwrap_or(json!(""));
                timeout(TTS_WRITE_TIMEOUT, async {
                    write_wyoming_event(&mut write_half, "pong", Some(&json!({"text": text})), None).await?;
                    write_half.flush().await.map_err(|e| e.to_string())
                })
                .await
                .map_err(|_| "wyoming TTS write timeout".to_string())??;
            }
            "synthesize" => {
                let text = data.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let voice_obj = data.get("voice");
                let voice_name = voice_obj.and_then(|v| v.get("name")).and_then(|v| v.as_str()).unwrap_or("");
                let voice_lang = voice_obj.and_then(|v| v.get("language")).and_then(|v| v.as_str());
                let (engine_override, mut actual_voice) = parse_wyoming_voice(voice_name);
                // If Wyoming uses Auto voice and a recognized person has a personal preferred TTS voice, honor it.
                if actual_voice.is_none() && engine_override.is_none() {
                    if let Some(pv) = rt.active_speaker_prefs(30.0).and_then(|p| p.tts_voice) {
                        actual_voice = Some(pv);
                    }
                }

                let settings = rt.settings.get();
                let (tx, mut rx) = mpsc::channel::<TtsAudioChunk>(64);
                let tts = Arc::clone(&rt.tts);
                let settings_bg = settings.clone();
                let text_bg = text.clone();
                let lang_bg = voice_lang.map(String::from);
                let voice_bg = actual_voice.clone();
                let synth_task = tokio::spawn(async move {
                    tts.synthesize_stream(
                        &settings_bg,
                        &text_bg,
                        engine_override,
                        None,
                        voice_bg.as_deref(),
                        lang_bg.as_deref(),
                        None,
                        None,
                        false,
                        tx,
                    )
                    .await
                });

                let mut started = false;
                let mut stream_rate = DEFAULT_TTS_SAMPLE_RATE;
                while let Some(chunk) = rx.recv().await {
                    if !started {
                        stream_rate = chunk.sample_rate;
                        write_wyoming_event(
                            &mut write_half,
                            "audio-start",
                            Some(&json!({"rate": stream_rate, "width": 2, "channels": 1})),
                            None,
                        )
                        .await?;
                        started = true;
                    }
                    for sub in chunk.pcm16.chunks(4096) {
                        write_wyoming_event(
                            &mut write_half,
                            "audio-chunk",
                            Some(&json!({"rate": stream_rate, "width": 2, "channels": 1})),
                            Some(sub),
                        )
                        .await?;
                    }
                    write_half.flush().await.map_err(|e| e.to_string())?;
                }
                if !started {
                    write_wyoming_event(
                        &mut write_half,
                        "audio-start",
                        Some(&json!({"rate": stream_rate, "width": 2, "channels": 1})),
                        None,
                    )
                    .await?;
                }
                write_wyoming_event(&mut write_half, "audio-stop", None, None).await?;
                write_half.flush().await.map_err(|e| e.to_string())?;

                match synth_task.await {
                    Ok(Ok(meta)) => {
                        rt.events.push_log(
                            "info",
                            "tts",
                            format!(
                                "Wyoming TTS engine={} voice={} ttfb={}ms total={}ms audio={}ms cache={}",
                                meta.engine, meta.voice, meta.ttfb_ms, meta.total_ms, meta.audio_ms, meta.cache_hit
                            ),
                        );
                    }
                    Ok(Err(e)) => {
                        warn!("Wyoming TTS synthesis error: {e}");
                        rt.events.push_log("error", "tts", format!("Wyoming TTS failed: {e}"));
                    }
                    Err(e) => warn!("Wyoming TTS join error: {e}"),
                }
            }
            other => debug!("Ignoring unknown Wyoming TTS event: {other}"),
        }
    }
    Ok(())
}

/// Allow selecting specific Klar TTS engine via Wyoming voice name (`kokoro:martin`, `neutts:felix`, `ming:lena`, `saved:<id>`).
fn parse_wyoming_voice(name: &str) -> (Option<TtsEngineKind>, Option<String>) {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed == "klar-auto" {
        return (None, None);
    }
    if trimmed.starts_with("saved:") {
        return (None, Some(trimmed.to_string()));
    }
    if let Some((prefix, voice)) = trimmed.split_once(':') {
        let eng = TtsEngineKind::from_str_loose(prefix);
        let v = (!voice.trim().is_empty()).then(|| voice.trim().to_string());
        return (eng, v);
    }
    (None, Some(trimmed.to_string()))
}

fn describe_tts_payload(rt: &VoiceRuntime) -> serde_json::Value {
    let settings = rt.settings.get();
    let status = rt.tts.status(&settings);
    let all_langs = crate::lang::LangId::compiled_codes();
    let mut voices = vec![json!({
        "name": "klar-auto",
        "description": format!("Klar TTS Auto ({})", status.active_engine),
        "attribution": { "name": "Klar NLU", "url": "https://github.com/FABBricate-IT-Solutions/klar-ha-nlu" },
        "installed": true,
        "version": env!("CARGO_PKG_VERSION"),
        "languages": all_langs
    })];
    for sv in status.saved_voices {
        voices.push(json!({
            "name": format!("saved:{}", sv.id),
            "description": format!("{} ({:?} · {})", sv.name, sv.kind, sv.model),
            "attribution": { "name": "Klar NLU", "url": "https://github.com/FABBricate-IT-Solutions/klar-ha-nlu" },
            "installed": true,
            "version": env!("CARGO_PKG_VERSION"),
            "languages": all_langs
        }));
    }
    for v in status.voices.into_iter().filter(|v| v.available) {
        voices.push(json!({
            "name": format!("{}:{}", v.engine, v.id),
            "description": format!("{} ({})", v.id, v.model),
            "attribution": { "name": "Klar NLU", "url": "https://github.com/FABBricate-IT-Solutions/klar-ha-nlu" },
            "installed": true,
            "version": env!("CARGO_PKG_VERSION"),
            "languages": all_langs
        }));
    }
    json!({
        "tts": [{
            "name": "klar-tts",
            "description": "Klar Voice — Unified Low-Latency Rust TTS (Kokoro ONNX, NeuTTS-Mini, MingTTS, QwenTTS)",
            "attribution": {
                "name": "FABBricate IT Solutions",
                "url": "https://github.com/FABBricate-IT-Solutions/klar-ha-nlu"
            },
            "installed": true,
            "version": env!("CARGO_PKG_VERSION"),
            "voices": voices
        }]
    })
}
