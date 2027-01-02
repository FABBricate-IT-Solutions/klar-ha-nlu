//! Universal Pure-Rust Wyoming STT Server for Home Assistant Assist Pipelines.

use crate::voice::audio::{pcm16_to_f32, resample_linear, StreamingAgc, StreamingHighpass};
use crate::voice::config::{UpstreamMode, VoiceSettings, SAMPLE_RATE};
use crate::voice::enroll::EnrollEvent;
use crate::voice::stt_upstream::{read_wyoming_event, write_wyoming_event, LiveSttStream, SpeculativeSttJob};
use crate::voice::voice_match::{AccessPolicy, LiveEvent, VoiceMatchConfig, VoiceMatchSession};
use crate::voice::wyoming_turn::{finalize_satellite_enrollment, finish_turn, send_transcript};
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

const MAX_STT_CONNS: usize = 32;
const STT_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const STT_WRITE_TIMEOUT: Duration = Duration::from_secs(5);

struct SttInflightGuard(Arc<AtomicUsize>);

impl Drop for SttInflightGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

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

    let inflight = Arc::new(AtomicUsize::new(0));
    let (alive, mut all_closed) = mpsc::channel::<()>(1);

    loop {
        let accepted = tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    info!("Wyoming STT server shutting down");
                    break;
                }
                continue;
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
        if inflight.load(Ordering::Relaxed) >= MAX_STT_CONNS {
            warn!("Wyoming STT connection limit ({MAX_STT_CONNS}) reached — rejecting {peer}");
            drop(stream);
            continue;
        }
        inflight.fetch_add(1, Ordering::Relaxed);
        let rt_clone = Arc::clone(&rt);
        let inflight_clone = Arc::clone(&inflight);
        let alive_clone = alive.clone();
        let stop_clone = shutdown.clone();
        tokio::spawn(async move {
            let _guard = SttInflightGuard(inflight_clone);
            let _alive = alive_clone;
            if let Err(e) = handle_connection(stream, peer, rt_clone, stop_clone).await {
                debug!("Wyoming STT connection {peer} ended: {e}");
            }
        });
    }

    drop(listener);
    drop(alive);
    let _ = timeout(Duration::from_secs(2), all_closed.recv()).await;
    rt.wyoming_stt_up.store(false, Ordering::Relaxed);
    Ok(())
}

