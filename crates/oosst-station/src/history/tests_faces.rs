//! History jobs of a session with a target swap (FR-MOD-008, FR-SCO-009,
//! FR-DATA-005, docs/12 §3.4): each shot keeps the face that it was shot
//! on, and the session file has the calibration of each face.

use super::tests::point;
use super::*;
use crate::history::{
    calibration::{CalibrationEvent, NewVersion, VersionReason},
    correction::ShotCorrection,
    rows::{Extra, RunRow},
};
use crate::session_actor::view::{EpisodeKind, EpisodeView, SessionFace};
use crate::Snapshot;
use oosst_core::{
    correction::CorrectionScope, geometry::CalibrationParams, vision::EpisodeEndReason,
};
use std::path::{Path, PathBuf};

const SESSION: &str = "swapped";
const PRECISION: &str = "issf_25m_precision_pistol";
const RAPID: &str = "issf_25m_rapid_fire_pistol";
/// 40 mm from the centre: 9 on the precision face, 10 on the rapid face.
const X_MM: f64 = 40.0;

/// Two shots at the same place, one on each face, stored after the swap.
/// `faces` is false for a session of a station before `snapshot.faces`.
async fn swapped(name: &str, faces: bool) -> (PathBuf, Arc<HistoryStore>, HistoryWriter) {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    let path = folder.join("oosst.db");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let equipment = store.default_equipment_id().expect("read").expect("id");
    let mut calibration_events = Vec::new();
    for (t_us, target_id) in [(0, PRECISION), (5_000_000, RAPID)] {
        let version = writer
            .calibration_version_create(NewVersion {
                equipment_id: equipment.clone(),
                target_id: target_id.to_owned(),
                reason: VersionReason::Wizard,
                params: CalibrationParams::default(),
            })
            .await
            .expect("version");
        calibration_events.push(CalibrationEvent {
            t_us,
            version_id: version["id"].as_str().expect("id").to_owned(),
        });
    }
    let shot = |number: i64, target_id: &str, score: u8| {
        serde_json::from_value(json!({
            "id": number - 1, "episode_start_us": number * 5_000_000 - 4_000_000,
            "t_us": number * 5_000_000 - 3_000_000, "timing_approx": false,
            "number": number, "x_mm": X_MM, "y_mm": 0.0, "score_int": score,
            "score_tenths": u16::from(score) * 10, "inner_ten": false, "counted_int": score,
            "counted_tenths": u16::from(score) * 10, "target_id": target_id,
        }))
        .expect("shot")
    };
    let document = |id: &str| -> Value {
        serde_json::from_str(&crate::target_data(id).expect("target")).expect("json")
    };
    let mut snapshot = Snapshot {
        session_id: Some(SESSION.into()),
        status: "ended".into(),
        target_id: PRECISION.into(),
        input_mode: "camera".into(),
        elapsed_us: 10_000_000,
        projectile_mm: Some(5.6),
        equipment_id: Some(equipment),
        ..Default::default()
    };
    let run = |run: usize, target_id: &str, t_start_us: i64| RunRow {
        run,
        kind: "match".into(),
        phase_index: Some(run),
        label: String::new(),
        target_id: Some(target_id.into()),
        t_start_us,
        t_end_us: Some(t_start_us + 5_000_000),
    };
    // The first commit writes `target_json` with the first face.
    writer
        .commit(SaveRequest::new(snapshot.clone()))
        .await
        .expect("created");
    snapshot.target_id = RAPID.into();
    snapshot.shots = vec![shot(1, PRECISION, 9), shot(2, RAPID, 10)];
    // One episode without a shot on each face.
    let episode = |id, t_start_us| EpisodeView {
        id,
        t_start_us,
        t_end_us: t_start_us + 1_500_000,
        kind: EpisodeKind::NonShot,
        shot_ids: Vec::new(),
        valid_samples: 151,
        end_reason: EpisodeEndReason::PostShot,
        preview: false,
    };
    snapshot.episodes = vec![episode(1, 3_000_000), episode(2, 8_000_000)];
    let mut points = Vec::new();
    for (seq, start) in [(0, 3_000_000), (1000, 8_000_000)] {
        points.extend((0..=150_u32).map(|i| {
            point(
                start + i64::from(i) * 10_000,
                1.0,
                seq + u64::from(i),
                start,
                i == 0,
            )
        }));
    }
    if faces {
        snapshot.faces = [PRECISION, RAPID]
            .map(|id| SessionFace {
                target_id: id.into(),
                projectile_mm: 5.6,
                target: document(id),
            })
            .into();
    }
    writer
        .commit(SaveRequest {
            points,
            calibration_events,
            extra: Extra {
                runs: vec![run(0, PRECISION, 0), run(1, RAPID, 5_000_000)],
                ..Extra::default()
            },
            ..SaveRequest::new(snapshot)
        })
        .await
        .expect("saved");
    (path, store, writer)
}

