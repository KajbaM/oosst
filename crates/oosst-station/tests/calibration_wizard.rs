//! The calibration wizard through the station (FR-CAL-007, FR-CAL-002,
//! FR-CAL-004, FR-CAL-005, FR-CAL-015; docs/10 §6, docs/17 §4.3). The session actor owns the
//! wizard. Without a session, the start creates a session from the
//! `quick_zero_then_free` preset. During a session, the start enters a
//! calibration phase. An accepted result is a `wizard` version that
//! applies from now. In simulator mode, only a library that is not the
//! default library stores the version.

mod common;

use common::{json_request, request, start, start_with_default_library, Station};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TARGET: &str = "issf_10m_air_pistol";
const RIGHT_UP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_right_up.json"
);
const SCALE_LOCK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_scale_lock.json"
);
const HORIZONTAL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_sweep_horizontal.json"
);
const VERTICAL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_sweep_vertical.json"
);
const WIZARD: &str = "/api/v1/calibration/wizard";

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-wizard-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

async fn wait_for(what: &str, timeout: Duration, mut check: impl AsyncFnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while !check().await {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The `cal_right_up` scenario with a camera mounted with `orientation`
/// (the truth). The script runs on session time (docs/19 §4.5), and the
/// wizard start creates the session, so the wizard sees the still target
/// first.
fn right_up_scenario(folder: &Path, orientation: &Value) -> String {
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(RIGHT_UP).expect("scenario")).expect("json");
    scenario["orientation"] = orientation.clone();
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
    assert_eq!(started["wizard"]["current"], "device_check");
    assert_eq!(started["wizard"]["steps"].as_array().map(Vec::len), Some(8));
    assert_eq!(started["target_id"], TARGET);

    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["preset_id"], "quick_zero_then_free", "{session}");
    assert_eq!(session["status"], "running");
    assert_eq!(session["input_mode"], "camera");
    assert_eq!(started["session_id"], session["session_id"]);
    assert_eq!(current_phase_kind(&session), "calibration", "{session}");

    // The wizard state is readable, and a second start is refused.
    let state = request(port, "GET", WIZARD, None).await;
    assert_eq!(state["wizard"]["current"], "device_check", "{state}");
    assert_eq!(state["session_id"], session["session_id"]);
    let (status, body) = json_request(port, "POST", WIZARD, Some(json!({}))).await;
    assert_eq!(status, 409, "{body}");

    // The station measures the camera (docs/13 §7.5 step 1). The simulated
    // camera delivers its rate, its light is steady, and its exposure is
    // automatic by default, which gives only advice.
    let mut check = Value::Null;
    wait_for("the device check", Duration::from_secs(20), async || {
        let state = request(port, "GET", WIZARD, None).await;
        check = state["wizard"]["device_check"].clone();
        check["passed"] == true
    })
    .await;
    assert_eq!(check["rate_ok"], true, "{check}");
    assert_eq!(check["flicker_ok"], true, "{check}");
    assert_eq!(check["exposure_manual"], false, "{check}");
    assert_eq!(check["exposure_priority_off"], true, "{check}");
    let accepted = request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    assert_eq!(accepted["wizard"]["current"], "orientation", "{accepted}");
    assert_eq!(accepted["wizard"]["steps"][0]["status"], "passed");
    assert_eq!(accepted["version"], Value::Null, "no parameter changed");

    // Skip goes to the next step; stop ends the wizard and its phase.
    let skipped = request(port, "POST", &format!("{WIZARD}/skip"), None).await;
    assert_eq!(skipped["wizard"]["current"], "image_quality", "{skipped}");
    // The image-quality step only advises: accept passes it (FR-CAL-003).
    let accepted = request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    assert_eq!(accepted["wizard"]["current"], "scale_lock", "{accepted}");
    // A step without a result refuses accept.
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

/// FR-CAL-007: the command "next phase" ends the calibration phase. The
/// wizard ends too, because it takes only calibration shots.
#[tokio::test]
async fn fr_cal_007_the_next_phase_ends_the_wizard() {
    let folder = folder("next-phase");
    let station = start(&folder, &["--simulate", RIGHT_UP]).await;
    let port = station.port;
    let body = json!({"step": "zeroing", "target_id": TARGET});
    let started = request(port, "POST", WIZARD, Some(body)).await;
    assert_eq!(started["active"], true, "{started}");
    let next = json!({"name": "session.phase.next"});
    let session = request(port, "POST", "/api/v1/session/action", Some(next)).await;
    assert_eq!(session["status"], "running", "{session}");
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(current_phase_kind(&session), "free", "{session}");
    let state = request(port, "GET", WIZARD, None).await;
    assert_eq!(state["active"], false, "{state}");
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
    // A slow start: the scenario time passes the end of the script before
    // the wizard starts. The script runs on session time, so the wizard
    // still sees the moves.
    let script_end_us = 4_000_000;
    wait_for(
        "the end of the script",
        Duration::from_secs(10),
        async || {
            let status = request(port, "GET", "/api/v1/simulator", None).await;
            status["now_us"]
                .as_i64()
                .is_some_and(|now| now > script_end_us)
        },
    )
    .await;

    let started = request(port, "POST", WIZARD, Some(json!({"step": "orientation"}))).await;
    assert_eq!(started["storage"]["stored"], true, "{started}");
    let session_id = started["session_id"].as_str().expect("session").to_owned();
    // FR-CAL-007: a zero change during the step stays after the accept.
    let zero_y = started["wizard"]["params"]["zero_mm"][1]
        .as_f64()
        .expect("zero");
    let nudge = json!({"change": {"kind": "nudge", "direction": "up", "step_mm": 0.5}, "scope": "from_now"});
    request(port, "POST", "/api/v1/session/zero", Some(nudge)).await;
    let accepted = run_orientation(&station, &truth).await;
    assert_eq!(accepted["wizard"]["finished"], true, "{accepted}");
    let version = &accepted["version"];
    assert_eq!(version["reason"], "wizard", "{accepted}");
    assert_eq!(version["params"]["orientation"], truth);
    assert!(
        near(&version["params"]["zero_mm"][1], zero_y + 0.5, 1e-9),
        "{accepted}"
    );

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
async fn fr_cal_015_nfr_inst_003_wizard_in_simulator_mode_does_not_store_to_the_default_library() {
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
            .is_some_and(|message| message.contains("default library")),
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
        folder.join(common::APP_FOLDER).join("oosst.db").exists(),
        "the station uses the default library"
    );
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn fr_cal_004_wizard_scale_lock_stores_the_scenario_scale() {
    let folder = folder("scale-lock");
    let station = start(&folder, &["--simulate", SCALE_LOCK]).await;
    let port = station.port;
    let started = request(port, "POST", WIZARD, Some(json!({"step": "scale_lock"}))).await;
    assert_eq!(started["wizard"]["current"], "scale_lock", "{started}");
    let mut state = Value::Null;
    wait_for("the scale lock", Duration::from_secs(20), async || {
        state = request(port, "GET", WIZARD, None).await;
        !state["wizard"]["scale_lock"].is_null()
    })
    .await;
    let result = &state["wizard"]["scale_lock"];
    assert!(
        result["samples"].as_u64().is_some_and(|n| n >= 100),
        "{state}"
    );
    assert!(
        result["duration_us"]
            .as_i64()
            .is_some_and(|us| us >= 1_000_000),
        "{state}"
    );
    // The scenario has 2.0 px/mm and a black diameter of 59.5 mm.
    let s_locked = result["s_locked"].as_f64().expect("s_locked");
    assert!((s_locked - 2.0).abs() < 0.02, "{state}");
    assert_eq!(result["r_ref_mm"], 29.75);
    let spread = result["spread"].as_f64().expect("spread");
    assert!(spread <= 0.02, "a steady aim is stable: {state}");
    assert_eq!(result["stable"], true);
    assert_eq!(result["warning"], Value::Null);
    // The tracker measures the radius in this step. A radius held at the
    // expected radius of the camera calibration gives an IQR of exactly 0.
    let iqr = result["iqr_r_px"].as_f64().expect("iqr");
    assert!(iqr > 0.0, "the radius is measured: {state}");

    let accepted = request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    assert_eq!(accepted["wizard"]["finished"], true, "{accepted}");
    let version = &accepted["version"];
    assert_eq!(version["reason"], "wizard", "{accepted}");
    let scale = &version["params"]["scale"];
    assert_eq!(scale["mode"], "locked", "{accepted}");
    assert_eq!(scale["s_locked"].as_f64(), Some(s_locked));
    assert_eq!(scale["r_ref_mm"], 29.75);
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The `cal_scale_lock` scenario with a gun that comes up after 2 s, and two
/// shot sounds: one while the gun is down, one after a hold.
fn trigger_scenario(folder: &Path) -> String {
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(SCALE_LOCK).expect("scenario"))
            .expect("json");
    scenario["duration_s"] = json!(8);
    scenario["shots"] = json!({"count": 2, "fire_mode": "air"});
    scenario["audio"] =
        json!({"rate": 48000, "click_db": -12, "noise_db": -60, "av_offset_ms": 0.0});
    scenario["script"] = json!({
        "path": [
            {"t_s": 0, "x_mm": 0, "y_mm": -300}, {"t_s": 2.0, "x_mm": 0, "y_mm": -300},
            {"t_s": 2.5, "x_mm": 3, "y_mm": -2}
        ],
        "shots": [{"t_s": 1.5}, {"t_s": 5.5}]
    });
    let file = folder.join("cal_scale_lock_trigger.json");
    std::fs::write(&file, scenario.to_string()).expect("scenario file");
    file.to_string_lossy().into_owned()
}

/// A dry shot accepts the scale lock and stores the version without a
/// click. A shot sound without the target in view accepts nothing.
#[tokio::test]
async fn fr_cal_017_a_trigger_accepts_the_scale_lock() {
    let folder = folder("trigger");
    let scenario = trigger_scenario(&folder);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    let started = request(port, "POST", WIZARD, Some(json!({"step": "scale_lock"}))).await;
    assert_eq!(started["trigger"], Value::Null, "{started}");
    let mut state = Value::Null;
    wait_for("the first sound", Duration::from_secs(20), async || {
        state = request(port, "GET", WIZARD, None).await;
        !state["trigger"].is_null()
    })
    .await;
    assert_eq!(state["trigger"]["outcome"], "no_target", "{state}");
    assert_eq!(state["trigger"]["step"], "scale_lock", "{state}");
    assert_eq!(state["wizard"]["finished"], false, "{state}");

    wait_for("the accepted step", Duration::from_secs(20), async || {
        state = request(port, "GET", WIZARD, None).await;
        state["trigger"]["outcome"] == "accept"
    })
    .await;
    assert_eq!(state["trigger"]["version"], "wizard", "{state}");
    assert_eq!(state["wizard"]["finished"], true, "{state}");
    let current = request(
        port,
        "GET",
        &format!("/api/v1/calibration-profiles/current?target_id={TARGET}"),
        None,
    )
    .await;
    let scale = &current["version"]["params"]["scale"];
    assert_eq!(scale["mode"], "locked", "{current}");
    assert!(near(&scale["s_locked"], 2.0, 0.02), "{current}");
    // The sounds are not shots of the session.
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["shots"], json!([]), "{session}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The scale hints of the tracker of the simulated camera.
async fn tracker_scale(port: u16) -> Value {
    let performance = request(
        port,
        "GET",
        "/api/v1/devices/cameras/oosst-sim-camera/performance",
        None,
    )
    .await;
    performance["tracker_scale"].clone()
}

/// docs/10 §4.2: the tracker takes its expected radius and its radius gate
/// from the locked scale of the current version, s_locked × R_ref. The
/// accept changes the gate from the next frame (FR-CAL-004, FR-CAL-015).
#[tokio::test]
async fn fr_cal_004_scale_lock_accept_changes_the_tracker_radius_gate() {
    let folder = folder("scale-gate");
    let station = start(&folder, &["--simulate", SCALE_LOCK]).await;
    let port = station.port;
    request(port, "POST", WIZARD, Some(json!({"step": "scale_lock"}))).await;
    // The step measures the radius: the tracker holds no radius.
    wait_for("the measured radius", Duration::from_secs(20), async || {
        let scale = tracker_scale(port).await;
        scale["radius_locked"] == false && scale["r_expected"].is_null()
    })
    .await;
    let mut state = Value::Null;
    wait_for("the scale lock", Duration::from_secs(20), async || {
        state = request(port, "GET", WIZARD, None).await;
        !state["wizard"]["scale_lock"].is_null()
    })
    .await;
    let s_locked = state["wizard"]["scale_lock"]["s_locked"]
        .as_f64()
        .expect("s_locked");
    request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    let expected = s_locked * 29.75;
    // The wizard ends the step before the handler stores the version, so
    // the tracker can use the camera calibration for a few frames first.
    let mut scale = Value::Null;
    wait_for(
        "the locked radius gate",
        Duration::from_secs(10),
        async || {
            scale = tracker_scale(port).await;
            scale["radius_locked"] == true && scale["px_per_mm"].as_f64() == Some(s_locked)
        },
    )
    .await;
    let r_expected = scale["r_expected"].as_f64().expect("r_expected");
    assert!((r_expected - expected).abs() < 1e-9, "{scale}");
    assert_eq!(scale["px_per_mm"].as_f64(), Some(s_locked), "{scale}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The horizontal sweep, then the vertical sweep: a 1 s hold at the end of
/// the horizontal sweep, a 0.5 s move to the start of the vertical sweep,
/// and a 1.5 s hold. The script runs on session time (docs/19 §4.5).
fn roll_scenario(folder: &Path) -> String {
    let read = |file: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(file).expect("scenario")).expect("json")
    };
    let (mut scenario, vertical) = (read(HORIZONTAL), read(VERTICAL));
    let end_s = scenario["duration_s"].as_f64().expect("duration");
    let path = scenario["script"]["path"].as_array_mut().expect("path");
    let last = path.last().expect("waypoint").clone();
    let next = vertical["script"]["path"].as_array().expect("path");
    path.push(json!({"t_s": end_s + 1.0, "x_mm": last["x_mm"], "y_mm": last["y_mm"]}));
    path.push(json!({"t_s": end_s + 1.5, "x_mm": next[0]["x_mm"], "y_mm": next[0]["y_mm"]}));
    for point in next {
        let t_s = point["t_s"].as_f64().expect("t_s") + end_s + 3.0;
        path.push(json!({"t_s": t_s, "x_mm": point["x_mm"], "y_mm": point["y_mm"]}));
    }
    let vertical_s = vertical["duration_s"].as_f64().expect("duration");
    scenario["duration_s"] = json!(end_s + 3.0 + vertical_s + 1.0);
    assert_eq!(
        vertical["camera"]["roll_deg"],
        scenario["camera"]["roll_deg"]
    );
    let file = folder.join("cal_sweeps.json");
    std::fs::write(&file, scenario.to_string()).expect("scenario file");
    file.to_string_lossy().into_owned()
}

#[tokio::test]
async fn fr_cal_005_at_cal_08_wizard_roll_step_through_the_station() {
    let folder = folder("roll");
    let scenario = roll_scenario(&folder);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    let started = request(port, "POST", WIZARD, Some(json!({"step": "roll"}))).await;
    assert_eq!(started["wizard"]["roll_phase"], "horizontal", "{started}");

    let mut state = Value::Null;
    wait_for("the roll result", Duration::from_secs(40), async || {
        state = request(port, "GET", WIZARD, None).await;
        !state["wizard"]["roll"]["vertical_ok"].is_null()
    })
    .await;
    assert_eq!(state["wizard"]["roll_phase"], "done", "{state}");
    let roll = &state["wizard"]["roll"];
    // AT-CAL-08: the scenario camera roll is 7°.
    let roll_deg = roll["roll_deg"].as_f64().expect("roll");
    assert!((roll_deg - 7.0).abs() <= 0.5, "{state}");
    assert_eq!(roll["vertical_ok"], true, "{state}");
    let axis = roll["vertical_axis_deg"].as_f64().expect("axis");
    assert!(90.0 - axis.abs() <= 5.0, "{state}");
    assert_eq!(roll["warning"], Value::Null);

    let accepted = request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    assert_eq!(accepted["wizard"]["finished"], true, "{accepted}");
    let version = &accepted["version"];
    assert_eq!(version["reason"], "wizard", "{accepted}");
    assert_eq!(version["params"]["roll_deg"].as_f64(), Some(roll_deg));
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

const SHOTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_shots.json"
);

/// The `cal_shots` scenario at 50 fps and 320×240 px, like the light
/// scenario of the wizard e2e tests. The simulated camera renders each
/// frame in real time. At 100 fps and 640×480 px a frame takes up to 23 ms
/// to render while the aim moves fast, so the camera skips frames. Under
/// CPU load it also skips frames during the hold. A skip is a gap longer
/// than `trace.gap_break_ms`, so G4 can reject a shot with "Need 300 ms of
/// continuous tracking before trigger" (docs/09 §5). With this scenario
/// the camera stays on time.
fn light_shots_scenario(folder: &Path) -> String {
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(SHOTS).expect("scenario")).expect("json");
    scenario["fps"] = json!(50);
    scenario["resolution"] = json!([320, 240]);
    let file = folder.join("cal_shots_light.json");
    std::fs::write(&file, scenario.to_string()).expect("scenario file");
    file.to_string_lossy().into_owned()
}

fn near(value: &Value, expected: f64, tolerance: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|actual| (actual - expected).abs() <= tolerance)
}

#[tokio::test]
async fn fr_cal_010_at_cal_06_wizard_mpi_zero_through_the_station() {
    let folder = folder("mpi-zero");
    let scenario = light_shots_scenario(&folder);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    let settings = json!({"calibration": {"mpi_shots": 3}});
    request(port, "PATCH", "/api/v1/settings/app", Some(settings)).await;
    let body = json!({"step": "zeroing", "target_id": TARGET});
    let started = request(port, "POST", WIZARD, Some(body)).await;
    let zeroing = &started["wizard"]["zeroing"];
    assert_eq!(zeroing["required"], 3, "{started}");
    let zero_old = started["wizard"]["params"]["zero_mm"].clone();
    // The step adds its result to this zero, so the zero cannot change now.
    let nudge = json!({"change": {"kind": "nudge", "direction": "up", "step_mm": 0.5}, "scope": "from_now"});
    let (status, refused) = json_request(port, "POST", "/api/v1/session/zero", Some(nudge)).await;
    assert_eq!(status, 409, "{refused}");
    let entry = json!({"target_id": TARGET, "zero_x_mm": 5.0, "zero_y_mm": 0.0});
    let path = "/api/v1/devices/cameras/oosst-sim-camera/calibration/zero";
    let (status, refused) = json_request(port, "PUT", path, Some(entry)).await;
    assert_eq!(status, 409, "{refused}");

    // The scenario fires at (1,1), (3,1) and (2,4) mm while the user aims
    // at the centre. Between the shots the aim leaves the target, so the
    // trace re-arms.
    let mut state = Value::Null;
    wait_for("the MPI zero", Duration::from_secs(30), async || {
        state = request(port, "GET", WIZARD, None).await;
        !state["wizard"]["zeroing"]["result"].is_null()
    })
    .await;
    let zeroing = &state["wizard"]["zeroing"];
    let shots = zeroing["shots"].as_array().expect("shots");
    for (shot, (x, y)) in shots.iter().zip([(1.0, 1.0), (3.0, 1.0), (2.0, 4.0)]) {
        assert!(near(&shot[0], x, 0.1) && near(&shot[1], y, 0.1), "{state}");
    }
    let result = &zeroing["result"];
    // AT-CAL-06: the zero changes by (−2, −2) mm.
    assert!(near(&result["delta_mm"][0], -2.0, 0.1), "{state}");
    assert!(near(&result["delta_mm"][1], -2.0, 0.1), "{state}");
    assert_eq!(result["large"], false);

    let accepted = request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    assert_eq!(accepted["wizard"]["finished"], true, "{accepted}");
    let version = &accepted["version"];
    assert_eq!(version["reason"], "mpi", "{accepted}");
    for axis in 0..2 {
        let expected = zero_old[axis].as_f64().expect("zero")
            + result["delta_mm"][axis].as_f64().expect("delta");
        assert!(
            near(&version["params"]["zero_mm"][axis], expected, 1e-9),
            "{accepted}"
        );
    }

    // The shots have the kind calibration and are not in the results.
    let session = request(port, "GET", "/api/v1/session", None).await;
    let shots = session["shots"].as_array().expect("shots");
    assert_eq!(shots.len(), 3, "{session}");
    assert!(shots.iter().all(|shot| shot["kind"] == "calibration"));
    let summary = &session["summary"];
    assert_eq!(summary["series"], json!([]), "{session}");
    assert!(summary["by_kind"].get("practice").is_none(), "{session}");
    let session_id = session["session_id"].as_str().expect("session id");
    let path = format!("/api/v1/history/sessions/{session_id}");
    let detail = request(port, "GET", &path, None).await;
    assert_eq!(
        detail["snapshot"]["shots"].as_array().map(Vec::len),
        Some(3)
    );
    assert_eq!(detail["analysis"]["shots"], 0, "{}", detail["analysis"]);

    // docs/10 §8: a nudge starts from the MPI zero of the wizard version,
    // also in simulator mode, and keeps its scale.
    let nudge = json!({"change": {"kind": "nudge", "direction": "up", "step_mm": 0.5}, "scope": "from_now"});
    request(port, "POST", "/api/v1/session/zero", Some(nudge)).await;
    let path = format!("/api/v1/calibration-profiles/current?target_id={TARGET}");
    let current = request(port, "GET", &path, None).await;
    let nudged = &current["version"]["params"];
    assert_eq!(current["version"]["reason"], "nudge", "{current}");
    assert_eq!(nudged["zero_mm"][0], version["params"]["zero_mm"][0]);
    let zero_y = version["params"]["zero_mm"][1].as_f64().expect("zero");
    assert!(near(&nudged["zero_mm"][1], zero_y + 0.5, 1e-9), "{current}");
    assert_eq!(nudged["scale"], version["params"]["scale"]);
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// `scenario` with a camera that has no calibration, as on a new station.
fn new_station_scenario(folder: &Path, scenario: &str) -> String {
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(scenario).expect("scenario")).expect("json");
    scenario["camera"]["calibrated"] = json!(false);
    let file = folder.join("new_station.json");
    std::fs::write(&file, scenario.to_string()).expect("scenario file");
    file.to_string_lossy().into_owned()
}

/// Waits for the orientation result of an upright camera, then accepts it.
async fn accept_upright(station: &Station, truth: &Value) -> Value {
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
    assert_eq!(
        state["wizard"]["orientation"]["proposal"], *truth,
        "{state}"
    );
    request(port, "POST", &format!("{WIZARD}/accept"), None).await
}

/// FR-CAL-007 "New station": the chained wizard starts without a scale of
/// the camera, measures it, and the session then has aim points.
#[tokio::test]
async fn fr_cal_007_the_wizard_calibrates_a_new_station() {
    let folder = folder("new-station");
    let scenario = new_station_scenario(&folder, RIGHT_UP);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;

    // A normal camera session still needs a scale.
    let new = json!({"title": "no scale", "input_mode": "camera", "target_id": TARGET});
    let (status, body) = json_request(port, "POST", "/api/v1/session", Some(new)).await;
    assert_eq!(status, 409, "{body}");
    // A step that needs aim points does not start alone.
    let (status, body) = json_request(port, "POST", WIZARD, Some(json!({"step": "zeroing"}))).await;
    assert_eq!(status, 409, "{body}");
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["status"], "idle", "no session stays: {session}");

    let started = request(port, "POST", WIZARD, Some(json!({"target_id": TARGET}))).await;
    assert_eq!(started["wizard"]["scale_missing"], true, "{started}");
    let skipped = request(port, "POST", &format!("{WIZARD}/skip"), None).await;
    assert_eq!(skipped["wizard"]["current"], "orientation", "{skipped}");
    // The orientation needs only the raw pixels.
    let truth = json!({"rotate": 0, "mirror_h": false, "mirror_v": false});
    let accepted = accept_upright(&station, &truth).await;
    assert_eq!(accepted["wizard"]["current"], "image_quality", "{accepted}");
    request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    let (status, body) = json_request(port, "POST", &format!("{WIZARD}/skip"), None).await;
    assert_eq!(status, 409, "the scale lock is necessary: {body}");
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["status"], "running", "{session}");

    let mut state = Value::Null;
    wait_for("the scale lock", Duration::from_secs(20), async || {
        state = request(port, "GET", WIZARD, None).await;
        !state["wizard"]["scale_lock"].is_null()
    })
    .await;
    let accepted = request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    assert_eq!(accepted["wizard"]["scale_missing"], false, "{accepted}");
    assert_eq!(accepted["version"]["reason"], "wizard", "{accepted}");
    let scale = accepted["version"]["params"]["scale"]["s_locked"].as_f64();
    assert!(scale.is_some_and(|s| (s - 1.7).abs() < 0.02), "{accepted}");
    // The camera has a calibration now: the tracker uses its radius.
    wait_for("the tracker scale", Duration::from_secs(10), async || {
        let hints = tracker_scale(port).await;
        hints["px_per_mm"]
            .as_f64()
            .is_some_and(|s| (s - 1.7).abs() < 0.02)
    })
    .await;
    // The session continues after the wizard.
    let stopped = request(port, "DELETE", WIZARD, None).await;
    assert_eq!(stopped["active"], false, "{stopped}");
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["status"], "running", "{session}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// FR-CAL-007 "New station": a wizard that stops before the first scale lock
/// leaves no session, because the session would have no aim points.
#[tokio::test]
async fn fr_cal_007_a_stop_without_a_scale_discards_the_session() {
    let folder = folder("new-station-stop");
    let scenario = new_station_scenario(&folder, SCALE_LOCK);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    let started = request(port, "POST", WIZARD, Some(json!({}))).await;
    assert_eq!(started["wizard"]["current"], "device_check", "{started}");
    request(port, "DELETE", WIZARD, None).await;
    let session = request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["status"], "discarded", "{session}");
    let stored = request(port, "GET", "/api/v1/history/sessions", None).await;
    assert_eq!(stored.as_array().map(Vec::len), Some(0), "{stored}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
