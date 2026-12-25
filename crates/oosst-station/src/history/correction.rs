//! Shot correction of a stored session (FR-CAL-011, FR-CAL-014; docs/10
//! §6.6–§6.7, docs/16 §4.7a). The history writer applies it in one
//! transaction. The session actor owns an active session (A5), so the
//! writer refuses a session that is not ended or recovered.
//!
//! The core plans the correction (`plan_last_shot_correction`) with the
//! corrected shot as the last shot. A zero change Δ moves every aim point by
//! exactly Δ. Thus the writer moves the stored shots and samples in scope,
//! adds a `last_shot` version for each version in scope with Z + Δ, and
//! re-derives scores, totals and metrics with the recompute job.

use super::{aim, calibration, error, faces::Faces, recompute, SampleShift};
use crate::session_actor::view::CorrectionRecord;
use crate::Snapshot;
use oosst_core::{
    correction::{
        plan_last_shot_correction, valid_zero, CorrectionError, CorrectionScope, CorrectionShot,
    },
    AimPosition,
};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// `POST /api/v1/sessions/{id}/correct-shot` (docs/17 §4.4).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotCorrection {
    /// The corrected shot (`ShotView::number`).
    pub shot_number: usize,
    /// Where the shot really landed or should have landed (mm).
    pub x_mm: f64,
    pub y_mm: f64,
    #[serde(default)]
    pub scope: CorrectionScope,
}

/// The snapshot and the target of a stored session that the history writer
/// can change: an ended or recovered session (A5).
pub(super) fn ended_session(
    transaction: &rusqlite::Transaction<'_>,
    id: &str,
) -> Result<(Snapshot, Faces), String> {
    let (text, target_json, status): (String, String, String) = transaction
        .query_row(
            "SELECT snapshot_json,target_json,status FROM session WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => "Session not found".to_owned(),
            other => other.to_string(),
        })?;
    match status.as_str() {
        "ended" | "recovered" => {}
        "discarded" => return Err("Session is discarded".to_owned()),
        _ => return Err("Session is active: correct its last shot in Live".to_owned()),
    }
    let snapshot = super::stored::parse(transaction, id, &text)?;
    let faces = Faces::load(&target_json, &snapshot)?;
    Ok((snapshot, faces))
}

/// The shots of the time-ordered list `shots` up to the shot `last`, or all
/// shots. The number of a promoted shot does not give its place.
pub(super) fn up_to(shots: &[CorrectionShot], last: Option<usize>) -> &[CorrectionShot] {
    let index = last.and_then(|number| shots.iter().position(|shot| shot.number == number));
    index.map_or(shots, |index| &shots[..=index])
}

/// The control time of the last recompute (default when none).
pub(super) fn stored_control_ms(snapshot: &Snapshot) -> u32 {
    snapshot
        .shots
        .iter()
        .find_map(|shot| shot.metrics.as_ref()?["control_ms"].as_u64())
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or_else(oosst_core::metrics::default_control_ms)
}

