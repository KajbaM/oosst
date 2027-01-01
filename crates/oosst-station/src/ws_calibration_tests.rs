//! FR-CAL-001 through the camera path (docs/10 §10 AT-CAL-01..04): a
//! synthetic camera delivers a target at a known pixel displacement. The
//! samples go through the core tracker, the camera history, the
//! input-loop transform of the current calibration version, the session
//! actor and the hub to a client.

use super::*;
use oosst_core::geometry::{CalibrationParams, ScaleParams};
use oosst_core::settings::{OrientationSettings, ScaleMode};
use oosst_core::vision::{
    Candidate, Detector, Hints, LumaFrame, Method, Quality, Roi, ScaleHints, Tracker, TrackerConfig,
};

const CAMERA: &str = "synthetic-audio-camera";
const TARGET: &str = "issf_10m_air_pistol";
/// Oriented centre of the 96×96 px synthetic camera.
const CENTRE: f64 = 47.5;

/// One candidate per frame at a fixed pixel.
struct Fixed(f64, f64);

impl Detector for Fixed {
    fn method(&self) -> Method {
        Method::D1
    }

    fn detect(&self, _frame: &LumaFrame<'_>, _roi: &Roi, _hints: &Hints) -> Vec<Candidate> {
        vec![Candidate {
            u: self.0,
            v: self.1,
            r: 10.0,
            confidence: 0.9,
            method: Method::D1,
            quality: Quality::default(),
        }]
    }
}

/// A locked scale of 2 px/mm with no zero (docs/10 §10).
fn locked() -> CalibrationParams {
    CalibrationParams {
        scale: ScaleParams {
            mode: ScaleMode::Locked,
            s_locked: Some(2.0),
            ..ScaleParams::default()
        },
        camera_id: Some(CAMERA.to_owned()),
        ..CalibrationParams::default()
    }
}

/// The aim points that a client receives for a target at raw pixel
/// (u, v), with `params` as the current calibration version.
async fn station_aims(params: CalibrationParams, u: f64, v: f64) -> Vec<(f64, f64)> {
    let camera = Arc::new(camera::CameraSettingsStore::with_test_frames(&[]));
    camera.set_calibration_versions(BTreeMap::from([(
        TARGET.to_owned(),
        Arc::new(camera::CalibrationVersion {
            id: "test-version".to_owned(),
            params,
        }),
    )]));
    let station = station_with(HubConfig::default(), Some("camera"), Arc::clone(&camera)).await;
    let hello = json!({"type": "hello", "data": {"protocol": PROTOCOL, "client_id": "calibration",
        "client_name": "Calibration test", "want": ["*"], "spike_delay": true,
        "aim_encoding": "json"}});
    let mut client = Client::connect_hello(&station, hello).await;
    let config =
        TrackerConfig::from_settings(&former_jump_settings(), 10_000, ScaleHints::default())
            .expect("tracker configuration");
    let mut tracker = Tracker::new(config);
    let detector = Fixed(u, v);
    let blank = vec![200; 96 * 96];
    let frame = LumaFrame::packed(96, 96, &blank).expect("frame");
    let started = Instant::now();
    let mut cursor = crate::inputs::CameraCursor::default();
    for k in 0..8_u64 {
        let released = tracker.process(&frame, k as i64 * 10_000, k, &detector, None);
        camera.record_test_output(CAMERA, &released, started, (96, 96));
        crate::inputs::forward_camera_samples(
            &camera,
            &station.commands,
            CAMERA,
            TARGET,
            &mut cursor,
        )
        .await;
    }
    client.collect(Duration::from_millis(400)).await;
    let aims: Vec<(f64, f64)> = client
        .others
        .iter()
        .filter(|message| message["type"] == "aim")
        .filter_map(|aim| Some((aim["data"]["x_mm"].as_f64()?, aim["data"]["y_mm"].as_f64()?)))
        .collect();
    assert!(aims.len() >= 6, "{:?}", client.others);
    aims
}

fn assert_aims(aims: &[(f64, f64)], x_mm: f64, y_mm: f64, tolerance_mm: f64) {
    for &(x, y) in aims {
        assert!(
            (x - x_mm).abs() <= tolerance_mm && (y - y_mm).abs() <= tolerance_mm,
            "aim ({x}, {y}) is not ({x_mm}, {y_mm})"
        );
    }
}

/// FR-CAL-004, FR-CAL-007: a scale is valid for its image size only. A frame
/// of another size has no aim point, and its raw size goes to the wizard,
/// which measures the scale again.
#[test]
fn fr_cal_004_a_frame_of_another_size_has_no_scale() {
    let samples = |size: (u32, u32)| {
        let camera = camera::CameraSettingsStore::with_test_frames(&[]);
        let config =
            TrackerConfig::from_settings(&former_jump_settings(), 10_000, ScaleHints::default())
                .expect("tracker configuration");
        let mut tracker = Tracker::new(config);
        let blank = vec![200; 96 * 96];
        let frame = LumaFrame::packed(96, 96, &blank).expect("frame");
        let started = Instant::now();
        for k in 0..8_u64 {
            let released = tracker.process(&frame, k as i64 * 100, k, &Fixed(CENTRE, CENTRE), None);
            camera.record_test_output(CAMERA, &released, started, size);
        }
        let live = camera.live_aims_since(CAMERA, TARGET, None, None);
        let sample = live.samples.last().expect("a sample");
        (
            sample.aim.is_some(),
            sample.unscaled,
            camera.has_scale(TARGET),
        )
    };
    assert_eq!(samples((96, 96)), (true, None, true));
    assert_eq!(samples((64, 48)), (false, Some((64, 48)), false));
}

/// AT-CAL-01 and AT-CAL-03: +10 px in u gives −5 mm in x; +10 px in v
/// (down) gives +5 mm in y.
#[tokio::test]
async fn fr_cal_001_station_scales_the_camera_offset_at_cal_01_and_03() {
    assert_aims(
        &station_aims(locked(), CENTRE + 10.0, CENTRE).await,
        -5.0,
        0.0,
        1e-6,
    );
    assert_aims(
        &station_aims(locked(), CENTRE, CENTRE + 10.0).await,
        0.0,
        5.0,
        1e-6,
    );
}

/// AT-CAL-02: the same +10 px in u with mirror_h gives +5 mm in x.
#[tokio::test]
async fn fr_cal_001_station_applies_mirror_h_at_cal_02() {
    let mirrored = CalibrationParams {
        orientation: OrientationSettings {
            mirror_h: true,
            ..OrientationSettings::default()
        },
        ..locked()
    };
    assert_aims(
        &station_aims(mirrored, CENTRE + 10.0, CENTRE).await,
        5.0,
        0.0,
        1e-6,
    );
}

/// AT-CAL-04: roll 10° and a_cam = (10, 0) mm (u − u0 = −20 px at
/// 2 px/mm) gives (9.848, −1.736) mm.
#[tokio::test]
async fn fr_cal_001_station_applies_roll_at_cal_04() {
    let rolled = CalibrationParams {
        roll_deg: 10.0,
        ..locked()
    };
    assert_aims(
        &station_aims(rolled, CENTRE - 20.0, CENTRE).await,
        9.848,
        -1.736,
        0.001,
    );
}

