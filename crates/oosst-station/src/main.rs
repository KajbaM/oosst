use anyhow::Context;
use axum::{extract::State, Json};
use serde::Serialize;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{broadcast, mpsc, oneshot},
    time,
};

mod about_api;
mod access;
mod advertise;
mod app_settings;
mod archive_api;
mod audio;
mod audio_api;
mod calibration_api;
mod calibration_sync;
mod camera;
mod camera_api;
mod camera_opener;
mod cli;
mod comparisons_api;
mod connections;
mod data_api;
mod dataset_io;
mod device_link;
mod device_watch;
mod diagnostics;
mod disciplines;
mod equipment_api;
mod headless;
mod history;
mod history_api;
mod history_changes;
mod hole_watch;
mod hub;
mod hub_client;
mod hub_collect;
mod hub_discovery;
mod hub_identity;
mod hub_mode;
mod hub_pairing;
mod hub_range;
mod hub_relay;
mod hub_stations_api;
mod images_api;
mod inputs;
mod json_body;
mod keep_awake;
mod library_lock;
mod locations;
mod log_file;
mod log_output;
mod logging;
mod mdns;
mod network;
mod network_api;
mod notes_api;
mod paired_clients;
mod pairing;
mod pairing_api;
mod perf;
mod permissions;
mod presets;
mod presets_api;
mod protocol;
mod ranges_api;
mod readiness_api;
#[cfg(target_os = "linux")]
mod realtime_kit;
mod recording;
mod router;
mod security;
mod sensors;
mod session_actor;
mod session_api;
mod session_shooter;
mod session_upload;
mod sessions_api;
mod settings_api;
mod settings_transfer;
mod shooters_api;
mod shot_decision;
mod sim;
mod sleep_clock;
mod sources;
mod start;
mod start_error_page;
mod station_platform;
mod stop_request;
mod stored_file;
mod target_registry;
mod targets_api;
mod task_guard;
mod thread_priority;
mod tray;
mod web_assets;
#[cfg(windows)]
mod windows_device_tree;
mod wizard_api;
mod wizard_device;
mod write_timing;
mod ws;
mod zero;

#[cfg(test)]
use router::router;
pub(crate) use session_actor::{Command, ShotView, Snapshot};

#[derive(Clone)]
struct AppState {
    history: Option<Arc<history::HistoryStore>>,
    commands: mpsc::Sender<Command>,
    events: broadcast::Sender<ServerEvent>,
    camera_settings: Arc<camera::CameraSettingsStore>,
    app_settings: Arc<app_settings::AppSettingsStore>,
    audio: Arc<audio::AudioService>,
    /// The external sensors (FR-SEN-001).
    sensors: Arc<sensors::Sensors>,
    stats: Arc<diagnostics::StationStats>,
    /// Live stream hub fed by `events` (FR-NET-002, `ws`).
    hub: hub::Hub,
    /// Open pairings and the attempt limits (FR-NET-003).
    pairing: Arc<pairing::Pairing>,
    /// The network values of the start and the mDNS state (FR-NET-004).
    network: Arc<network_api::NetworkState>,
    /// Station or hub (FR-HUB-001): the hub refuses the session and
    /// device commands and routes.
    mode: hub_mode::StationMode,
    /// The station list of the hub (FR-HUB-002). `None` in station mode:
    /// a station starts no hub task (NFR-SEC-002).
    stations: Option<Arc<hub_discovery::Discovery>>,
}

#[derive(Clone, Serialize)]
struct ServerEvent {
    #[serde(rename = "type")]
    kind: &'static str,
    ch: &'static str,
    seq: u64,
    t_us: i64,
    data: Value,
    /// The roles that receive the message (docs/17 §3.5). The hub sends a
    /// `withheld` message in its place to each other connection.
    #[serde(skip_serializing)]
    audience: access::Class,
    /// The JSON text of the data when the producer wrote it once: the
    /// `state` message (FR-NET-011, design D2 of `state-bounded-lists`).
    /// `data` is then `Null`, and a clone of the event clones a pointer.
    #[serde(skip_serializing)]
    text: Option<Arc<str>>,
    /// A binary frame of a sensor channel (docs/17 §3.5.4). The hub writes
    /// its sequence number into it. `data` is then `Null`.
    #[serde(skip_serializing)]
    frame: Option<Arc<[u8]>>,
    /// The `session_id` of the data of a `state` text, for the clock reset
    /// of the hub (FR-MOD-004). `None` for an event with `data`.
    #[serde(skip_serializing)]
    session_id: Option<Value>,
}