/// Applies `request` to the stored session `id`. Returns the plan, the new
/// calibration versions and the recompute result.
pub(super) fn run(
    connection: &mut Connection,
    id: &str,
    request: &ShotCorrection,
) -> Result<Value, String> {
    let transaction = connection.transaction().map_err(error)?;
    let (mut snapshot, faces) = ended_session(&transaction, id)?;
    // Deleted shots are not corrected, as in Live.
    let shots: Vec<CorrectionShot> = snapshot
        .shots
        .iter()
        .filter(|shot| shot.counts_in_statistics())
        .map(|shot| shot.correction_shot())
        .collect();
    let shots = up_to(&shots, Some(request.shot_number));
    let Some(corrected) = shots.last().filter(|s| s.number == request.shot_number) else {
        return Err(format!("Shot {} not found", request.shot_number));
    };
    let view = snapshot
        .shots
        .iter()
        .find(|shot| shot.number == corrected.number);
    let corrected_t_us = view.map_or(corrected.episode_start_us, |shot| shot.t_us);
    let target = view
        .and_then(|shot| faces.of(shot))
        .unwrap_or_else(|| faces.first());
    let events = calibration::session_events(&transaction, id)?;
    let zero_old = match events
        .iter()
        .rev()
        .find(|event| event.t_us <= corrected_t_us)
    {
        Some(event) => AimPosition {
            x_mm: event.params.zero_mm[0],
            y_mm: event.params.zero_mm[1],
        },
        None => AimPosition {
            x_mm: snapshot.zero_x_mm,
            y_mm: snapshot.zero_y_mm,
        },
    };
    let click = AimPosition {
        x_mm: request.x_mm,
        y_mm: request.y_mm,
    };
    let plan = plan_last_shot_correction(target, zero_old, shots, click, request.scope).map_err(
        |error| match error {
            CorrectionError::NoShot => "No shot to correct".to_owned(),
            other => format!("Invalid correction: {other:?}"),
        },
    )?;

    for shot in snapshot
        .shots
        .iter_mut()
        .map(Arc::make_mut)
        .filter(|shot| shot.moved_by(&plan))
    {
        let moved = plan.apply(AimPosition {
            x_mm: shot.x_mm,
            y_mm: shot.y_mm,
        });
        shot.x_mm = moved.x_mm;
        shot.y_mm = moved.y_mm;
    }
    snapshot.move_sound_events(&plan);
    if snapshot.input_mode != "camera" {
        snapshot.zero_x_mm = plan.zero_x_mm;
        snapshot.zero_y_mm = plan.zero_y_mm;
    }
    snapshot.corrections.push(CorrectionRecord {
        shot_number: plan.shot_number,
        scope: plan.scope,
        dx_mm: plan.dx_mm,
        dy_mm: plan.dy_mm,
        from_us: plan.from_us,
        first_shot: plan.first_shot,
        applied_us: snapshot.now_us.max(snapshot.elapsed_us),
        applied_unix_ms: crate::session_actor::view::unix_ms(),
    });
    aim::shift_session(
        &transaction,
        id,
        &SampleShift {
            from_us: plan.from_us,
            dx_mm: plan.dx_mm,
            dy_mm: plan.dy_mm,
            applied_us: None,
        },
    )?;

    // Each version in force in the scope gets a copy with Z + Δ, at the
    // same time or at the cut (docs/16 §4.7a).
    // Another version in the scope can have another Z.
    let in_range = std::cell::Cell::new(true);
    let versions = calibration::derive_in_scope(
        &transaction,
        id,
        plan.from_us,
        None,
        calibration::VersionReason::LastShot,
        |params| {
            let mut params = params.clone();
            params.zero_mm[0] += plan.dx_mm;
            params.zero_mm[1] += plan.dy_mm;
            let [x_mm, y_mm] = params.zero_mm;
            in_range.set(in_range.get() && valid_zero(AimPosition { x_mm, y_mm }).is_ok());
            params
        },
    )?;
    if !in_range.get() {
        return Err(format!(
            "Invalid correction: {:?}",
            CorrectionError::InvalidCoordinate
        ));
    }

    transaction
        .execute(
            "UPDATE session SET snapshot_json=?2 WHERE id=?1",
            params![id, super::stored::text(&snapshot)?],
        )
        .map_err(error)?;
    // `rederive` reads the moved shots again (`session-shots-from-rows` D3).
    super::stored::sync_shots(&transaction, id, &snapshot)?;
    let recompute = recompute::rederive(&transaction, id, stored_control_ms(&snapshot))?;
    transaction.commit().map_err(error)?;
    Ok(json!({"correction": plan, "versions": versions, "recompute": recompute}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{
        calibration::{CalibrationEvent, NewVersion, VersionReason},
        HistoryStore, HistoryWriter, RecordedPoint, SaveRequest,
    };
    use oosst_core::{geometry::CalibrationParams, trace::TracePoint};
    use std::{path::PathBuf, sync::Arc};

    const SESSION: &str = "ended-camera";

    /// An ended camera session with 12 shots at (1, 0) mm, one trace
    /// episode per shot and the version `zero_mm` = (0.5, 0) from t = 0.
    async fn ended_session(name: &str) -> (PathBuf, Arc<HistoryStore>, HistoryWriter, Value) {
        let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
        let path = folder.join("oosst.db");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        let equipment = store
            .default_equipment_id()
            .expect("read")
            .expect("default");
        let version = writer
            .calibration_version_create(NewVersion {
                equipment_id: equipment.clone(),
                target_id: "issf_10m_air_pistol".to_owned(),
                reason: VersionReason::Wizard,
                params: CalibrationParams {
                    zero_mm: [0.5, 0.0],
                    ..CalibrationParams::default()
                },
            })
            .await
            .expect("version");
        let shots = (1..=12)
            .map(|number: i64| {
                serde_json::from_value(json!({
                    "id": number - 1, "episode_start_us": number * 1_000_000,
                    "t_us": number * 1_000_000 + 500_000, "timing_approx": false,
                    "number": number, "x_mm": 1.0, "y_mm": 0.0, "score_int": 10,
                    "score_tenths": 108, "inner_ten": true, "counted_int": 10,
                    "counted_tenths": 108, "series_index": (number - 1) / 10,
                }))
                .expect("shot")
            })
            .collect();
        let points = (1..=12_i64)
            .flat_map(|number| {
                (0..10_i64).map(move |k| RecordedPoint {
                    raw: None,
                    episode_start_us: number * 1_000_000,
                    point: TracePoint {
                        x_mm: 1.0,
                        y_mm: 0.0,
                        t_us: number * 1_000_000 + k * 100_000,
                        seq: (number * 10 + k) as u64,
                        break_before: k == 0,
                        interpolated_join: false,
                    },
                })
            })
            .collect();
        let snapshot = Snapshot {
            session_id: Some(SESSION.into()),
            status: "ended".into(),
            title: "Ended camera session".into(),
            target_id: "issf_10m_air_pistol".into(),
            input_mode: "camera".into(),
            elapsed_us: 14_000_000,
            shots,
            equipment_id: Some(equipment),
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
        (path, store, writer, version)
    }

    fn request(shot_number: usize, scope: CorrectionScope) -> ShotCorrection {
        ShotCorrection {
            shot_number,
            x_mm: 0.0,
            y_mm: 0.0,
            scope,
        }
    }

    /// x, score_tenths and calib_version_id of a shot row.
    type StoredShot = (f64, i64, String);

    /// (x, score_tenths, calib_version_id) of each shot row, and (t, x) of
    /// the trace samples of each shot.
    fn stored(store: &HistoryStore, path: &PathBuf) -> (Vec<StoredShot>, Vec<Vec<(i64, f64)>>) {
        let c = Connection::open(path).expect("reader");
        let shots = c
            .prepare("SELECT x_mm,score_tenths,calib_version_id FROM shot ORDER BY number")
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                    .collect()
            })
            .expect("shots");
        let traces = (1..=12)
            .map(|number| {
                let shot = store.shot(SESSION, number).expect("read").expect("shot");
                shot["points"]
                    .as_array()
                    .expect("points")
                    .iter()
                    .map(|point| {
                        let t_us = point["t_us"].as_i64().expect("t");
                        (t_us, point["x_mm"].as_f64().expect("x"))
                    })
                    .collect()
            })
            .collect();
        (shots, traces)
    }

    fn cleanup(path: &std::path::Path) {
        if let Some(folder) = path.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    /// FR-CAL-011: a whole-session correction of an ended session moves every
    /// shot and sample by the same delta, recomputes the scores, stores a
    /// `last_shot` version and writes an audit entry (docs/10 §6.7).
    #[tokio::test]
    async fn fr_cal_011_fr_sco_009_correct_an_ended_session() {
        let (path, store, writer, version) = ended_session("correct-session").await;
        let result = writer
            .correct_shot(SESSION.into(), request(12, CorrectionScope::Session))
            .await
            .expect("corrected");
        assert_eq!(result["correction"]["dx_mm"], -1.0);
        assert_eq!(result["correction"]["first_shot"], 1);
        let versions = result["versions"].as_array().expect("versions");
        assert_eq!(versions.len(), 1, "{result}");
        let new = &versions[0];
        assert_eq!(new["reason"], "last_shot");
        assert_eq!(new["parent_id"], version["id"]);
        assert_eq!(new["profile_id"], version["profile_id"]);
        assert_eq!(new["params"]["zero_mm"], json!([-0.5, 0.0]));
        assert_eq!(
            result["recompute"]["changed_shots"]
                .as_array()
                .map(Vec::len),
            Some(12)
        );

        let new_id = new["id"].as_str().expect("id");
        let (shots, traces) = stored(&store, &path);
        for (x_mm, score_tenths, version_id) in &shots {
            assert_eq!((*x_mm, *score_tenths), (0.0, 109));
            assert_eq!(version_id, new_id);
        }
        assert!(
            traces.iter().flatten().all(|(_, x)| *x == 0.0),
            "{traces:?}"
        );
        let detail = store.session(SESSION).expect("read").expect("session");
        assert_eq!(detail["analysis"]["total_tenths"], 12 * 109);
        let c = Connection::open(&path).expect("reader");
        let payload: String = c
            .query_row(
                "SELECT payload_json FROM audit_entry WHERE action='recalibrate'",
                [],
                |row| row.get(0),
            )
            .expect("one audit entry");
        let payload: Value = serde_json::from_str(&payload).expect("JSON");
        assert_eq!(
            (payload["scope"].clone(), payload["dx_mm"].clone()),
            (json!("session"), json!(-1.0))
        );
        let chunks: i64 = c
            .query_row(
                "SELECT count(*) FROM stream_chunk WHERE calib_version_id IS NOT ?1",
                [new_id],
                |row| row.get(0),
            )
            .expect("chunks");
        assert_eq!(chunks, 0);
        // The live calibration does not change.
        let current: String = c
            .query_row(
                "SELECT current_version_id FROM calibration_profile",
                [],
                |row| row.get(0),
            )
            .expect("profile");
        assert_eq!(current, version["id"].as_str().expect("id"));
        drop((c, store, writer));
        cleanup(&path);
    }

    /// FR-CAL-011 "Zero outside the range of the settings": each version in
    /// the scope has its own Z. A refused correction changes nothing.
    #[tokio::test]
    async fn fr_cal_011_each_zero_in_the_scope_is_in_the_range() {
        let (path, store, writer, version) = ended_session("correct-range").await;
        let low = writer
            .calibration_version_create(NewVersion {
                equipment_id: store
                    .default_equipment_id()
                    .expect("read")
                    .expect("default"),
                target_id: "issf_10m_air_pistol".to_owned(),
                reason: VersionReason::Manual,
                params: CalibrationParams {
                    zero_mm: [-499.5, 0.0],
                    ..CalibrationParams::default()
                },
            })
            .await
            .expect("version");
        let c = Connection::open(&path).expect("writer");
        c.execute(
            "INSERT INTO calibration_event(id,session_id,t_us,version_id) VALUES('low',?1,9000000,?2)",
            params![SESSION, low["id"].as_str().expect("id")],
        )
        .expect("event");
        let before = stored(&store, &path);
        let message = writer
            .correct_shot(SESSION.into(), request(4, CorrectionScope::Session))
            .await
            .expect_err("-500.5 mm");
        assert!(message.contains("InvalidCoordinate"), "{message}");
        assert_eq!(stored(&store, &path), before);
        assert_eq!(before.0[3].2, version["id"].as_str().expect("id"));
        drop((c, store, writer));
        cleanup(&path);
    }

    /// FR-CAL-011: a correction in History also moves the deleted and the
    /// excluded shots in its scope, as their traces.
    #[tokio::test]
    async fn fr_cal_011_correct_an_ended_session_with_uncounted_shots() {
        let (path, store, writer, _) = ended_session("correct-uncounted").await;
        let c = Connection::open(&path).expect("writer");
        for (number, status) in [(5, "excluded"), (6, "deleted")] {
            let changed = c
                .execute(
                    "UPDATE shot SET status=?2,
                        snapshot_json=json_set(snapshot_json,'$.status',?2) WHERE number=?1",
                    params![number, status],
                )
                .expect("status");
            assert_eq!(changed, 1);
        }
        drop(c);
        writer
            .correct_shot(SESSION.into(), request(4, CorrectionScope::FromShot))
            .await
            .expect("corrected");
        let detail = store.session(SESSION).expect("read").expect("session");
        let shots = detail["snapshot"]["shots"].as_array().expect("shots");
        let read = |index: usize| {
            (
                shots[index]["x_mm"].as_f64(),
                shots[index]["status"].clone(),
            )
        };
        assert_eq!(read(2).0, Some(1.0), "before the scope");
        assert_eq!(read(4), (Some(0.0), json!("excluded")));
        assert_eq!(read(5), (Some(0.0), json!("deleted")));
        drop((store, writer));
        cleanup(&path);
    }

    /// FR-CAL-011, FR-CAL-014: the series scope moves the series of the
    /// corrected shot and the later samples. Earlier series keep their
    /// positions, scores and version. Active sessions and unknown shots are
    /// refused.
    #[tokio::test]
    async fn fr_cal_014_correct_an_ended_session_series_scope() {
        let (path, store, writer, version) = ended_session("correct-series").await;
        let refused = |message: String, part: &str| assert!(message.contains(part), "{message}");
        refused(
            writer
                .correct_shot(SESSION.into(), request(13, CorrectionScope::Series))
                .await
                .expect_err("unknown shot"),
            "not found",
        );
        refused(
            writer
                .correct_shot("missing".into(), request(1, CorrectionScope::Series))
                .await
                .expect_err("unknown session"),
            "not found",
        );
        let result = writer
            .correct_shot(SESSION.into(), request(12, CorrectionScope::Series))
            .await
            .expect("corrected");
        assert_eq!(result["correction"]["first_shot"], 11);
        assert_eq!(result["correction"]["from_us"], 11_000_000);
        let new = &result["versions"][0];
        assert_eq!(new["params"]["zero_mm"], json!([-0.5, 0.0]));
        let (shots, traces) = stored(&store, &path);
        for (index, (x_mm, score_tenths, version_id)) in shots.iter().enumerate() {
            if index < 10 {
                assert_eq!((*x_mm, *score_tenths), (1.0, 108), "shot {}", index + 1);
                assert_eq!(version_id, version["id"].as_str().expect("id"));
            } else {
                assert_eq!((*x_mm, *score_tenths), (0.0, 109), "shot {}", index + 1);
                assert_eq!(version_id, new["id"].as_str().expect("id"));
            }
        }
        for (t_us, x_mm) in traces.iter().flatten() {
            let moved = *t_us >= 11_000_000;
            assert_eq!(*x_mm, if moved { 0.0 } else { 1.0 }, "sample at {t_us}");
        }
        let c = Connection::open(&path).expect("reader");
        let events: Vec<(i64, String)> = c
            .prepare("SELECT t_us,version_id FROM calibration_event ORDER BY t_us,rowid")
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                    .collect()
            })
            .expect("events");
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].0, 11_000_000);

        // The session that the actor runs is refused (A5).
        let mut running: Snapshot = serde_json::from_value(
            store.session(SESSION).expect("read").expect("session")["snapshot"].clone(),
        )
        .expect("snapshot");
        running.status = "running".into();
        writer.save(running, Vec::new()).await.expect("saved");
        refused(
            writer
                .correct_shot(SESSION.into(), request(12, CorrectionScope::Session))
                .await
                .expect_err("active"),
            "active",
        );
        drop((c, store, writer));
        cleanup(&path);
    }

    /// FR-CAL-014, FR-SES-007: the series scope follows the session actor's
    /// series. Shot 3 of series 1 is deleted, so series 1 ends at record 11
    /// and series 2 holds only record 12 (docs/12 §4).
    #[tokio::test]
    async fn fr_cal_014_correct_an_ended_session_series_scope_after_a_delete() {
        let (path, store, writer, _version) = ended_session("correct-series-delete").await;
        let mut snapshot: Snapshot = serde_json::from_value(
            store.session(SESSION).expect("read").expect("session")["snapshot"].clone(),
        )
        .expect("snapshot");
        for shot in snapshot.shots.iter_mut().map(Arc::make_mut) {
            shot.series_index = if shot.number <= 11 { 0 } else { 1 };
            if shot.number == 3 {
                shot.status = oosst_core::session::ShotStatus::Deleted;
            }
        }
        writer.save(snapshot, Vec::new()).await.expect("saved");
        let result = writer
            .correct_shot(SESSION.into(), request(12, CorrectionScope::Series))
            .await
            .expect("corrected");
        assert_eq!(result["correction"]["first_shot"], 12);
        assert_eq!(result["correction"]["from_us"], 12_000_000);
        let (shots, _) = stored(&store, &path);
        let xs: Vec<f64> = shots.iter().map(|shot| shot.0).collect();
        assert_eq!(xs[..11], [1.0; 11]);
        assert_eq!(xs[11], 0.0);
        drop((store, writer));
        cleanup(&path);
    }

    /// FR-CAL-011, FR-SHOT-011: a promoted shot has the highest number and
    /// an earlier time. The user can correct it and each shot after it, and
    /// the scope follows the time.
    #[tokio::test]
    async fn fr_cal_011_correct_a_session_with_a_promoted_shot() {
        let (path, store, writer, _version) = ended_session("correct-promoted").await;
        let detail = store.session(SESSION).expect("read").expect("session");
        let mut snapshot: Snapshot =
            serde_json::from_value(detail["snapshot"].clone()).expect("snapshot");
        // Record 13 is a promoted shot between the shots 4 and 5.
        let mut promoted = (*snapshot.shots[3]).clone();
        (promoted.id, promoted.number) = (12, 13);
        promoted.t_us += 300_000;
        snapshot.shots.insert(4, Arc::new(promoted));
        writer.save(snapshot, Vec::new()).await.expect("saved");
        let xs = || -> Vec<f64> { stored(&store, &path).0.iter().map(|shot| shot.0).collect() };

        let last = request(12, CorrectionScope::FromShot);
        let result = writer.correct_shot(SESSION.into(), last).await;
        assert_eq!(result.expect("shot 12")["correction"]["shot_number"], 12);
        let mut expected = [1.0; 13];
        expected[11] = 0.0;
        assert_eq!(xs(), expected, "the promoted shot stays");

        let own = request(13, CorrectionScope::FromShot);
        let result = writer.correct_shot(SESSION.into(), own).await;
        assert_eq!(result.expect("shot 13")["correction"]["first_shot"], 13);
        let expected = [
            1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0,
        ];
        assert_eq!(xs(), expected, "the shots after the promoted shot move");
        drop((store, writer));
        cleanup(&path);
    }

    /// Stores the session in the form of schema 13: the session row without
    /// the shot list (`session-shots-from-rows` design D1).
    fn to_new_form(path: &PathBuf) {
        let c = Connection::open(path).expect("library");
        let text: String = c
            .query_row(
                "SELECT snapshot_json FROM session WHERE id=?1",
                [SESSION],
                |row| row.get(0),
            )
            .expect("session");
        let mut snapshot: Snapshot = serde_json::from_str(&text).expect("snapshot");
        snapshot.shots.clear();
        c.execute(
            "UPDATE session SET snapshot_json=?2 WHERE id=?1",
            rusqlite::params![SESSION, serde_json::to_string(&snapshot).expect("json")],
        )
        .expect("new form");
    }

    /// The stored snapshot as JSON, without the wall-clock times of the
    /// corrections and the audit entries, and without the equipment id
    /// (each library makes its own default equipment profile).
    async fn stored_json(writer: &HistoryWriter) -> Value {
        let snapshot = writer
            .stored_snapshot(SESSION.into())
            .await
            .expect("read")
            .expect("stored");
        let mut value = serde_json::to_value(&snapshot).expect("json");
        value["equipment_id"] = Value::Null;
        for list in ["corrections", "audit"] {
            for entry in value[list].as_array_mut().into_iter().flatten() {
                entry["applied_unix_ms"] = json!(0);
            }
        }
        value
    }

    /// `session-shots-from-rows` task 1.2 (FR-DATA-001, design D2 and D3):
    /// a correction, an exclusion, a recompute and a metadata edit give the
    /// same session when the session row has the shot list (schema 12) and
    /// when the shots come from the shot rows (schema 13). After the jobs,
    /// the text of each shot row equals its shot in the read.
    #[tokio::test]
    async fn fr_data_001_history_jobs_give_the_same_session_in_both_forms() {
        let mut results = Vec::new();
        for (name, new_form) in [("jobs-old", false), ("jobs-new", true)] {
            let (path, store, writer, _) = ended_session(name).await;
            if new_form {
                to_new_form(&path);
            }
            writer
                .correct_shot(SESSION.into(), request(12, CorrectionScope::Session))
                .await
                .unwrap_or_else(|e| panic!("{name}: correction: {e}"));
            writer
                .exclude_shot(
                    SESSION.into(),
                    crate::history::exclusion::ShotExclusion {
                        shot_number: 3,
                        excluded: true,
                    },
                )
                .await
                .unwrap_or_else(|e| panic!("{name}: exclusion: {e}"));
            writer
                .recompute(SESSION.into(), 750)
                .await
                .unwrap_or_else(|e| panic!("{name}: recompute: {e}"));
            writer
                .update_meta(
                    SESSION.into(),
                    oosst_core::session::SessionMetaPatch {
                        title: Some("Edited".into()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap_or_else(|e| panic!("{name}: metadata: {e}"));
            let value = stored_json(&writer).await;
            let rows: Vec<String> = Connection::open(&path)
                .expect("reader")
                .prepare("SELECT snapshot_json FROM shot WHERE session_id=?1 ORDER BY number")
                .and_then(|mut statement| {
                    statement.query_map([SESSION], |row| row.get(0))?.collect()
                })
                .expect("shot rows");
            let shots: Vec<String> = value["shots"]
                .as_array()
                .expect("shots")
                .iter()
                .map(|shot| {
                    let shot: crate::ShotView = serde_json::from_value(shot.clone()).expect("shot");
                    serde_json::to_string(&shot).expect("text")
                })
                .collect();
            assert_eq!(rows, shots, "{name}: shot rows");
            results.push(value);
            drop((store, writer));
            cleanup(&path);
        }
        assert_eq!(results[0]["title"], "Edited");
        assert_eq!(results[0], results[1]);
    }
}
