//! Voice Guard / Matcher / Authz reject sound & speech feedback for Home Assistant satellites.

use crate::voice::audio::encode_wav_bytes;
use crate::voice::config::{RejectFeedbackMode, SAMPLE_RATE};
use crate::voice::VoiceRuntime;
use serde::Serialize;
use serde_json::json;
use std::f32::consts::PI;
use std::net::{IpAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tracing::{debug, info, warn};

const IDLE_WAIT_MAX: Duration = Duration::from_millis(2_500);
const PIPELINE_SETTLE_DELAY: Duration = Duration::from_millis(120);

static REJECT_WAV: OnceLock<Vec<u8>> = OnceLock::new();
static AUTHZ_DENIED_WAV: OnceLock<Vec<u8>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardRejectKind {
    VoiceMatch,
    Authz,
}

impl GuardRejectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VoiceMatch => "voice_match",
            Self::Authz => "authz",
        }
    }

    pub fn sound_filename(self) -> &'static str {
        match self {
            Self::VoiceMatch => "reject.wav",
            Self::Authz => "authz_denied.wav",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GuardRejectNotice {
    pub satellite_id: String,
    pub satellite_name: String,
    pub kind: GuardRejectKind,
    pub mode: RejectFeedbackMode,
    pub language: String,
    pub reason: String,
    pub score: Option<f32>,
    pub threshold: Option<f32>,
    pub speaker_name: Option<String>,
    pub custom_sound_url: String,
}

/// Synthesize a gentle descending two-note tone (G4 392 Hz -> D4 294 Hz, 240 ms) for Voice Guard rejections.
pub fn reject_wav() -> &'static [u8] {
    REJECT_WAV.get_or_init(|| {
        let mut pcm = Vec::new();
        pcm.extend(render_tone(392.0, 0.105, 0.36));
        pcm.extend(vec![0.0_f32; (SAMPLE_RATE as f32 * 0.020) as usize]);
        pcm.extend(render_tone(293.66, 0.125, 0.34));
        encode_wav_bytes(&pcm, SAMPLE_RATE).unwrap_or_default()
    })
}

/// Synthesize a crisp double low pulse (E4 330 Hz -> B3 247 Hz, 270 ms) for Authz / RBAC denials.
pub fn authz_denied_wav() -> &'static [u8] {
    AUTHZ_DENIED_WAV.get_or_init(|| {
        let mut pcm = Vec::new();
        pcm.extend(render_tone(329.63, 0.095, 0.36));
        pcm.extend(vec![0.0_f32; (SAMPLE_RATE as f32 * 0.040) as usize]);
        pcm.extend(render_tone(246.94, 0.135, 0.36));
        encode_wav_bytes(&pcm, SAMPLE_RATE).unwrap_or_default()
    })
}

pub fn sound_wav(name: &str) -> Option<&'static [u8]> {
    match name {
        "reject.wav" => Some(reject_wav()),
        "authz_denied.wav" => Some(authz_denied_wav()),
        _ => None,
    }
}

fn render_tone(freq_hz: f32, dur_s: f32, amp: f32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * dur_s).round() as usize;
    let fade_in = ((SAMPLE_RATE as f32 * 0.010) as usize).max(1);
    let fade_out = ((SAMPLE_RATE as f32 * 0.024) as usize).max(1);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env_in = if i < fade_in { 0.5 - 0.5 * (PI * i as f32 / fade_in as f32).cos() } else { 1.0 };
        let rem = n.saturating_sub(1 + i);
        let env_out = if rem < fade_out { 0.5 - 0.5 * (PI * rem as f32 / fade_out as f32).cos() } else { 1.0 };
        // Fundamental + gentle 2nd harmonic so small satellite speakers reproduce the cue cleanly.
        let sample = (2.0 * PI * freq_hz * t).sin() + 0.18 * (4.0 * PI * freq_hz * t).sin();
        out.push((amp * env_in * env_out * sample / 1.18).clamp(-0.95, 0.95));
    }
    out
}

pub fn valid_sound_url(raw: &str) -> bool {
    let s = raw.trim();
    s.is_empty()
        || s.starts_with("http://")
        || s.starts_with("https://")
        || s.starts_with("media-source://")
        || (s.starts_with('/') && !s.starts_with("//"))
}

/// Resolve the media URL a Home Assistant satellite should fetch for reject sound playback.
pub fn resolve_sound_url(custom_url: &str, ha_url: &str, http_port: u16, kind: GuardRejectKind) -> Option<String> {
    let custom = custom_url.trim();
    if !custom.is_empty() {
        return Some(custom.to_string());
    }
    let path = format!("/api/v2/voice/sounds/{}", kind.sound_filename());
    if let Ok(public) = std::env::var("KLAR_PUBLIC_URL") {
        let trimmed = public.trim().trim_end_matches('/');
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            return Some(format!("{trimmed}{path}"));
        }
    }
    let ip = detect_outbound_ip_for_url(ha_url)?;
    let host = match ip {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => format!("[{v6}]"),
    };
    Some(format!("http://{host}:{http_port}{path}"))
}

