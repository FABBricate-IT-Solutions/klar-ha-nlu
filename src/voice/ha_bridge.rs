//! Home Assistant WebSocket & REST bridge (universal satellite discovery, correlation & speaker push).

use crate::voice::config::{is_klar_voice_stt_entity, VoiceSettingsStore};
use crate::voice::events::VoiceEventHub;
use crate::voice::people::{PeopleStore, Person};
use crate::voice::satellites::SatelliteStore;
use crate::voice::voice_match::RecognizedSpeaker;
use futures_util::{SinkExt, StreamExt};
use parking_lot::{Mutex, RwLock};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{watch, Notify};
use tokio::time::{interval, sleep, timeout, MissedTickBehavior};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{debug, info, warn};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HaEntityRef {
    pub entity_id: String,
    pub name: String,
    pub state: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct HaDiscoveryCache {
    pub connected: bool,
    pub ha_url: Option<String>,
    pub persons: Vec<HaEntityRef>,
    pub calendars: Vec<HaEntityRef>,
    pub todos: Vec<HaEntityRef>,
    pub media_players: Vec<HaEntityRef>,
    pub lights: Vec<HaEntityRef>,
    pub stt_entities: Vec<HaEntityRef>,
    pub last_error: Option<String>,
}

pub type FallbackHaCreds = Arc<dyn Fn() -> Option<(String, String)> + Send + Sync>;

pub type TtsDoneCallback = Arc<dyn Fn(u64) + Send + Sync>;

pub struct HaBridge {
    settings: Arc<VoiceSettingsStore>,
    satellites: Arc<SatelliteStore>,
    people: Arc<PeopleStore>,
    events: Arc<VoiceEventHub>,
    fallback_creds: Option<FallbackHaCreds>,
    http: Client,
    cache: RwLock<HaDiscoveryCache>,
    reconnect: Arc<Notify>,
    on_tts_done: RwLock<Option<TtsDoneCallback>>,
    led_locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

enum WsExit {
    Shutdown,
    ReconnectNow,
    Disconnected(String),
}

impl HaBridge {
    pub fn new(
        settings: Arc<VoiceSettingsStore>,
        satellites: Arc<SatelliteStore>,
        people: Arc<PeopleStore>,
        events: Arc<VoiceEventHub>,
        fallback_creds: Option<FallbackHaCreds>,
    ) -> Self {
        let http = Client::builder().timeout(Duration::from_secs(10)).build().unwrap_or_else(|_| Client::new());
        Self {
            settings,
            satellites,
            people,
            events,
            fallback_creds,
            http,
            cache: RwLock::new(HaDiscoveryCache::default()),
            reconnect: Arc::new(Notify::new()),
            on_tts_done: RwLock::new(None),
            led_locks: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_on_tts_done(&self, cb: TtsDoneCallback) {
        *self.on_tts_done.write() = Some(cb);
    }

    pub fn notify_credentials_changed(&self) {
        // notify_one() stores a permit so updates arriving during REST/connect handshakes are never dropped.
        self.reconnect.notify_one();
    }

    pub fn snapshot(&self) -> HaDiscoveryCache {
        self.cache.read().clone()
    }

    pub fn resolve_credentials(&self) -> Option<(String, String)> {
        self.credentials()
    }

    pub fn http_client(&self) -> &Client {
        &self.http
    }

    fn credentials(&self) -> Option<(String, String)> {
        let s = self.settings.get();
        let url = s.ha_url.trim().trim_end_matches('/').to_string();
        let token = s.ha_token.trim().to_string();
        if !url.is_empty() && !token.is_empty() {
            return Some((url, token));
        }
        self.fallback_creds
            .as_ref()
            .and_then(|f| f())
            .map(|(u, t)| (u.trim().trim_end_matches('/').to_string(), t.trim().to_string()))
            .filter(|(u, t)| !u.is_empty() && !t.is_empty())
    }

    pub fn spawn(self: &Arc<Self>, shutdown: watch::Receiver<bool>) {
        let this = Arc::clone(self);
        tokio::spawn(async move {
            this.run_loop(shutdown).await;
        });
    }

    async fn run_loop(self: Arc<Self>, mut shutdown: watch::Receiver<bool>) {
        loop {
            if *shutdown.borrow() {
                break;
            }
            let Some((url, token)) = self.credentials() else {
                {
                    let mut c = self.cache.write();
                    c.connected = false;
                    c.ha_url = None;
                    c.last_error = Some("HA URL / Token not configured".to_string());
                }
                tokio::select! {
                    _ = sleep(Duration::from_secs(5)) => continue,
                    _ = self.reconnect.notified() => continue,
                    _ = shutdown.changed() => break,
                }
            };

            if let Err(e) = self.refresh_entities(&url, &token).await {
                warn!("Voice HA entity refresh failed: {e}");
                {
                    let mut c = self.cache.write();
                    c.connected = false;
                    c.ha_url = Some(url.clone());
                    c.last_error = Some(e);
                }
                tokio::select! {
                    _ = sleep(Duration::from_secs(5)) => continue,
                    _ = self.reconnect.notified() => continue,
                    _ = shutdown.changed() => break,
                }
            }

            match self.run_websocket(&url, &token, &mut shutdown).await {
                WsExit::Shutdown => break,
                WsExit::ReconnectNow => {
                    let mut c = self.cache.write();
                    c.connected = false;
                    c.last_error = None;
                    continue;
                }
                WsExit::Disconnected(e) => {
                    if *shutdown.borrow() {
                        break;
                    }
                    warn!("Voice HA WebSocket disconnected: {e}");
                    let mut c = self.cache.write();
                    c.connected = false;
                    c.last_error = Some(e);
                }
            }

            tokio::select! {
                _ = sleep(Duration::from_secs(4)) => {}
                _ = self.reconnect.notified() => {}
                _ = shutdown.changed() => break,
            }
        }
    }

    pub async fn refresh_now(&self) -> Result<HaDiscoveryCache, String> {
        let (url, token) = self.credentials().ok_or_else(|| "HA URL / Token not configured".to_string())?;
        self.refresh_entities(&url, &token).await?;
        Ok(self.snapshot())
    }

    async fn refresh_entities(&self, base_url: &str, token: &str) -> Result<(), String> {
        let resp =
            self.http.get(format!("{base_url}/api/states")).bearer_auth(token).send().await.map_err(|e| format!("HA REST error: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("HA REST status {}", resp.status()));
        }
        let states: Vec<Value> = resp.json().await.map_err(|e| format!("HA states parse error: {e}"))?;

        let (mut persons, mut calendars, mut todos, mut media_players, mut lights, mut stt_entities) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut ha_person_pairs = Vec::new();
        let mut sat_count = 0usize;

        for st in states {
            let Some(entity_id) = st.get("entity_id").and_then(|v| v.as_str()) else {
                continue;
            };
            let state = st.get("state").and_then(|v| v.as_str()).unwrap_or("unknown");
            let name = st.get("attributes").and_then(|a| a.get("friendly_name")).and_then(|v| v.as_str()).unwrap_or(entity_id);
            let item = HaEntityRef { entity_id: entity_id.to_string(), name: name.to_string(), state: state.to_string() };

            if entity_id.starts_with("assist_satellite.") {
                self.satellites.upsert_discovered(entity_id, name, state, None);
                sat_count += 1;
            } else if entity_id.starts_with("person.") {
                ha_person_pairs.push((entity_id.to_string(), name.to_string()));
                persons.push(item);
            } else if entity_id.starts_with("calendar.") {
                calendars.push(item);
            } else if entity_id.starts_with("todo.") {
                todos.push(item);
            } else if entity_id.starts_with("media_player.") {
                media_players.push(item);
            } else if entity_id.starts_with("light.") {
                lights.push(item);
            } else if entity_id.starts_with("stt.") && !is_klar_voice_stt_entity(entity_id, Some(name)) {
                stt_entities.push(item);
            }
        }
        // Sort LED rings & satellite lights first for effortless selection in Satellite cards.
        sort_ha_lights(&mut lights);
        stt_entities.sort_by(|a, b| {
            let a_cloud = a.entity_id == "stt.home_assistant_cloud";
            let b_cloud = b.entity_id == "stt.home_assistant_cloud";
            b_cloud.cmp(&a_cloud).then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });

        let added = self.people.sync_ha_persons(&ha_person_pairs);
        if added > 0 {
            info!("Synced {added} Home Assistant person(s) into Klar Voice");
        }

        {
            let mut c = self.cache.write();
            c.connected = true;
            c.ha_url = Some(base_url.to_string());
            c.persons = persons;
            c.calendars = calendars;
            c.todos = todos;
            c.media_players = media_players;
            c.lights = lights;
            c.stt_entities = stt_entities;
            c.last_error = None;
        }
        self.events.emit("ha_sync", json!({ "connected": true, "satellites": sat_count }));
        Ok(())
    }

    async fn run_websocket(&self, base_url: &str, token: &str, shutdown: &mut watch::Receiver<bool>) -> WsExit {
        let ws_url = if let Some(rest) = base_url.strip_prefix("https://") {
            format!("wss://{rest}/api/websocket")
        } else if let Some(rest) = base_url.strip_prefix("http://") {
            format!("ws://{rest}/api/websocket")
        } else {
            return WsExit::Disconnected(format!("unsupported HA URL scheme: {base_url}"));
        };

        let (mut ws, _) = match timeout(Duration::from_secs(15), connect_async(&ws_url)).await {
            Ok(Ok(pair)) => pair,
            Ok(Err(e)) => return WsExit::Disconnected(format!("WS connect failed: {e}")),
            Err(_) => return WsExit::Disconnected("WS connect timed out".to_string()),
        };
        if let Ok(Some(Ok(Message::Text(txt)))) = timeout(Duration::from_secs(10), ws.next()).await {
            debug!("HA WS hello: {txt}");
        }
        match timeout(Duration::from_secs(10), ws.send(Message::Text(json!({"type": "auth", "access_token": token}).to_string().into())))
            .await
        {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return WsExit::Disconnected(format!("WS auth send failed: {e}")),
            Err(_) => return WsExit::Disconnected("WS auth send timed out".to_string()),
        }

        match timeout(Duration::from_secs(10), ws.next()).await {
            Ok(Some(Ok(Message::Text(txt)))) => {
                let v: Value = serde_json::from_str(&txt).unwrap_or_default();
                if v.get("type").and_then(|t| t.as_str()) != Some("auth_ok") {
                    return WsExit::Disconnected(format!("HA WS auth failed: {txt}"));
                }
            }
            Ok(other) => return WsExit::Disconnected(format!("HA WS auth unexpected: {other:?}")),
            Err(_) => return WsExit::Disconnected("HA WS auth timed out".to_string()),
        }

        match timeout(
            Duration::from_secs(10),
            ws.send(Message::Text(json!({"id": 1, "type": "subscribe_events", "event_type": "state_changed"}).to_string().into())),
        )
        .await
        {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return WsExit::Disconnected(format!("WS subscribe failed: {e}")),
            Err(_) => return WsExit::Disconnected("WS subscribe timed out".to_string()),
        }

        {
            let mut c = self.cache.write();
            c.connected = true;
            c.last_error = None;
        }
        self.events.push_log("info", "ha_bridge", format!("Connected to Home Assistant WebSocket ({base_url})"));

        let mut ping_id: u64 = 2;
        let mut heartbeat = interval(Duration::from_secs(30));
        heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
        heartbeat.tick().await;
        let mut last_activity = Instant::now();

        loop {
            let next_msg = tokio::select! {
                _ = shutdown.changed() => return WsExit::Shutdown,
                _ = self.reconnect.notified() => {
                    info!("HA credentials updated — reconnecting WebSocket");
                    return WsExit::ReconnectNow;
                }
                _ = heartbeat.tick() => {
                    if last_activity.elapsed() > Duration::from_secs(75) {
                        return WsExit::Disconnected("HA WS heartbeat timeout".to_string());
                    }
                    let id = ping_id;
                    ping_id = ping_id.wrapping_add(1).max(2);
                    match timeout(Duration::from_secs(10), ws.send(Message::Text(json!({"id": id, "type": "ping"}).to_string().into()))).await {
                        Ok(Ok(())) => continue,
                        Ok(Err(e)) => return WsExit::Disconnected(format!("WS ping send failed: {e}")),
                        Err(_) => return WsExit::Disconnected("WS ping send timed out".to_string()),
                    }
                }
                m = ws.next() => m,
            };
            let Some(msg) = next_msg else {
                return WsExit::Disconnected("HA WS stream closed".to_string());
            };
            let msg = match msg {
                Ok(m) => m,
                Err(e) => return WsExit::Disconnected(format!("WS read error: {e}")),
            };
            last_activity = Instant::now();
            let Message::Text(txt) = msg else {
                if matches!(msg, Message::Close(_)) {
                    return WsExit::Disconnected("HA WS closed by peer".to_string());
                }
                continue;
            };
            let Ok(v) = serde_json::from_str::<Value>(&txt) else {
                continue;
            };
            if v.get("type").and_then(|t| t.as_str()) != Some("event") {
                continue;
            }
            let Some(data) = v.get("event").and_then(|e| e.get("data")) else {
                continue;
            };
            let Some(entity_id) = data.get("entity_id").and_then(|s| s.as_str()) else {
                continue;
            };
            let new_state_obj = data.get("new_state").filter(|v| !v.is_null());

            if entity_id.starts_with("light.") {
                let mut c = self.cache.write();
                match new_state_obj {
                    None => {
                        c.lights.retain(|l| l.entity_id != entity_id);
                    }
                    Some(ns) => {
                        let new_state = ns.get("state").and_then(|s| s.as_str()).unwrap_or("unknown");
                        let friendly = ns.get("attributes").and_then(|a| a.get("friendly_name")).and_then(|s| s.as_str());
                        if let Some(existing) = c.lights.iter_mut().find(|l| l.entity_id == entity_id) {
                            existing.state = new_state.to_string();
                            if let Some(n) = friendly.filter(|s| !s.is_empty()) {
                                existing.name = n.to_string();
                            }
                        } else {
                            c.lights.push(HaEntityRef {
                                entity_id: entity_id.to_string(),
                                name: friendly.unwrap_or(entity_id).to_string(),
                                state: new_state.to_string(),
                            });
                            sort_ha_lights(&mut c.lights);
                        }
                    }
                }
                continue;
            }
            if !entity_id.starts_with("assist_satellite.") {
                continue;
            }
            let new_state = new_state_obj.and_then(|ns| ns.get("state")).and_then(|s| s.as_str()).unwrap_or("unknown");
            let friendly = new_state_obj.and_then(|ns| ns.get("attributes")).and_then(|a| a.get("friendly_name")).and_then(|s| s.as_str());

            if let Some(tts_ms) = self.satellites.update_state(entity_id, new_state, friendly) {
                if let Some(cb) = self.on_tts_done.read().clone() {
                    cb(tts_ms);
                }
                self.events.emit("tts_done", json!({ "entity_id": entity_id, "tts_ms": tts_ms }));
            }
            self.events.emit("satellite_state", json!({ "entity_id": entity_id, "state": new_state }));
        }
    }

    pub async fn publish_speaker(
        &self,
        satellite_id: &str,
        satellite_name: &str,
        speaker: Option<&RecognizedSpeaker>,
        person: Option<&Person>,
    ) {
        let state_str = speaker.and_then(|s| s.name.as_deref()).unwrap_or("unknown");
        let attrs = json!({
            "friendly_name": "Klar Voice Speaker",
            "icon": "mdi:account-voice",
            "person_id": speaker.and_then(|s| s.id.as_deref()),
            "person_entity": person.and_then(|p| p.things.person_entity.as_deref()),
            "satellite_entity": satellite_id,
            "satellite_name": satellite_name,
            "score": speaker.and_then(|s| s.score),
            "margin": speaker.and_then(|s| s.margin),
            "method": speaker.and_then(|s| s.method.as_deref()),
            "calendar": person.and_then(|p| p.things.calendar.as_deref()),
            "todo_list": person.and_then(|p| p.things.todo_list.as_deref()),
            "playlist": person.and_then(|p| p.things.playlist.as_deref()),
        });

        self.events.emit(
            "speaker",
            json!({ "satellite_id": satellite_id, "satellite_name": satellite_name, "state": state_str, "attributes": attrs }),
        );

        let Some((base_url, token)) = self.credentials() else {
            return;
        };
        if !self.settings.get().publish_ha_sensors {
            return;
        }

        let slug = sanitize_slug(satellite_id.strip_prefix("assist_satellite.").unwrap_or(satellite_id));
        let mut sat_attrs = attrs.clone();
        if let Some(obj) = sat_attrs.as_object_mut() {
            obj.insert("friendly_name".to_string(), json!(format!("{satellite_name} Speaker")));
        }

        let global_req = self
            .http
            .post(format!("{base_url}/api/states/sensor.klar_voice_speaker"))
            .bearer_auth(&token)
            .json(&json!({ "state": state_str, "attributes": &attrs }))
            .send();

        let sat_req = self
            .http
            .post(format!("{base_url}/api/states/sensor.klar_voice_{slug}_speaker"))
            .bearer_auth(&token)
            .json(&json!({ "state": state_str, "attributes": sat_attrs }))
            .send();

        let event_req = self
            .http
            .post(format!("{base_url}/api/events/klar_voice_speaker_recognized"))
            .bearer_auth(&token)
            .json(&json!({
                "speaker": state_str,
                "satellite_id": satellite_id,
                "satellite_name": satellite_name,
                "attributes": &attrs,
            }))
            .send();

        let _ = tokio::join!(global_req, sat_req, event_req);
    }

    pub async fn trigger_satellite_enrollment_prompt(&self, satellite_id: &str, prompt: &str) -> Result<(), String> {
        let (base_url, token) = self.credentials().ok_or_else(|| "HA URL / Token not configured".to_string())?;

        let started = Instant::now();
        let ask_resp = self
            .http
            .post(format!("{base_url}/api/services/assist_satellite/ask_question?return_response"))
            .timeout(Duration::from_secs(90))
            .bearer_auth(&token)
            .json(&json!({ "entity_id": satellite_id, "question": prompt, "preannounce": false }))
            .send()
            .await;

        match ask_resp {
            Ok(resp) if resp.status().is_success() => return Ok(()),
            Ok(resp) => {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                let lower = body.to_ascii_lowercase();
                // Klar intentionally returns an empty Wyoming transcript during enrollment so HA never
                // executes the read-aloud passage as a command. HA's `ask_question` reports that as
                // "No answer received" (HTTP 500) after the satellite has already spoken and listened —
                // never fall back to `start_conversation` in that case or the prompt would play twice.
                if lower.contains("no answer received")
                    || lower.contains("stt-no-text-recognized")
                    || (status.is_server_error() && started.elapsed() >= Duration::from_secs(2))
                {
                    debug!("ask_question completed enrollment capture ({status}): {body}");
                    return Ok(());
                }
                debug!("ask_question returned {status} ({body}), falling back to start_conversation");
            }
            Err(e) => debug!("ask_question error ({e}), falling back to start_conversation"),
        }

        let resp = self
            .http
            .post(format!("{base_url}/api/services/assist_satellite/start_conversation"))
            .timeout(Duration::from_secs(90))
            .bearer_auth(&token)
            .json(&json!({ "entity_id": satellite_id, "start_message": prompt, "preannounce": false }))
            .send()
            .await
            .map_err(|e| format!("HA start_conversation error: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("HA start_conversation failed ({status}): {body}"));
        }
        Ok(())
    }

    /// Briefly flash a satellite LED ring or RGB light entity in the recognized person's Klar color
    /// using the selected visual effect (`blink`, `double_blink`, `pulse`, `breathe`, `solid`, `rainbow`),
    /// then cleanly restore the light's previous state. Runs off the hot path in a background task.
    pub async fn flash_person_led(&self, entity_id: &str, hex_color: &str, effect: &str) -> Result<(), String> {
        let entity = entity_id.trim();
        if !is_valid_light_entity(entity) || effect.eq_ignore_ascii_case("off") {
            return Ok(());
        }
        let (base_url, token) = self.credentials().ok_or_else(|| "HA URL / Token not configured".to_string())?;
        let rgb = hex_to_rgb(hex_color).unwrap_or([79, 138, 110]);

        // Serialize concurrent flashes on the same light entity so overlapping turns never snapshot
        // an in-progress flash as the "prior state" and leave the LED stuck on.
        let lock = {
            let mut map = self.led_locks.lock();
            Arc::clone(map.entry(entity.to_string()).or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))))
        };
        let _led_guard = lock.lock().await;

        // Snapshot prior state so we can restore it cleanly after the indicator effect finishes.
        let prior_resp = self
            .http
            .get(format!("{base_url}/api/states/{entity}"))
            .timeout(Duration::from_secs(3))
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| format!("HA LED state snapshot failed: {e}"))?;
        if !prior_resp.status().is_success() {
            return Err(format!("HA LED entity '{entity}' unavailable (HTTP {})", prior_resp.status()));
        }
        let prior_json: Value = prior_resp.json().await.map_err(|e| format!("HA LED state parse error: {e}"))?;
        let was_on = prior_json.get("state").and_then(Value::as_str) == Some("on");
        let prior_attrs = prior_json.get("attributes");

        let turn_on = |rgb_c: [u8; 3], bri_pct: u8, transition: f32| {
            let http = self.http.clone();
            let url = format!("{base_url}/api/services/light/turn_on");
            let tok = token.clone();
            let ent = entity.to_string();
            async move {
                let mut body = json!({
                    "entity_id": ent,
                    "rgb_color": [rgb_c[0], rgb_c[1], rgb_c[2]],
                    "brightness_pct": bri_pct,
                });
                if transition > 0.0 {
                    body["transition"] = json!(transition);
                }
                let _ = http.post(url).timeout(Duration::from_secs(3)).bearer_auth(&tok).json(&body).send().await;
            }
        };
        let turn_off = |transition: f32| {
            let http = self.http.clone();
            let url = format!("{base_url}/api/services/light/turn_off");
            let tok = token.clone();
            let ent = entity.to_string();
            async move {
                let mut body = json!({ "entity_id": ent });
                if transition > 0.0 {
                    body["transition"] = json!(transition);
                }
                let _ = http.post(url).timeout(Duration::from_secs(3)).bearer_auth(&tok).json(&body).send().await;
            }
        };

        match effect.trim().to_ascii_lowercase().as_str() {
            "blink" => {
                turn_on(rgb, 95, 0.0).await;
                sleep(Duration::from_millis(450)).await;
            }
            "double_blink" => {
                for _ in 0..2 {
                    turn_on(rgb, 100, 0.0).await;
                    sleep(Duration::from_millis(210)).await;
                    turn_off(0.0).await;
                    sleep(Duration::from_millis(160)).await;
                }
            }
            "breathe" => {
                turn_on(rgb, 25, 0.2).await;
                sleep(Duration::from_millis(220)).await;
                turn_on(rgb, 95, 0.45).await;
                sleep(Duration::from_millis(500)).await;
                turn_on(rgb, 20, 0.45).await;
                sleep(Duration::from_millis(450)).await;
            }
            "solid" => {
                turn_on(rgb, 85, 0.15).await;
                sleep(Duration::from_millis(1000)).await;
            }
            "rainbow" => {
                let palette = [rgb, [232, 108, 44], [56, 189, 248], rgb];
                for c in palette {
                    turn_on(c, 90, 0.12).await;
                    sleep(Duration::from_millis(220)).await;
                }
            }
            _ => {
                // Default "pulse"
                turn_on(rgb, 95, 0.18).await;
                sleep(Duration::from_millis(360)).await;
                turn_on(rgb, 35, 0.25).await;
                sleep(Duration::from_millis(260)).await;
            }
        }

        // Restore previous state cleanly.
        if was_on {
            let mut restore = json!({ "entity_id": entity, "transition": 0.25 });
            if let Some(a) = prior_attrs {
                if let Some(b) = a.get("brightness").and_then(Value::as_u64) {
                    restore["brightness"] = json!(b);
                }
                if let Some(c) = a.get("rgb_color").and_then(Value::as_array) {
                    restore["rgb_color"] = Value::Array(c.clone());
                } else if let Some(k) = a.get("color_temp_kelvin").and_then(Value::as_u64) {
                    restore["color_temp_kelvin"] = json!(k);
                }
            }
            let _ = self
                .http
                .post(format!("{base_url}/api/services/light/turn_on"))
                .timeout(Duration::from_secs(3))
                .bearer_auth(&token)
                .json(&restore)
                .send()
                .await;
        } else {
            turn_off(0.2).await;
        }
        Ok(())
    }
}

pub fn sort_ha_lights(lights: &mut [HaEntityRef]) {
    lights.sort_by(|a, b| {
        let is_led = |x: &HaEntityRef| {
            let id_l = x.entity_id.to_ascii_lowercase();
            let name_l = x.name.to_ascii_lowercase();
            id_l.contains("led")
                || id_l.contains("ring")
                || id_l.contains("voice")
                || id_l.contains("sat")
                || name_l.contains("led")
                || name_l.contains("ring")
        };
        is_led(b).cmp(&is_led(a)).then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
}

fn is_valid_light_entity(entity_id: &str) -> bool {
    let Some(obj) = entity_id.strip_prefix("light.") else {
        return false;
    };
    !obj.is_empty() && obj.len() <= 128 && obj.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn hex_to_rgb(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim().strip_prefix('#')?;
    if !s.is_ascii() {
        return None;
    }
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some([r, g, b])
    } else if s.len() == 3 {
        let r = u8::from_str_radix(&s[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&s[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&s[2..3], 16).ok()? * 17;
        Some([r, g, b])
    } else {
        None
    }
}

fn sanitize_slug(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "default".to_string()
    } else {
        trimmed.to_string()
    }
}
