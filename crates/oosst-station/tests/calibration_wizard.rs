//! The calibration wizard through the station (FR-CAL-007, FR-CAL-002,
//! FR-CAL-015; docs/10 §6, docs/17 §4.3). The session actor owns the
//! wizard. Without a session, the start creates a session from the
//! `quick_zero_then_free` preset. During a session, the start enters a
//! calibration phase. An accepted result is a `wizard` version that
//! applies from now. In simulator mode, only a library that is not the
//! default library stores the version.

mod common;

use common::{json_request, start, start_with_default_library, Station};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TARGET: &str = "issf_10m_air_pistol";
const RIGHT_UP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_right_up.json"
);
const WIZARD: &str = "/api/v1/calibration/wizard";
/// Scenario time of the first scripted move. The station must start the
/// wizard before it.
const MOVE_AT_S: f64 = 10.0;

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-wizard-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

async fn request(port: u16, method: &str, path: &str, body: Option<Value>) -> Value {
    let (status, body) = json_request(port, method, path, body).await;
    assert_eq!(status, 200, "{method} {path}: {body}");
    body
}

async fn wait_for(what: &str, timeout: Duration, mut check: impl AsyncFnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while !check().await {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The `cal_right_up` scenario with a camera mounted with `orientation`
/// (the truth). The moves start at [`MOVE_AT_S`], so the wizard sees the
/// still target first.
fn right_up_scenario(folder: &Path, orientation: &Value) -> String {
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(RIGHT_UP).expect("scenario")).expect("json");
    scenario["orientation"] = orientation.clone();
    let path = scenario["script"]["path"].as_array_mut().expect("path");
    let first = path[0]["t_s"].as_f64().expect("t_s");
    for point in path {
        let t_s = point["t_s"].as_f64().expect("t_s");
        point["t_s"] = json!(t_s - first + MOVE_AT_S);
    }
    scenario["duration_s"] = json!(MOVE_AT_S + 4.0);
    let file = folder.join("cal_right_up_mounted.json");
    std::fs::write(&file, scenario.to_string()).expect("scenario file");
    file.to_string_lossy().into_owned()
}

/// The phase kind of the session step that runs now.
fn current_phase_kind(session: &Value) -> Value {
    session["timer"]["kind"]["phase"].clone()
}

/// Waits for the orientation result, then accepts it.
async fn run_orientation(station: &Station, truth: &Value) -> Value {
    let port = station.port;
    let mut state = Value::Null;
    wait_for(
        "the orientation result",
        Duration::from_secs(40),
        async || {
            state = request(port, "GET", WIZARD, None).await;
            !state["wizard"]["orientation"].is_null()
        },
    )
    .await;
    let result = &state["wizard"]["orientation"];
    assert_eq!(result["proposal"], *truth, "{state}");
    assert_eq!(result["up_ok"], true, "{state}");
    assert_eq!(result["right_ok"], false, "{state}");
    request(port, "POST", &format!("{WIZARD}/accept"), None).await
}

#[tokio::test]
async fn fr_cal_007_wizard_start_without_a_session_creates_a_quick_zero_session() {
    let folder = folder("no-session");
    let station = start(&folder, &["--simulate", RIGHT_UP]).await;
    let port = station.port;

    let (status, idle) = json_request(port, "GET", WIZARD, None).await;
    assert_eq!(status, 200, "{idle}");
    assert_eq!(idle["active"], false, "{idle}");

    let started = request(port, "POST", WIZARD, Some(json!({"target_id": TARGET}))).await;
    assert_eq!(started["active"], true, "{started}");
    assert_eq!(started["wizard"]["single"], false);
    assert_eq!(started["wizard"]["current"], "orientation");
    assert_eq!(started["wizard"]["steps"].as_array().map(Vec::len), Some(6));
    assert_eq!(started["target_id"], TARGET);

    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["preset_id"], "quick_zero_then_free", "{session}");
    assert_eq!(session["status"], "running");
    assert_eq!(session["input_mode"], "camera");
    assert_eq!(started["session_id"], session["session_id"]);
    assert_eq!(current_phase_kind(&session), "calibration", "{session}");

    // The wizard state is readable, and a second start is refused.
    let state = request(port, "GET", WIZARD, None).await;
    assert_eq!(state["wizard"]["current"], "orientation", "{state}");
    assert_eq!(state["session_id"], session["session_id"]);
    let (status, body) = json_request(port, "POST", WIZARD, Some(json!({}))).await;
    assert_eq!(status, 409, "{body}");

    // Skip goes to the next step; stop ends the wizard and its phase.
    let skipped = request(port, "POST", &format!("{WIZARD}/skip"), None).await;
    assert_eq!(skipped["wizard"]["current"], "image_quality", "{skipped}");
    let (status, body) = json_request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    assert_eq!(status, 409, "{body}");
    let stopped = request(port, "DELETE", WIZARD, None).await;
    assert_eq!(stopped["active"], false, "{stopped}");
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(current_phase_kind(&session), "free", "{session}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn fr_cal_007_wizard_start_during_a_session_enters_a_calibration_phase() {
    let folder = folder("in-session");
    let station = start(&folder, &["--simulate", RIGHT_UP]).await;
    let port = station.port;
    let body = json!({"input_mode": "camera", "target_id": TARGET, "preset": "free_training"});
    let created = request(port, "POST", "/api/v1/session", Some(body)).await;
    let session_id = created["session_id"].clone();
    if created["status"] == "created" {
        let start = json!({"name": "session.start"});
        request(port, "POST", "/api/v1/session/action", Some(start)).await;
    }
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(current_phase_kind(&session), "free", "{session}");

    let started = request(port, "POST", WIZARD, Some(json!({"step": "orientation"}))).await;
    assert_eq!(started["wizard"]["single"], true, "{started}");
    assert_eq!(started["wizard"]["current"], "orientation");
    assert_eq!(started["session_id"], session_id, "the same session");
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["session_id"], session_id);
    assert_eq!(current_phase_kind(&session), "calibration", "{session}");
    assert!(
        session["phases"]
            .as_array()
            .expect("phases")
            .iter()
            .any(|phase| phase["kind"] == "calibration" && phase["shot_kind"] == "calibration"),
        "{session}"
    );

    // Stop returns to free training in the same session.
    request(port, "DELETE", WIZARD, None).await;
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["session_id"], session_id);
    assert_eq!(session["status"], "running");
    assert_eq!(current_phase_kind(&session), "free", "{session}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The calibration events of a session in the library, oldest first.
fn calibration_events(database: &Path, session_id: &str) -> Vec<(i64, String)> {
    let connection =
        rusqlite::Connection::open_with_flags(database, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .expect("library");
    let mut statement = connection
        .prepare("SELECT t_us,version_id FROM calibration_event WHERE session_id=?1 ORDER BY t_us")
        .expect("query");
    statement
        .query_map([session_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("rows")
        .collect::<Result<_, _>>()
        .expect("events")
}

#[tokio::test]
async fn fr_cal_002_wizard_orientation_step_stores_a_wizard_version_from_now() {
    let folder = folder("orientation");
    let truth = json!({"rotate": 0, "mirror_h": true, "mirror_v": false});
    let scenario = right_up_scenario(&folder, &truth);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;

    let started = request(port, "POST", WIZARD, Some(json!({"step": "orientation"}))).await;
    assert_eq!(started["storage"]["stored"], true, "{started}");
    let session_id = started["session_id"].as_str().expect("session").to_owned();
    let accepted = run_orientation(&station, &truth).await;
    assert_eq!(accepted["wizard"]["finished"], true, "{accepted}");
    let version = &accepted["version"];
    assert_eq!(version["reason"], "wizard", "{accepted}");
    assert_eq!(version["params"]["orientation"], truth);

    let current = request(
        port,
        "GET",
        &format!("/api/v1/calibration-profiles/current?target_id={TARGET}"),
        None,
    )
    .await;
    assert_eq!(current["version"]["id"], version["id"], "{current}");

    // The session records the version from the first frame that uses it,
    // not from the session start: earlier samples keep their calibration.
    let version_id = version["id"].as_str().expect("id").to_owned();
    let database = folder.join("oosst.db");
    let mut events = Vec::new();
    wait_for("the version event", Duration::from_secs(10), async || {
        events = calibration_events(&database, &session_id);
        events.iter().any(|(_, id)| *id == version_id)
    })
    .await;
    let (t_us, _) = events
        .iter()
        .find(|(_, id)| *id == version_id)
        .expect("event");
    assert!(*t_us > 0, "the version applies from now: {events:?}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn fr_cal_015_wizard_in_simulator_mode_does_not_store_to_the_default_library() {
    let folder = folder("default-library");
    let truth = json!({"rotate": 0, "mirror_h": true, "mirror_v": false});
    let scenario = right_up_scenario(&folder, &truth);
    let station = start_with_default_library(&folder, &["--simulate", &scenario]).await;
    let port = station.port;

    let started = request(port, "POST", WIZARD, Some(json!({"step": "orientation"}))).await;
    let storage = &started["storage"];
    assert_eq!(storage["stored"], false, "{started}");
    assert!(
        storage["message"]
            .as_str()
            .is_some_and(|message| message.contains("not stored")),
        "{started}"
    );
    let accepted = run_orientation(&station, &truth).await;
    // The wizard shows the result, but it stores no version.
    assert_eq!(
        accepted["wizard"]["params"]["orientation"], truth,
        "{accepted}"
    );
    assert_eq!(accepted["version"], Value::Null, "{accepted}");
    assert_eq!(accepted["storage"]["stored"], false);
    let (status, current) = json_request(
        port,
        "GET",
        &format!("/api/v1/calibration-profiles/current?target_id={TARGET}"),
        None,
    )
    .await;
    assert!(
        status == 404 || current["version"].is_null(),
        "{status} {current}"
    );
    assert!(
        folder.join("oosst/oosst.db").exists(),
        "the station uses the default library"
    );
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
