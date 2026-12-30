//! Universal Pure-Rust Wyoming STT Server for Home Assistant Assist Pipelines.

use crate::voice::audio::{pcm16_to_f32, resample_linear, StreamingAgc, StreamingHighpass};
use crate::voice::config::{VoiceSettings, SAMPLE_RATE};
use crate::voice::enroll::EnrollEvent;
use crate::voice::stt_upstream::{read_wyoming_event, write_wyoming_event};
use crate::voice::voice_match::{AccessPolicy, LiveEvent, VoiceMatchConfig, VoiceMatchSession};
use crate::voice::wyoming_turn::{finalize_satellite_enrollment, finish_turn, send_transcript};
use crate::voice::VoiceRuntime;
use serde_json::json;
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tracing::{debug, info, warn};

pub async fn serve_wyoming_stt(addr: SocketAddr, rt: Arc<VoiceRuntime>, shutdown: watch::Receiver<bool>) -> Result<(), String> {
    let listener = TcpListener::bind(addr).await.map_err(|e| format!("Wyoming STT bind {addr} failed: {e}"))?;
    serve_wyoming_stt_listener(listener, rt, shutdown).await
}

pub async fn serve_wyoming_stt_listener(
    listener: TcpListener,
    rt: Arc<VoiceRuntime>,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), String> {
    let local_addr = listener.local_addr().map_err(|e| e.to_string())?;
    *rt.wyoming_stt_addr.write() = Some(local_addr.to_string());
    rt.wyoming_stt_up.store(true, Ordering::Relaxed);
    info!("Klar Voice Wyoming STT server listening on tcp://{local_addr}");
    rt.events.push_log("info", "wyoming", format!("Wyoming STT server listening on tcp://{local_addr}"));

    loop {
        let accepted = tokio::select! {
            _ = shutdown.changed() => {
                info!("Wyoming STT server shutting down");
                break;
            }
            res = listener.accept() => res,
        };
        let (stream, peer) = match accepted {
            Ok(pair) => pair,
            Err(e) => {
                warn!("Wyoming STT accept error: {e}");
                continue;
            }
        };
        let rt_clone = Arc::clone(&rt);
        tokio::spawn(async move {
            if let Err(e) = handle_connection(stream, peer, rt_clone).await {
                debug!("Wyoming STT connection {peer} ended: {e}");
            }
        });
    }

    rt.wyoming_stt_up.store(false, Ordering::Relaxed);
    Ok(())
}