fn scores(path: &Path) -> Vec<(i64, i64)> {
    let connection = Connection::open(path).expect("reader");
    let mut statement = connection
        .prepare("SELECT score_int,counted_int FROM shot ORDER BY number")
        .expect("statement");
    let rows = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("rows");
    rows.collect::<Result<_, _>>().expect("scores")
}

fn cleanup(path: &Path) {
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// FR-SCO-009, FR-MOD-008: a recompute and a correction score each shot on
/// its own face, also in a session stored before `snapshot.faces`.
#[tokio::test]
async fn fr_sco_009_history_scores_each_shot_on_its_own_face() {
    for faces in [true, false] {
        let (path, _store, writer) = swapped("faces-recompute", faces).await;
        assert_eq!(scores(&path), [(9, 9), (10, 10)]);
        let result = writer
            .recompute(SESSION.into(), 200)
            .await
            .expect("recomputed");
        assert_eq!(scores(&path), [(9, 9), (10, 10)], "faces {faces}: {result}");
        let correction = ShotCorrection {
            shot_number: 2,
            x_mm: X_MM + 0.1,
            y_mm: 0.0,
            scope: CorrectionScope::Session,
        };
        writer
            .correct_shot(SESSION.into(), correction)
            .await
            .expect("corrected");
        assert_eq!(scores(&path), [(9, 9), (10, 10)], "faces {faces}");
        cleanup(&path);
    }
}

/// FR-REP-005, FR-MOD-008: the episode answer names the face that was up,
/// so the replay draws the correct target.
#[tokio::test]
async fn fr_rep_005_an_episode_names_its_face_after_a_target_swap() {
    for faces in [true, false] {
        let (path, store, _writer) = swapped("faces-episode", faces).await;
        let face = |number| {
            let detail = store.episode(SESSION, number).expect("read");
            detail.expect("episode")["episode"]["target_id"].clone()
        };
        assert_eq!([face(1), face(2)], [PRECISION, RAPID], "faces {faces}");
        cleanup(&path);
    }
}

/// FR-SCO-009: a shot on a face that the station does not know keeps its
/// score. The score of the first face is not its score.
#[tokio::test]
async fn fr_sco_009_a_shot_on_an_unknown_face_keeps_its_score() {
    let (path, store, writer) = swapped("faces-unknown", false).await;
    let connection = Connection::open(&path).expect("library");
    let unknown = "UPDATE session SET snapshot_json=replace(snapshot_json,?1,'deleted_target')";
    connection.execute(unknown, [RAPID]).expect("snapshot");
    let rows = "UPDATE shot SET target_id='deleted_target',
        snapshot_json=replace(snapshot_json,?1,'deleted_target') WHERE target_id=?1";
    connection.execute(rows, [RAPID]).expect("shot rows");
    writer
        .recompute(SESSION.into(), 200)
        .await
        .expect("recomputed");
    assert_eq!(scores(&path), [(9, 9), (10, 10)]);
    let metrics = store
        .session_metrics(SESSION, 200)
        .expect("read")
        .expect("rows");
    assert_eq!(metrics["rows"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        store.shot(SESSION, 2).expect_err("no face"),
        "Target deleted_target is not in the library"
    );
    cleanup(&path);
}

/// FR-DATA-005: the session file of a session with a target swap has the
/// calibration profile of each target, and the import keeps the scores.
#[tokio::test]
async fn fr_data_005_a_session_with_a_target_swap_exports_and_imports() {
    let (path, _store, writer) = swapped("faces-export", true).await;
    let file = path.with_file_name("swapped.oosst");
    let bytes = archive::export(&path, SESSION, false).expect("export");
    std::fs::write(&file, bytes).expect("file");
    assert_eq!(archive::check_file(&file).expect("checked"), SESSION);
    let count = |path: &Path, table: &str| -> i64 {
        Connection::open(path)
            .expect("file")
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .expect("count")
    };
    assert_eq!(count(&file, "calibration_profile"), 2);
    assert_eq!(count(&file, "calibration_event"), 2);
    writer.delete(SESSION.into()).await.expect("deleted");

    let folder = std::env::temp_dir().join(format!("oosst-faces-in-{}", uuid::Uuid::now_v7()));
    let other = folder.join("oosst.db");
    let (_other_store, other_writer) = HistoryStore::open(other.clone()).expect("library");
    let answer = other_writer
        .import_session(file, SESSION.into(), archive::OnConflict::Ask)
        .await
        .expect("import");
    assert_eq!(answer["status"], "imported");
    assert_eq!(scores(&other), [(9, 9), (10, 10)]);
    assert_eq!(count(&other, "calibration_event"), 2);
    cleanup(&other);
    cleanup(&path);
}

/// FR-DATA-005: the library has its own calibration profile for the second
/// target of the file, with the same equipment and another id. The import
/// keeps the versions and the events of both faces.
#[tokio::test]
async fn fr_data_005_an_import_joins_the_calibration_profile_of_the_library() {
    let (path, _store, _writer) = swapped("faces-join", true).await;
    let file = path.with_file_name("swapped.oosst");
    let bytes = archive::export(&path, SESSION, false).expect("export");
    std::fs::write(&file, bytes).expect("file");
    let folder = std::env::temp_dir().join(format!("oosst-join-in-{}", uuid::Uuid::now_v7()));
    let other = folder.join("oosst.db");
    let (_other_store, other_writer) = HistoryStore::open(other.clone()).expect("library");
    let library = Connection::open(&other).expect("library");
    library
        .execute("ATTACH DATABASE ?1 AS f", [file.to_string_lossy()])
        .expect("attach");
    library
        .execute_batch(&format!(
            "INSERT INTO equipment_profile SELECT * FROM f.equipment_profile;
            INSERT INTO calibration_profile(id,equipment_id,target_id,distance_m,print_scale,created_utc)
            SELECT 'local',equipment_id,target_id,distance_m,print_scale,created_utc
            FROM f.calibration_profile WHERE target_id='{RAPID}';
            DETACH DATABASE f;"
        ))
        .expect("profile of the library");
    for (choice, status) in [
        (archive::OnConflict::Ask, "imported"),
        (archive::OnConflict::Ask, "identical"),
        (archive::OnConflict::Copy, "identical"),
    ] {
        // The import changes the file, and each request has its own file.
        let request = file.with_file_name("request.oosst");
        std::fs::copy(&file, &request).expect("copy");
        assert_eq!(archive::check_file(&request).expect("checked"), SESSION);
        let answer = other_writer
            .import_session(request, SESSION.into(), choice)
            .await
            .expect("import");
        assert_eq!(answer["status"], status);
    }
    let text = |sql: &str| -> String {
        library
            .query_row(sql, [], |row| row.get(0))
            .expect("one value")
    };
    assert_eq!(text("SELECT count(*)||'' FROM calibration_event"), "2");
    assert_eq!(text("SELECT count(*)||'' FROM calibration_profile"), "2");
    let second = "SELECT v.profile_id FROM calibration_event e
        JOIN calibration_version v ON v.id=e.version_id ORDER BY e.t_us DESC LIMIT 1";
    assert_eq!(text(second), "local");
    let current =
        "SELECT coalesce(current_version_id,'none') FROM calibration_profile WHERE id='local'";
    assert_eq!(text(current), "none", "the live calibration stays");
    assert_eq!(scores(&other), [(9, 9), (10, 10)]);
    drop(library);
    cleanup(&other);
    cleanup(&path);
}
