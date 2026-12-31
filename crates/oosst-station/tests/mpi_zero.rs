//! FR-COACH-008: the `calib.mpi_zero` command (docs/17 §3.7, §3.9). The
//! session actor takes the MPI of the selected shots with the core
//! function of the wizard zeroing step (FR-CAL-010). The station stores a
//! calibration version with the reason `mpi`, and later samples use the
//! new zero (docs/10 §6.6–§6.7, §8).

mod common;

use common::{json_request, request, start};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TARGET: &str = "issf_10m_air_pistol";
const SHOTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_shots.json"
);

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-mpi-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

/// The `cal_shots` scenario (shots at (1,1), (3,1) and (2,4) mm) at 50 fps
/// and 320×240 px, with a fourth shot at their MPI (2,2) mm 6 s later.
/// Between the shots the aim leaves the target, so the trace re-arms.
fn scenario(folder: &Path) -> String {
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(SHOTS).expect("scenario")).expect("json");
    scenario["fps"] = json!(50);
    scenario["resolution"] = json!([320, 240]);
    scenario["duration_s"] = json!(18);
    scenario["shots"]["count"] = json!(4);
    let path = scenario["script"]["path"].as_array_mut().expect("path");
    path.extend([
        json!({"t_s": 11.5, "x_mm": 0, "y_mm": -300}),
        json!({"t_s": 14.5, "x_mm": 0, "y_mm": -300}),
        json!({"t_s": 15.0, "x_mm": 2, "y_mm": 2}),
        json!({"t_s": 17.0, "x_mm": 2, "y_mm": 2}),
    ]);
    let shots = scenario["script"]["shots"].as_array_mut().expect("shots");
    shots.push(json!({"t_s": 16.5}));
    let file = folder.join("mpi_shots.json");
    std::fs::write(&file, scenario.to_string()).expect("scenario file");
    file.to_string_lossy().into_owned()
}

async fn action(port: u16, args: Value) -> (u16, Value) {
    let body = json!({"name": "calib.mpi_zero", "args": args});
    json_request(port, "POST", "/api/v1/session/action", Some(body)).await
}

