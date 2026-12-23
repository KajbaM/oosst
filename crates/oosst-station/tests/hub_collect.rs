//! The hub collects the finished sessions of a paired station
//! (FR-HUB-007). A simulated station records a session with shots and ends
//! it; a hub lists and pairs the station, and its library gets the session
//! with the same shots. The station keeps its own copy.

mod common;

use common::{json_request, start, start_with_default_library};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const SHOTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_shots.json"
);

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

/// Records a session with at least one shot, ends it and waits until the
/// library has it.
async fn record(port: u16) -> String {
    let body = json!({"title": "Lane session", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    let id = session["session_id"].as_str().expect("id").to_owned();
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let (_, session) = json_request(port, "GET", "/api/v1/session", None).await;
        let decided = session["sound_events"].as_array().map_or(0, Vec::len);
        let shots = session["shots"].as_array().map_or(0, Vec::len);
        // Each decision stores an audio snippet some 100 ms later.
        let snippets = session["snippets_stored"].as_u64().unwrap_or(0);
        if shots >= 1 && snippets >= decided as u64 {
            break;
        }
        assert!(Instant::now() < deadline, "no shot in time");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let end = json!({"name": "session.end"});
    let (status, body) = json_request(port, "POST", "/api/v1/session/action", Some(end)).await;
    assert_eq!(status, 200, "{body}");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let path = format!("/api/v1/history/sessions/{id}");
        let (status, detail) = json_request(port, "GET", &path, None).await;
        if status == 200 && detail["snapshot"]["status"] == "ended" {
            return id;
        }
        assert!(Instant::now() < deadline, "session not stored");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The scored shots of a stored session: number, position and score.
async fn shots(port: u16, id: &str) -> Vec<Value> {
    let path = format!("/api/v1/sessions/{id}/shots");
    let (status, list) = json_request(port, "GET", &path, None).await;
    assert_eq!(status, 200, "{list}");
    let rows = list.as_array().cloned().unwrap_or_default();
    rows.iter()
        .map(|shot| {
            json!({"number": shot["number"], "x_mm": shot["x_mm"], "y_mm": shot["y_mm"],
                "score_tenths": shot["score_tenths"]})
        })
        .collect()
}

/// Waits until the station list of the hub meets `done`.
async fn wait_for(hub: u16, what: &str, done: impl Fn(&Value) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let (_, list) = json_request(hub, "GET", "/api/v1/hub/stations", None).await;
        if done(&list) {
            return;
        }
        assert!(Instant::now() < deadline, "not in time: {what}: {list}");
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

#[tokio::test]
async fn fr_hub_007_hub_collects_a_finished_session_of_a_paired_station() {
    let station_folder = folder("collect-station");
    let hub_folder = folder("collect-hub");
    let mut station = start(&station_folder, &["--simulate", SHOTS]).await;
    let mut hub = start_with_default_library(&hub_folder, &["--hub"]).await;
    let id = record(station.port).await;

    let url = json!({"url": format!("http://127.0.0.1:{}/", station.port)});
    let (status, entry) = json_request(hub.port, "POST", "/api/v1/hub/stations", Some(url)).await;
    assert_eq!(status, 200, "{entry}");
    let station_id = entry["station_id"].as_str().expect("station id").to_owned();
    let role = json!({"role": "coach"});
    let (status, pairing) =
        json_request(station.port, "POST", "/api/v1/pairing/start", Some(role)).await;
    assert_eq!(status, 200, "{pairing}");
    let pin = json!({"pin": pairing["pin"]});
    let path = format!("/api/v1/hub/stations/{station_id}/pair");
    let (status, paired) = json_request(hub.port, "POST", &path, Some(pin)).await;
    assert_eq!(status, 200, "{paired}");

    // The hub collects every 10 s.
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let path = format!("/api/v1/history/sessions/{id}");
        let (status, detail) = json_request(hub.port, "GET", &path, None).await;
        if status == 200 {
            assert_eq!(detail["snapshot"]["status"], "ended", "{detail}");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the hub did not collect the session"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let station_shots = shots(station.port, &id).await;
    assert!(!station_shots.is_empty());
    assert_eq!(shots(hub.port, &id).await, station_shots);
    // The station keeps its copy.
    let (status, _) = json_request(
        station.port,
        "GET",
        &format!("/api/v1/history/sessions/{id}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (_, list) = json_request(hub.port, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(
        list["collect"],
        json!({"imported": 1, "conflicts": 0, "failed": 0}),
        "{list}"
    );

    // A change on the station replaces the copy of the hub.
    let path = format!("/api/v1/sessions/{id}");
    let rename = |title: &str| Some(json!({"title": title}));
    let (status, body) = json_request(station.port, "PATCH", &path, rename("Corrected")).await;
    assert_eq!(status, 200, "{body}");
    wait_for(hub.port, "the corrected session", |list| {
        list["collect"]["imported"] == 2
    })
    .await;
    let (_, copy) = json_request(hub.port, "GET", &path, None).await;
    assert_eq!(copy["title"], "Corrected");
    assert_eq!(shots(hub.port, &id).await, station_shots);

    // The hub does not replace a copy that the user changed on the hub.
    let (status, body) = json_request(hub.port, "PATCH", &path, rename("Hub title")).await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = json_request(station.port, "PATCH", &path, rename("Lane title")).await;
    assert_eq!(status, 200, "{body}");
    wait_for(hub.port, "the conflict", |list| {
        list["stations"][0]["collect"]["conflicts"] == 1
    })
    .await;
    let (_, copy) = json_request(hub.port, "GET", &path, None).await;
    assert_eq!(copy["title"], "Hub title");

    let _ = station.child.kill();
    let _ = hub.child.kill();
    let _ = std::fs::remove_dir_all(&station_folder);
    let _ = std::fs::remove_dir_all(&hub_folder);
}
