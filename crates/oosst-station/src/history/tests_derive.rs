//! Values that a History job derives again (FR-DATA-007, FR-SES-005,
//! FR-SES-011): the counted values follow the stored out-of-window policy,
//! and the metrics follow the status and the kind of the shots.

use super::*;
use crate::history::{
    calibration::{CalibrationEvent, NewVersion, VersionReason},
    correction::ShotCorrection,
    exclusion::ShotExclusion,
    kind::ShotKindChange,
};
use crate::Snapshot;
use oosst_core::trace::TracePoint;
use oosst_core::{correction::CorrectionScope, geometry::CalibrationParams, session::ShotKind};
use std::path::{Path, PathBuf};

const SESSION: &str = "derived";
const TARGET: &str = "issf_10m_air_pistol";

/// An ended session with three shots at `x_mm`, with samples around each
/// shot and a stored preset with the out-of-window policy `policy`. The
/// second shot is outside its window.
async fn ended(
    name: &str,
    x_mm: [f64; 3],
    policy: Option<&str>,
) -> (PathBuf, Arc<HistoryStore>, HistoryWriter) {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    let path = folder.join("oosst.db");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let equipment = store.default_equipment_id().expect("read").expect("id");
    let version = writer
        .calibration_version_create(NewVersion {
            equipment_id: equipment.clone(),
            target_id: TARGET.to_owned(),
            reason: VersionReason::Wizard,
            params: CalibrationParams::default(),
        })
        .await
        .expect("version");
    let target: oosst_core::Target =
        serde_json::from_str(&crate::target_data(TARGET).expect("target")).expect("json");
    let mut shots = Vec::new();
    let mut points = Vec::new();
    for (index, x) in x_mm.into_iter().enumerate() {
        let start_us = index as i64 * 3_000_000;
        let score = oosst_core::score_shot(&target, x, 0.0, 4.5).expect("score");
        let out = index == 1;
        let counts = !(out && policy == Some("zero"));
        shots.push(
            serde_json::from_value(json!({
                "id": index, "episode_start_us": start_us, "t_us": start_us + 2_000_000,
                "timing_approx": false, "number": index + 1, "display_number": index + 1,
                "number_in_series": index + 1, "kind": "match", "x_mm": x, "y_mm": 0.0,
                "score_int": score.score_int, "score_tenths": score.score_tenths,
                "inner_ten": score.inner_ten, "out_of_window": out,
                "counted_int": if counts { score.score_int } else { 0 },
                "counted_tenths": if counts { score.score_tenths } else { 0 },
            }))
            .expect("shot"),
        );
        points.extend((0..=25_i64).map(|k| RecordedPoint {
            raw: None,
            episode_start_us: start_us,
            point: TracePoint {
                x_mm: x + k as f64 * 0.01,
                y_mm: 0.0,
                t_us: start_us + k * 100_000,
                seq: (index as i64 * 100 + k) as u64,
                break_before: k == 0,
                interpolated_join: false,
            },
        }));
    }
    let snapshot = Snapshot {
        session_id: Some(SESSION.into()),
        status: "ended".into(),
        target_id: TARGET.into(),
        input_mode: "camera".into(),
        elapsed_us: 10_000_000,
        equipment_id: Some(equipment),
        shots,
        ..Default::default()
    };
    writer
        .commit(SaveRequest {
            points,
            calibration_events: vec![CalibrationEvent {
                t_us: 0,
                version_id: version["id"].as_str().expect("id").to_owned(),
            }],
            ..SaveRequest::new(snapshot)
        })
        .await
        .expect("saved");
    if let Some(policy) = policy {
        let preset = json!({"phases": [{"out_of_window_policy": policy, "series_size": 10}]});
        Connection::open(&path)
            .expect("writer")
            .execute(
                "UPDATE session SET mode_preset_json=?1",
                [preset.to_string()],
            )
            .expect("preset");
    }
    (path, store, writer)
}

fn stored_shots(store: &HistoryStore) -> Vec<Value> {
    let detail = store.session(SESSION).expect("read").expect("session");
    detail["snapshot"]["shots"]
        .as_array()
        .expect("shots")
        .clone()
}

fn metrics(store: &HistoryStore) -> Vec<Value> {
    stored_shots(store)
        .into_iter()
        .map(|shot| shot["metrics"].clone())
        .collect()
}