impl ServerEvent {
    /// The data as a `Value`: `data`, or the parsed `text` (tests).
    #[cfg(test)]
    fn value(&self) -> Value {
        self.text.as_deref().map_or_else(
            || self.data.clone(),
            |text| serde_json::from_str(text).unwrap_or(Value::Null),
        )
    }
}

/// Worker threads of the async runtime: a fixed number, not one for each
/// processor core (NFR-PERF-009, docs/15 ADR-020).
const RUNTIME_WORKERS: usize = 4;

/// The longest wait at the end for device calls that still run.
const RUNTIME_END: Duration = Duration::from_secs(2);

fn main() -> std::process::ExitCode {
    // The drop at the end writes the last lines to the log files.
    let _log = logging::init();
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            // The text comes before the page, which can wait for the user.
            eprintln!("Error: {error:?}");
            start_error_page::show(&error);
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<()> {
    // A dataset run keeps its files in a temporary folder (FR-DATA-009).
    // The folder lives longer than the runtime, so no task uses it when the
    // drop deletes it.
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let scratch = locations::is_dataset_run(&args)
        .then(locations::Scratch::new)
        .transpose()
        .context("making the temporary folder")?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(RUNTIME_WORKERS)
        .thread_name("oosst-rt")
        .enable_all()
        .build()?;
    let result = runtime.block_on(start::station_main(scratch.as_ref()));
    if scratch.is_some() {
        // Before the drop of `scratch`: a task of the runtime has the library
        // open, and Windows does not delete an open file.
        drop(runtime);
    } else {
        // The library is closed. A call of a camera driver that hangs must
        // not hold the process (NFR-REL-012).
        runtime.shutdown_timeout(RUNTIME_END);
    }
    if let Err(error) = &result {
        // The standard error output gets the error from `main`.
        if log_file::is_open() {
            tracing::error!("OOSST stops with an error: {error:#}");
        }
    }
    result
}

async fn info(State(state): State<AppState>) -> Json<Value> {
    let simulator = state.camera_settings.simulator();
    let lane = network::lane(&state.app_settings.current().station);
    Json(json!({
        "name": "OOSST",
        "version": env!("CARGO_PKG_VERSION"),
        "simulator": true,
        // `simulated` when `--simulate` replaced the real devices.
        "devices": if simulator.is_some() { "simulated" } else { "native" },
        "scenario": simulator.map(|simulator| simulator.scenario.name.clone()),
        // The system and the camera back end (NFR-PORT-001, docs/17 §4.1).
        "platform": station_platform::info(std::env::consts::OS, simulator.is_some()),
        // `station` or `hub` (FR-HUB-001, docs/17 §4.1).
        "mode": state.mode,
        // The hub reads them for a station added by address (FR-HUB-002).
        "station_id": state.network.station_id(),
        "station_name": lane.name,
        "lane_number": lane.number,
        // Another value for each run: two stations with one station id
        // give two epochs (FR-HUB-002).
        "epoch": state.hub.epoch(),
        // A hub shows a lane with a wrong clock (FR-HUB-004).
        "time_unix_ms": hub_discovery::now_unix_ms(),
    }))
}

/// The current session snapshot from the actor, for a `welcome` sent
/// before any `state` message was published (docs/17 §3.4). Bounded wait.
async fn session_snapshot_value(state: &AppState) -> Option<Value> {
    let (reply, result) = oneshot::channel();
    let answer = async {
        state.commands.send(Command::Snapshot(reply)).await.ok()?;
        result.await.ok()
    };
    let mut snapshot = time::timeout(Duration::from_millis(250), answer)
        .await
        .ok()??;
    // The same bounded form as a `state` message (FR-NET-010).
    Some(snapshot.wire_value())
}

/// The document of a built-in or a custom target (FR-SCO-001, FR-SCO-008).
fn target_data(id: &str) -> Option<std::borrow::Cow<'static, str>> {
    builtin_target(id)
        .map(std::borrow::Cow::Borrowed)
        .or_else(|| target_registry::get(id).map(|json| std::borrow::Cow::Owned(json.to_string())))
}

