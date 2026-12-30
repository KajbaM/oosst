//! `GET /api/v1/diagnostics`: one cheap snapshot of station health
//! (docs/14 §11, FR-SET-010 partial). Every value comes from atomics, short
//! read locks or one bounded actor request, so building it never blocks the
//! session actor, the capture/vision threads or the audio callback (A4), and
//! every drop/reject counter the station keeps is visible in one place (A10).

use crate::{access::Role, AppState, Command};
use axum::{extract::State, Extension, Json};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{mpsc, oneshot};

/// Diagnostics document schema id (A12).
pub const SCHEMA: &str = "oosst.diagnostics.v1";

/// How long the endpoint waits for the session actor before reporting it as
/// unavailable instead of hanging.
const ACTOR_TIMEOUT: Duration = Duration::from_millis(250);

/// Process-wide counters owned by the web layer.
pub struct StationStats {
    started: Instant,
    ws_connected: AtomicU64,
    ws_connections_total: AtomicU64,
    ws_events_sent: AtomicU64,
    ws_lag_occurrences: AtomicU64,
    ws_lagged_events: AtomicU64,
    ws_client_frames_rejected: AtomicU64,
    rejected_host: AtomicU64,
    rejected_origin: AtomicU64,
    rejected_role: AtomicU64,
    rejected_hub_mode: AtomicU64,
    /// Owner claims of a `--headless` station, and the refused claims.
    owner_claims: AtomicU64,
    owner_claims_refused: AtomicU64,
    rejected_hub_address: AtomicU64,
    /// Connections above a limit (NFR-REL-016).
    refused_connections: AtomicU64,
    /// Background tasks that started again after a defect (NFR-REL-021).
    pub(crate) task_restarts: AtomicU64,
    /// The first-start file of a `--headless` station (NFR-INST-010).
    first_boot: Option<crate::headless::FirstBoot>,
}