async fn handle_connection(stream: TcpStream, peer: SocketAddr, rt: Arc<VoiceRuntime>) -> Result<(), String> {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    let mut language = rt.settings.get().default_language.clone();
    let mut in_rate = SAMPLE_RATE;
    let mut in_channels = 1u32;

    let mut active_sat_id = "assist_satellite.default".to_string();
    let mut active_sat_name = "Assist Satellite".to_string();
    let mut vm_session: Option<VoiceMatchSession> = None;
    let mut passthrough_buf: Option<Vec<f32>> = None;
    let mut enrolling_sat_id: Option<String> = None;
    let mut hp = StreamingHighpass::voice();
    let mut agc = StreamingAgc::new();
    let mut speaker_pushed = false;
    let mut finalized = false;

    while let Some((ev_type, data, payload)) = read_wyoming_event(&mut reader).await? {
        match ev_type.as_str() {
            "describe" => {
                let info = describe_payload(&rt.settings.get());
                write_wyoming_event(&mut write_half, "info", Some(&info), None).await?;
                write_half.flush().await.map_err(|e| e.to_string())?;
            }
            "ping" => {
                let text = data.get("text").cloned().unwrap_or(json!(""));
                write_wyoming_event(&mut write_half, "pong", Some(&json!({"text": text})), None).await?;
                write_half.flush().await.map_err(|e| e.to_string())?;
            }
            "transcribe" => {
                if let Some(lang) = data.get("language").and_then(|v| v.as_str()) {
                    if !lang.is_empty() {
                        language = lang.to_string();
                    }
                }
            }
            "audio-start" => {
                in_rate = data.get("rate").and_then(|v| v.as_u64()).unwrap_or(SAMPLE_RATE as u64) as u32;
                in_channels = data.get("channels").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                finalized = false;
                speaker_pushed = false;
                enrolling_sat_id = None;
                vm_session = None;
                passthrough_buf = None;
                hp = StreamingHighpass::voice();
                agc = StreamingAgc::new();

                let sat_cfg = rt.satellites.correlate_active_satellite().unwrap_or_default();
                active_sat_id = sat_cfg.entity_id.clone();
                active_sat_name = sat_cfg.name.clone();

                let enroll_match = rt
                    .satellites
                    .active_enrollment(&active_sat_id)
                    .or_else(|| (active_sat_id == "assist_satellite.default").then(|| rt.satellites.any_active_enrollment()).flatten());

                if let Some(enr) = enroll_match {
                    enrolling_sat_id = Some(enr.satellite_id.clone());
                    info!("Wyoming STT from {peer} captured for satellite enrollment ({})", enr.satellite_id);
                } else {
                    let settings = rt.settings.get();
                    let model_key = settings.resolved_model_key();
                    match rt.embedders.get(model_key) {
                        Ok(embedder) => {
                            let _ = rt.people.ensure_profiles(embedder.as_ref());
                            let vad = rt.current_vad();
                            let eos = sat_cfg.eos_override.unwrap_or(settings.finished_speaking);
                            let vm_cfg = VoiceMatchConfig {
                                policy: if sat_cfg.voice_match_enabled { sat_cfg.policy } else { AccessPolicy::Anyone },
                                allowed_people: sat_cfg.allowed_people.clone(),
                                recognition_threshold: settings.recognition_threshold(model_key),
                                other_voice_threshold: settings.other_voice_threshold(model_key),
                                eos_silence_s: eos.silence_seconds(),
                                max_s: settings.max_session_s,
                                trimming_enabled: sat_cfg.voice_match_enabled && sat_cfg.trimming_enabled,
                                denoise_enabled: sat_cfg.denoise_enabled && settings.spectral_denoise,
                                trailing_silence_s: settings.trailing_silence_s,
                                take_short_answers: settings.take_short_answers,
                                ..VoiceMatchConfig::default()
                            };
                            vm_session = Some(VoiceMatchSession::new(vm_cfg, embedder, vad.as_ref(), Arc::clone(&rt.people)));
                        }
                        Err(e) => {
                            // Graceful passthrough to upstream STT when ONNX speaker models are not downloaded yet!
                            warn!("Speaker model unavailable ({e}) — running STT passthrough");
                            passthrough_buf = Some(Vec::with_capacity(SAMPLE_RATE as usize * 8));
                        }
                    }
                    rt.events.emit(
                        "turn_started",
                        json!({ "satellite_id": active_sat_id, "satellite_name": active_sat_name, "language": language }),
                    );
                }
            }
            "audio-chunk" => {
                if finalized || payload.is_empty() {
                    continue;
                }
                let samples = pcm16_to_f32(&payload);
                let mono: Vec<f32> = if in_channels > 1 {
                    let ch = in_channels as usize;
                    samples.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect()
                } else {
                    samples
                };
                let resampled = resample_linear(&mono, in_rate, SAMPLE_RATE);
                let filtered = hp.process(&resampled);
                let audio = agc.process(&filtered);

                if let Some(ref sat_id) = enrolling_sat_id {
                    if let Some(enr) = rt.satellites.active_enrollment(sat_id) {
                        let evs = enr.enrollment.lock().feed(&audio);
                        let is_done = evs.iter().any(|e| matches!(e, EnrollEvent::Done { .. }));
                        for ev in evs {
                            if let Ok(val) = serde_json::to_value(&ev) {
                                rt.events
                                    .emit("satellite_enroll", json!({ "satellite_id": sat_id, "person_id": enr.person_id, "event": val }));
                            }
                        }
                        if is_done {
                            finalize_satellite_enrollment(&rt, sat_id).await;
                            send_transcript(&mut write_half, "").await?;
                            finalized = true;
                        }
                    }
                    continue;
                }

                if let Some(ref mut buf) = passthrough_buf {
                    let max_samples = (rt.settings.get().max_session_s * SAMPLE_RATE as f32) as usize;
                    let room = max_samples.saturating_sub(buf.len());
                    buf.extend_from_slice(&audio[..audio.len().min(room)]);
                    continue;
                }

                if let Some(ref mut session) = vm_session {
                    for ev in session.feed(&audio) {
                        match ev {
                            LiveEvent::SpeakerIdentified(ref spk) => {
                                rt.record_recent_speaker(&active_sat_id, &active_sat_name, spk);
                                let ha = Arc::clone(&rt.ha);
                                let sat_id = active_sat_id.clone();
                                let sat_name = active_sat_name.clone();
                                let spk_owned = spk.clone();
                                let person = spk.id.as_deref().and_then(|id| rt.people.get(id));
                                tokio::spawn(async move {
                                    ha.publish_speaker(&sat_id, &sat_name, Some(&spk_owned), person.as_ref()).await;
                                });
                                speaker_pushed = true;
                            }
                            LiveEvent::EndOfSpeech { reason, .. } => {
                                debug!("VoiceMatch early EOS ({reason}) on {active_sat_id}");
                                finish_turn(&rt, session, &active_sat_id, &active_sat_name, &language, speaker_pushed, &mut write_half)
                                    .await?;
                                finalized = true;
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
            "audio-stop" => {
                if finalized {
                    continue;
                }
                if let Some(ref sat_id) = enrolling_sat_id {
                    if let Some(enr) = rt.satellites.active_enrollment(sat_id) {
                        let evs = enr.enrollment.lock().flush();
                        let is_done = evs.iter().any(|e| matches!(e, EnrollEvent::Done { .. }));
                        for ev in evs {
                            if let Ok(val) = serde_json::to_value(&ev) {
                                rt.events
                                    .emit("satellite_enroll", json!({ "satellite_id": sat_id, "person_id": enr.person_id, "event": val }));
                            }
                        }
                        if is_done {
                            finalize_satellite_enrollment(&rt, sat_id).await;
                        } else {
                            let (speech_s, target_s) = {
                                let g = enr.enrollment.lock();
                                (g.heard_s(), g.target_s())
                            };
                            rt.events.emit(
                                "satellite_enroll",
                                json!({ "satellite_id": sat_id, "person_id": enr.person_id, "event": { "type": "utterance_paused", "speech_s": speech_s, "target_s": target_s } }),
                            );
                        }
                    }
                    send_transcript(&mut write_half, "").await?;
                    finalized = true;
                    continue;
                }

                if let Some(buf) = passthrough_buf.take() {
                    let settings = rt.settings.get();
                    let boost = if settings.auto_asr_boost { rt.resolve_asr_boost(&language).await } else { None };
                    let prompt_str = rt.settings.resolve_stt_prompt(boost.as_deref());
                    let prompt = (!prompt_str.is_empty()).then_some(prompt_str);
                    let text = match rt.stt.transcribe(&settings, &buf, &language, prompt.as_deref()).await {
                        Ok(res) => res.text,
                        Err(e) => {
                            rt.events.push_log("error", "stt", format!("Upstream STT passthrough failed: {e}"));
                            String::new()
                        }
                    };
                    send_transcript(&mut write_half, &text).await?;
                    finalized = true;
                    continue;
                }

                if let Some(ref mut session) = vm_session {
                    finish_turn(&rt, session, &active_sat_id, &active_sat_name, &language, speaker_pushed, &mut write_half).await?;
                    finalized = true;
                } else {
                    send_transcript(&mut write_half, "").await?;
                    finalized = true;
                }
            }
            other => debug!("Ignoring unknown Wyoming STT event: {other}"),
        }
    }

    Ok(())
}

fn describe_payload(settings: &VoiceSettings) -> serde_json::Value {
    json!({
        "asr": [{
            "name": "klar-voice",
            "description": "Klar Voice — Native Speaker Recognition, VoxLock Isolation & Voice Trimming STT (Klar NLU)",
            "attribution": {
                "name": "FABBricate IT Solutions",
                "url": "https://github.com/FABBricate-IT-Solutions/klar-ha-nlu"
            },
            "installed": true,
            "version": env!("CARGO_PKG_VERSION"),
            "models": [{
                "name": settings.stt_upstream_model,
                "description": "Klar Voice Match + Upstream STT",
                "attribution": {
                    "name": "Klar NLU",
                    "url": "https://github.com/FABBricate-IT-Solutions/klar-ha-nlu"
                },
                "installed": true,
                "version": env!("CARGO_PKG_VERSION"),
                "languages": ["de", "en", "fr", "es", "it", "nl", "pl", "pt"]
            }]
        }]
    })
}
