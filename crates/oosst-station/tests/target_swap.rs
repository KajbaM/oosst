//! The target-swap break through the station (FR-MOD-008, docs/12 §3.4,
//! design decision 7 of the change `m7-modes-presets`). At the break the
//! session actor loads the calibration profile for the equipment and the
//! new target, and creates an empty profile when none exists. A camera
//! session can re-lock the scale with the wizard step `scale_lock` inside
//! the break. Confirm needs a scale for the new target. `timer.skip`
//! always continues, and without a scale it writes a counted warning.

mod common;

use common::{json_request, start, Station};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const AIR_PISTOL: &str = "issf_10m_air_pistol";
const AIR_RIFLE: &str = "issf_10m_air_rifle";
const RAPID_FIRE: &str = "issf_25m_rapid_fire_pistol";
const BASIC: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);
const SCALE_LOCK: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_scale_lock.json"
);
const WIZARD: &str = "/api/v1/calibration/wizard";
const SESSION: &str = "/api/v1/session";
const ACTION: &str = "/api/v1/session/action";

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-swap-{name}-{}", std::process::id()));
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

/// A free phase with a manual end on `target_id` (`None` = the session
/// target).
fn free_phase(label: &str, target_id: Option<&str>) -> Value {
    let mut phase = json!({
        "kind": "free",
        "label": label,
        "shot_kind": "practice",
        "duration_s": null,
        "max_shots": null,
        "series_size": 10,
        "accept_shots": true,
        "windows": null,
        "end_when": ["manual"],
        "out_of_window_policy": "flag",
        "signals": []
    });
    if let Some(target_id) = target_id {
        phase["target_id"] = json!(target_id);
    }
    phase
}

/// Imports a preset with two free phases on `first` and `second`, so the
/// session has a target swap between them. Returns the preset id.
async fn swap_preset(port: u16, first: Option<&str>, second: &str) -> String {
    let preset = json!({
        "schema": "oosst.preset.v1",
        "id": "swap_copy",
        "name": "Target swap",
        "discipline": "*",
        "scoring_totals": "decimal",
        "start": "auto",
        "pause_stops_timer": true,
        "auto_end": true,
        "phases": [free_phase("First target", first), free_phase("Second target", Some(second))]
    });
    let (status, body) = json_request(port, "POST", "/api/v1/presets/import", Some(preset)).await;
    assert_eq!(status, 201, "{body}");
    body["id"].as_str().expect("preset id").to_owned()
}

/// Creates a running session of `preset` on `target_id`.
async fn start_session(port: u16, input_mode: &str, target_id: &str, preset: &str) -> Value {
    let body = json!({
        "title": "Target swap",
        "input_mode": input_mode,
        "target_id": target_id,
        "preset": preset,
    });
    let session = request(port, "POST", SESSION, Some(body)).await;
    assert_eq!(session["status"], "running", "{session}");
    session
}

/// Ends the first phase with `session.phase.next`. Returns the session in
/// the target-swap break.
async fn enter_swap(port: u16) -> Value {
    request(
        port,
        "POST",
        ACTION,
        Some(json!({"name": "session.phase.next"})),
    )
    .await;
    let session = request(port, "GET", SESSION, None).await;
    assert_eq!(session["timer"]["kind"], "target_swap", "{session}");
    session
}

async fn profiles(port: u16, target_id: &str) -> Vec<Value> {
    let path = format!("/api/v1/calibration-profiles?target_id={target_id}");
    let body = request(port, "GET", &path, None).await;
    body["profiles"].as_array().cloned().unwrap_or_default()
}

/// The `cal_scale_lock` scenario at 50 fps and 320×240 px. The simulated
/// camera renders each frame in real time, and at 100 fps and 640×480 px
/// it skips frames under CPU load. With this scenario the camera stays on
/// time (see `light_shots_scenario` in `calibration_wizard.rs`).
fn light_scale_lock_scenario(folder: &Path) -> String {
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(SCALE_LOCK).expect("scenario"))
            .expect("json");
    scenario["fps"] = json!(50);
    scenario["resolution"] = json!([320, 240]);
    let file = folder.join("cal_scale_lock_light.json");
    std::fs::write(&file, scenario.to_string()).expect("scenario file");
    file.to_string_lossy().into_owned()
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