impl StationStats {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            ws_connected: AtomicU64::new(0),
            ws_connections_total: AtomicU64::new(0),
            ws_events_sent: AtomicU64::new(0),
            ws_lag_occurrences: AtomicU64::new(0),
            ws_lagged_events: AtomicU64::new(0),
            ws_client_frames_rejected: AtomicU64::new(0),
            rejected_host: AtomicU64::new(0),
            rejected_origin: AtomicU64::new(0),
            rejected_role: AtomicU64::new(0),
            rejected_hub_mode: AtomicU64::new(0),
            owner_claims: AtomicU64::new(0),
            owner_claims_refused: AtomicU64::new(0),
            rejected_hub_address: AtomicU64::new(0),
            refused_connections: AtomicU64::new(0),
            task_restarts: AtomicU64::new(0),
            first_boot: None,
        }
    }

    /// The counters of a station with the result of its first-start file.
    pub fn with_first_boot(first_boot: Option<crate::headless::FirstBoot>) -> Self {
        Self {
            first_boot,
            ..Self::new()
        }
    }

    /// Counts a WebSocket client for as long as the guard lives.
    pub fn client(self: &Arc<Self>) -> ClientGuard {
        self.ws_connected.fetch_add(1, Ordering::Relaxed);
        self.ws_connections_total.fetch_add(1, Ordering::Relaxed);
        ClientGuard(Arc::clone(self))
    }

    pub fn event_sent(&self) {
        self.ws_events_sent.fetch_add(1, Ordering::Relaxed);
    }

    /// A slow client's bounded queue overflowed and `count` of its oldest
    /// events were dropped (it receives an explicit `gap`, A6).
    pub fn lagged(&self, count: u64) {
        self.ws_lag_occurrences.fetch_add(1, Ordering::Relaxed);
        self.ws_lagged_events.fetch_add(count, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn diagnostic_lagged_events(&self) -> u64 {
        self.ws_lagged_events.load(Ordering::Relaxed)
    }

    /// A client binary frame was refused (reserved sensor code, A10).
    pub fn client_frame_rejected(&self) {
        self.ws_client_frames_rejected
            .fetch_add(1, Ordering::Relaxed);
    }

    /// A request failed the Origin/Host checks (FR-NET-009, A10).
    pub fn security_rejected(&self, rejection: crate::security::Rejection) {
        match rejection {
            crate::security::Rejection::Host => &self.rejected_host,
            crate::security::Rejection::Origin => &self.rejected_origin,
        }
        .fetch_add(1, Ordering::Relaxed);
    }

    /// The permission table refused a request or a command (FR-NET-003,
    /// A10).
    pub fn role_refused(&self) {
        self.rejected_role.fetch_add(1, Ordering::Relaxed);
    }

    /// The hub refused a session or device request or command (FR-HUB-001,
    /// A10).
    pub fn hub_mode_refused(&self) {
        self.rejected_hub_mode.fetch_add(1, Ordering::Relaxed);
    }

    /// A LAN client claimed the role `owner` (FR-NET-003, A10).
    pub fn owner_claimed(&self) {
        self.owner_claims.fetch_add(1, Ordering::Relaxed);
    }

    /// The station refused an owner claim (FR-NET-003, A10).
    pub fn owner_claim_refused(&self) {
        self.owner_claims_refused.fetch_add(1, Ordering::Relaxed);
    }

    /// The hub refused a station address that is not loopback, private
    /// or link-local (FR-HUB-002, ADR-023, A10).
    pub fn hub_address_refused(&self) {
        self.rejected_hub_address.fetch_add(1, Ordering::Relaxed);
    }

    /// The station closed a connection above a limit (NFR-REL-016, A10).
    pub fn connection_refused(&self) {
        self.refused_connections.fetch_add(1, Ordering::Relaxed);
    }
}

pub struct ClientGuard(Arc<StationStats>);

impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.0.ws_connected.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Session-actor counters, answered by the actor itself (A5).
#[derive(Clone, Debug, Default, Serialize)]
pub struct ActorDiagnostics {
    pub session_id: Option<String>,
    pub status: String,
    pub input_mode: String,
    pub elapsed_us: i64,
    pub shots: usize,
    /// Trace points buffered for the next history flush.
    pub trace_points_pending: usize,
    pub recording: bool,
    /// Aim events published in this session (the aim sequence number).
    pub aim_events: u64,
    /// Camera samples that reached the actor, valid or rejected.
    pub camera_samples: u64,
    /// Camera samples without an aim point, by reason (FR-TRK-001, A10).
    pub camera_rejected: BTreeMap<&'static str, u64>,
    pub shot_events: u64,
    pub state_events: u64,
    /// Events forwarded to the WebSocket broadcast since start.
    pub events_broadcast: u64,
    /// Events lost inside the actor's own staging queue (should stay 0).
    pub internal_lagged_events: u64,
    /// Frame time to `aim` emission over the last 5 s of camera samples
    /// (`lat_capture_ms`, NFR-LAT-001); `None` without camera samples.
    pub aim_latency_ms: Option<crate::perf::Latency>,
    /// The stages of the aim latency over the last 5 s (NFR-REL-002,
    /// `shot-work-flat` design D1); `None` without staged camera samples.
    pub aim_latency_stages_ms: Option<crate::perf::LatencyStages>,
    /// Failed computations of live metrics from the stored session
    /// (FR-MET-002, A10).
    pub metrics_job_failures: u64,
    /// The time that the actor waited for History commits: the last wait,
    /// the largest wait of the last 5 s and since start (NFR-REL-002,
    /// `history-write-timing`).
    pub history_wait_us: crate::write_timing::WindowMaxReport,
    /// The write outbox (NFR-LAT-001, `history-write-outbox`).
    pub history_outbox: OutboxDiagnostics,
}

/// The state of the write outbox of the session actor (docs/17 §4).
#[derive(Clone, Debug, Default, Serialize)]
pub struct OutboxDiagnostics {
    /// Time since the start of the write in progress; `None` without one.
    pub in_flight_us: Option<u64>,
    /// Messages that wait for a commit.
    pub held_messages: usize,
    /// Commands that wait for the end of the write in progress.
    pub waiting_commands: usize,
    /// How often a slow write stopped the input of the actor since start.
    pub limit_count: u64,
}

/// Camera sample counters of the session actor (FR-TRK-001, A10).
#[derive(Clone, Debug, Default)]
pub struct CameraSampleCounts {
    pub samples: u64,
    /// Samples without an aim point, by reason. A sample that failed
    /// several gates counts once for each gate.
    pub rejected: BTreeMap<&'static str, u64>,
}

impl CameraSampleCounts {
    /// Counts one camera sample. `aimed` is false when the sample has no
    /// calibrated aim point.
    pub fn count(&mut self, sample: &oosst_core::vision::AimSample, aimed: bool) {
        use oosst_core::vision::flags;
        self.samples += 1;
        if aimed {
            return;
        }
        let reasons = [
            (flags::REJ_CONFIDENCE, "confidence"),
            (flags::REJ_RADIUS, "radius"),
            (flags::REJ_JUMP, "jump"),
            (flags::REJ_NO_CANDIDATE, "no_candidate"),
            (flags::SPIKE, "spike"),
        ];
        let mut counted = false;
        for (bit, reason) in reasons {
            if sample.flags & bit != 0 {
                *self.rejected.entry(reason).or_default() += 1;
                counted = true;
            }
        }
        if !counted {
            // A valid sample that does not match the calibration.
            *self.rejected.entry("uncalibrated").or_default() += 1;
        }
    }
}

pub(crate) async fn actor_snapshot(
    commands: &mpsc::Sender<Command>,
) -> Result<ActorDiagnostics, String> {
    let (reply, result) = oneshot::channel();
    commands
        .try_send(Command::Diagnostics(reply))
        .map_err(|error| format!("session actor queue: {error}"))?;
    tokio::time::timeout(ACTOR_TIMEOUT, result)
        .await
        .map_err(|_| "session actor did not answer within 250 ms".to_owned())?
        .map_err(|_| "session actor stopped".to_owned())
}

pub async fn diagnostics(
    State(state): State<AppState>,
    role: Option<Extension<Role>>,
) -> Json<Value> {
    let actor = actor_snapshot(&state.commands).await;
    let mut doc = build(&state, actor);
    if role.map(|Extension(role)| role) != Some(Role::Owner) {
        hide_client_identity(&mut doc);
    }
    Json(doc)
}

/// Sets `client_id` and `client_name` of each socket to null (docs/17
/// §2, FR-NET-003). Only the owner sees who is connected. A coach or a
/// viewer still sees the counters and the `client.perf` values.
fn hide_client_identity(doc: &mut Value) {
    let Some(clients) = doc
        .pointer_mut("/stream/hub/clients")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for client in clients {
        client["client_id"] = Value::Null;
        client["client_name"] = Value::Null;
    }
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Origin/Host (FR-NET-009), role (FR-NET-003), hub mode (FR-HUB-001)
/// and hub address (FR-HUB-002) rejection counters (A10).
pub fn build_security(stats: &StationStats) -> Value {
    json!({
        "rejected_host": stats.rejected_host.load(Ordering::Relaxed),
        "rejected_origin": stats.rejected_origin.load(Ordering::Relaxed),
        "rejected_role": stats.rejected_role.load(Ordering::Relaxed),
        "rejected_hub_mode": stats.rejected_hub_mode.load(Ordering::Relaxed),
        "owner_claims": stats.owner_claims.load(Ordering::Relaxed),
        "owner_claims_refused": stats.owner_claims_refused.load(Ordering::Relaxed),
        "rejected_hub_address": stats.rejected_hub_address.load(Ordering::Relaxed),
        "refused_connections": stats.refused_connections.load(Ordering::Relaxed),
    })
}

/// Assembles the diagnostics document from cheap snapshots.
pub fn build(state: &AppState, actor: Result<ActorDiagnostics, String>) -> Value {
    let stats = &state.stats;
    let session = match &actor {
        Ok(actor) => {
            let mut value = json!(actor);
            value["available"] = json!(true);
            value
        }
        Err(error) => json!({"available": false, "error": error}),
    };
    let camera_id = state.camera_settings.snapshot().selected_device_id;
    let performance = camera_id
        .as_deref()
        .and_then(|id| state.camera_settings.performance_for(id));
    let history = state.history.as_ref().map_or_else(
        || json!({"available": false}),
        |history| history.diagnostics(),
    );
    json!({
        "schema": SCHEMA,
        "generated_unix_ms": unix_ms(),
        "station": {
            "version": env!("CARGO_PKG_VERSION"),
            "core_version": oosst_core::VERSION,
            "build_profile": if cfg!(debug_assertions) { "debug" } else { "release" },
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "uptime_s": stats.started.elapsed().as_secs_f64(),
            // The worker threads of the async runtime (NFR-PERF-009).
            "runtime_workers": tokio::runtime::Handle::try_current()
                .ok()
                .map(|runtime| runtime.metrics().num_workers()),
            // Background tasks that started again after a defect
            // (NFR-REL-021).
            "task_restarts": stats.task_restarts.load(Ordering::Relaxed),
            // The active log level (`station.log_level`, FR-SET-010).
            "log_level": crate::logging::current().map(|level| level.to_string().to_lowercase()),
            // The log files (FR-DATA-010).
            "log": crate::log_file::diagnostics(),
            // Device groups on Linux (NFR-INST-005); null elsewhere.
            "permissions": crate::permissions::linux(),
            // The first-start file (NFR-INST-010); null without
            // `--headless`.
            "first_boot": stats.first_boot,
        },
        "session": session,
        "stream": {
            "clients_connected": stats.ws_connected.load(Ordering::Relaxed),
            "connections_total": stats.ws_connections_total.load(Ordering::Relaxed),
            "subscribers": state.events.receiver_count(),
            "events_sent": stats.ws_events_sent.load(Ordering::Relaxed),
            "lag_occurrences": stats.ws_lag_occurrences.load(Ordering::Relaxed),
            "lagged_events": stats.ws_lagged_events.load(Ordering::Relaxed),
            "client_frames_rejected": stats.ws_client_frames_rejected.load(Ordering::Relaxed),
            "events_broadcast": actor.as_ref().ok().map(|actor| actor.events_broadcast),
            "hub": state.hub.diagnostics(),
        },
        "security": build_security(stats),
        "camera": {
            "selected_device_id": camera_id,
            "performance": performance,
            "link": state.camera_settings.link.snapshot(),
        },
        "audio": state.audio.status(),
        // The simulated devices of `--simulate`, or null (FR-CAP-011).
        "simulator": state
            .camera_settings
            .simulator()
            .map(|simulator| simulator.status_json()),
        // The external sensors, or null while they are off (FR-SEN-006).
        "sensors": crate::sensors::diagnostics(&state.sensors),
        "history": history,
        "settings": {
            "app_load_error": state.app_settings.load_error(),
            "camera_load_error": state.camera_settings.load_error(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_actor::{run_actor_with_history, NewSessionSpec};
    use crate::{app_settings, audio, camera, history};
    use tokio::sync::broadcast;

    #[tokio::test]
    async fn fr_set_010_diagnostics_document_aggregates_station_state() {
        let id = uuid::Uuid::now_v7();
        let path = std::env::temp_dir().join(format!("oosst-diagnostics-{id}.db"));
        let (store, writer) = history::HistoryStore::open(path.clone()).expect("history");
        let (commands, receiver) = mpsc::channel(16);
        let (events, _) = broadcast::channel(16);
        let actor = tokio::spawn(run_actor_with_history(
            receiver,
            events.clone(),
            Some(writer),
        ));
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::NewSession {
                spec: NewSessionSpec {
                    title: "Diagnostics".into(),
                    target_id: crate::session_api::default_target(),
                    input_mode: "simulator".into(),
                    // A match preset stays CREATED until Start.
                    preset_id: Some("issf_10m_ap_qualification".into()),
                    ..NewSessionSpec::default()
                },
                reply,
            })
            .await
            .expect("new session");
        result.await.expect("reply").expect("session");
        let stats = Arc::new(StationStats::new());
        let state = AppState {
            sensors: Arc::default(),
            hub: crate::hub::Hub::new(crate::hub::HubConfig::default(), Arc::clone(&stats)),
            pairing: crate::pairing::Pairing::system(),
            network: crate::network_api::NetworkState::local(),
            mode: crate::hub_mode::StationMode::Station,
            stations: None,
            history: Some(Arc::clone(&store)),
            commands: commands.clone(),
            events,
            camera_settings: Arc::new(camera::CameraSettingsStore::with_audio_test_history(
                Instant::now(),
            )),
            app_settings: Arc::new(app_settings::AppSettingsStore::load_from(
                std::env::temp_dir().join(format!("oosst-diagnostics-{id}.json")),
            )),
            audio: Arc::new(audio::AudioService::new()),
            stats,
        };
        let client = state.stats.client();
        state.stats.event_sent();
        state.stats.lagged(7);

        // The endpoint waits ACTOR_TIMEOUT (250 ms) for the actor. The other
        // unit tests run at the same time, and on a busy CI runner the actor
        // can answer later (Windows CI, 2026-12-04, run 47408009531). This
        // test checks the content of the document, so it asks again until
        // the actor answers. The end of this test checks the timeout case.
        let deadline = Instant::now() + Duration::from_secs(10);
        let doc = loop {
            let Json(doc) = diagnostics(State(state.clone()), Some(Extension(Role::Owner))).await;
            if doc["session"]["available"] == true || Instant::now() >= deadline {
                break doc;
            }
        };
        assert_eq!(doc["schema"], SCHEMA);
        assert_eq!(doc["station"]["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(doc["station"]["core_version"], oosst_core::VERSION);
        assert!(doc["station"]["build_profile"].is_string());
        assert_eq!(doc["station"]["os"], std::env::consts::OS);
        assert!(doc["station"]["uptime_s"].as_f64().expect("uptime") >= 0.0);
        assert_eq!(doc["session"]["available"], true);
        assert_eq!(doc["session"]["status"], "created");
        assert_eq!(doc["session"]["shots"], 0);
        assert_eq!(doc["session"]["recording"], true);
        for key in [
            "aim_events",
            "trace_points_pending",
            "internal_lagged_events",
        ] {
            assert!(doc["session"][key].is_u64(), "session.{key}");
        }
        assert_eq!(doc["stream"]["clients_connected"], 1);
        assert_eq!(doc["stream"]["events_sent"], 1);
        assert_eq!(doc["stream"]["lag_occurrences"], 1);
        assert_eq!(doc["stream"]["lagged_events"], 7);
        assert!(doc["stream"]["events_broadcast"].is_u64());
        assert_eq!(doc["stream"]["hub"]["epoch"], state.hub.epoch());
        assert!(doc["stream"]["hub"]["clients"].is_array());
        assert_eq!(doc["security"]["rejected_host"], 0);
        assert_eq!(doc["security"]["rejected_origin"], 0);
        assert_eq!(doc["security"]["rejected_role"], 0);
        assert_eq!(
            doc["camera"]["selected_device_id"],
            "synthetic-audio-camera"
        );
        assert!(doc["camera"]["performance"]["pipeline_drops"].is_u64());
        assert_eq!(doc["audio"]["running"], false);
        assert_eq!(doc["history"]["available"], true);
        assert_eq!(doc["history"]["path"], path.display().to_string());
        assert!(doc["history"]["size_bytes"].as_u64().expect("db size") > 0);
        assert!(doc["history"]["commits"].as_u64().expect("commits") >= 1);
        assert_eq!(doc["history"]["errors"], 0);
        assert_eq!(doc["history"]["queued"], 0);
        assert!(doc["history"]["last_commit_unix_ms"].is_u64());
        assert!(doc["settings"]["app_load_error"].is_null());
        assert!(doc["settings"]["camera_load_error"].is_null());

        drop(client);
        actor.abort();
        let _ = actor.await;
        // A stopped actor is reported, not waited for.
        let Json(doc) = diagnostics(State(state.clone()), Some(Extension(Role::Owner))).await;
        assert_eq!(doc["stream"]["clients_connected"], 0);
        assert_eq!(doc["stream"]["connections_total"], 1);
        assert_eq!(doc["session"]["available"], false);
        assert!(doc["session"]["error"].is_string());
        assert!(doc["stream"]["events_broadcast"].is_null());
        drop(state);
        drop(store);
        let _ = std::fs::remove_file(&path);
    }
}