fn detect_outbound_ip_for_url(url_str: &str) -> Option<IpAddr> {
    let parsed = reqwest::Url::parse(url_str).ok()?;
    let host = parsed.host_str()?;
    let port = parsed.port_or_known_default().unwrap_or(8123);
    let target = (host, port).to_socket_addrs().ok()?.next()?;
    let bind_addr = if target.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
    let sock = UdpSocket::bind(bind_addr).ok()?;
    sock.connect(target).ok()?;
    let local = sock.local_addr().ok()?.ip();
    if local.is_unspecified() {
        None
    } else {
        Some(local)
    }
}

pub fn spoken_reject_message(kind: GuardRejectKind, reason: &str, language: &str) -> String {
    let de = language.to_ascii_lowercase().starts_with("de");
    let not_allowed = reason.to_ascii_lowercase().contains("not allowed");
    match (kind, de, not_allowed) {
        (GuardRejectKind::Authz, true, _) => "Dafür hast du keine Berechtigung.".to_string(),
        (GuardRejectKind::Authz, false, _) => "You don't have permission for that.".to_string(),
        (GuardRejectKind::VoiceMatch, true, true) => "Auf diesem Satelliten nicht erlaubt.".to_string(),
        (GuardRejectKind::VoiceMatch, false, true) => "Not allowed on this satellite.".to_string(),
        (GuardRejectKind::VoiceMatch, true, false) => "Stimme nicht erkannt.".to_string(),
        (GuardRejectKind::VoiceMatch, false, false) => "Voice not recognized.".to_string(),
    }
}

/// Fire the HA event and (if enabled) play reject sound or speech feedback after the satellite exits its pipeline.
pub async fn deliver_guard_feedback(rt: Arc<VoiceRuntime>, notice: GuardRejectNotice) {
    let payload = json!({
        "kind": notice.kind.as_str(),
        "mode": notice.mode,
        "satellite_id": notice.satellite_id,
        "satellite_name": notice.satellite_name,
        "reason": notice.reason,
        "score": notice.score,
        "threshold": notice.threshold,
        "speaker": notice.speaker_name,
    });
    rt.events.emit("guard_rejected", payload.clone());

    let Some((base_url, token)) = rt.ha.resolve_credentials() else {
        return;
    };
    let http = rt.ha.http_client();
    let settings = rt.settings.get();
    if settings.publish_ha_sensors {
        let _ = http.post(format!("{base_url}/api/events/klar_voice_guard_rejected")).bearer_auth(&token).json(&payload).send().await;
    }

    if notice.mode == RejectFeedbackMode::Off || notice.satellite_id.is_empty() || notice.satellite_id == "assist_satellite.default" {
        return;
    }

    // Never call assist_satellite.announce while the Assist pipeline is still active (issue #683).
    tokio::time::sleep(PIPELINE_SETTLE_DELAY).await;
    rt.satellites.wait_until_idle(&notice.satellite_id, IDLE_WAIT_MAX).await;

    let announce_body = match notice.mode {
        RejectFeedbackMode::Off => return,
        RejectFeedbackMode::Sound => {
            let port = rt.http_port.load(Ordering::Relaxed);
            let Some(media_id) = resolve_sound_url(&notice.custom_sound_url, &base_url, port, notice.kind) else {
                warn!("Could not resolve reachable reject sound URL for {}", notice.satellite_id);
                return;
            };
            json!({
                "entity_id": notice.satellite_id,
                "media_id": media_id,
                "preannounce": false,
            })
        }
        RejectFeedbackMode::Speech => {
            // For Authz denials, the Assist pipeline itself already speaks the denial reply.
            if notice.kind == GuardRejectKind::Authz {
                return;
            }
            let message = spoken_reject_message(notice.kind, &notice.reason, &notice.language);
            json!({
                "entity_id": notice.satellite_id,
                "message": message,
                "preannounce": false,
            })
        }
    };

    let res = http
        .post(format!("{base_url}/api/services/assist_satellite/announce"))
        .timeout(Duration::from_secs(10))
        .bearer_auth(&token)
        .json(&announce_body)
        .send()
        .await;
    match res {
        Ok(resp) if resp.status().is_success() => {
            info!("Delivered {} {:?} feedback to {}", notice.kind.as_str(), notice.mode, notice.satellite_id);
            rt.events.push_log(
                "info",
                "guard",
                format!("[{}] {} reject feedback ({:?})", notice.satellite_name, notice.kind.as_str(), notice.mode),
            );
        }
        Ok(resp) => {
            let status = resp.status();
            debug!("Guard reject feedback announce returned {status} on {}", notice.satellite_id);
            rt.events.push_log("warn", "guard", format!("[{}] reject feedback HTTP {status}", notice.satellite_name));
        }
        Err(e) => {
            debug!("Guard reject feedback announce failed on {}: {e}", notice.satellite_id);
            rt.events.push_log("warn", "guard", format!("[{}] reject feedback failed: {e}", notice.satellite_name));
        }
    }
}