fn cleanup(path: &Path) {
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// FR-SES-007: a session stored before the shots had the size of a full
/// series gets it from its stored preset. Without a preset, it has none.
#[tokio::test]
async fn fr_ses_007_an_older_session_gets_the_series_size_of_its_preset() {
    for (policy, size) in [(Some("flag"), json!(10)), (None, Value::Null)] {
        let (path, store, _writer) = ended("derive-series-size", [1.0, 2.0, 3.0], policy).await;
        for shot in stored_shots(&store) {
            assert_eq!(shot["series_size"], size);
        }
        cleanup(&path);
    }
}

/// FR-DATA-007, FR-CAL-011: a miss outside its window has the score 0. After
/// a correction gives it a score, the stored policy decides if it counts.
#[tokio::test]
async fn fr_data_007_a_corrected_miss_counts_by_the_stored_policy() {
    for (policy, counts) in [("zero", false), ("flag", true)] {
        let (path, store, writer) = ended("derive-miss", [1.0, 200.0, 2.0], Some(policy)).await;
        assert_eq!(stored_shots(&store)[1]["score_int"], 0, "a miss");
        let correction = ShotCorrection {
            shot_number: 2,
            x_mm: 0.0,
            y_mm: 0.0,
            scope: CorrectionScope::Session,
        };
        writer
            .correct_shot(SESSION.into(), correction)
            .await
            .expect("corrected");
        let shot = &stored_shots(&store)[1];
        assert_eq!(shot["score_int"], 10, "{policy}");
        let expected = if counts { 10 } else { 0 };
        assert_eq!(shot["counted_int"], expected, "{policy}");
        cleanup(&path);
    }
}

/// FR-SES-005, FR-SES-011: after a status or kind change, the stored metrics
/// are equal to the metrics of a full recompute.
#[tokio::test]
async fn fr_ses_005_exclusion_and_kind_change_derive_the_metrics_again() {
    let (path, store, writer) = ended("derive-metrics", [1.0, 20.0, 2.0], Some("flag")).await;
    writer
        .recompute(SESSION.into(), 750)
        .await
        .expect("recomputed");
    let before = metrics(&store);
    assert_eq!(before[2]["interval_s"], 3.0);

    let exclude = |excluded| ShotExclusion {
        shot_number: 2,
        excluded,
    };
    writer
        .exclude_shot(SESSION.into(), exclude(true))
        .await
        .expect("excluded");
    let excluded = metrics(&store);
    assert_eq!(excluded[2]["interval_s"], 6.0);
    assert_eq!(excluded[2]["control_ms"], 750, "the control time stays");
    assert_ne!(excluded[0], before[0], "the group centre moved");
    writer
        .recompute(SESSION.into(), 750)
        .await
        .expect("recomputed");
    assert_eq!(metrics(&store), excluded);

    writer
        .exclude_shot(SESSION.into(), exclude(false))
        .await
        .expect("included");
    assert_eq!(metrics(&store), before);

    let change = ShotKindChange {
        shot_number: 2,
        kind: ShotKind::Sighter,
    };
    writer
        .set_kind(SESSION.into(), change)
        .await
        .expect("changed");
    let changed = metrics(&store);
    writer
        .recompute(SESSION.into(), 750)
        .await
        .expect("recomputed");
    assert_eq!(metrics(&store), changed);
    cleanup(&path);
}

/// FR-SES-005: a session without stored metrics stays without them.
#[tokio::test]
async fn fr_ses_005_exclusion_does_not_add_metrics() {
    let (path, store, writer) = ended("derive-none", [1.0, 20.0, 2.0], None).await;
    let request = ShotExclusion {
        shot_number: 2,
        excluded: true,
    };
    writer
        .exclude_shot(SESSION.into(), request)
        .await
        .expect("excluded");
    assert!(metrics(&store).iter().all(Value::is_null));
    cleanup(&path);
}

/// The number of calibration versions of the library and the number of
/// version events of the session.
fn versions_and_events(path: &Path) -> (i64, i64) {
    Connection::open(path)
        .expect("reader")
        .query_row(
            "SELECT (SELECT count(*) FROM calibration_version),
                (SELECT count(*) FROM calibration_event)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("counts")
}

/// FR-CAL-011: a correction copies only the version in force at each time.
/// Before, it also copied the versions that an earlier correction replaced,
/// so each correction doubled their number.
#[tokio::test]
async fn fr_cal_011_each_correction_of_a_session_adds_one_version() {
    let (path, store, writer) = ended("derive-repeat", [1.0, 2.0, 3.0], None).await;
    for count in 1..=8_i64 {
        let correction = ShotCorrection {
            shot_number: 3,
            x_mm: count as f64,
            y_mm: 0.0,
            scope: CorrectionScope::Session,
        };
        let answer = writer
            .correct_shot(SESSION.into(), correction)
            .await
            .expect("corrected");
        let versions = answer["versions"].as_array().expect("versions");
        assert_eq!(versions.len(), 1, "correction {count}");
        // The first correction moves shot 3 from 3 mm to 1 mm.
        assert_eq!(
            versions[0]["params"]["zero_mm"],
            json!([count as f64 - 3.0, 0.0])
        );
        assert_eq!(versions_and_events(&path), (1 + count, 1 + count));
        assert_eq!(stored_shots(&store)[2]["x_mm"], count as f64);
    }
    drop((store, writer));
    cleanup(&path);
}

/// FR-CAL-011: the corrections of a running session follow the same rule.
#[tokio::test]
async fn fr_cal_011_each_live_correction_adds_one_version() {
    let (path, store, writer) = ended("derive-live", [1.0, 2.0, 3.0], None).await;
    let detail = store.session(SESSION).expect("read").expect("session");
    let mut snapshot: Snapshot =
        serde_json::from_value(detail["snapshot"].clone()).expect("snapshot");
    snapshot.status = "running".into();
    for count in 1..=8_i64 {
        let request = SaveRequest {
            shifts: vec![SampleShift {
                from_us: None,
                dx_mm: 1.0,
                dy_mm: 0.0,
                applied_us: Some(10_000_000 + count),
            }],
            ..SaveRequest::new(snapshot.clone())
        };
        writer.commit(request).await.expect("saved");
        assert_eq!(versions_and_events(&path), (1 + count, 1 + count));
    }
    drop((store, writer));
    cleanup(&path);
}
