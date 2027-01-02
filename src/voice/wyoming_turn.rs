//! Turn finalization & satellite enrollment persistence for the Wyoming STT server.

use crate::voice::audio::{
    append_trailing_silence, consonant_retention_ratio, highpass_voice, normalize_speech, speech_retention_ratio, speech_snr_db,
    suppress_stationary_whine,
};
use crate::voice::config::SAMPLE_RATE;
use crate::voice::feedback::{deliver_guard_feedback, GuardRejectKind, GuardRejectNotice};
use crate::voice::isolator::VOXLOCK_SAMPLE_SAMPLES;
use crate::voice::stt_upstream::{write_wyoming_event, LiveSttStream, SpeculativeSttJob};
use crate::voice::voice_match::VoiceMatchSession;
use crate::voice::VoiceRuntime;
use serde_json::json;
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tracing::{debug, error, info, warn};

pub async fn send_transcript<W: AsyncWriteExt + Unpin>(writer: &mut W, text: &str) -> Result<(), String> {
    write_wyoming_event(writer, "transcript-start", None, None).await?;
    write_wyoming_event(writer, "transcript", Some(&json!({"text": text})), None).await?;
    write_wyoming_event(writer, "transcript-stop", None, None).await?;
    writer.flush().await.map_err(|e| format!("wyoming flush: {e}"))
}