/// The bundled document of a built-in target.
fn builtin_target(id: &str) -> Option<&'static str> {
    match id {
        "issf_10m_air_pistol" => Some(include_str!(
            "../../../data/targets/issf_10m_air_pistol.json"
        )),
        "issf_10m_air_rifle" => Some(include_str!(
            "../../../data/targets/issf_10m_air_rifle.json"
        )),
        "issf_25m_precision_pistol" => Some(include_str!(
            "../../../data/targets/issf_25m_precision_pistol.json"
        )),
        "issf_25m_rapid_fire_pistol" => Some(include_str!(
            "../../../data/targets/issf_25m_rapid_fire_pistol.json"
        )),
        "issf_50m_rifle" => Some(include_str!("../../../data/targets/issf_50m_rifle.json")),
        _ => None,
    }
}

#[cfg(test)]
mod compatibility_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio_api::{PresetRequest, TeachRequest, ThresholdRequest},
        camera_api::{
            CameraControlRequest, CameraSelectionRequest, ScaleLockRequest, ZeroCalibrationRequest,
        },
        inputs::run_inputs,
        router::change_task,
        settings_api::TraceSettingsRequest,
    };
    use axum::{body::Body, routing::put, Router};
    use session_actor::{run_actor, NewSessionSpec};
    use std::time::Instant;

    /// NFR-REL-008: the change continues when the request ends early.
    #[tokio::test]
    async fn nfr_rel_008_a_camera_change_continues_when_the_client_leaves() {
        let (stored, mut answer) = tokio::sync::mpsc::unbounded_channel();
        let handler = move || {
            let stored = stored.clone();
            async move {
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                let _ = stored.send(());
            }
        };
        let app = Router::new()
            .route("/camera", put(handler))
            .route_layer(axum::middleware::from_fn(change_task));
        let request = axum::http::Request::put("/camera")
            .body(Body::empty())
            .expect("request");
        let change = tower::ServiceExt::oneshot(app, request);
        let left = tokio::time::timeout(std::time::Duration::from_millis(10), change).await;
        assert!(left.is_err(), "the change ended too early");
        assert_eq!(answer.recv().await, Some(()));
    }

    /// Parses `valid`, then the same body with one more field. The first
    /// parse must pass and the second must fail.
    fn refuses_extra_field<T: serde::de::DeserializeOwned>(valid: &str) {
        assert!(
            serde_json::from_str::<T>(valid).is_ok(),
            "valid body: {valid}"
        );
        let extra = format!("{},\"unknown_field\":1}}", valid.trim_end_matches('}'));
        assert!(
            serde_json::from_str::<T>(&extra).is_err(),
            "extra field: {extra}"
        );
    }

    /// NFR-SEC-003, A10: a request body with an unknown field gives 400,
    /// so the station does not ignore a misspelled field.
    #[test]
    fn nfr_sec_003_request_bodies_refuse_unknown_fields() {
        refuses_extra_field::<data_api::RestoreRequest>(r#"{"name":"a.sqlite"}"#);
        refuses_extra_field::<data_api::DeleteRequest>(r#"{"confirm":"DELETE"}"#);
        refuses_extra_field::<equipment_api::CurrentRequest>(r#"{"id":"p1"}"#);
        refuses_extra_field::<session_api::CorrectShotRequest>(r#"{"x_mm":1.0,"y_mm":2.0}"#);
        refuses_extra_field::<session_api::NewSessionRequest>(r#"{"title":"T"}"#);
        refuses_extra_field::<session_api::ActionRequest>(r#"{"name":"sim.shot"}"#);
        refuses_extra_field::<zero::ZeroRequest>(
            r#"{"change":{"kind":"set","x_mm":0.0,"y_mm":0.0}}"#,
        );
        refuses_extra_field::<ThresholdRequest>(r#"{"threshold_dbfs":-20.0}"#);
        refuses_extra_field::<PresetRequest>(r#"{"preset":"standard"}"#);
        refuses_extra_field::<TraceSettingsRequest>(r#"{"outside_hold_ms":1500}"#);
        refuses_extra_field::<audio_api::StartRequest>(r#"{"device_id":"auto"}"#);
        refuses_extra_field::<TeachRequest>(r#"{"fire_kind":"live"}"#);
        refuses_extra_field::<CameraControlRequest>(r#"{"value":1}"#);
        refuses_extra_field::<CameraSelectionRequest>(r#"{"device_id":"cam0"}"#);
        refuses_extra_field::<ScaleLockRequest>(r#"{"target_id":"t"}"#);
        refuses_extra_field::<ZeroCalibrationRequest>(
            r#"{"target_id":"t","zero_x_mm":0.0,"zero_y_mm":0.0}"#,
        );
    }

    #[tokio::test]
    async fn fr_shot_001_threshold_candidate_scores_bracketed_camera_aim() {
        let (commands, receiver) = mpsc::channel(128);
        let (events, _) = broadcast::channel(128);
        let actor = tokio::spawn(run_actor(receiver, events.clone()));
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::NewSession {
                spec: NewSessionSpec {
                    title: "Threshold integration".to_owned(),
                    target_id: "issf_10m_air_pistol".to_owned(),
                    input_mode: "camera".to_owned(),
                    ..NewSessionSpec::default()
                },
                reply,
            })
            .await
            .expect("session command");
        // Free training starts on creation (preset `start: auto`).
        result.await.expect("reply").expect("session");
        time::sleep(Duration::from_millis(350)).await;
        let at = Instant::now();
        let audio = Arc::new(audio::AudioService::new());
        audio.inject_candidate(-14.0, at);
        let state = AppState {
            sensors: Arc::default(),
            history: None,
            commands: commands.clone(),
            events,
            camera_settings: Arc::new(camera::CameraSettingsStore::with_audio_test_history(at)),
            app_settings: Arc::new(app_settings::AppSettingsStore::load_from(
                std::env::temp_dir().join(format!("oosst-test-{}.json", uuid::Uuid::now_v7())),
            )),
            audio: audio.clone(),
            stats: Arc::new(diagnostics::StationStats::new()),
            hub: hub::Hub::new(
                hub::HubConfig::default(),
                Arc::new(diagnostics::StationStats::new()),
            ),
            pairing: crate::pairing::Pairing::system(),
            network: network_api::NetworkState::local(),
            mode: hub_mode::StationMode::Station,
            stations: None,
        };
        let inputs = tokio::spawn(run_inputs(state));
        let snapshot = time::timeout(Duration::from_secs(1), async {
            loop {
                let (reply, result) = oneshot::channel();
                commands
                    .send(Command::Snapshot(reply))
                    .await
                    .expect("snapshot command");
                let snapshot = result.await.expect("snapshot");
                if !snapshot.shots.is_empty() {
                    break snapshot;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("automatic threshold shot");
        assert_eq!(snapshot.shots.len(), 1);
        assert!((snapshot.shots[0].x_mm + 0.5).abs() < 0.001);
        assert_eq!(snapshot.shots[0].score_int, 10);
        assert!(snapshot.shots[0].t_us >= 300_000);
        let (reply, result) = oneshot::channel();
        commands
            .send(Command::Action {
                name: "session.pause".to_owned(),
                args: Value::Null,
                reply,
            })
            .await
            .expect("pause command");
        result.await.expect("reply").expect("pause");
        audio.inject_candidate(-14.0, Instant::now());
        time::timeout(Duration::from_secs(1), async {
            while audio.status()["last_event"]["accepted"] != false {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("paused trigger rejected");
        inputs.abort();
        actor.abort();
        audio.stop();
    }
}
