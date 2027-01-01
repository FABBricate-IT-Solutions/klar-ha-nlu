use crate::home::labels::rebuild_label_index;
use crate::home::overlay::{apply_overlay, load_overlay};
use crate::home::snapshot::{ingest, sanitize_attributes, sanitize_live_state, save_home_snapshot, HomeSnapshot, SnapshotError};
use crate::io::auth::home_writes_allowed;
use crate::io::limits::MAX_HOME_SNAPSHOT_BYTES;
use crate::io::state::AppState;
use crate::types::{EntityState, HomeGraph};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::Response;
use axum::routing::{patch, post};
use axum::{Json, Router};
use flate2::read::GzDecoder;
use std::collections::HashMap;
use std::io::Read;
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_INCREMENTAL_STATE_UPDATES: usize = 512;

pub fn routes(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/api/v2/home", post(api_home_http))
        .route("/api/v2/home/states", patch(api_home_states))
        .layer(DefaultBodyLimit::max(MAX_HOME_SNAPSHOT_BYTES))
        .layer(from_fn_with_state(state, authorize_home))
}

// Reject untrusted writers before Json buffers/deserializes a multi-megabyte body.
async fn authorize_home(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    if !home_writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(request).await)
}

#[derive(Debug, serde::Serialize)]
struct HomeAck {
    entities: usize,
    areas: usize,
    floors: usize,
    assist: Option<usize>,
}

fn decode_home_snapshot_bytes(raw: &[u8], is_gzip: bool) -> Result<HomeSnapshot, StatusCode> {
    let json_bytes: std::borrow::Cow<'_, [u8]> = if is_gzip {
        let mut decoder = GzDecoder::new(raw).take(MAX_HOME_SNAPSHOT_BYTES as u64 + 1);
        let mut out = Vec::with_capacity(raw.len().saturating_mul(4).min(MAX_HOME_SNAPSHOT_BYTES));
        decoder.read_to_end(&mut out).map_err(|_| StatusCode::BAD_REQUEST)?;
        if out.len() > MAX_HOME_SNAPSHOT_BYTES {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        std::borrow::Cow::Owned(out)
    } else {
        std::borrow::Cow::Borrowed(raw)
    };
    serde_json::from_slice::<HomeSnapshot>(&json_bytes).map_err(|err| {
        if err.is_data() {
            StatusCode::UNPROCESSABLE_ENTITY
        } else {
            StatusCode::BAD_REQUEST
        }
    })
}

async fn api_home_http(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    raw: Bytes,
) -> Result<Json<HomeAck>, StatusCode> {
    if !home_writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let content_type_ok = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("application/json"));
    if !content_type_ok {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let is_gzip = match headers.get(header::CONTENT_ENCODING).and_then(|v| v.to_str().ok()) {
        None | Some("") => false,
        Some(enc) if enc.trim().eq_ignore_ascii_case("gzip") => true,
        Some(enc) if enc.trim().eq_ignore_ascii_case("identity") => false,
        Some(_) => return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE),
    };
    let snapshot = tokio::task::spawn_blocking(move || decode_home_snapshot_bytes(&raw, is_gzip))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;
    api_home(State(state), ConnectInfo(peer), headers, Json(snapshot)).await
}

