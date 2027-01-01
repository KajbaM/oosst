//! FR-SHOT-005: teach runs and shot fingerprints per equipment profile
//! (docs/09 §5.1, docs/17 §4.3, Q-DATA-8). A teach run keeps the
//! candidates that pass G2 and G3, and "Save" writes the fingerprint of
//! its fire kind to the current equipment profile. The label and G6 read
//! the fingerprints of the current profile only, with no fallback to the
//! default profile.

use super::what_if::send;
use super::*;
use crate::access::Role;
use crate::history::HistoryStore;
use oosst_core::audio::{Features, FireKind};
use oosst_core::settings::Settings;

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

/// The stored fingerprint of `kind` in the profile `id` (`null` = none).
async fn stored(station: &Station, id: &str, kind: &str) -> Value {
    let (status, row) = send(station, "GET", &format!("/api/v1/equipment/{id}"), "").await;
    assert_eq!(status, 200, "{row}");
    row["fingerprints"][kind].clone()
}

/// `GET /api/v1/audio`.
async fn audio(station: &Station) -> Value {
    let (status, body) = send(station, "GET", "/api/v1/audio", "").await;
    assert_eq!(status, 200, "{body}");
    body
}

/// The features of the sample `k` of a taught shot.
fn sample(k: u32) -> Features {
    Features {
        peak_db: -10.0,
        rise_ms: 0.2,
        decay_ms: 12.0 + f64::from(k % 3),
        crest: 8.0,
        centroid_hz: 4000.0 + 100.0 * f64::from(k % 4),
        bands_db: [Some(-25.0), Some(-12.0), Some(-6.0), Some(-5.0), Some(-5.0)],
        ..Features::default()
    }
}

/// Starts a teach run of `kind` and offers `n` samples 1 s apart.
async fn teach(station: &Station, kind: &str, n: u32) {
    station.state.audio.start_test_capture();
    let body = json!({"fire_kind": kind}).to_string();
    let (status, run) = send(station, "POST", "/api/v1/audio/fingerprint/teach", &body).await;
    assert_eq!(status, 200, "{run}");
    assert_eq!(run, json!({"fire_kind": kind, "samples": 0, "needed": 5}));
    for k in 0..n {
        assert!(station.state.audio.offer_teach_sample(
            i64::from(k) * 1_000_000,
            sample(k),
            500_000
        ));
    }
}

/// "Training from accepted shots": "Teach live shot", 7 shots, "Save".
#[tokio::test]
async fn fr_shot_005_training_from_accepted_shots() {
    let folder = std::env::temp_dir().join(format!("oosst-prints-{}", uuid::Uuid::now_v7()));
    let station = owner_station(&folder).await;
    let history = station.state.history.clone().expect("library");
    let default = history.default_equipment_id().expect("read").expect("id");
    let pistol = create(&station, "Pistol").await;
    select(&station, &pistol).await;

    teach(&station, "live", 7).await;
    // A candidate in the refractory time after a sample is no sample.
    assert!(!station
        .state
        .audio
        .offer_teach_sample(6_200_000, sample(7), 500_000));
    assert_eq!(audio(&station).await["teach"]["samples"], 7);
    let (status, saved) = send(
        &station,
        "POST",
        "/api/v1/audio/fingerprint/teach/finish",
        "",
    )
    .await;
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["fire_kind"], "live");
    assert_eq!(saved["fingerprint"]["shots"], 7);
    // The teach run ends; the template is in the current profile only.
    let status = audio(&station).await;
    assert_eq!(status["teach"], Value::Null);
    assert_eq!(status["fingerprints"]["live"]["shots"], 7);
    assert_eq!(status["fingerprints"]["dry"], Value::Null);
    assert_eq!(stored(&station, &pistol, "live").await["shots"], 7);
    assert_eq!(stored(&station, &default, "live").await, Value::Null);
    // The samples made no session shot.
    let (_, session) = send(&station, "GET", "/api/v1/session", "").await;
    assert_eq!(session["status"], "idle");

    // Forget removes the fingerprint from the current profile.
    let (status, _) = send(&station, "DELETE", "/api/v1/audio/fingerprint/live", "").await;
    assert_eq!(status, 204);
    assert_eq!(stored(&station, &pistol, "live").await, Value::Null);
    assert_eq!(audio(&station).await["fingerprints"]["live"], Value::Null);
    let (status, _) = send(&station, "DELETE", "/api/v1/audio/fingerprint/live", "").await;
    assert_eq!(status, 404);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