async fn ask<E: std::fmt::Debug>(
    commands: &mpsc::Sender<Command>,
    command: impl FnOnce(oneshot::Sender<Result<(), E>>) -> Command,
) {
    let (reply, result) = oneshot::channel();
    commands.send(command(reply)).await.expect("command");
    result.await.expect("reply").expect("accepted");
}

/// FR-CAL-015: a version change during a camera session writes a
/// `calibration_event`. Each aim chunk and each shot resolves to exactly
/// one version, and no chunk spans a change (docs/10 §8, docs/16 §4.7a).
#[tokio::test]
async fn fr_cal_015_aim_samples_resolve_to_one_version() {
    use crate::history::calibration::{NewVersion, VersionReason};
    let folder = std::env::temp_dir().join(format!("oosst-calib-events-{}", uuid::Uuid::now_v7()));
    let path = folder.join("oosst.db");
    let (store, writer) = crate::history::HistoryStore::open(path.clone()).expect("database");
    let equipment = store
        .default_equipment_id()
        .expect("read")
        .expect("default");
    let version = async |params: CalibrationParams, reason| {
        let row = writer
            .calibration_version_create(NewVersion {
                equipment_id: equipment.clone(),
                target_id: TARGET.to_owned(),
                reason,
                params,
            })
            .await
            .expect("version");
        camera::CalibrationVersion {
            id: row["id"].as_str().expect("id").to_owned(),
            params: serde_json::from_value(row["params"].clone()).expect("params"),
        }
    };
    let first = version(locked(), VersionReason::Wizard).await;
    let camera = Arc::new(camera::CameraSettingsStore::with_test_frames(&[]));
    camera.set_calibration_version(TARGET, first.clone());
    let (commands, receiver) = mpsc::channel(128);
    let (events, _) = broadcast::channel(4096);
    tokio::spawn(crate::session_actor::run_actor_with_history(
        receiver,
        events,
        Some(writer.clone()),
    ));
    ask(&commands, |reply| Command::NewSession {
        spec: NewSessionSpec {
            title: "Calibration events".into(),
            target_id: TARGET.into(),
            input_mode: "camera".into(),
            equipment_id: Some(equipment.clone()),
            ..NewSessionSpec::default()
        },
        reply,
    })
    .await;

    let config =
        TrackerConfig::from_settings(&former_jump_settings(), 10_000, ScaleHints::default())
            .expect("tracker configuration");
    let mut tracker = Tracker::new(config);
    let blank = vec![200; 96 * 96];
    let frame = LumaFrame::packed(96, 96, &blank).expect("frame");
    let started = Instant::now();
    let mut cursor = crate::inputs::CameraCursor::default();
    let mut second = None;
    for k in 0..60_u64 {
        if k == 30 {
            let nudged = CalibrationParams {
                zero_mm: [0.5, 0.0],
                ..locked()
            };
            let next = version(nudged, VersionReason::Nudge).await;
            camera.set_calibration_version(TARGET, next.clone());
            second = Some(next);
        }
        let detector = Fixed(CENTRE + 0.1 * (k % 5) as f64, CENTRE);
        let released = tracker.process(&frame, k as i64 * 10_000, k, &detector, None);
        camera.record_test_output(CAMERA, &released, started, (96, 96));
        crate::inputs::forward_camera_samples(&camera, &commands, CAMERA, TARGET, &mut cursor)
            .await;
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let second = second.expect("second version");
    ask(&commands, |reply| Command::CameraShot {
        x_mm: 0.5,
        y_mm: 0.0,
        reply,
    })
    .await;
    ask(&commands, |reply| Command::Action {
        name: "session.end".into(),
        args: Value::Null,
        reply,
    })
    .await;

    let c = rusqlite::Connection::open(&path).expect("reader");
    let (session, profile): (String, Option<String>) = c
        .query_row("SELECT id,calibration_profile_id FROM session", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .expect("session");
    let events: Vec<(i64, String)> = c
        .prepare("SELECT t_us,version_id FROM calibration_event WHERE session_id=?1 ORDER BY t_us")
        .and_then(|mut statement| {
            statement
                .query_map([&session], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect()
        })
        .expect("events");
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(events[0], (0, first.id.clone()));
    assert!(events[1].0 > 0 && events[1].1 == second.id, "{events:?}");
    let profile_of_first: String = c
        .query_row(
            "SELECT profile_id FROM calibration_version WHERE id=?1",
            [&first.id],
            |row| row.get(0),
        )
        .expect("profile");
    assert_eq!(profile, Some(profile_of_first));
    let resolve = |t_us: i64| {
        events
            .iter()
            .rev()
            .find(|(at, _)| *at <= t_us)
            .map(|(_, id)| id.clone())
    };
    let chunks: Vec<(i64, i64, Option<String>)> = c
        .prepare(
            "SELECT k.t0_us,k.t1_us,k.calib_version_id FROM stream_chunk k
            JOIN stream m ON m.id=k.stream_id WHERE m.session_id=?1 ORDER BY k.chunk_index",
        )
        .and_then(|mut statement| {
            statement
                .query_map([&session], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })?
                .collect()
        })
        .expect("chunks");
    let mut seen = std::collections::BTreeSet::new();
    for (t0_us, t1_us, version_id) in &chunks {
        assert_eq!(*version_id, resolve(*t0_us), "{chunks:?} {events:?}");
        assert_eq!(resolve(*t1_us), resolve(*t0_us), "a chunk spans a change");
        seen.extend(version_id.clone());
    }
    assert_eq!(seen.len(), 2, "both versions have samples: {chunks:?}");
    let (shot_t_us, shot_version): (i64, Option<String>) = c
        .query_row(
            "SELECT t_shot_us,calib_version_id FROM shot WHERE session_id=?1",
            [&session],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("shot");
    assert_eq!(shot_version, resolve(shot_t_us));
    assert_eq!(shot_version, Some(second.id));
    drop((c, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// A station with an empty library, the default equipment and a session
/// actor.
struct ManualRig {
    folder: std::path::PathBuf,
    store: Arc<crate::history::HistoryStore>,
    writer: crate::history::HistoryWriter,
    camera: Arc<camera::CameraSettingsStore>,
    commands: mpsc::Sender<Command>,
    state: AppState,
}

fn manual_rig() -> ManualRig {
    let folder = std::env::temp_dir().join(format!("oosst-calib-manual-{}", uuid::Uuid::now_v7()));
    let (store, writer) =
        crate::history::HistoryStore::open(folder.join("oosst.db")).expect("database");
    let equipment = store
        .default_equipment_id()
        .expect("read")
        .expect("default");
    let camera = Arc::new(camera::CameraSettingsStore::with_test_frames(&[]));
    camera.set_test_equipment(&equipment);
    let (commands, receiver) = mpsc::channel(16);
    let (events, _) = broadcast::channel(256);
    tokio::spawn(crate::session_actor::run_actor(receiver, events.clone()));
    let stats = Arc::new(StationStats::new());
    let state = AppState {
        sensors: Arc::default(),
        history: Some(Arc::clone(&store)),
        commands: commands.clone(),
        events,
        camera_settings: Arc::clone(&camera),
        app_settings: Arc::new(app_settings::AppSettingsStore::load_from(
            folder.join("app-settings.json"),
        )),
        audio: Arc::new(audio::AudioService::new()),
        hub: Hub::new(HubConfig::default(), Arc::clone(&stats)),
        pairing: crate::pairing::Pairing::system(),
        network: crate::network_api::NetworkState::local(),
        mode: crate::hub_mode::StationMode::Station,
        stations: None,
        stats,
    };
    ManualRig {
        folder,
        store,
        writer,
        camera,
        commands,
        state,
    }
}

/// FR-CAL-015: `PATCH /api/v1/calibration-profiles/{id}` stores the values
/// of an earlier version as a new `manual` version. The camera path uses
/// them, also the reference pixel and the lens of the version.
#[tokio::test]
async fn fr_cal_015_restore_makes_the_values_of_an_earlier_version_current() {
    use crate::calibration_api::restore;
    use axum::{extract::Path, extract::State, response::IntoResponse, Json};
    let ManualRig {
        folder,
        store,
        writer,
        camera,
        commands,
        state,
    } = manual_rig();
    // Version 1 has 2 px/mm. Version 2 moves the reference pixel by 10 px
    // and has other lens values.
    let first = locked();
    let second = CalibrationParams {
        reference_px: Some([CENTRE - 10.0, CENTRE]),
        lens: Some(oosst_core::settings::LensSettings {
            focal_mm: Some(25.0),
            ..Default::default()
        }),
        ..locked()
    };
    for params in [&first, &second] {
        let changed = crate::calibration_sync::change(
            &state,
            TARGET,
            crate::history::calibration::VersionReason::Wizard,
            |values| *values = params.clone(),
        );
        assert!(changed.await.expect("version"));
    }
    let profile = store.calibration_profiles().expect("profiles")[0]["id"]
        .as_str()
        .expect("profile")
        .to_owned();
    let versions = store.calibration_versions(&profile).expect("versions");
    let id = |index: usize| versions[index]["id"].clone();
    let send = |profile: &str, body: Value| {
        restore(
            State(state.clone()),
            Path(profile.to_owned()),
            Json(serde_json::from_value(body).expect("request")),
        )
    };
    let current = || {
        let version = camera.calibration_version(TARGET).expect("current version");
        (version.id.clone(), version.params.clone())
    };
    assert_eq!(current().1, second);

    let Json(answer) = send(&profile, json!({"restore_version_id": id(0)}))
        .await
        .expect("restore");
    assert_eq!(answer["version"]["reason"], "manual", "{answer}");
    assert_eq!(answer["version"]["parent_id"], id(1), "{answer}");
    assert_eq!(answer["version"]["params"], versions[0]["params"]);
    assert_eq!(current(), (text(&answer["version"]["id"]), first.clone()));
    // A target 10 px to the right of the centre: the aim point is on the
    // left (docs/10 §4.3).
    assert_aims(
        &station_aims(current().1, CENTRE + 10.0, CENTRE).await,
        -5.0,
        0.0,
        1e-6,
    );
    // The reference pixel and the lens come back with their version.
    let Json(answer) = send(&profile, json!({"restore_version_id": id(1)}))
        .await
        .expect("restore");
    assert_eq!(current(), (text(&answer["version"]["id"]), second));
    assert_aims(
        &station_aims(current().1, CENTRE + 10.0, CENTRE).await,
        -10.0,
        0.0,
        1e-6,
    );
    // The current values create no version.
    let Json(same) = send(&profile, json!({"restore_version_id": id(1)}))
        .await
        .expect("same values");
    assert_eq!(same["version"]["id"], answer["version"]["id"]);
    let count = || {
        store
            .calibration_versions(&profile)
            .expect("versions")
            .len()
    };
    assert_eq!(count(), 4);

    let status = |result: Result<Json<Value>, crate::shooters_api::ApiError>| {
        result.map_or_else(|error| error.into_response().status().as_u16(), |_| 200)
    };
    for (profile, body, expected) in [
        (
            profile.as_str(),
            json!({"restore_version_id": "unknown"}),
            400,
        ),
        ("unknown", json!({"restore_version_id": id(0)}), 404),
    ] {
        assert_eq!(
            status(send(profile, body.clone()).await),
            expected,
            "{body}"
        );
    }
    // The profile of another equipment, then a running session.
    let equipment = camera.equipment().expect("equipment").0;
    camera.set_test_equipment("other");
    let body = json!({"restore_version_id": id(0)});
    assert_eq!(status(send(&profile, body.clone()).await), 409);
    camera.set_test_equipment(&equipment);
    // docs/10 §8: a version applies to its camera only.
    camera.select_test_camera("second-camera", TARGET, 4.0);
    assert_eq!(status(send(&profile, body.clone()).await), 409);
    camera.select_test_camera(CAMERA, TARGET, 1.0);
    let (reply, result) = oneshot::channel();
    let spec = NewSessionSpec {
        title: "Restore".into(),
        target_id: TARGET.into(),
        input_mode: "simulator".into(),
        ..NewSessionSpec::default()
    };
    commands
        .send(Command::NewSession { spec, reply })
        .await
        .expect("command");
    result.await.expect("reply").expect("session");
    assert_eq!(status(send(&profile, body).await), 409);
    assert_eq!(count(), 4, "a refused restore stores no version");
    drop((state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAL-015, FR-PRO-002: a change of the current equipment of a running
/// station gives the versions of the new equipment to the camera path. The
/// versions of the other equipment stay in the library.
#[tokio::test]
async fn fr_cal_015_equipment_change_loads_the_versions_of_the_new_equipment() {
    use crate::equipment_api::{select, CurrentRequest};
    use axum::{extract::State, Json};
    let ManualRig {
        folder,
        store,
        writer,
        camera,
        state,
        ..
    } = manual_rig();
    let first = camera.equipment().expect("equipment").0;
    let patch = serde_json::from_value(json!({ "name": "Second" })).expect("patch");
    let row = writer.equipment_create(patch).await.expect("equipment");
    let second = text(&row["id"]);
    let choose = async |id: &str| {
        let request = serde_json::from_value::<CurrentRequest>(json!({ "id": id }));
        let answer = select(State(state.clone()), Json(request.expect("request"))).await;
        assert_eq!(answer.expect("equipment").0["current_id"], id);
    };
    let change = |params: CalibrationParams| {
        crate::calibration_sync::change(
            &state,
            TARGET,
            crate::history::calibration::VersionReason::Wizard,
            |values| *values = params,
        )
    };
    let zero = |x_mm: f64| CalibrationParams {
        zero_mm: [x_mm, 0.0],
        ..locked()
    };
    let version = || camera.calibration_version(TARGET).map(|v| v.params.clone());

    choose(&first).await;
    assert_eq!(version(), None, "no version yet");
    change(zero(1.0)).await.expect("version of the first");
    choose(&second).await;
    assert_eq!(version(), None, "the second equipment has no version");
    change(zero(2.0)).await.expect("version of the second");
    choose(&first).await;
    assert_eq!(version(), Some(zero(1.0)));
    choose(&second).await;
    assert_eq!(version(), Some(zero(2.0)));
    let profiles = store.calibration_profiles().expect("profiles");
    assert_eq!(profiles.len(), 2, "one profile for each equipment");
    drop((state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-PRO-002: a change of the current profile and a settings patch at the
/// same time do not lose a value. The stored profile and the settings in
/// use are the same.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fr_pro_002_a_profile_change_and_a_settings_patch_at_the_same_time_agree() {
    use crate::equipment_api::{patch_settings, select, update, CurrentRequest};
    use axum::{
        extract::{Path, State},
        Json,
    };
    let ManualRig {
        folder,
        store,
        writer,
        camera,
        state,
        ..
    } = manual_rig();
    let id = camera.equipment().expect("equipment").0;
    let request = serde_json::from_value::<CurrentRequest>(json!({ "id": id }));
    let answer = select(State(state.clone()), Json(request.expect("request"))).await;
    assert!(answer.is_ok());
    for round in 0..20_u32 {
        let (threshold, inliers) = (60 + round, 21 + round);
        let profile = tokio::spawn(update(
            State(state.clone()),
            Path(id.clone()),
            axum::Json(
                serde_json::from_value(json!({"notes": format!("round {round}")})).expect("patch"),
            ),
        ));
        let detection = json!({"detection": {"d1": {"threshold": threshold}}});
        let layer = tokio::spawn(update(
            State(state.clone()),
            Path(id.clone()),
            axum::Json(serde_json::from_value(detection).expect("patch")),
        ));
        let other = state.clone();
        let patch = tokio::spawn(async move {
            patch_settings(&other, json!({"d2": {"ransac_iters": inliers}})).await
        });
        assert!(profile.await.expect("task").is_ok());
        assert!(layer.await.expect("task").is_ok());
        patch.await.expect("task").expect("patch");
        let row = store.equipment(&id).expect("read").expect("row");
        let mut stored = row["detection"].clone();
        oosst_core::settings::merge_patch(&mut stored, &row["audio"]);
        assert_eq!(stored, *state.app_settings.equipment_layer(), "{round}");
        let settings = state.app_settings.current();
        assert_eq!(
            json!(settings.d1.threshold),
            row["detection"]["d1"]["threshold"],
            "{round}"
        );
    }
    drop((state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAL-015: a version belongs to one camera. The selection of another
/// camera makes the newest version of that camera current, or its
/// calibration when it has no version. No value of the former camera stays.
#[tokio::test]
async fn fr_cal_015_the_selection_of_another_camera_uses_the_values_of_that_camera() {
    let ManualRig {
        folder,
        store,
        writer,
        camera,
        state,
        ..
    } = manual_rig();
    crate::calibration_sync::import(&state)
        .await
        .expect("import");
    let change = async |roll_deg: f64, x_mm: f64| {
        crate::calibration_sync::change(
            &state,
            TARGET,
            crate::history::calibration::VersionReason::Wizard,
            |values| {
                values.zero_mm = [x_mm, 0.0];
                values.roll_deg = roll_deg;
                values.av_offset_us = (roll_deg * 1_000.0) as i32;
            },
        )
        .await
        .expect("change")
    };
    let current = || {
        let params = camera
            .calibration_version(TARGET)
            .expect("version")
            .params
            .clone();
        (
            params.scale.s_locked.expect("scale"),
            params.zero_mm[0],
            params.roll_deg,
            params.av_offset_us,
        )
    };
    let select = async |id: &str| {
        camera.select_test_camera(id, TARGET, 4.0);
        crate::camera_api::apply_selected_camera(
            &state,
            crate::calibration_sync::turn(&state).await,
        )
        .await
        .expect("selection");
    };
    let offset = || state.app_settings.current().av_offset_us;
    change(3.0, 1.0).await;
    assert_eq!(current(), (1.0, 1.0, 3.0, 3_000));
    select("second-camera").await;
    assert_eq!(current(), (4.0, 0.0, 0.0, 0));
    assert_eq!(offset(), 0, "FR-SHOT-007: the settings show the offset");
    change(-2.0, 0.5).await;
    select(CAMERA).await;
    assert_eq!(offset(), 3_000);
    assert_eq!(current(), (1.0, 1.0, 3.0, 3_000));
    select("second-camera").await;
    assert_eq!(current(), (4.0, 0.5, -2.0, -2_000));
    let id = camera
        .calibration_version(TARGET)
        .expect("version")
        .id
        .clone();
    select("second-camera").await;
    let same = camera.calibration_version(TARGET).expect("version");
    assert_eq!(same.id, id, "the same camera adds no version");

    // A camera without a calibration of the target has no version.
    camera.select_test_camera("third-camera", "another_target", 4.0);
    crate::camera_api::apply_selected_camera(&state, crate::calibration_sync::turn(&state).await)
        .await
        .expect("selection");
    assert!(camera.calibration_version(TARGET).is_none());
    drop((same, state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-SHOT-007, docs/09 §6.1: the A/V offset belongs to the camera and the
/// microphone. The value of the settings goes to each target. An older
/// station stored a tap test for one target only: its offset goes to the
/// other targets and to the settings at the next start.
#[tokio::test]
async fn fr_shot_007_the_av_offset_is_the_same_for_all_targets_and_the_settings() {
    const OTHER: &str = "issf_10m_air_rifle";
    let ManualRig {
        folder,
        store,
        writer,
        camera,
        state,
        ..
    } = manual_rig();
    let change = async |target: &str, offset_us: i32| {
        crate::calibration_sync::change(
            &state,
            target,
            crate::history::calibration::VersionReason::Wizard,
            |values| {
                values.av_offset_us = offset_us;
                values.zero_mm = [1.0, 0.0];
            },
        )
        .await
        .expect("change")
    };
    let offsets = || {
        let of = |target| {
            let version = camera.calibration_version(target).expect("version");
            assert_eq!(version.params.zero_mm, [1.0, 0.0], "the other values stay");
            version.params.av_offset_us
        };
        (
            of(TARGET),
            of(OTHER),
            state.app_settings.current().av_offset_us,
        )
    };
    let start = async || {
        crate::calibration_sync::import(&state)
            .await
            .expect("import")
    };
    // A tap test of an older station, then a version of another target.
    change(TARGET, 12_000).await;
    change(OTHER, 0).await;
    assert_eq!(offsets(), (12_000, 0, 0));
    start().await;
    assert_eq!(offsets(), (12_000, 12_000, 12_000));
    let id = |target| {
        camera
            .calibration_version(target)
            .expect("version")
            .id
            .clone()
    };
    let before = (id(TARGET), id(OTHER));
    start().await;
    assert_eq!((id(TARGET), id(OTHER)), before, "no new version");

    // Settings → Sound.
    let patch = async |patch: serde_json::Value| {
        crate::equipment_api::patch_settings(&state, patch)
            .await
            .expect("patch")
    };
    patch(json!({"av_offset_us": 5_000})).await;
    assert_eq!(offsets(), (5_000, 5_000, 5_000));
    patch(json!({"audio": {"refractory_ms": 600}})).await;
    assert_eq!(offsets(), (5_000, 5_000, 5_000));
    patch(json!({"av_offset_us": 0})).await;
    assert_eq!(offsets(), (0, 0, 0));
    start().await;
    assert_eq!(offsets(), (0, 0, 0), "0 is a value of the user");

    // The next tap test applies to each target.
    change(OTHER, 9_000).await;
    crate::calibration_sync::share_av_offset(
        &state,
        9_000,
        crate::history::calibration::VersionReason::Wizard,
    )
    .await
    .expect("share");
    assert_eq!(offsets(), (9_000, 9_000, 9_000));
    drop((state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAL-015, docs/10 §8: after a change of the equipment profile, the
/// import of the next start does not put the values of the former profile
/// into the new one. The profiles have no camera part, as the profiles that
/// the web page creates. A profile that was calibrated with another camera
/// does not change the calibration of the selected camera.
#[tokio::test]
async fn fr_cal_015_an_equipment_change_keeps_the_values_of_each_profile_and_camera() {
    use crate::equipment_api::{select, CurrentRequest};
    use axum::{extract::State, Json};
    let ManualRig {
        folder,
        store,
        writer,
        camera,
        state,
        ..
    } = manual_rig();
    let first = camera.equipment().expect("equipment").0;
    let patch = serde_json::from_value(json!({ "name": "Second" })).expect("patch");
    let row = writer.equipment_create(patch).await.expect("equipment");
    let second = text(&row["id"]);
    let choose = async |id: &str| {
        let request = serde_json::from_value::<CurrentRequest>(json!({ "id": id }));
        let answer = select(State(state.clone()), Json(request.expect("request"))).await;
        assert_eq!(answer.expect("equipment").0["current_id"], id);
    };
    let zero = async |x_mm: f64| {
        crate::calibration_sync::change(
            &state,
            TARGET,
            crate::history::calibration::VersionReason::Nudge,
            |values| values.zero_mm = [x_mm, 0.0],
        )
        .await
        .expect("nudge")
    };
    let current = || {
        let version = camera.calibration_version(TARGET).expect("version");
        (version.params.scale.s_locked, version.params.zero_mm[0])
    };
    let start = async || {
        crate::calibration_sync::import(&state)
            .await
            .expect("import");
        current()
    };
    let select_camera = async |id: &str| {
        camera.select_test_camera(id, TARGET, 4.0);
        crate::camera_api::apply_selected_camera(
            &state,
            crate::calibration_sync::turn(&state).await,
        )
        .await
        .expect("selection");
    };
    let file_zeros = || {
        let settings = camera.snapshot();
        let zeros = settings.calibrations.values();
        zeros.map(|camera| camera.zero_x_mm).collect::<Vec<_>>()
    };
    zero(1.0).await;
    assert_eq!(file_zeros(), [1.0]);
    // A profile without a version does not get the zero of the former one,
    // also not at the next start.
    let patch = serde_json::from_value(json!({ "name": "New" })).expect("patch");
    let row = writer.equipment_create(patch).await.expect("equipment");
    choose(&text(&row["id"])).await;
    assert!(camera.calibration_version(TARGET).is_none());
    assert_eq!(file_zeros(), [0.0]);
    assert_eq!(start().await, (Some(1.0), 0.0));
    choose(&first).await;
    assert_eq!(current(), (Some(1.0), 1.0));
    choose(&second).await;
    zero(2.0).await;
    choose(&first).await;
    assert_eq!(start().await, (Some(1.0), 1.0));
    choose(&second).await;
    assert_eq!(start().await, (Some(1.0), 2.0));

    // The first profile gets another camera. The second profile then takes
    // the calibration of this camera, and each zero stays in its profile.
    choose(&first).await;
    select_camera("second-camera").await;
    assert_eq!(current(), (Some(4.0), 0.0));
    zero(5.0).await;
    choose(&second).await;
    assert_eq!(current(), (Some(4.0), 0.0));
    zero(6.0).await;
    choose(&first).await;
    assert_eq!(start().await, (Some(4.0), 5.0));
    choose(&second).await;
    assert_eq!(start().await, (Some(4.0), 6.0));
    // The first camera has the values of both profiles from before.
    select_camera(CAMERA).await;
    assert_eq!(current(), (Some(1.0), 2.0));
    choose(&first).await;
    assert_eq!(start().await, (Some(1.0), 1.0));
    drop((state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAL-015, A12: a version of an older station does not name its camera.
/// The start of the station gives it the selected camera once, and a later
/// selection of another camera and back keeps all its values.
#[tokio::test]
async fn fr_cal_015_a_version_without_a_camera_gets_the_selected_camera_at_the_start() {
    use crate::history::calibration::{NewVersion, VersionReason};
    let ManualRig {
        folder,
        store,
        writer,
        camera,
        state,
        ..
    } = manual_rig();
    let old = CalibrationParams {
        roll_deg: 3.0,
        camera_id: None,
        ..CalibrationParams::default()
    };
    let scale = ScaleParams {
        mode: ScaleMode::Locked,
        s_locked: Some(1.0),
        ..ScaleParams::default()
    };
    writer
        .calibration_version_create(NewVersion {
            equipment_id: camera.equipment().expect("equipment").0,
            target_id: TARGET.to_owned(),
            reason: VersionReason::Wizard,
            params: CalibrationParams { scale, ..old },
        })
        .await
        .expect("version of an older station");
    let import = async || {
        crate::calibration_sync::import(&state)
            .await
            .expect("import");
        let version = camera.calibration_version(TARGET).expect("version");
        assert_eq!(version.params.camera_id.as_deref(), Some(CAMERA));
        assert_eq!(version.params.roll_deg, 3.0);
        version.id.clone()
    };
    let id = import().await;
    assert_eq!(import().await, id, "one new version only");
    camera.select_test_camera("second-camera", TARGET, 4.0);
    crate::camera_api::apply_selected_camera(&state, crate::calibration_sync::turn(&state).await)
        .await
        .expect("selection");
    let version = camera.calibration_version(TARGET).expect("version");
    assert_eq!(version.params.roll_deg, 0.0);
    camera.select_test_camera(CAMERA, TARGET, 1.0);
    import().await;
    drop((version, state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

fn text(value: &Value) -> String {
    value.as_str().expect("text").to_owned()
}

/// FR-CAL-002, FR-CAL-005, FR-CAL-015: a manual orientation and roll
/// change (`PATCH /api/v1/calibration-profiles/current`) creates a
/// `manual` version. The camera path applies it: with rotate 90 and roll
/// 5°, +10 px in u is a_cam = (0, 10) mm at 1 px/mm, and the aim point is
/// R(−5°)·a_cam = (0.872, 9.962) mm.
#[tokio::test]
async fn fr_cal_015_manual_rotate_90_and_roll_5_create_a_version() {
    use crate::calibration_api::update_current;
    use axum::{extract::State, response::IntoResponse, Json};
    let ManualRig {
        folder,
        store,
        writer,
        camera,
        commands,
        state,
    } = manual_rig();
    let patch = |body: Value| update_current(State(state.clone()), Json(body));
    let status = |result: Result<Json<Value>, crate::shooters_api::ApiError>| {
        result.map_or_else(|error| error.into_response().status().as_u16(), |_| 200)
    };

    let body = json!({"target_id": TARGET, "orientation": {"rotate": 90}, "roll_deg": 5.0});
    let Json(current) = patch(body.clone()).await.expect("manual change");
    let version = &current["version"];
    assert_eq!(version["reason"], "manual", "{current}");
    assert_eq!(version["params"]["orientation"]["rotate"], 90);
    assert_eq!(version["params"]["roll_deg"], 5.0);
    assert_eq!(version["params"]["scale"]["s_locked"], 1.0, "camera scale");
    let params = camera
        .calibration_version(TARGET)
        .expect("current version")
        .params
        .clone();
    assert_eq!(
        serde_json::to_value(&params).expect("params"),
        version["params"]
    );
    assert_aims(
        &station_aims(params, CENTRE + 10.0, CENTRE).await,
        10.0 * libm::sin(5f64.to_radians()),
        10.0 * libm::cos(5f64.to_radians()),
        1e-6,
    );

    // The same values create no version; invalid values are refused.
    let Json(same) = patch(body).await.expect("same values");
    assert_eq!(same["version"]["id"], version["id"]);
    // A roll without an orientation keeps the orientation.
    let Json(roll) = patch(json!({"target_id": TARGET, "roll_deg": 4.0}))
        .await
        .expect("roll only");
    assert_eq!(roll["version"]["params"]["orientation"]["rotate"], 90);
    assert_eq!(roll["version"]["params"]["roll_deg"], 4.0);
    for invalid in [
        json!({"target_id": TARGET, "roll_deg": 45.5}),
        json!({"target_id": TARGET, "orientation": {"rotate": 45}}),
        json!({"target_id": TARGET, "orientation": {"spin": true}}),
        json!({"target_id": "unknown", "roll_deg": 1.0}),
        json!({"roll_deg": 1.0}),
    ] {
        assert_eq!(status(patch(invalid).await), 400);
    }
    // During a session the change applies from now, as a wizard step.
    let (reply, result) = oneshot::channel();
    let spec = NewSessionSpec {
        title: "Manual calibration".into(),
        target_id: TARGET.into(),
        input_mode: "simulator".into(),
        ..NewSessionSpec::default()
    };
    commands
        .send(Command::NewSession { spec, reply })
        .await
        .expect("command");
    result.await.expect("reply").expect("session");
    let body = json!({"target_id": TARGET, "roll_deg": 1.0});
    let Json(live) = patch(body).await.expect("change during a session");
    assert_eq!(live["version"]["reason"], "manual", "{live}");
    assert_eq!(live["version"]["params"]["roll_deg"], 1.0);
    assert_eq!(
        live["version"]["params"]["orientation"]["rotate"], 90,
        "only the roll changes"
    );
    let version = camera.calibration_version(TARGET).expect("live version");
    assert_eq!(version.params.roll_deg, 1.0, "the camera path uses it");
    let profile = current["profile"]["id"].as_str().expect("profile");
    assert_eq!(
        store.calibration_versions(profile).expect("versions").len(),
        3
    );
    drop((state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// Sends frames `ks` of a target near the centre through the camera path.
async fn feed(
    camera: &camera::CameraSettingsStore,
    commands: &mpsc::Sender<Command>,
    tracker: &mut Tracker,
    cursor: &mut crate::inputs::CameraCursor,
    started: Instant,
    ks: std::ops::Range<u64>,
) {
    let blank = vec![200; 96 * 96];
    let frame = LumaFrame::packed(96, 96, &blank).expect("frame");
    for k in ks {
        let detector = Fixed(CENTRE + 0.1 * (k % 5) as f64, CENTRE);
        let released = tracker.process(&frame, k as i64 * 10_000, k, &detector, None);
        camera.record_test_output(CAMERA, &released, started, (96, 96));
        crate::inputs::forward_camera_samples(camera, commands, CAMERA, TARGET, cursor).await;
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// FR-CAL-014 "Zero changes at the same time": four devices nudge the zero
/// of a camera session at the same time. The stored zero moves four steps,
/// as the shots of the session do.
#[tokio::test]
async fn fr_cal_014_zero_changes_at_the_same_time_all_count() {
    use crate::zero::{change_zero, ZeroRequest};
    use axum::{extract::State, Json};
    use oosst_core::correction::{CorrectionScope, NudgeArrow, ZeroChange};
    let ManualRig {
        folder,
        store,
        writer,
        camera,
        commands,
        state,
    } = manual_rig();
    crate::calibration_sync::import(&state)
        .await
        .expect("import");
    ask(&commands, |reply| Command::NewSession {
        spec: NewSessionSpec {
            title: "Zero changes".into(),
            target_id: TARGET.into(),
            input_mode: "camera".into(),
            ..NewSessionSpec::default()
        },
        reply,
    })
    .await;
    let nudge = || {
        let request = ZeroRequest {
            change: ZeroChange::Nudge {
                direction: NudgeArrow::Right,
                step_mm: 0.5,
            },
            scope: Some(CorrectionScope::Session),
        };
        change_zero(State(state.clone()), Json(request))
    };
    let answers = tokio::join!(nudge(), nudge(), nudge(), nudge());
    for answer in [answers.0, answers.1, answers.2, answers.3] {
        let _ = answer.expect("nudge");
    }
    let session = crate::session_api::snapshot(&state).await.expect("session");
    let moved: f64 = session.corrections.iter().map(|c| c.dx_mm).sum();
    let version = camera.calibration_version(TARGET).expect("version");
    assert_eq!((moved, version.params.zero_mm), (2.0, [2.0, 0.0]));
    drop((state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAL-012, FR-CAL-011, FR-CAL-015: in a camera session, a nudge one
/// step right (`POST /api/v1/session/zero`) adds `calibration.nudge_step_mm`
/// to zero x and stores a `nudge` version. A numeric zero entry stores a
/// `manual` version and a last-shot correction a `last_shot` version. The
/// session records an event for each version (docs/10 §6.6, §8).
#[tokio::test]
async fn fr_cal_012_nudge_creates_a_version() {
    use crate::zero::{change_zero, ZeroRequest};
    use axum::{extract::State, Json};
    use oosst_core::correction::{CorrectionScope, NudgeArrow, ZeroChange};
    let folder = std::env::temp_dir().join(format!("oosst-calib-nudge-{}", uuid::Uuid::now_v7()));
    let path = folder.join("oosst.db");
    let (store, writer) = crate::history::HistoryStore::open(path.clone()).expect("database");
    let equipment = store
        .default_equipment_id()
        .expect("read")
        .expect("default");
    let camera = Arc::new(camera::CameraSettingsStore::with_test_frames(&[]));
    camera.set_test_equipment(&equipment);
    let (commands, receiver) = mpsc::channel(128);
    let (events, _) = broadcast::channel(4096);
    tokio::spawn(crate::session_actor::run_actor_with_history(
        receiver,
        events.clone(),
        Some(writer.clone()),
    ));
    let stats = Arc::new(StationStats::new());
    let state = AppState {
        sensors: Arc::default(),
        history: Some(Arc::clone(&store)),
        commands: commands.clone(),
        events,
        camera_settings: Arc::clone(&camera),
        app_settings: Arc::new(app_settings::AppSettingsStore::load_from(
            folder.join("app-settings.json"),
        )),
        audio: Arc::new(audio::AudioService::new()),
        hub: Hub::new(HubConfig::default(), Arc::clone(&stats)),
        pairing: crate::pairing::Pairing::system(),
        network: crate::network_api::NetworkState::local(),
        mode: crate::hub_mode::StationMode::Station,
        stations: None,
        stats,
    };
    crate::calibration_sync::import(&state)
        .await
        .expect("import");
    let current = || {
        let version = camera.calibration_version(TARGET).expect("version");
        let row = store
            .calibration_current(&equipment, TARGET)
            .expect("read")
            .expect("profile");
        assert_eq!(row["version"]["id"], version.id.as_str());
        (
            version.id.clone(),
            row["version"]["reason"].clone(),
            version.params.zero_mm,
        )
    };
    let (import, reason, zero) = current();
    assert_eq!((reason, zero), (json!("import"), [0.0, 0.0]));
    ask(&commands, |reply| Command::NewSession {
        spec: NewSessionSpec {
            title: "Zero changes".into(),
            target_id: TARGET.into(),
            input_mode: "camera".into(),
            equipment_id: Some(equipment.clone()),
            ..NewSessionSpec::default()
        },
        reply,
    })
    .await;
    let config =
        TrackerConfig::from_settings(&former_jump_settings(), 10_000, ScaleHints::default())
            .expect("tracker configuration");
    let mut tracker = Tracker::new(config);
    let mut cursor = crate::inputs::CameraCursor::default();
    let started = Instant::now();
    feed(
        &camera,
        &commands,
        &mut tracker,
        &mut cursor,
        started,
        0..10,
    )
    .await;

    // One step right.
    let step_mm = oosst_core::settings::Settings::default()
        .calibration
        .nudge_step_mm;
    let zero = |change| {
        change_zero(
            State(state.clone()),
            Json(ZeroRequest {
                change,
                scope: Some(CorrectionScope::FromNow),
            }),
        )
    };
    let Json(nudged) = zero(ZeroChange::Nudge {
        direction: NudgeArrow::Right,
        step_mm,
    })
    .await
    .expect("nudge");
    assert_eq!(nudged["camera_zero"]["zero_x_mm"], step_mm);
    let (nudge, reason, zero_mm) = current();
    assert_eq!((reason, zero_mm), (json!("nudge"), [step_mm, 0.0]));
    feed(
        &camera,
        &commands,
        &mut tracker,
        &mut cursor,
        started,
        10..20,
    )
    .await;

    // Numeric zero entry.
    let _ = zero(ZeroChange::Set {
        x_mm: 1.0,
        y_mm: -1.0,
    })
    .await
    .expect("numeric zero");
    let (manual, reason, zero_mm) = current();
    assert_eq!((reason, zero_mm), (json!("manual"), [1.0, -1.0]));
    feed(
        &camera,
        &commands,
        &mut tracker,
        &mut cursor,
        started,
        20..30,
    )
    .await;

    // Last-shot correction: Z_new = Z_old + (p_click − p_last).
    ask(&commands, |reply| Command::CameraShot {
        x_mm: 2.0,
        y_mm: 0.0,
        reply,
    })
    .await;
    let body = serde_json::from_value(json!({"x_mm": 0.0, "y_mm": 0.5})).expect("request");
    let _ = crate::session_api::correct_shot(State(state.clone()), Json(body))
        .await
        .expect("correction");
    let (last_shot, reason, zero_mm) = current();
    assert_eq!((reason, zero_mm), (json!("last_shot"), [-1.0, -0.5]));

    // FR-CAL-011 "Zero outside the range of the settings": the check uses Z
    // of the camera calibration. This shift alone is in the range.
    let before = crate::session_api::snapshot(&state).await.expect("session");
    let x_mm = before.shots.last().expect("shot").x_mm - 499.5;
    let body = serde_json::from_value(json!({"x_mm": x_mm, "y_mm": 0.0})).expect("request");
    let refused = crate::session_api::correct_shot(State(state.clone()), Json(body)).await;
    assert_eq!(refused.expect_err("out of range").0, 409);
    let after = crate::session_api::snapshot(&state).await.expect("session");
    assert_eq!(
        (after.shots.last().map(|shot| shot.x_mm), current().2),
        (before.shots.last().map(|shot| shot.x_mm), [-1.0, -0.5]),
        "nothing moved"
    );
    feed(
        &camera,
        &commands,
        &mut tracker,
        &mut cursor,
        started,
        30..40,
    )
    .await;

    // NFR-REL-008: the client leaves before the answer. The change in the
    // session also goes to the camera.
    let app = axum::Router::new()
        .route("/zero", axum::routing::post(change_zero))
        .route_layer(axum::middleware::from_fn(crate::router::change_task))
        .with_state(state.clone());
    let body = json!({"change": {"kind": "set", "x_mm": 3.0, "y_mm": 4.0}, "scope": "from_now"});
    let request = axum::http::Request::post("/zero")
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body.to_string()))
        .expect("request");
    let left = tower::ServiceExt::oneshot(app, request);
    let left = tokio::time::timeout(Duration::ZERO, left).await;
    assert!(left.is_err(), "the answer came at once");
    let stored = tokio::time::timeout(Duration::from_secs(10), async {
        let zero = || camera.calibration_version(TARGET).map(|v| v.params.zero_mm);
        while zero() != Some([3.0, 4.0]) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    stored.await.expect("the camera has the zero");
    ask(&commands, |reply| Command::Action {
        name: "session.end".into(),
        args: Value::Null,
        reply,
    })
    .await;

    let c = rusqlite::Connection::open(&path).expect("reader");
    // (version, reason, parent, zero) of each event in resolution order.
    let recorded: Vec<(String, String, Option<String>, String)> = c
        .prepare(
            "SELECT e.version_id,v.reason,v.parent_id,json_extract(v.params_json,'$.zero_mm')
            FROM calibration_event e JOIN calibration_version v ON v.id=e.version_id
            ORDER BY e.t_us,e.rowid",
        )
        .and_then(|mut statement| {
            statement
                .query_map([], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })?
                .collect()
        })
        .expect("events");
    let changes: Vec<&String> = recorded
        .iter()
        .filter(|(id, reason, ..)| reason != "last_shot" || *id == last_shot)
        .map(|(id, ..)| id)
        .collect();
    assert_eq!(changes, [&import, &nudge, &manual, &last_shot]);
    // The last-shot correction (from_shot) moved the samples since the
    // episode start of the shot. Each version in force since then gets a
    // `last_shot` copy with Z + Δ, Δ = (−2, 0.5) (docs/16 §4.7a).
    let copies: Vec<(Option<String>, String)> = recorded
        .iter()
        .filter(|(id, reason, ..)| reason == "last_shot" && *id != last_shot)
        .map(|(_, _, parent, zero)| (parent.clone(), zero.clone()))
        .collect();
    assert_eq!(
        copies,
        [
            (Some(import), "[-2.0,0.5]".to_owned()),
            (Some(nudge), format!("[{},0.5]", step_mm - 2.0)),
            (Some(manual), "[-1.0,-0.5]".to_owned()),
        ]
    );
    drop((c, state, store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAL-015, docs/10 §8: the current version is the source of truth for
/// Z and the scale. After a wizard MPI zero and scale lock, a nudge, a
/// numeric zero and a last-shot correction start from the zero of the
/// version and keep its scale. The camera calibration in the settings file
/// has another zero and scale.
#[tokio::test]
async fn fr_cal_015_changes_after_the_wizard_keep_its_zero_and_scale() {
    use crate::history::calibration::VersionReason;
    use crate::zero::{change_zero, ZeroRequest};
    use axum::{extract::State, Json};
    use oosst_core::correction::{CorrectionScope, NudgeArrow, ZeroChange};
    let folder = std::env::temp_dir().join(format!("oosst-calib-truth-{}", uuid::Uuid::now_v7()));
    let (store, writer) =
        crate::history::HistoryStore::open(folder.join("oosst.db")).expect("database");
    let equipment = store
        .default_equipment_id()
        .expect("read")
        .expect("default");
    let camera = Arc::new(camera::CameraSettingsStore::with_test_frames(&[]));
    camera.set_test_equipment(&equipment);
    let (commands, receiver) = mpsc::channel(128);
    let (events, _) = broadcast::channel(4096);
    tokio::spawn(crate::session_actor::run_actor_with_history(
        receiver,
        events.clone(),
        Some(writer),
    ));
    let stats = Arc::new(StationStats::new());
    let state = AppState {
        sensors: Arc::default(),
        history: Some(Arc::clone(&store)),
        commands: commands.clone(),
        events,
        camera_settings: Arc::clone(&camera),
        app_settings: Arc::new(app_settings::AppSettingsStore::load_from(
            folder.join("app-settings.json"),
        )),
        audio: Arc::new(audio::AudioService::new()),
        hub: Hub::new(HubConfig::default(), Arc::clone(&stats)),
        pairing: crate::pairing::Pairing::system(),
        network: crate::network_api::NetworkState::local(),
        mode: crate::hub_mode::StationMode::Station,
        stations: None,
        stats,
    };
    crate::calibration_sync::import(&state)
        .await
        .expect("import");
    // The wizard locks 2.5 px/mm and the MPI zero moves Z to (−2, −2) mm.
    let mut wizard = camera
        .calibration_version(TARGET)
        .expect("import")
        .params
        .clone();
    wizard.scale = ScaleParams {
        mode: ScaleMode::Locked,
        s_locked: Some(2.5),
        r_ref_mm: Some(29.75),
        ..ScaleParams::default()
    };
    wizard.zero_mm = [-2.0, -2.0];
    crate::calibration_sync::store_wizard(
        &state,
        &crate::calibration_sync::turn(&state).await,
        TARGET,
        wizard,
        VersionReason::Mpi,
    )
    .await
    .expect("wizard version");
    let current = || {
        let version = camera.calibration_version(TARGET).expect("version");
        (version.params.zero_mm, version.params.scale.clone())
    };
    let wizard_scale = current().1;
    ask(&commands, |reply| Command::NewSession {
        spec: NewSessionSpec {
            title: "Changes after the wizard".into(),
            target_id: TARGET.into(),
            input_mode: "camera".into(),
            equipment_id: Some(equipment.clone()),
            ..NewSessionSpec::default()
        },
        reply,
    })
    .await;
    let config =
        TrackerConfig::from_settings(&former_jump_settings(), 10_000, ScaleHints::default())
            .expect("tracker configuration");
    let mut tracker = Tracker::new(config);
    let mut cursor = crate::inputs::CameraCursor::default();
    let started = Instant::now();
    feed(
        &camera,
        &commands,
        &mut tracker,
        &mut cursor,
        started,
        0..10,
    )
    .await;
    let zero = |change| {
        change_zero(
            State(state.clone()),
            Json(ZeroRequest {
                change,
                scope: Some(CorrectionScope::FromNow),
            }),
        )
    };

    // A nudge: Z = MPI zero + one step.
    let Json(nudged) = zero(ZeroChange::Nudge {
        direction: NudgeArrow::Right,
        step_mm: 0.5,
    })
    .await
    .expect("nudge");
    assert_eq!(current(), ([-1.5, -2.0], wizard_scale.clone()), "{nudged}");
    assert_eq!(nudged["correction"]["zero_x_mm"], -1.5);
    feed(
        &camera,
        &commands,
        &mut tracker,
        &mut cursor,
        started,
        10..20,
    )
    .await;

    // A numeric zero keeps the scale.
    let _ = zero(ZeroChange::Set {
        x_mm: 1.0,
        y_mm: -1.0,
    })
    .await
    .expect("numeric zero");
    assert_eq!(current(), ([1.0, -1.0], wizard_scale.clone()));
    feed(
        &camera,
        &commands,
        &mut tracker,
        &mut cursor,
        started,
        20..30,
    )
    .await;

    // A last-shot correction: Z_new = Z_old + (p_click − p_last).
    ask(&commands, |reply| Command::CameraShot {
        x_mm: 2.0,
        y_mm: 0.0,
        reply,
    })
    .await;
    let body = serde_json::from_value(json!({"x_mm": 0.0, "y_mm": 0.5})).expect("request");
    let _ = crate::session_api::correct_shot(State(state.clone()), Json(body))
        .await
        .expect("correction");
    assert_eq!(current(), ([-1.0, -0.5], wizard_scale.clone()));
    // The settings file agrees with the version: the import at the next
    // start adds no version (docs/16 §4.7a).
    let before = camera
        .calibration_version(TARGET)
        .expect("version")
        .id
        .clone();
    crate::calibration_sync::import(&state)
        .await
        .expect("import");
    assert_eq!(
        camera.calibration_version(TARGET).expect("version").id,
        before
    );
    assert_eq!(current(), ([-1.0, -0.5], wizard_scale));
}

/// The default settings with the former jump gate of 6 px for the 96 px
/// test frames (FR-DET-008: `gate.jump_pct` is in % of the frame width).
fn former_jump_settings() -> oosst_core::settings::Settings {
    let mut settings = oosst_core::settings::Settings::default();
    settings.gate.jump_pct = 6.0 * 100.0 / 96.0;
    settings
}

#[path = "ws_calibration_race_tests.rs"]
mod races;

#[path = "ws_settings_race_tests.rs"]
mod settings_races;
