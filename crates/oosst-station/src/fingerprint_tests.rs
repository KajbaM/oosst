//! FR-SHOT-005: shot fingerprints per equipment profile (docs/09 §5.1,
//! docs/17 §4.3, Q-DATA-8). "Learn my shot" writes to the current
//! equipment profile. G6 reads the fingerprints of the current profile
//! only, with no fallback to the default profile.

use super::what_if::send;
use super::*;
use crate::access::Role;
use crate::history::HistoryStore;
use oosst_core::audio::{Features, FireMode};

/// An owner station with a library and no session, so that the equipment
/// can change.
async fn owner_station(folder: &std::path::Path) -> Station {
    let history = HistoryStore::open(folder.join("oosst.db")).expect("library");
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    station_build(
        HubConfig::default(),
        None,
        Arc::new(camera),
        Some(Role::Owner),
        listener,
        None,
        Some(history),
    )
    .await
}

/// Creates an equipment profile and returns its id.
async fn create(station: &Station, name: &str) -> String {
    let body = json!({"name": name}).to_string();
    let (status, row) = send(station, "POST", "/api/v1/equipment", &body).await;
    assert_eq!(status, 201, "{row}");
    row["id"].as_str().expect("id").to_owned()
}

async fn select(station: &Station, id: &str) {
    let body = json!({"id": id}).to_string();
    let (status, reply) = send(station, "PUT", "/api/v1/equipment/current", &body).await;
    assert_eq!(status, 200, "{reply}");
}

/// The stored fingerprint of `mode` in the profile `id` (`null` = none).
async fn stored(station: &Station, id: &str, mode: &str) -> Value {
    let (status, row) = send(station, "GET", &format!("/api/v1/equipment/{id}"), "").await;
    assert_eq!(status, 200, "{row}");
    row["fingerprints"][mode].clone()
}

/// The fingerprint of `mode` that `GET /api/v1/audio` shows.
async fn shown(station: &Station, mode: &str) -> Value {
    let (status, body) = send(station, "GET", "/api/v1/audio", "").await;
    assert_eq!(status, 200, "{body}");
    body["fingerprints"][mode].clone()
}

/// "Learn my shot" from 5 accepted air shots.
async fn learn_air(station: &Station) {
    for k in 0..5 {
        let features = Features {
            peak_db: -10.0,
            rise_ms: 0.2,
            decay_ms: 12.0 + f64::from(k % 3),
            crest: 8.0,
            centroid_hz: 4000.0 + 100.0 * f64::from(k % 4),
            bands_db: [Some(-25.0), Some(-12.0), Some(-6.0), Some(-5.0), Some(-5.0)],
            ..Features::default()
        };
        station
            .state
            .audio
            .remember_accepted(FireMode::Air, features);
    }
    let body = json!({"fire_mode": "air", "n_shots": 5}).to_string();
    let (status, print) = send(station, "POST", "/api/v1/audio/fingerprint", &body).await;
    assert_eq!(status, 200, "{print}");
    assert_eq!(print["shots"], 5);
}

#[tokio::test]
async fn fr_shot_005_fingerprint_is_stored_in_the_current_equipment_profile() {
    let folder = std::env::temp_dir().join(format!("oosst-prints-{}", uuid::Uuid::now_v7()));
    let station = owner_station(&folder).await;
    let history = station.state.history.clone().expect("library");
    let default = history.default_equipment_id().expect("read").expect("id");
    let pistol = create(&station, "Pistol").await;
    select(&station, &pistol).await;

    learn_air(&station).await;
    assert_eq!(stored(&station, &pistol, "air").await["shots"], 5);
    assert_eq!(stored(&station, &default, "air").await, Value::Null);
    assert_eq!(shown(&station, "air").await["shots"], 5);

    // Forget removes the fingerprint from the current profile.
    let (status, _) = send(&station, "DELETE", "/api/v1/audio/fingerprint/air", "").await;
    assert_eq!(status, 204);
    assert_eq!(stored(&station, &pistol, "air").await, Value::Null);
    assert_eq!(shown(&station, "air").await, Value::Null);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn fr_shot_005_other_profile_has_no_fingerprint() {
    let folder = std::env::temp_dir().join(format!("oosst-prints-{}", uuid::Uuid::now_v7()));
    let station = owner_station(&folder).await;
    let history = station.state.history.clone().expect("library");
    // Profile A is the default profile, so B cannot fall back to it.
    let a = history.default_equipment_id().expect("read").expect("id");
    let b = create(&station, "Rifle").await;
    select(&station, &a).await;
    learn_air(&station).await;
    assert!(station.state.audio.fingerprint(FireMode::Air).is_some());

    // G6 reads the fingerprint of the audio service (shot decision and
    // what-if). With profile B, there is none.
    select(&station, &b).await;
    assert!(station.state.audio.fingerprint(FireMode::Air).is_none());
    assert_eq!(shown(&station, "air").await, Value::Null);
    assert_eq!(stored(&station, &b, "air").await, Value::Null);
    assert_eq!(stored(&station, &a, "air").await["shots"], 5);
    // The accepted shots of profile A do not train profile B.
    let (_, audio) = send(&station, "GET", "/api/v1/audio", "").await;
    assert_eq!(audio["training_shots"]["air"], 0);
    let body = json!({"fire_mode": "air", "n_shots": 5}).to_string();
    let (status, _) = send(&station, "POST", "/api/v1/audio/fingerprint", &body).await;
    assert_eq!(status, 409);

    select(&station, &a).await;
    let print = station.state.audio.fingerprint(FireMode::Air).expect("A");
    assert_eq!(print.shots, 5);
    assert_eq!(shown(&station, "air").await["shots"], 5);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
