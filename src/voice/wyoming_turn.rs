//! Turn finalization & satellite enrollment persistence for the Wyoming STT server.

use crate::voice::audio::{
    append_trailing_silence, consonant_retention_ratio, highpass_voice, normalize_speech, speech_retention_ratio, speech_snr_db,
};
use crate::voice::config::SAMPLE_RATE;
use crate::voice::isolator::VOXLOCK_SAMPLE_SAMPLES;
use crate::voice::stt_upstream::write_wyoming_event;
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
    let Ok(embedder) = rt.embedders.get(settings.resolved_model_key()) else {
        return;
    };
    let vad = rt.current_vad();
    let source = format!("satellite:{sat_id}");
    match rt.people.add_voice_sample(&enr.person_id, &speech, &source, vad.as_ref(), embedder.as_ref(), true) {
        Ok(meta) => {
            if let Some(iso) = rt.current_isolator() {
                iso.invalidate_person(&enr.person_id);
            }
            info!("Saved satellite enrollment sample {} ({:.1}s) for person {}", meta.id, meta.speech_s, enr.person_id);
            rt.events.push_log("info", "enroll", format!("Saved {:.1}s voice sample from {sat_id} for {}", meta.speech_s, enr.person_id));
            rt.events.emit("satellite_enroll_saved", json!({ "satellite_id": sat_id, "person_id": enr.person_id, "sample": meta }));
        }
        Err(e) => {
            warn!("Failed saving satellite enrollment: {e}");
            rt.events.emit("satellite_enroll_error", json!({"satellite_id": sat_id, "error": e}));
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
    already_pushed: bool,
    writer: &mut W,
) -> Result<(), String> {
    let settings = rt.settings.get();
    let sat_cfg = rt.satellites.get_config(satellite_id);
    let isolator_opt = rt.current_isolator();
    let will_try_voxlock = isolator_opt.is_some() && settings.voice_isolation && sat_cfg.voice_match_enabled && sat_cfg.isolation_enabled;

    let (mut cleaned, mut summary) = session.finish_with_options(!will_try_voxlock);
    let raw = session.raw_audio().to_vec();
    let speech_span = session.speech_span_samples(0.25);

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
    let needs_fallback_ready = will_try_voxlock && !summary.rejected && speaker_id.is_none() && raw.len() < VOXLOCK_SAMPLE_SAMPLES;
    if needs_fallback_ready {
        cleaned = session.build_cleaned_audio_now();
        summary.trimmed_speech_s = ((cleaned.len() as f32 / SAMPLE_RATE as f32) * 100.0).round() / 100.0;
    }

    let nlu_boost = if settings.auto_asr_boost { rt.resolve_asr_boost(language).await } else { None };
    let prompt_str = rt.settings.resolve_stt_prompt(nlu_boost.as_deref());
    let stt_prompt = (!prompt_str.is_empty()).then_some(prompt_str);

    let should_push_ha = !already_pushed || summary.speaker.is_some();
    let ha_push_fut = async {
        if should_push_ha {
            let person = summary.speaker.as_ref().and_then(|s| s.id.as_deref()).and_then(|id| rt.people.get(id));
            rt.ha.publish_speaker(satellite_id, satellite_name, summary.speaker.as_ref(), person.as_ref()).await;
        }
    };

    let stt_pipeline_fut = async {
        let mut isolated_by_voxlock = false;
        let mut isolation_ms = 0u64;
        let mut final_cleaned = cleaned;

        let raw_snr_db = speech_snr_db(&raw);
        let skip_clean_single_speaker = summary.other_voice_removed_s <= 0.0 && raw_snr_db >= 16.0;
        if skip_clean_single_speaker && will_try_voxlock && !summary.rejected && !raw.is_empty() {
            debug!("VoxLock skipped on {satellite_name} (clean single-speaker audio, snr={raw_snr_db:.1}dB)");
        }

        if will_try_voxlock && !skip_clean_single_speaker && !summary.rejected && !raw.is_empty() && !needs_fallback_ready {
            if let Some(ref iso) = isolator_opt {
                let iso_arc = Arc::clone(iso);
                let people_arc = Arc::clone(&rt.people);
                let pid_opt = speaker_id.clone();

                let raw_span = match (&pid_opt, speech_span) {
                    (Some(_), Some((lo, hi))) => &raw[lo..hi],
                    (None, Some((lo, hi))) if hi - lo >= VOXLOCK_SAMPLE_SAMPLES => &raw[lo..hi],
                    _ => &raw[..],
                };
                let iso_input = normalize_speech(&highpass_voice(raw_span), -18.0, 0.85, 24.0);
                let min_retention = if summary.other_voice_removed_s > 0.0 { 0.22 } else { 0.45 };
                let min_hi_retention = if summary.other_voice_removed_s > 0.0 { 0.42 } else { 0.65 };

                let iso_res = tokio::task::spawn_blocking(move || {
                    let res = if let Some(ref pid) = pid_opt {
                        iso_arc
                            .get_or_enroll_person(pid, || people_arc.combined_voice_audio(pid))
                            .and_then(|enr| iso_arc.isolate_with_enrollment(&iso_input, &enr))
                    } else if iso_input.len() >= VOXLOCK_SAMPLE_SAMPLES {
                        iso_arc.isolate_self(&iso_input)
                    } else {
                        Err("utterance shorter than 3 s without enrolled speaker".to_string())
                    };
                    res.map(|(isolated, iso_ms)| {
                        let isolated_hp = highpass_voice(&isolated);
                        let retention = speech_retention_ratio(&iso_input, &isolated_hp);
                        let hi_retention = consonant_retention_ratio(&iso_input, &isolated_hp);
                        (isolated_hp, iso_ms, retention, hi_retention)
                    })
                })
                .await
                .unwrap_or_else(|e| Err(format!("voxlock task join error: {e}")));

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
        }

        if !isolated_by_voxlock && final_cleaned.is_empty() && !summary.rejected {
            return (Vec::new(), false, 0, None, 0);
        }

        let (transcript, stt_ms) = if summary.rejected || final_cleaned.is_empty() {
            (String::new(), 0)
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

        (final_cleaned, isolated_by_voxlock, isolation_ms, Some(transcript), stt_ms)
    };

    let ((), (mut final_cleaned, isolated_by_voxlock, isolation_ms, transcript_opt, mut stt_ms)) =
        tokio::join!(ha_push_fut, stt_pipeline_fut);

    let transcript = match transcript_opt {
        Some(t) => t,
        None => {
            final_cleaned = session.build_cleaned_audio_now();
            if final_cleaned.is_empty() {
                String::new()
            } else {
                match rt.stt.transcribe(&settings, &final_cleaned, language, stt_prompt.as_deref()).await {
                    Ok(res) => {
                        stt_ms = res.elapsed_ms;
                        res.text
                    }
                    Err(e) => {
                        error!("Upstream STT failed: {e}");
                        rt.events.push_log("error", "stt", format!("Upstream STT failed: {e}"));
                        String::new()
                    }
                }
            }
        }
    };

    summary.isolated_by_voxlock = isolated_by_voxlock;
    summary.isolation_ms = isolation_ms;
    summary.trimmed_speech_s = ((final_cleaned.len() as f32 / SAMPLE_RATE as f32) * 100.0).round() / 100.0;

    send_transcript(writer, &transcript).await?;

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

    let max_stored = settings.max_stored_sessions;
    let retention_days = settings.session_retention_days;
    if max_stored > 0 {
        let rt_bg = Arc::clone(rt);
        let sat_id_bg = satellite_id.to_string();
        let sat_name_bg = satellite_name.to_string();
        let lang_bg = language.to_string();
        tokio::spawn(async move {
            if let Ok(rec) = rt_bg.sessions.save(
                &sat_id_bg,
                &sat_name_bg,
                &lang_bg,
                &transcript,
                stt_ms,
                &raw,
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
