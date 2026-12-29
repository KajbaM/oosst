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

/// Adds the station to the hub, pairs them and gives the station id.
async fn pair(hub: u16, station: u16) -> String {
    let url = json!({"url": format!("http://127.0.0.1:{station}/")});
    let (status, entry) = json_request(hub, "POST", "/api/v1/hub/stations", Some(url)).await;
    assert_eq!(status, 200, "{entry}");
    let station_id = entry["station_id"].as_str().expect("station id").to_owned();
    let role = json!({"role": "coach"});
    let (status, pairing) =
        json_request(station, "POST", "/api/v1/pairing/start", Some(role)).await;
    assert_eq!(status, 200, "{pairing}");
    let pin = json!({"pin": pairing["pin"]});
    let path = format!("/api/v1/hub/stations/{station_id}/pair");
    let (status, paired) = json_request(hub, "POST", &path, Some(pin)).await;
    assert_eq!(status, 200, "{paired}");
    station_id
}

/// FR-HUB-008: one person on two lanes is one shooter on both lanes and in
/// the library of the hub.
#[tokio::test]
async fn fr_hub_008_the_shooter_of_each_lane_comes_from_the_hub() {
    let folders = ["shooter-lane-1", "shooter-lane-2", "shooter-hub"].map(folder);
    let mut lanes = [
        start(&folders[0], &["--simulate", SHOTS]).await,
        start(&folders[1], &["--simulate", SHOTS]).await,
    ];
    let mut hub = start_with_default_library(&folders[2], &["--hub"]).await;
    let mut ids = Vec::new();
    for lane in &lanes {
        ids.push(pair(hub.port, lane.port).await);
    }
    let mut shooters = json!({});
    shooters[&ids[0]] = json!(" Ana ");
    shooters[&ids[1]] = json!("ana");
    let command = json!({"station_ids": ids, "name": "session.new", "shooters": shooters,
        "args": {"title": "Match", "input_mode": "simulator"}});
    let path = "/api/v1/hub/range/command";
    let (status, answer) = json_request(hub.port, "POST", path, Some(command)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["applied"], 2, "{answer}");

    let (_, known) = json_request(hub.port, "GET", "/api/v1/shooters", None).await;
    let known = known["shooters"].as_array().expect("shooters");
    assert_eq!(known.len(), 1, "one shooter of the hub: {known:?}");
    let ana = &known[0]["id"];
    let mut sessions = Vec::new();
    for lane in &lanes {
        let (_, session) = json_request(lane.port, "GET", "/api/v1/session", None).await;
        assert_eq!(session["shooter_name"], "Ana", "{session}");
        assert_eq!(&session["shooter_id"], ana, "{session}");
        sessions.push(session["session_id"].as_str().expect("id").to_owned());
        let end = json!({"name": "session.end"});
        let (status, body) =
            json_request(lane.port, "POST", "/api/v1/session/action", Some(end)).await;
        assert_eq!(status, 200, "{body}");
    }
    wait_for(hub.port, "both sessions", |list| {
        list["collect"]["imported"] == 2
    })
    .await;
    let (_, stored) = json_request(hub.port, "GET", "/api/v1/history/sessions", None).await;
    let stored = stored.as_array().expect("sessions");
    assert_eq!(stored.len(), 2, "{stored:?}");
    for session in stored {
        assert_eq!(&session["shooter_id"], ana, "{session}");
    }

    // FR-HUB-011: the results of a time range, with the corrected name.
    let path = format!("/api/v1/shooters/{}", ana.as_str().expect("id"));
    let name = json!({"name": "Ana K."});
    let (status, body) = json_request(hub.port, "PATCH", &path, Some(name)).await;
    assert_eq!(status, 200, "{body}");
    let results = |range: &'static str| async move {
        let path = format!("/api/v1/history/results{range}");
        json_request(hub.port, "GET", &path, None).await
    };
    let (status, day) = results("?from=2020-01-01T00:00:00Z&to=2999-01-01T00:00:00Z").await;
    assert_eq!(status, 200, "{day}");
    assert_eq!(day["unreadable"], 0, "{day}");
    let rows = day["sessions"].as_array().expect("sessions");
    assert_eq!(rows.len(), 2, "{day}");
    for row in rows {
        assert_eq!(row["shooter_name"], "Ana K.", "{row}");
        assert_eq!(&row["shooter_id"], ana, "{row}");
        assert_eq!(row["status"], "ended", "{row}");
        assert!(row["preset_name"].is_string(), "{row}");
        assert!(row["lane"]["name"].is_string(), "{row}");
    }
    let (_, before) = results("?from=2020-01-01T00:00:00Z&to=2020-01-02T00:00:00Z").await;
    assert_eq!(before["sessions"], json!([]), "{before}");
    assert_eq!(results("?from=2020-01-01T00:00:00Z").await.0, 400);

    for lane in &mut lanes {
        let _ = lane.child.kill();
    }
    let _ = hub.child.kill();
    for folder in &folders {
        let _ = std::fs::remove_dir_all(folder);
    }
}

#[tokio::test]
async fn fr_hub_007_hub_collects_a_finished_session_of_a_paired_station() {
    let station_folder = folder("collect-station");
    let hub_folder = folder("collect-hub");
    let mut station = start(&station_folder, &["--simulate", SHOTS]).await;
    let mut hub = start_with_default_library(&hub_folder, &["--hub"]).await;
    let id = record(station.port).await;

    pair(hub.port, station.port).await;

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
    // FR-HUB-011: the results have the score fields for the ranking.
    let path = "/api/v1/history/results?from=2020-01-01T00:00:00Z&to=2999-01-01T00:00:00Z";
    let (_, day) = json_request(hub.port, "GET", path, None).await;
    let ranked = day["sessions"][0]["shots"].as_array().expect("shots");
    assert_eq!(ranked.len(), station_shots.len(), "{day}");
    for (shot, recorded) in ranked.iter().zip(&station_shots) {
        assert_eq!(shot["number"], recorded["number"], "{shot}");
        assert_eq!(shot["counted_tenths"], recorded["score_tenths"], "{shot}");
        for field in ["kind", "status", "counted_int", "inner_ten"] {
            assert!(!shot[field].is_null(), "{field}: {shot}");
        }
    }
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