/// "Too few samples": 4 samples and "Save", or a second teach run.
#[tokio::test]
async fn fr_shot_005_too_few_samples() {
    let folder = std::env::temp_dir().join(format!("oosst-prints-{}", uuid::Uuid::now_v7()));
    let station = owner_station(&folder).await;
    let history = station.state.history.clone().expect("library");
    let default = history.default_equipment_id().expect("read").expect("id");
    // Without capture no teach run starts.
    let body = json!({"fire_kind": "dry"}).to_string();
    let (status, _) = send(&station, "POST", "/api/v1/audio/fingerprint/teach", &body).await;
    assert_eq!(status, 409);

    teach(&station, "dry", 4).await;
    let (status, _) = send(
        &station,
        "POST",
        "/api/v1/audio/fingerprint/teach/finish",
        "",
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(
        station.state.audio.finish_teach().map(|_| ()),
        Err("4 of 5 shots".to_owned())
    );
    assert_eq!(stored(&station, &default, "dry").await, Value::Null);
    // A second client cannot start a teach run while one is active.
    let body = json!({"fire_kind": "live"}).to_string();
    let (status, _) = send(&station, "POST", "/api/v1/audio/fingerprint/teach", &body).await;
    assert_eq!(status, 409);
    assert_eq!(
        audio(&station).await["teach"],
        json!({"fire_kind": "dry", "samples": 4, "needed": 5})
    );
    // Cancel ends the run and stores nothing.
    let (status, _) = send(&station, "DELETE", "/api/v1/audio/fingerprint/teach", "").await;
    assert_eq!(status, 204);
    let (status, _) = send(&station, "DELETE", "/api/v1/audio/fingerprint/teach", "").await;
    assert_eq!(status, 404);
    let (status, _) = send(
        &station,
        "POST",
        "/api/v1/audio/fingerprint/teach/finish",
        "",
    )
    .await;
    assert_eq!(status, 409, "no teach run");
    assert_eq!(audio(&station).await["fingerprints"]["dry"], Value::Null);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

/// "Fingerprint per equipment profile": profile B has no fingerprint of
/// profile A, and the label uses the fingerprints of the current profile.
#[tokio::test]
async fn fr_shot_005_fingerprint_per_equipment_profile() {
    let folder = std::env::temp_dir().join(format!("oosst-prints-{}", uuid::Uuid::now_v7()));
    let station = owner_station(&folder).await;
    let history = station.state.history.clone().expect("library");
    // Profile A is the default profile, so B cannot fall back to it.
    let a = history.default_equipment_id().expect("read").expect("id");
    let b = create(&station, "Rifle").await;
    select(&station, &a).await;
    teach(&station, "live", 5).await;
    let (status, _) = send(
        &station,
        "POST",
        "/api/v1/audio/fingerprint/teach/finish",
        "",
    )
    .await;
    assert_eq!(status, 200);
    let settings = Settings::default();
    let label = station.state.audio.label(&settings, &sample(1));
    assert!(label.similarity_live.is_some());

    // The label and G6 read the fingerprints of the audio service (shot
    // decision and what-if). With profile B, there is none.
    select(&station, &b).await;
    assert!(station.state.audio.fingerprint(FireKind::Live).is_none());
    let label = station.state.audio.label(&settings, &sample(1));
    assert_eq!(label.similarity_live, None);
    assert_eq!(label.kind, settings.shot.untaught_fire_kind);
    assert_eq!(audio(&station).await["fingerprints"]["live"], Value::Null);
    assert_eq!(stored(&station, &b, "live").await, Value::Null);
    assert_eq!(stored(&station, &a, "live").await["shots"], 5);
    // A teach run ends when the profile changes: its samples belong to the
    // gun of the other profile.
    teach(&station, "live", 3).await;
    select(&station, &a).await;
    assert_eq!(audio(&station).await["teach"], Value::Null);
    let print = station.state.audio.fingerprint(FireKind::Live).expect("A");
    assert_eq!(print.shots, 5);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

/// A failed store changes nothing: the station keeps the former
/// fingerprints in use, and they are the same as in the library.
#[tokio::test]
async fn fr_shot_005_a_failed_store_keeps_the_former_fingerprint() {
    let folder = std::env::temp_dir().join(format!("oosst-prints-{}", uuid::Uuid::now_v7()));
    let station = owner_station(&folder).await;
    let pistol = create(&station, "Pistol").await;
    select(&station, &pistol).await;
    let finish = "/api/v1/audio/fingerprint/teach/finish";
    teach(&station, "live", 7).await;
    assert_eq!(send(&station, "POST", finish, "").await.0, 200);

    // Fault injection: the library refuses each change of a profile.
    let library = rusqlite::Connection::open(folder.join("oosst.db")).expect("library");
    library
        .busy_timeout(Duration::from_secs(5))
        .expect("busy timeout");
    library
        .execute_batch(
            "CREATE TRIGGER refuse_profile BEFORE UPDATE ON equipment_profile \
             BEGIN SELECT RAISE(ABORT, 'test fault'); END;",
        )
        .expect("trigger");
    teach(&station, "live", 5).await;
    assert_eq!(send(&station, "POST", finish, "").await.0, 500);
    assert_eq!(audio(&station).await["fingerprints"]["live"]["shots"], 7);
    let (status, _) = send(&station, "DELETE", "/api/v1/audio/fingerprint/live", "").await;
    assert_eq!(status, 500);
    assert_eq!(audio(&station).await["fingerprints"]["live"]["shots"], 7);
    assert_eq!(stored(&station, &pistol, "live").await["shots"], 7);
    drop(library);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