pub async fn finalize_satellite_enrollment(rt: &Arc<VoiceRuntime>, sat_id: &str) {
    let Some(enr) = rt.satellites.stop_enrollment(sat_id) else {
        return;
    };
    let speech = enr.enrollment.lock().speech_audio();
    let settings = rt.settings.get();
    let model_key = settings.resolved_model_key();
    let rt_bg = Arc::clone(rt);
    let pid = enr.person_id.clone();
    let source = format!("satellite:{sat_id}");
    let save_res = tokio::task::spawn_blocking(move || {
        let embedder = rt_bg.embedders.get(model_key)?;
        let vad = rt_bg.current_vad();
        let meta = rt_bg.people.add_voice_sample(&pid, &speech, &source, vad.as_ref(), embedder.as_ref(), true)?;
        if let Some(iso) = rt_bg.current_isolator() {
            iso.invalidate_person(&pid);
        }
        Ok::<_, String>(meta)
    })
    .await
    .unwrap_or_else(|e| Err(format!("enrollment save join error: {e}")));

    match save_res {
        Ok(meta) => {
            info!("Saved satellite enrollment sample {} ({:.1}s) for person {}", meta.id, meta.speech_s, enr.person_id);
            rt.events.push_log("info", "enroll", format!("Saved {:.1}s voice sample from {sat_id} for {}", meta.speech_s, enr.person_id));
            rt.events.emit("satellite_enroll_saved", json!({ "satellite_id": sat_id, "person_id": enr.person_id, "sample": meta }));
        }
        Err(e) => {
            warn!("Failed saving satellite enrollment: {e}");
            rt.events.emit("satellite_enroll_error", json!({"satellite_id": sat_id, "person_id": enr.person_id, "error": e}));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn finish_turn<W: AsyncWriteExt + Unpin>(
    rt: &Arc<VoiceRuntime>,
    session: &mut VoiceMatchSession,
    satellite_id: &str,
    satellite_name: &str,
    language: &str,
    prefetched_boost: Option<String>,
    already_pushed: bool,
    pushed_speaker_id: Option<&str>,
    live_stt: Option<LiveSttStream>,
    spec_stt: Option<SpeculativeSttJob>,
    writer: &mut W,
) -> Result<(), String> {
    let settings = rt.settings.get();
    let sat_cfg = rt.satellites.get_config(satellite_id);
    let isolator_opt = rt.current_isolator();
    let will_try_voxlock = isolator_opt.is_some() && settings.voice_isolation && sat_cfg.voice_match_enabled && sat_cfg.isolation_enabled;

    let (mut cleaned, mut summary) = session.finish_with_options(false);
    let raw = session.raw_audio().to_vec();
    let post_chime_raw = &raw[session.chime_floor_sample()..];
    // Use generous 0.70 s pre-pad so VoxLock never clips soft far-field opening syllables ("Wie...", "Wohnzimmer...").
    let speech_span = session.speech_span_samples(0.70);

    if !summary.rejected {
        if let Some(ref spk) = summary.speaker {
            rt.record_recent_speaker(satellite_id, satellite_name, spk);
        } else {
            rt.clear_recent_speaker();
        }
    } else {
        rt.clear_recent_speaker();
    }

    let speaker_id = summary.speaker.as_ref().and_then(|s| s.id.clone());
    let raw_snr_db = speech_snr_db(post_chime_raw);
    // VoxLock separates competing speakers; on single-speaker quiet/far-field rooms (no foreign voice detected
    // and SNR >= 8 dB), running neural target-speaker separation wastes ~160 ms and muffles fricatives ("W"/"F").
    let skip_clean_single_speaker = summary.other_voice_removed_s <= 0.0 && raw_snr_db >= 8.0;
    let needs_fallback_ready =
        will_try_voxlock && !summary.rejected && speaker_id.is_none() && post_chime_raw.len() < VOXLOCK_SAMPLE_SAMPLES;
    let run_voxlock =
        will_try_voxlock && !skip_clean_single_speaker && !summary.rejected && !post_chime_raw.is_empty() && !needs_fallback_ready;
    if skip_clean_single_speaker && will_try_voxlock && !summary.rejected && !post_chime_raw.is_empty() {
        debug!("VoxLock skipped on {satellite_name} (clean single-speaker audio, snr={raw_snr_db:.1}dB)");
    }
    if !run_voxlock && !summary.rejected {
        cleaned = session.build_cleaned_audio_now();
        summary.trimmed_speech_s = ((cleaned.len() as f32 / SAMPLE_RATE as f32) * 100.0).round() / 100.0;
    }

    let speaker_changed = summary.speaker.as_ref().and_then(|s| s.id.as_deref()) != pushed_speaker_id;
    if !summary.rejected && (!already_pushed || speaker_changed) {
        let ha = Arc::clone(&rt.ha);
        let sat_id_bg = satellite_id.to_string();
        let sat_name_bg = satellite_name.to_string();
        let spk_bg = summary.speaker.clone();
        let person_bg = summary.speaker.as_ref().and_then(|s| s.id.as_deref()).and_then(|id| rt.people.get(id));
        let led_cfg = sat_cfg.clone();
        let should_flash_led =
            led_cfg.led_indicator_enabled && led_cfg.led_entity.is_some() && spk_bg.as_ref().and_then(|s| s.id.as_ref()).is_some();
        tokio::spawn(async move {
            ha.publish_speaker(&sat_id_bg, &sat_name_bg, spk_bg.as_ref(), person_bg.as_ref()).await;
            if should_flash_led {
                if let Some(led_ent) = led_cfg.led_entity.as_deref() {
                    let color = person_bg
                        .as_ref()
                        .map(|p| p.color.as_str())
                        .or_else(|| spk_bg.as_ref().and_then(|s| s.color.as_deref()))
                        .unwrap_or("#4F8A6E");
                    let eff = person_bg.as_ref().and_then(|p| p.prefs.led_effect.as_deref()).unwrap_or(led_cfg.led_effect.as_str());
                    let _ = ha.flash_person_led(led_ent, color, eff).await;
                }
            }
        });
    }

    let boost_fut = async {
        if settings.auto_asr_boost {
            match prefetched_boost {
                Some(b) => Some(b),
                None => rt.resolve_asr_boost(language).await,
            }
        } else {
            None
        }
    };

    let mut isolated_by_voxlock = false;
    let mut isolation_ms = 0u64;
    let mut final_cleaned = cleaned;

    // Run ASR boost resolution concurrently with off-thread DSP whine-notch + VoxLock isolation!
    let vox_fut = async {
        if !run_voxlock {
            return None;
        }
        let iso = isolator_opt.as_ref()?;
        let iso_arc = Arc::clone(iso);
        let people_arc = Arc::clone(&rt.people);
        let pid_opt = speaker_id.clone();
        let raw_span = match (&pid_opt, speech_span) {
            (Some(_), Some((lo, hi))) => raw[lo..hi].to_vec(),
            (None, Some((lo, hi))) if hi - lo >= VOXLOCK_SAMPLE_SAMPLES => raw[lo..hi].to_vec(),
            _ => post_chime_raw.to_vec(),
        };
        let do_whine = sat_cfg.denoise_enabled && settings.spectral_denoise;
        let res = tokio::task::spawn_blocking(move || {
            let hp = highpass_voice(&raw_span);
            let pre_vox = if do_whine { suppress_stationary_whine(&hp, None) } else { hp };
            let iso_input = normalize_speech(&pre_vox, -18.0, 0.85, 24.0);
            let out = if let Some(ref pid) = pid_opt {
                iso_arc
                    .get_or_enroll_person(pid, || people_arc.combined_voice_audio(pid))
                    .and_then(|enr| iso_arc.isolate_with_enrollment(&iso_input, &enr))
            } else if iso_input.len() >= VOXLOCK_SAMPLE_SAMPLES {
                iso_arc.isolate_self(&iso_input)
            } else {
                Err("utterance shorter than 3 s without enrolled speaker".to_string())
            };
            out.map(|(isolated, iso_ms)| {
                let isolated_hp = highpass_voice(&isolated);
                let retention = speech_retention_ratio(&iso_input, &isolated_hp);
                let hi_retention = consonant_retention_ratio(&iso_input, &isolated_hp);
                (isolated_hp, iso_ms, retention, hi_retention)
            })
        })
        .await
        .unwrap_or_else(|e| Err(format!("voxlock task join error: {e}")));
        Some(res)
    };

    let (nlu_boost, vox_outcome) = tokio::join!(boost_fut, vox_fut);
    let prompt_str = rt.settings.resolve_stt_prompt(nlu_boost.as_deref());
    let stt_prompt = (!prompt_str.is_empty()).then_some(prompt_str);

    if let Some(iso_res) = vox_outcome {
        let min_retention = if summary.other_voice_removed_s > 0.0 { 0.22 } else { 0.45 };
        let min_hi_retention = if summary.other_voice_removed_s > 0.0 { 0.42 } else { 0.65 };
        match iso_res {
            Ok((isolated_hp, iso_ms, retention, hi_retention))
                if !isolated_hp.is_empty() && retention >= min_retention && hi_retention >= min_hi_retention =>
            {
                let leveled = normalize_speech(&isolated_hp, -18.0, 0.85, 24.0);
                final_cleaned = append_trailing_silence(&leveled, settings.trailing_silence_s);
                isolated_by_voxlock = true;
                isolation_ms = iso_ms;
            }
            Ok((_, iso_ms, retention, hi_retention)) => {
                warn!(
                    "VoxLock degraded speech on {satellite_name} (retention={retention:.2} [min {min_retention:.2}], hi_retention={hi_retention:.2} [min {min_hi_retention:.2}], {iso_ms}ms) — falling back to trimmed audio"
                );
                rt.events.push_log(
                    "warn",
                    "voxlock",
                    format!(
                        "[{satellite_name}] VoxLock degraded speech (retention={retention:.2}, hi_retention={hi_retention:.2}) — fell back to trimmed audio"
                    ),
                );
            }
            Err(e) => debug!("VoxLock skipped ({e}) — falling back to trimmed audio"),
        }
    }

    if !isolated_by_voxlock && final_cleaned.is_empty() && !summary.rejected {
        final_cleaned = session.build_cleaned_audio_now();
    }

    let turn_t0 = std::time::Instant::now();
    let can_use_live = !summary.rejected && summary.other_voice_removed_s <= 0.0 && !isolated_by_voxlock;
    let current_speech_end = session.last_speech_end_sample();
    let mut stt_overlap_ms: Option<u64> = None;
    let mut stt_speculative: Option<bool> = None;

    let (raw_transcript, stt_ms) = if summary.rejected || final_cleaned.is_empty() {
        if let Some(stream) = live_stt {
            stream.abort();
        }
        if let Some(job) = spec_stt {
            job.abort();
        }
        (String::new(), 0)
    } else if let Some(stream) = live_stt {
        if let Some(job) = spec_stt {
            job.abort();
        }
        if can_use_live {
            match stream.finish().await {
                Ok(res) if !res.text.is_empty() => {
                    stt_speculative = Some(true);
                    (res.text, res.elapsed_ms)
                }
                Ok(_) => {
                    debug!("Speculative live STT returned empty — falling back to cleaned batch STT");
                    match rt.stt.transcribe(&settings, &final_cleaned, language, stt_prompt.as_deref()).await {
                        Ok(res) => (res.text, res.elapsed_ms),
                        Err(e) => {
                            error!("Upstream STT failed: {e}");
                            rt.events.push_log("error", "stt", format!("Upstream STT failed: {e}"));
                            (String::new(), 0)
                        }
                    }
                }
                Err(e) => {
                    debug!("Speculative live STT failed ({e}) — falling back to cleaned batch STT");
                    match rt.stt.transcribe(&settings, &final_cleaned, language, stt_prompt.as_deref()).await {
                        Ok(res) => (res.text, res.elapsed_ms),
                        Err(e2) => {
                            error!("Upstream STT failed: {e2}");
                            rt.events.push_log("error", "stt", format!("Upstream STT failed: {e2}"));
                            (String::new(), 0)
                        }
                    }
                }
            }
        } else {
            stream.abort();
            match rt.stt.transcribe(&settings, &final_cleaned, language, stt_prompt.as_deref()).await {
                Ok(res) => (res.text, res.elapsed_ms),
                Err(e) => {
                    error!("Upstream STT failed: {e}");
                    rt.events.push_log("error", "stt", format!("Upstream STT failed: {e}"));
                    (String::new(), 0)
                }
            }
        }
    } else if let Some(job) = spec_stt {
        if can_use_live && job.speech_end_sample == current_speech_end {
            match job.finish().await {
                Ok((res, overlap_ms)) if !res.text.is_empty() => {
                    stt_speculative = Some(true);
                    if overlap_ms > 0 {
                        stt_overlap_ms = Some(overlap_ms);
                    }
                    debug!("Speculative EOS pre-STT hit on {satellite_name} (post_eos={}ms, overlap={}ms)", res.elapsed_ms, overlap_ms);
                    (res.text, res.elapsed_ms)
                }
                Ok(_) => {
                    debug!("Speculative EOS pre-STT returned empty — falling back to cleaned batch STT");
                    match rt.stt.transcribe(&settings, &final_cleaned, language, stt_prompt.as_deref()).await {
                        Ok(res) => (res.text, res.elapsed_ms),
                        Err(e) => {
                            error!("Upstream STT failed: {e}");
                            rt.events.push_log("error", "stt", format!("Upstream STT failed: {e}"));
                            (String::new(), 0)
                        }
                    }
                }
                Err(e) => {
                    debug!("Speculative EOS pre-STT failed ({e}) — falling back to cleaned batch STT");
                    match rt.stt.transcribe(&settings, &final_cleaned, language, stt_prompt.as_deref()).await {
                        Ok(res) => (res.text, res.elapsed_ms),
                        Err(e2) => {
                            error!("Upstream STT failed: {e2}");
                            rt.events.push_log("error", "stt", format!("Upstream STT failed: {e2}"));
                            (String::new(), 0)
                        }
                    }
                }
            }
        } else {
            job.abort();
            match rt.stt.transcribe(&settings, &final_cleaned, language, stt_prompt.as_deref()).await {
                Ok(res) => (res.text, res.elapsed_ms),
                Err(e) => {
                    error!("Upstream STT failed: {e}");
                    rt.events.push_log("error", "stt", format!("Upstream STT failed: {e}"));
                    (String::new(), 0)
                }
            }
        }
    } else {
        match rt.stt.transcribe(&settings, &final_cleaned, language, stt_prompt.as_deref()).await {
            Ok(res) => (res.text, res.elapsed_ms),
            Err(e) => {
                error!("Upstream STT failed: {e}");
                rt.events.push_log("error", "stt", format!("Upstream STT failed: {e}"));
                (String::new(), 0)
            }
        }
    };

    // Sub-millisecond automatic STT Trainer repair (learned confusion rules + unique household phonetic homophones).
    let (transcript, trainer_us, repaired_rules) = if settings.auto_stt_repair && !raw_transcript.is_empty() {
        let rep = rt.stt_trainer.repair_transcript(&raw_transcript, language);
        (rep.text, rep.elapsed_us, rep.applied_rules)
    } else {
        (raw_transcript.clone(), 0, Vec::new())
    };
    if !repaired_rules.is_empty() {
        rt.events.push_log(
            "info",
            "stt_trainer",
            format!("[{satellite_name}] Auto-repaired \"{raw_transcript}\" -> \"{transcript}\" ({trainer_us}us)"),
        );
    }

    summary.isolated_by_voxlock = isolated_by_voxlock;
    summary.isolation_ms = isolation_ms;
    summary.stt_overlap_ms = stt_overlap_ms;
    summary.stt_speculative = stt_speculative;
    summary.trimmed_speech_s = ((final_cleaned.len() as f32 / SAMPLE_RATE as f32) * 100.0).round() / 100.0;

    send_transcript(writer, &transcript).await?;
    let total_finalize_ms = turn_t0.elapsed().as_millis() as u64;
    rt.events.emit(
        "turn_latency",
        json!({
            "satellite_id": satellite_id,
            "stt_ms": stt_ms,
            "stt_overlap_ms": stt_overlap_ms,
            "stt_speculative": stt_speculative,
            "isolation_ms": isolation_ms,
            "trainer_us": trainer_us,
            "finalize_ms": total_finalize_ms,
            "repaired": !repaired_rules.is_empty(),
        }),
    );

    if summary.rejected {
        let feedback_mode = sat_cfg.effective_reject_feedback(settings.reject_feedback);
        let notice = GuardRejectNotice {
            satellite_id: satellite_id.to_string(),
            satellite_name: satellite_name.to_string(),
            kind: GuardRejectKind::VoiceMatch,
            mode: feedback_mode,
            language: language.to_string(),
            reason: summary.reject_reason.clone().unwrap_or_else(|| "voice rejected".to_string()),
            score: summary.speaker.as_ref().and_then(|s| s.score),
            threshold: summary.applied_recognition_threshold,
            speaker_name: summary.speaker.as_ref().and_then(|s| s.name.clone()),
            custom_sound_url: settings.reject_sound_url.clone(),
        };
        let rt_fb = Arc::clone(rt);
        tokio::spawn(async move {
            deliver_guard_feedback(rt_fb, notice).await;
        });
    }

    rt.satellites.record_turn_result(satellite_id, summary.speaker.clone(), (!transcript.is_empty()).then_some(transcript.clone()));

    let spk_name = summary.speaker.as_ref().and_then(|s| s.name.as_deref()).unwrap_or("unknown");
    rt.events.push_log(
        "info",
        "voice_match",
        format!(
            "[{satellite_name}] speaker={spk_name} rejected={} trimmed={:.2}s removed={:.2}s iso={}ms stt={}ms text=\"{}\"",
            summary.rejected, summary.trimmed_speech_s, summary.other_voice_removed_s, summary.isolation_ms, stt_ms, transcript
        ),
    );

    let chime_floor = session.chime_floor_sample();
    let saved_raw = if chime_floor > 0 && chime_floor < raw.len() {
        let cut_s = chime_floor as f32 / SAMPLE_RATE as f32;
        summary.strip_leading_chime(cut_s, raw.len() - chime_floor);
        raw[chime_floor..].to_vec()
    } else if chime_floor > 0 && chime_floor >= raw.len() {
        summary.strip_leading_chime(raw.len() as f32 / SAMPLE_RATE as f32, 0);
        Vec::new()
    } else {
        raw
    };

    let max_stored = settings.max_stored_sessions;
    let retention_days = settings.session_retention_days;
    if max_stored > 0 {
        let rt_bg = Arc::clone(rt);
        let sat_id_bg = satellite_id.to_string();
        let sat_name_bg = satellite_name.to_string();
        let lang_bg = language.to_string();
        tokio::task::spawn_blocking(move || {
            if let Ok(rec) = rt_bg.sessions.save(
                &sat_id_bg,
                &sat_name_bg,
                &lang_bg,
                &transcript,
                stt_ms,
                &saved_raw,
                &final_cleaned,
                summary,
                retention_days,
                max_stored,
            ) {
                if let Ok(val) = serde_json::to_value(&rec) {
                    rt_bg.events.emit("session_created", val);
                }
            }
        });
    }

    Ok(())
}