async fn api_home(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<HomeSnapshot>,
) -> Result<Json<HomeAck>, StatusCode> {
    if !home_writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let data_dir = state.data_dir.clone();
    let config_dir = state.config_dir.clone();
    let (ingested, graph) = tokio::task::spawn_blocking(move || {
        let ingested = ingest(body.clone()).map_err(|err| match err {
            SnapshotError::Caps => StatusCode::PAYLOAD_TOO_LARGE,
            SnapshotError::Schema | SnapshotError::Malformed(_) => StatusCode::BAD_REQUEST,
        })?;
        // D-17: keep the last push on disk so a restart does not drop the live home.
        if let Err(err) = save_home_snapshot(&data_dir, &body) {
            tracing::error!("home_snapshot.json nicht gespeichert: {err}");
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
        let mut graph = ingested.clone();
        apply_overlay(&mut graph, &load_overlay(&config_dir));
        if data_dir != config_dir {
            apply_overlay(&mut graph, &load_overlay(&data_dir));
        }
        rebuild_label_index(&mut graph);
        Ok((ingested, graph))
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;
    *state.live_base.lock().await = Some(Arc::new(ingested));
    let ack = HomeAck {
        entities: graph.entities.len(),
        areas: graph.areas.len(),
        floors: graph.floors.len(),
        assist: graph.assist.as_ref().map(std::collections::HashSet::len),
    };
    state.voice.stt_trainer.sync_home_vocab(&graph);
    state.voice.invalidate_asr_boost_cache();
    state.home.replace(graph).await;
    state.live_sync.store(true, Ordering::Relaxed);
    let synced_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    state.home_synced_ms.store(synced_ms, Ordering::Relaxed);
    Ok(Json(ack))
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StatePatchIn {
    updates: Vec<StateUpdateRow>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StateUpdateRow {
    entity_id: String,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    attributes: HashMap<String, serde_json::Value>,
}

#[derive(Debug, serde::Serialize)]
struct StatePatchAck {
    updated: usize,
}

/// Incremental live-state update for changed entities only. Avoids full snapshot
/// serialization, disk rewrites, and label-index rebuilds on large homes.
async fn api_home_states(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<StatePatchIn>,
) -> Result<Json<StatePatchAck>, StatusCode> {
    if !home_writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.updates.len() > MAX_INCREMENTAL_STATE_UPDATES {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    if !state.live_sync.load(Ordering::Relaxed) {
        return Err(StatusCode::CONFLICT);
    }
    let updates: Vec<(String, Option<EntityState>)> = body
        .updates
        .into_iter()
        .filter_map(|row| {
            let eid = row.entity_id.trim().to_string();
            if eid.is_empty() || eid.len() > 128 || !eid.contains('.') || eid.chars().any(char::is_control) {
                return None;
            }
            let next = sanitize_live_state(row.state).map(|s| EntityState { state: s, attributes: sanitize_attributes(row.attributes) });
            Some((eid, next))
        })
        .collect();
    let updated = state.home.patch_states(updates);
    let synced_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    state.home_synced_ms.store(synced_ms, Ordering::Relaxed);
    Ok(Json(StatePatchAck { updated }))
}

/// The pushed home with the calibration of both directories on top. The label index is built
/// again afterwards: the one from ingest does not know the aliases the overlays add.
pub(crate) fn apply_live_overlays(state: &AppState, mut graph: HomeGraph) -> HomeGraph {
    apply_overlay(&mut graph, &load_overlay(&state.config_dir));
    if state.data_dir != state.config_dir {
        apply_overlay(&mut graph, &load_overlay(&state.data_dir));
    }
    rebuild_label_index(&mut graph);
    graph
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::snapshot::HOME_SCHEMA_VERSION;
    use crate::home::test_dir::TestDir;
    use crate::home::LoadedHome;
    use crate::types::Settings;
    use serde_json::json;

    #[tokio::test]
    async fn snapshot_replaces_graph_and_enables_live_sync() {
        let scratch = TestDir::new("home-sync");
        let dir = scratch.path().to_path_buf();
        let state = AppState::new(
            LoadedHome {
                graph: HomeGraph::default(),
                settings: Settings::default(),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            None,
        );
        let body = serde_json::from_value::<HomeSnapshot>(json!({
            "schema_version": HOME_SCHEMA_VERSION,
            "entities": [{"entity_id": "light.living", "name": "Living", "area_id": "living"}],
            "areas": [{"id": "living", "name": "Wohnzimmer", "floor_id": "upper"}],
            "floors": [{"floor_id": "upper", "name": "Upper Floor", "level": 1}],
            "assist": ["light.living"]
        }))
        .expect("snapshot json");
        let ack = api_home(State(state.clone()), ConnectInfo("127.0.0.1:9".parse().unwrap()), HeaderMap::new(), Json(body))
            .await
            .expect("accepted")
            .0;
        assert_eq!(ack.entities, 1);
        assert_eq!(ack.floors, 1);
        assert!(state.live_sync.load(Ordering::Relaxed));
        let home = state.home.snapshot().await;
        assert_eq!(home.areas[0].floor_id.as_deref(), Some("upper"));
        assert!(state.data_dir.join(crate::home::snapshot::HOME_SNAPSHOT_FILE).is_file());
        let restored = crate::home::snapshot::load_home_snapshot(&state.data_dir).expect("persisted");
        assert_eq!(restored.entities.len(), 1);
    }

    #[tokio::test]
    async fn empty_snapshot_is_rejected_and_does_not_clear_home() {
        let scratch = TestDir::new("home-sync-empty");
        let dir = scratch.path().to_path_buf();
        let state = AppState::new(
            LoadedHome {
                graph: crate::home::default_home(),
                settings: Settings::default(),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            None,
        );
        let before = state.home.snapshot().await.entities.len();
        let body = serde_json::from_value::<HomeSnapshot>(json!({
            "schema_version": HOME_SCHEMA_VERSION,
            "entities": [],
            "assist": []
        }))
        .expect("snapshot json");
        let err =
            api_home(State(state.clone()), ConnectInfo("127.0.0.1:9".parse().unwrap()), HeaderMap::new(), Json(body)).await.unwrap_err();
        assert_eq!(err, StatusCode::BAD_REQUEST);
        assert_eq!(state.home.snapshot().await.entities.len(), before);
    }

    #[tokio::test]
    async fn malformed_snapshot_is_rejected() {
        let scratch = TestDir::new("home-sync-bad");
        let dir = scratch.path().to_path_buf();
        let state = AppState::new(
            LoadedHome {
                graph: HomeGraph::default(),
                settings: Settings::default(),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            None,
        );
        let body = serde_json::from_value::<HomeSnapshot>(json!({
            "schema_version": HOME_SCHEMA_VERSION,
            "entities": [{"entity_id": "not-an-id"}]
        }))
        .expect("snapshot json");
        let err = api_home(State(state), ConnectInfo("127.0.0.1:9".parse().unwrap()), HeaderMap::new(), Json(body)).await.unwrap_err();
        assert_eq!(err, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn supervisor_snapshot_without_token_is_rejected() {
        let scratch = TestDir::new("home-sync-sup");
        let dir = scratch.path().to_path_buf();
        let state = AppState::new(
            LoadedHome {
                graph: HomeGraph::default(),
                settings: Settings::default(),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            None,
        );
        let body = serde_json::from_value::<HomeSnapshot>(json!({
            "schema_version": HOME_SCHEMA_VERSION,
            "entities": [{"entity_id": "light.living", "name": "Living", "area_id": "living"}],
            "areas": [{"id": "living", "name": "Wohnzimmer"}],
            "assist": ["light.living"]
        }))
        .expect("snapshot json");
        let err = api_home(State(state), ConnectInfo("172.30.32.1:9".parse().unwrap()), HeaderMap::new(), Json(body)).await.unwrap_err();
        assert_eq!(err, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn supervisor_snapshot_with_token_is_accepted() {
        let scratch = TestDir::new("home-sync-sup-tok");
        let dir = scratch.path().to_path_buf();
        let state = AppState::new(
            LoadedHome {
                graph: HomeGraph::default(),
                settings: Settings::default(),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            Some("secret".into()),
        );
        let body = serde_json::from_value::<HomeSnapshot>(json!({
            "schema_version": HOME_SCHEMA_VERSION,
            "entities": [{"entity_id": "light.living", "name": "Living", "area_id": "living"}],
            "areas": [{"id": "living", "name": "Wohnzimmer"}],
            "assist": ["light.living"]
        }))
        .expect("snapshot json");
        let mut headers = HeaderMap::new();
        headers.insert("x-klar-token", "secret".parse().unwrap());
        let ack =
            api_home(State(state.clone()), ConnectInfo("172.30.32.1:9".parse().unwrap()), headers, Json(body)).await.expect("accepted").0;
        assert_eq!(ack.entities, 1);
        assert!(state.live_sync.load(Ordering::Relaxed));
    }

    #[tokio::test]
    async fn lan_snapshot_without_token_is_rejected() {
        let scratch = TestDir::new("home-sync-lan");
        let dir = scratch.path().to_path_buf();
        let state = AppState::new(
            LoadedHome {
                graph: HomeGraph::default(),
                settings: Settings::default(),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            None,
        );
        let body = serde_json::from_value::<HomeSnapshot>(json!({
            "schema_version": HOME_SCHEMA_VERSION,
            "entities": [{"entity_id": "light.living", "name": "Living", "area_id": "living"}]
        }))
        .expect("snapshot json");
        let err = api_home(State(state), ConnectInfo("10.0.0.8:9".parse().unwrap()), HeaderMap::new(), Json(body)).await.unwrap_err();
        assert_eq!(err, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn incremental_state_patch_updates_live_state_without_full_snapshot() {
        let scratch = TestDir::new("home-sync-patch");
        let dir = scratch.path().to_path_buf();
        let state = AppState::new(
            LoadedHome {
                graph: HomeGraph::default(),
                settings: Settings::default(),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            None,
        );
        let peer = ConnectInfo("127.0.0.1:9".parse().unwrap());
        let patch_before = serde_json::from_value::<StatePatchIn>(json!({
            "updates": [{"entity_id": "light.living", "state": "on", "attributes": {"brightness": 200}}]
        }))
        .unwrap();
        // Before initial full sync, incremental patch returns 409 so HA falls back to full POST /api/v2/home.
        let conflict = api_home_states(State(state.clone()), peer, HeaderMap::new(), Json(patch_before)).await.unwrap_err();
        assert_eq!(conflict, StatusCode::CONFLICT);

        let full = serde_json::from_value::<HomeSnapshot>(json!({
            "schema_version": HOME_SCHEMA_VERSION,
            "entities": [{"entity_id": "light.living", "name": "Living", "area_id": "living", "state": "off"}],
            "areas": [{"id": "living", "name": "Wohnzimmer"}]
        }))
        .unwrap();
        let _ = api_home(State(state.clone()), peer, HeaderMap::new(), Json(full)).await.expect("initial full sync");
        let before_ptr = state.home.snapshot().await;
        assert_eq!(before_ptr.entity_state("light.living").map(|s| s.state), Some("off".to_string()));

        let patch_after = serde_json::from_value::<StatePatchIn>(json!({
            "updates": [{"entity_id": "light.living", "state": "on", "attributes": {"brightness": 200}}]
        }))
        .unwrap();
        let ack = api_home_states(State(state.clone()), peer, HeaderMap::new(), Json(patch_after)).await.expect("patch ok").0;
        assert_eq!(ack.updated, 1);
        let after_ptr = state.home.snapshot().await;
        // Proof of zero-clone O(k) state patching: the Arc<HomeGraph> pointer must not change.
        assert!(Arc::ptr_eq(&before_ptr, &after_ptr));
        let living = after_ptr.entity_state("light.living").expect("living state");
        assert_eq!(living.state, "on");
        assert_eq!(living.attributes.get("brightness"), Some(&json!(200)));
    }
}

#[cfg(test)]
#[path = "home_sync_http_tests.rs"]
mod http_tests;