async fn handle_connection(
    stream: TcpStream,
    peer: SocketAddr,
    rt: Arc<VoiceRuntime>,
    mut stop: watch::Receiver<bool>,
) -> Result<(), String> {
    let _ = stream.set_nodelay(true);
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
    let mut agc_enabled = true;
    let mut chime_cut_remaining = 0usize;
    let mut speaker_pushed = false;
    let mut pushed_speaker_id: Option<String> = None;
    let mut boost_task: Option<tokio::task::JoinHandle<Option<String>>> = None;
    let mut cached_boost: Option<Option<String>> = None;
    let mut live_stt: Option<LiveSttStream> = None;
    let mut spec_stt: Option<SpeculativeSttJob> = None;
    let mut finalized = false;

    loop {
        if *stop.borrow() {
            break;
        }
        let next_ev = tokio::select! {
            _ = stop.changed() => {
                if *stop.borrow() {
                    break;
                }
                continue;
            }
            res = timeout(STT_IDLE_TIMEOUT, read_wyoming_event(&mut reader)) => res,
        };
        let Some((ev_type, data, payload)) = next_ev.map_err(|_| "wyoming STT idle timeout".to_string())?? else {
            break;
        };
        match ev_type.as_str() {
            "describe" => {
                let info = describe_payload(&rt.settings.get());
                timeout(STT_WRITE_TIMEOUT, async {
                    write_wyoming_event(&mut write_half, "info", Some(&info), None).await?;
                    write_half.flush().await.map_err(|e| e.to_string())
                })
                .await
                .map_err(|_| "wyoming write timeout".to_string())??;
            }
            "ping" => {
                let text = data.get("text").cloned().unwrap_or(json!(""));
                timeout(STT_WRITE_TIMEOUT, async {
                    write_wyoming_event(&mut write_half, "pong", Some(&json!({"text": text})), None).await?;
                    write_half.flush().await.map_err(|e| e.to_string())
                })
                .await
                .map_err(|_| "wyoming write timeout".to_string())??;
            }
            "transcribe" => {
                if let Some(lang) = data.get("language").and_then(|v| v.as_str()) {
                    if !lang.is_empty() {
                        language = lang.to_string();
                    }
                }
            }
            "audio-start" => {
                in_rate = (data.get("rate").and_then(|v| v.as_u64()).unwrap_or(SAMPLE_RATE as u64) as u32).clamp(4_000, 192_000);
                in_channels = (data.get("channels").and_then(|v| v.as_u64()).unwrap_or(1) as u32).clamp(1, 16);
                finalized = false;
                speaker_pushed = false;
                pushed_speaker_id = None;
                enrolling_sat_id = None;
                vm_session = None;
                passthrough_buf = None;
                if let Some(stream) = live_stt.take() {
                    stream.abort();
                }
                if let Some(job) = spec_stt.take() {
                    job.abort();
                }
                cached_boost = None;
                hp = StreamingHighpass::voice();
                agc = StreamingAgc::new();

                let sat_cfg = rt
                    .satellites
                    .correlate_active_satellite()
                    .unwrap_or_else(|| rt.satellites.get_config(crate::voice::satellites::DEFAULT_SATELLITE_ID));
                active_sat_id = sat_cfg.entity_id.clone();
                active_sat_name = sat_cfg.name.clone();
                agc_enabled = sat_cfg.agc_enabled;
                let is_followup = rt.satellites.is_followup_turn(&active_sat_id, 15.0);
                let effective_cut_ms = if is_followup { 0 } else { sat_cfg.effective_chime_cut_ms() };
                chime_cut_remaining = (effective_cut_ms as usize * SAMPLE_RATE as usize) / 1000;

                // Universal enrollment capture: if ANY satellite enrollment session is active, route incoming
                // Wyoming STT audio into it even when HA state correlation lags or the user triggered via wake word.
                let enroll_match = rt.satellites.active_enrollment(&active_sat_id).or_else(|| rt.satellites.any_active_enrollment());

                if let Some(enr) = enroll_match {
                    enrolling_sat_id = Some(enr.satellite_id.clone());
                    info!("Wyoming STT from {peer} captured for satellite enrollment ({})", enr.satellite_id);
                } else {
                    let settings = rt.settings.get();
                    boost_task = if settings.auto_asr_boost {
                        let rt_boost = Arc::clone(&rt);
                        let lang_boost = language.clone();
                        Some(tokio::spawn(async move { rt_boost.resolve_asr_boost(&lang_boost).await }))
                    } else {
                        None
                    };
                    let model_key = settings.resolved_model_key();
                    // Fast zero-hop path when speaker embedder & voiceprints are already warmed in memory (<50 us).
                    let prep_res = match rt.embedders.get_cached(model_key) {
                        Some(emb) if rt.people.profiles_ready(emb.spec().key) => Ok(emb),
                        _ => {
                            let rt_prep = Arc::clone(&rt);
                            tokio::task::spawn_blocking(move || {
                                let embedder = rt_prep.embedders.get(model_key)?;
                                let _ = rt_prep.people.ensure_profiles(embedder.as_ref());
                                Ok::<_, String>(embedder)
                            })
                            .await
                            .unwrap_or_else(|e| Err(format!("embedder load join error: {e}")))
                        }
                    };
                    match prep_res {
                        Ok(embedder) => {
                            let vad = rt.current_vad();
                            let eos = sat_cfg.eos_override.unwrap_or(settings.finished_speaking);
                            let effective_policy = if sat_cfg.voice_match_enabled { sat_cfg.policy } else { AccessPolicy::Anyone };
                            let resolved_allowed = if effective_policy == AccessPolicy::Groups {
                                rt.resolve_group_people(&sat_cfg.allowed_groups)
                            } else {
                                sat_cfg.allowed_people.clone()
                            };
                            let vm_cfg = VoiceMatchConfig {
                                policy: effective_policy,
                                allowed_people: resolved_allowed,
                                recognition_threshold: sat_cfg.effective_recognition_threshold(settings.recognition_threshold(model_key)),
                                other_voice_threshold: sat_cfg.effective_other_voice_threshold(settings.other_voice_threshold(model_key)),
                                eos_silence_s: eos.silence_seconds(),
                                eos_min_speech_s: eos.min_speech_seconds(),
                                max_s: settings.max_session_s,
                                trimming_enabled: sat_cfg.voice_match_enabled && sat_cfg.trimming_enabled,
                                denoise_enabled: sat_cfg.denoise_enabled && settings.spectral_denoise,
                                trailing_silence_s: settings.trailing_silence_s,
                                take_short_answers: settings.take_short_answers,
                                is_followup,
                                chime_cut_ms: sat_cfg.effective_chime_cut_ms(),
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
                let mut audio: Vec<f32> = if in_channels > 1 {
                    let ch = in_channels as usize;
                    let mono: Vec<f32> = samples.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
                    if in_rate == SAMPLE_RATE {
                        mono
                    } else {
                        resample_linear(&mono, in_rate, SAMPLE_RATE)
                    }
                } else if in_rate == SAMPLE_RATE {
                    // Zero-copy fast path for standard 16 kHz mono Assist satellites.
                    samples
                } else {
                    resample_linear(&samples, in_rate, SAMPLE_RATE)
                };
                hp.process_in_place(&mut audio);
                let cut = audio.len().min(chime_cut_remaining);
                chime_cut_remaining -= cut;
                if agc_enabled && cut < audio.len() {
                    agc.process_in_place(&mut audio[cut..]);
                }
                let live_audio = &audio[cut..];

                if let Some(ref sat_id) = enrolling_sat_id {
                    if !live_audio.is_empty() {
                        if let Some(enr) = rt.satellites.active_enrollment(sat_id) {
                            let evs = enr.enrollment.lock().feed(live_audio);
                            let is_done = evs.iter().any(|e| matches!(e, EnrollEvent::Done { .. }));
                            for ev in evs {
                                if let Ok(val) = serde_json::to_value(&ev) {
                                    rt.events.emit(
                                        "satellite_enroll",
                                        json!({ "satellite_id": sat_id, "person_id": enr.person_id, "event": val }),
                                    );
                                }
                            }
                            if is_done {
                                finalize_satellite_enrollment(&rt, sat_id).await;
                                send_transcript(&mut write_half, "").await?;
                                finalized = true;
                            }
                        }
                    }
                    continue;
                }

                if let Some(ref mut buf) = passthrough_buf {
                    if !live_audio.is_empty() {
                        let max_samples = (rt.settings.get().max_session_s * SAMPLE_RATE as f32) as usize;
                        let room = max_samples.saturating_sub(buf.len());
                        buf.extend_from_slice(&live_audio[..live_audio.len().min(room)]);
                    }
                    continue;
                }

                if let Some(ref mut session) = vm_session {
                    let mut live_started_now = false;
                    let evs = session.feed(&audio);
                    for ev in evs {
                        match ev {
                            LiveEvent::SpeechStart { .. } => {
                                if live_stt.is_none() {
                                    let settings = rt.settings.get();
                                    let prompt_opt = {
                                        let p = rt.settings.resolve_stt_prompt(None);
                                        (!p.is_empty()).then_some(p)
                                    };
                                    if let Some(mut stream) = rt.stt.start_live_stream(&settings, &language, prompt_opt.as_deref()) {
                                        // Seed live stream with up to 0.70 s post-chime pre-roll so opening syllables are never clipped.
                                        let raw = session.raw_audio();
                                        let floor = session.chime_floor_sample();
                                        let preroll_start = raw.len().saturating_sub((SAMPLE_RATE as usize * 70) / 100).max(floor);
                                        if raw.len() > preroll_start {
                                            stream.push_audio(&raw[preroll_start..]);
                                        }
                                        live_stt = Some(stream);
                                        live_started_now = true;
                                    }
                                }
                            }
                            LiveEvent::SpeakerIdentified(ref spk) => {
                                if session.rejected || spk.id.is_none() {
                                    continue;
                                }
                                rt.record_recent_speaker(&active_sat_id, &active_sat_name, spk);
                                let ha = Arc::clone(&rt.ha);
                                let sat_id = active_sat_id.clone();
                                let sat_name = active_sat_name.clone();
                                let sat_led = rt.satellites.get_config(&active_sat_id);
                                let spk_owned = spk.clone();
                                let person = spk.id.as_deref().and_then(|id| rt.people.get(id));
                                tokio::spawn(async move {
                                    ha.publish_speaker(&sat_id, &sat_name, Some(&spk_owned), person.as_ref()).await;
                                    if sat_led.led_indicator_enabled {
                                        if let Some(led_ent) = sat_led.led_entity.as_deref() {
                                            let color = person
                                                .as_ref()
                                                .map(|p| p.color.as_str())
                                                .or(spk_owned.color.as_deref())
                                                .unwrap_or("#4F8A6E");
                                            let eff = person
                                                .as_ref()
                                                .and_then(|p| p.prefs.led_effect.as_deref())
                                                .unwrap_or(sat_led.led_effect.as_str());
                                            let _ = ha.flash_person_led(led_ent, color, eff).await;
                                        }
                                    }
                                });
                                speaker_pushed = true;
                                pushed_speaker_id = spk.id.clone();
                            }
                            LiveEvent::EndOfSpeech { reason, .. } => {
                                debug!("VoiceMatch early EOS ({reason}) on {active_sat_id}");
                                if !live_started_now {
                                    if let Some(ref mut stream) = live_stt {
                                        stream.push_audio(&audio);
                                    }
                                }
                                let prefetched_boost = if let Some(b) = cached_boost.take() {
                                    b
                                } else {
                                    match boost_task.take() {
                                        Some(h) => h.await.ok().flatten(),
                                        None => None,
                                    }
                                };
                                finish_turn(
                                    &rt,
                                    session,
                                    &active_sat_id,
                                    &active_sat_name,
                                    &language,
                                    prefetched_boost,
                                    speaker_pushed,
                                    pushed_speaker_id.as_deref(),
                                    live_stt.take(),
                                    spec_stt.take(),
                                    &mut write_half,
                                )
                                .await?;
                                finalized = true;
                                break;
                            }
                            _ => {}
                        }
                    }
                    if !finalized {
                        if !live_started_now {
                            if let Some(ref mut stream) = live_stt {
                                stream.push_audio(&audio);
                            }
                        }
                        // If the user resumed speaking after a brief pause, cancel any stale speculative EOS decode.
                        let speech_end = session.last_speech_end_sample();
                        if spec_stt.as_ref().is_some_and(|j| j.speech_end_sample != speech_end) {
                            if let Some(job) = spec_stt.take() {
                                job.abort();
                            }
                        }
                        // Launch speculative LocalOnnx STT once trailing silence enters the EOS window so
                        // local Whisper/Parakeet/Cohere overlaps with the remaining EOS silence frames!
                        if live_stt.is_none() && spec_stt.is_none() && session.ready_for_speculative_stt() {
                            let settings = rt.settings.get();
                            if settings.stt_upstream_mode == UpstreamMode::LocalOnnx {
                                if cached_boost.is_none() && boost_task.as_ref().is_some_and(|h| h.is_finished()) {
                                    if let Some(h) = boost_task.take() {
                                        cached_boost = Some(h.await.ok().flatten());
                                    }
                                }
                                let boost_ref = cached_boost.as_ref().and_then(|o| o.as_deref());
                                let prompt_str = rt.settings.resolve_stt_prompt(boost_ref);
                                let prompt_opt = (!prompt_str.is_empty()).then_some(prompt_str);
                                let snap = session.build_cleaned_audio_now();
                                if !snap.is_empty() {
                                    spec_stt = rt.stt.start_speculative_eos(settings, snap, language.clone(), prompt_opt, speech_end);
                                }
                            }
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
                    let prefetched_boost = if let Some(b) = cached_boost.take() {
                        b
                    } else {
                        match boost_task.take() {
                            Some(h) => h.await.ok().flatten(),
                            None => None,
                        }
                    };
                    finish_turn(
                        &rt,
                        session,
                        &active_sat_id,
                        &active_sat_name,
                        &language,
                        prefetched_boost,
                        speaker_pushed,
                        pushed_speaker_id.as_deref(),
                        live_stt.take(),
                        spec_stt.take(),
                        &mut write_half,
                    )
                    .await?;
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
    let mut languages: Vec<String> = crate::lang::LangId::compiled_codes();
    let def = settings.default_language.trim();
    if !def.is_empty() && !languages.iter().any(|l| l.eq_ignore_ascii_case(def)) {
        languages.insert(0, def.to_string());
    }
    let active_model_name = match settings.stt_upstream_mode {
        crate::voice::config::UpstreamMode::LocalOnnx if !settings.local_stt_model.trim().is_empty() => settings.local_stt_model.clone(),
        crate::voice::config::UpstreamMode::HaStt if !settings.stt_upstream_ha_entity.trim().is_empty() => {
            settings.stt_upstream_ha_entity.clone()
        }
        _ => settings.stt_upstream_model.clone(),
    };
    json!({
        "asr": [{
            "name": "klar-voice",
            "description": "Klar Voice — Native Speaker Recognition, VoxLock Isolation & Voice Trimming STT (Klar)",
            "attribution": {
                "name": "FABBricate IT Solutions",
                "url": "https://github.com/FABBricate-IT-Solutions/klar-ha-nlu"
            },
            "installed": true,
            "version": env!("CARGO_PKG_VERSION"),
            "models": [{
                "name": active_model_name,
                "description": "Klar Voice Match + Upstream STT",
                "attribution": {
                    "name": "Klar NLU",
                    "url": "https://github.com/FABBricate-IT-Solutions/klar-ha-nlu"
                },
                "installed": true,
                "version": env!("CARGO_PKG_VERSION"),
                "languages": languages
            }]
        }]
    })
}