fn stop(station: Station, folder: &Path) {
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn fr_mod_008_swap_loads_the_profile_of_the_new_target() {
    let folder = folder("profile");
    let station = start(&folder, &["--simulate", BASIC]).await;
    let port = station.port;
    let preset = swap_preset(port, None, RAPID_FIRE).await;
    let session = start_session(port, "simulator", AIR_PISTOL, &preset).await;
    let equipment_id = session["equipment_id"].clone();
    assert!(equipment_id.is_string(), "a current equipment: {session}");
    assert_eq!(session["target_swap"], Value::Null, "{session}");
    assert_eq!(profiles(port, RAPID_FIRE).await, Vec::<Value>::new());

    let session = enter_swap(port).await;
    assert_eq!(session["target_id"], RAPID_FIRE, "{session}");
    let swap = &session["target_swap"];
    assert_eq!(swap["from"], AIR_PISTOL, "{session}");
    assert_eq!(swap["to"], RAPID_FIRE, "{session}");
    // In a simulator session the scale of the simulator applies.
    assert_eq!(swap["scale"], true, "{session}");
    assert_eq!(session["actions"]["target_confirm"], true, "{session}");

    // The break creates the empty profile of the equipment and the new
    // target, as `session.new` does, and the snapshot names it.
    let mut found = Vec::new();
    wait_for(
        "the profile of the new target",
        Duration::from_secs(5),
        async || {
            found = profiles(port, RAPID_FIRE).await;
            !found.is_empty()
        },
    )
    .await;
    assert_eq!(found.len(), 1, "{found:?}");
    let profile = &found[0];
    assert_eq!(profile["equipment_id"], equipment_id, "{profile}");
    assert_eq!(profile["current_version_id"], Value::Null, "{profile}");
    let mut session = Value::Null;
    wait_for(
        "the profile id in the snapshot",
        Duration::from_secs(5),
        async || {
            session = request(port, "GET", SESSION, None).await;
            !session["target_swap"]["profile_id"].is_null()
        },
    )
    .await;
    assert_eq!(
        session["target_swap"]["profile_id"], profile["id"],
        "{session}"
    );

    // Confirm continues on the new target, and the break view goes away.
    request(
        port,
        "POST",
        ACTION,
        Some(json!({"name": "target.confirm"})),
    )
    .await;
    let session = request(port, "GET", SESSION, None).await;
    assert_eq!(session["timer"]["kind"]["phase"], "free", "{session}");
    assert_eq!(session["timer"]["label"], "Second target", "{session}");
    assert_eq!(session["target_id"], RAPID_FIRE);
    assert_eq!(session["target_swap"], Value::Null, "{session}");
    assert_eq!(
        profiles(port, RAPID_FIRE).await.len(),
        1,
        "no second profile"
    );
    stop(station, &folder);
}

#[tokio::test]
async fn fr_mod_008_scale_relock_in_the_swap_break_stores_a_version() {
    let folder = folder("relock");
    let scenario = light_scale_lock_scenario(&folder);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    // The first phase is on the air rifle target. The second phase is on
    // the target of the scenario, which the simulated camera has a scale
    // for.
    let preset = swap_preset(port, Some(AIR_RIFLE), AIR_PISTOL).await;
    let session = start_session(port, "camera", AIR_PISTOL, &preset).await;
    assert_eq!(session["target_id"], AIR_RIFLE, "{session}");
    let session_id = session["session_id"].as_str().expect("id").to_owned();
    let session = enter_swap(port).await;
    assert_eq!(session["target_swap"]["to"], AIR_PISTOL, "{session}");
    assert_eq!(session["target_swap"]["scale"], true, "{session}");

    // Only the scale-lock step runs in the break.
    let (status, body) = json_request(port, "POST", WIZARD, Some(json!({}))).await;
    assert_eq!(status, 409, "{body}");
    let body = json!({"step": "orientation"});
    let (status, body) = json_request(port, "POST", WIZARD, Some(body)).await;
    assert_eq!(status, 409, "{body}");
    let body = json!({"step": "scale_lock"});
    let started = request(port, "POST", WIZARD, Some(body)).await;
    assert_eq!(started["wizard"]["single"], true, "{started}");
    assert_eq!(started["wizard"]["current"], "scale_lock", "{started}");
    assert_eq!(started["target_id"], AIR_PISTOL);
    assert_eq!(started["session_id"], session_id.as_str());
    // The break stays: the wizard does not enter a calibration phase.
    let session = request(port, "GET", SESSION, None).await;
    assert_eq!(session["timer"]["kind"], "target_swap", "{session}");

    let mut state = Value::Null;
    wait_for("the scale lock", Duration::from_secs(30), async || {
        state = request(port, "GET", WIZARD, None).await;
        !state["wizard"]["scale_lock"].is_null()
    })
    .await;
    // The scenario has 2.0 px/mm.
    let s_locked = state["wizard"]["scale_lock"]["s_locked"]
        .as_f64()
        .expect("s_locked");
    assert!((s_locked - 2.0).abs() < 0.02, "{state}");
    let accepted = request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    let version = &accepted["version"];
    assert_eq!(version["reason"], "wizard", "{accepted}");
    assert_eq!(version["params"]["scale"]["mode"], "locked", "{accepted}");
    assert_eq!(
        version["params"]["scale"]["s_locked"].as_f64(),
        Some(s_locked)
    );
    let path = format!("/api/v1/calibration-profiles/current?target_id={AIR_PISTOL}");
    let current = request(port, "GET", &path, None).await;
    assert_eq!(current["version"]["id"], version["id"], "{current}");

    // The version applies from now: the session records it after the start.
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
    assert!(*t_us > 0, "{events:?}");

    // The wizard stop keeps the break. Confirm starts the second phase.
    request(port, "DELETE", WIZARD, None).await;
    let session = request(port, "GET", SESSION, None).await;
    assert_eq!(session["timer"]["kind"], "target_swap", "{session}");
    request(
        port,
        "POST",
        ACTION,
        Some(json!({"name": "target.confirm"})),
    )
    .await;
    let session = request(port, "GET", SESSION, None).await;
    assert_eq!(session["timer"]["label"], "Second target", "{session}");
    assert_eq!(session["target_id"], AIR_PISTOL);
    stop(station, &folder);
}

/// The camera has no scale for the new target. The scale lock of the swap
/// dialog gives it one, so the user does not need to skip.
#[tokio::test]
async fn fr_mod_008_scale_lock_in_the_swap_break_without_a_scale() {
    let folder = folder("first-lock");
    let scenario = light_scale_lock_scenario(&folder);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    let preset = swap_preset(port, None, AIR_RIFLE).await;
    start_session(port, "camera", AIR_PISTOL, &preset).await;
    let session = enter_swap(port).await;
    assert_eq!(session["target_swap"]["scale"], false, "{session}");

    let body = json!({"step": "scale_lock"});
    let started = request(port, "POST", WIZARD, Some(body)).await;
    assert_eq!(started["wizard"]["scale_missing"], true, "{started}");
    let mut state = Value::Null;
    wait_for("the scale lock", Duration::from_secs(30), async || {
        state = request(port, "GET", WIZARD, None).await;
        !state["wizard"]["scale_lock"].is_null()
    })
    .await;
    // The simulated black disc has 59.5 mm at 2.0 px/mm. The black of the
    // new target has 30.5 mm.
    let s_locked = state["wizard"]["scale_lock"]["s_locked"]
        .as_f64()
        .expect("s_locked");
    assert!((s_locked - 2.0 * 59.5 / 30.5).abs() < 0.05, "{state}");
    let accepted = request(port, "POST", &format!("{WIZARD}/accept"), None).await;
    assert_eq!(accepted["version"]["reason"], "wizard", "{accepted}");
    request(port, "DELETE", WIZARD, None).await;

    // The session has the scale now, so Confirm continues.
    wait_for(
        "the scale of the break",
        Duration::from_secs(5),
        async || {
            let session = request(port, "GET", SESSION, None).await;
            assert_eq!(session["timer"]["kind"], "target_swap", "{session}");
            session["target_swap"]["scale"] == true && session["actions"]["target_confirm"] == true
        },
    )
    .await;
    let confirm = json!({"name": "target.confirm"});
    request(port, "POST", ACTION, Some(confirm)).await;
    let session = request(port, "GET", SESSION, None).await;
    assert_eq!(session["timer"]["label"], "Second target", "{session}");
    assert_eq!(session["target_id"], AIR_RIFLE);
    assert_eq!(
        session["swap_skips_without_scale"],
        Value::Null,
        "{session}"
    );
    stop(station, &folder);
}

#[tokio::test]
async fn fr_mod_008_skip_without_a_scale_warns_and_counts() {
    let folder = folder("skip");
    let station = start(&folder, &["--simulate", BASIC]).await;
    let port = station.port;
    // The simulated camera has a scale only for the scenario target.
    let preset = swap_preset(port, None, AIR_RIFLE).await;
    start_session(port, "camera", AIR_PISTOL, &preset).await;
    let session = enter_swap(port).await;
    assert_eq!(session["target_swap"]["to"], AIR_RIFLE, "{session}");
    assert_eq!(session["target_swap"]["scale"], false, "{session}");
    assert_eq!(session["actions"]["target_confirm"], false, "{session}");
    assert_eq!(session["actions"]["skip"], true, "{session}");

    // Confirm needs a scale.
    let confirm = json!({"name": "target.confirm"});
    let (status, body) = json_request(port, "POST", ACTION, Some(confirm)).await;
    assert_eq!(status, 409, "{body}");
    let session = request(port, "GET", SESSION, None).await;
    assert_eq!(session["timer"]["kind"], "target_swap", "{session}");
    assert_eq!(
        session["swap_skips_without_scale"],
        Value::Null,
        "{session}"
    );

    // `timer.skip` continues, with a warning that is counted (A10).
    request(port, "POST", ACTION, Some(json!({"name": "timer.skip"}))).await;
    let session = request(port, "GET", SESSION, None).await;
    assert_eq!(session["timer"]["label"], "Second target", "{session}");
    assert_eq!(session["target_id"], AIR_RIFLE);
    assert_eq!(session["target_swap"], Value::Null, "{session}");
    assert_eq!(session["swap_skips_without_scale"], 1, "{session}");
    let warnings = session["warnings"].as_array().expect("warnings");
    assert_eq!(warnings.len(), 1, "{session}");
    assert_eq!(warnings[0]["code"], "swap_without_scale", "{session}");
    assert_eq!(warnings[0]["target_id"], AIR_RIFLE, "{session}");
    assert!(
        warnings[0]["t_us"].as_i64().is_some_and(|t| t > 0),
        "{session}"
    );

    // The stored session keeps the warning.
    request(port, "POST", ACTION, Some(json!({"name": "session.end"}))).await;
    let session_id = session["session_id"].as_str().expect("id");
    let detail = request(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{session_id}"),
        None,
    )
    .await;
    assert_eq!(
        detail["snapshot"]["swap_skips_without_scale"], 1,
        "{detail}"
    );
    stop(station, &folder);
}

#[tokio::test]
async fn fr_mod_008_failed_swap_profile_write_warns_and_counts() {
    let folder = folder("profile-failure");
    let station = start(&folder, &["--simulate", BASIC]).await;
    let port = station.port;
    let preset = swap_preset(port, None, RAPID_FIRE).await;
    start_session(port, "simulator", AIR_PISTOL, &preset).await;
    // Fault injection: the library refuses each new calibration profile.
    let connection = rusqlite::Connection::open(folder.join("oosst.db")).expect("library");
    connection
        .busy_timeout(Duration::from_secs(5))
        .expect("busy timeout");
    connection
        .execute_batch(
            "CREATE TRIGGER refuse_profile BEFORE INSERT ON calibration_profile \
             BEGIN SELECT RAISE(ABORT, 'test fault'); END;",
        )
        .expect("trigger");
    drop(connection);

    // The break continues, but the failed write is a counted warning (A10).
    enter_swap(port).await;
    let mut session = Value::Null;
    wait_for(
        "the counted profile failure",
        Duration::from_secs(5),
        async || {
            session = request(port, "GET", SESSION, None).await;
            session["swap_profile_failures"] == 1
        },
    )
    .await;
    assert_eq!(
        session["target_swap"]["profile_id"],
        Value::Null,
        "{session}"
    );
    let warnings = session["warnings"].as_array().expect("warnings");
    assert_eq!(warnings.len(), 1, "{session}");
    assert_eq!(warnings[0]["code"], "swap_profile_failed", "{session}");
    assert_eq!(warnings[0]["target_id"], RAPID_FIRE, "{session}");
    assert!(
        warnings[0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("test fault")),
        "{session}"
    );
    assert_eq!(profiles(port, RAPID_FIRE).await, Vec::<Value>::new());

    // Confirm continues on the new target.
    request(
        port,
        "POST",
        ACTION,
        Some(json!({"name": "target.confirm"})),
    )
    .await;
    let session = request(port, "GET", SESSION, None).await;
    assert_eq!(session["timer"]["label"], "Second target", "{session}");
    assert_eq!(session["swap_profile_failures"], 1, "{session}");
    stop(station, &folder);
}