async fn shots(port: u16) -> Vec<Value> {
    request(port, "GET", "/api/v1/session", None).await["shots"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

async fn wait_for_shots(port: u16, count: usize) -> Vec<Value> {
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let shots = shots(port).await;
        if shots.len() >= count {
            return shots;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {count} shots"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Z of the current calibration version, else of the camera calibration
/// of the selected camera and the target (docs/10 §8).
async fn current_zero(port: u16) -> [f64; 2] {
    let path = format!("/api/v1/calibration-profiles/current?target_id={TARGET}");
    let current = request(port, "GET", &path, None).await;
    if let Some(zero) = current["version"]["params"]["zero_mm"].as_array() {
        return [number(&zero[0]), number(&zero[1])];
    }
    let settings = request(port, "GET", "/api/v1/settings", None).await;
    let device = settings["selected_device_id"].as_str().expect("camera");
    let calibration = &settings["calibrations"][format!("{device}|{TARGET}")];
    [
        number(&calibration["zero_x_mm"]),
        number(&calibration["zero_y_mm"]),
    ]
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("{value} is not a number"))
}

#[tokio::test]
async fn fr_coach_008_mpi_zero_command_stores_an_mpi_version() {
    let folder = folder("command");
    let scenario = scenario(&folder);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    let body = json!({"title": "MPI zero", "target_id": TARGET, "input_mode": "camera"});
    request(port, "POST", "/api/v1/session", Some(body)).await;
    let before = wait_for_shots(port, 3).await;
    let zero_old = current_zero(port).await;

    // The station refuses a selection that is not valid. The zero does not change.
    for args in [
        json!({"last_n": 2, "scope": "from_now"}),
        json!({"last_n": 3, "shot_ids": [0, 1, 2]}),
        json!({"scope": "from_now"}),
    ] {
        let (status, body) = action(port, args.clone()).await;
        assert_eq!(status, 400, "{args}: {body}");
    }
    let (status, body) = action(port, json!({"shot_ids": [0, 1, 99]})).await;
    assert_eq!(status, 404, "{body}");
    let (status, body) = action(port, json!({"last_n": 5})).await;
    assert_eq!(status, 409, "{body}");

    // MPI zero of the last 3 shots from now: ΔZ = (0, 0) − MPI.
    let (status, session) = action(port, json!({"last_n": 3, "scope": "from_now"})).await;
    assert_eq!(status, 200, "{session}");
    let corrections = session["corrections"].as_array().expect("corrections");
    assert_eq!(corrections.len(), 1, "{session}");
    let correction = &corrections[0];
    assert_eq!(correction["scope"], "from_now", "{correction}");
    let mean = |axis: &str| before.iter().map(|shot| number(&shot[axis])).sum::<f64>() / 3.0;
    let (dx, dy) = (number(&correction["dx_mm"]), number(&correction["dy_mm"]));
    assert!((dx + mean("x_mm")).abs() < 1e-9, "{correction}");
    assert!((dy + mean("y_mm")).abs() < 1e-9, "{correction}");
    // AT-CAL-06: the shots at (1,1), (3,1) and (2,4) mm give ΔZ = (−2, −2) mm.
    assert!(
        (dx + 2.0).abs() < 0.1 && (dy + 2.0).abs() < 0.1,
        // Another value means that the station missed one of the shots 1 to 3.
        "{correction}: shots {}, sound events {}, rejections {}, episodes {}",
        session["shots"],
        session["sound_events"],
        session["rejections"],
        session["episodes"]
    );

    // The current version has the reason `mpi` and the new zero.
    let path = format!("/api/v1/calibration-profiles/current?target_id={TARGET}");
    let current = request(port, "GET", &path, None).await;
    let version = &current["version"];
    assert_eq!(version["reason"], "mpi", "{current}");
    let zero = &version["params"]["zero_mm"];
    assert!(
        (number(&zero[0]) - (zero_old[0] + dx)).abs() < 1e-9,
        "{current}"
    );
    assert!(
        (number(&zero[1]) - (zero_old[1] + dy)).abs() < 1e-9,
        "{current}"
    );

    // "From now": the earlier shots keep their positions.
    let after = shots(port).await;
    for (old, new) in before.iter().zip(&after) {
        assert_eq!((&old["x_mm"], &old["y_mm"]), (&new["x_mm"], &new["y_mm"]));
    }
    // The later samples use the new zero: a shot at the old MPI is at the centre.
    let later = wait_for_shots(port, 4).await;
    let fourth = &later[3];
    assert!(
        number(&fourth["x_mm"]).abs() < 0.1 && number(&fourth["y_mm"]).abs() < 0.1,
        "{fourth}"
    );
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// FR-CAL-011, FR-CAL-012: a zero that the user types in Settings during a
/// session does not count twice in a later last-shot correction.
#[tokio::test]
async fn fr_cal_011_a_correction_after_a_typed_zero_starts_from_the_zero_of_the_shot() {
    let folder = folder("typed");
    let scenario = scenario(&folder);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    let body = json!({"title": "Typed zero", "target_id": TARGET, "input_mode": "camera"});
    request(port, "POST", "/api/v1/session", Some(body)).await;
    let before = wait_for_shots(port, 3).await;
    let zero_old = current_zero(port).await;

    let body =
        json!({"target_id": TARGET, "zero_x_mm": zero_old[0] - 1.0, "zero_y_mm": zero_old[1]});
    let path = "/api/v1/devices/cameras/oosst-sim-camera/calibration/zero";
    let typed = request(port, "PUT", path, Some(body)).await;
    assert!(
        (number(&typed["zero_x_mm"]) - (zero_old[0] - 1.0)).abs() < 1e-9,
        "{typed}"
    );
    // The session knows the change, and no shot moves.
    let session = request(port, "GET", "/api/v1/session", None).await;
    let correction = &session["corrections"][0];
    assert_eq!(correction["scope"], "from_now", "{session}");
    assert_eq!(number(&correction["dx_mm"]), -1.0, "{correction}");
    let shots = session["shots"].as_array().expect("shots");
    for (old, new) in before.iter().zip(shots) {
        assert_eq!(old["x_mm"], new["x_mm"]);
    }

    let last = shots.last().expect("shot");
    let body = json!({"x_mm": 0, "y_mm": 0, "scope": "from_shot"});
    request(port, "POST", "/api/v1/session/correct-shot", Some(body)).await;
    let zero = current_zero(port).await;
    for (axis, old, new) in [
        ("x_mm", zero_old[0], zero[0]),
        ("y_mm", zero_old[1], zero[1]),
    ] {
        let want = old - number(&last[axis]);
        assert!((new - want).abs() < 1e-9, "{axis}: {new}, want {want}");
    }
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
