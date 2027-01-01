//! Retroactive recalibration of a stored session (FR-CAL-014, FR-DATA-007;
//! docs/10 §6.7, §8, docs/16 §4.7a). The history writer applies it in one
//! transaction, for an ended or recovered session only (A5).
//!
//! A change of the scale, the roll or the orientation cannot be applied
//! as a translation. The writer adds a `manual` version for each version
//! in force in the scope, with the change applied, or records the events
//! of an earlier version of the profile (restore). Then it recomputes the
//! samples and shots in the scope from the raw detections with the
//! version in force at each time, writes an audit entry and runs the
//! recompute job. Sessions without raw detections allow only a zero
//! correction (`POST …/correct-shot`).

use super::{aim, calibration, correction, error, recompute, schema::NOW_UTC};
use oosst_core::{
    correction::{plan_last_shot_correction, CorrectionScope, CorrectionShot},
    geometry::CalibrationParams,
    settings::{OrientationSettings, ScaleMode, Settings},
    AimPosition,
};
use rusqlite::{params, Connection, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// The message for a session without raw detections (docs/16 §4.7a).
pub const NO_RAW: &str =
    "This session has no raw detections: only a zero correction (correct a shot) is possible";

/// New calibration values. Values that are not given stay as they are in
/// each version.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationChange {
    #[serde(default)]
    pub orientation: Option<OrientationSettings>,
    #[serde(default)]
    pub roll_deg: Option<f64>,
    /// A locked scale in px per nominal mm.
    #[serde(default)]
    pub s_locked: Option<f64>,
}

impl CalibrationChange {
    fn validate(&self) -> Result<(), String> {
        if let Some(roll_deg) = self.roll_deg {
            Settings::validate_leaf("calibration.roll_deg", &json!(roll_deg))
                .map_err(|e| format!("Invalid roll: {e}"))?;
        }
        if let Some(orientation) = &self.orientation {
            Settings::validate_leaf("orientation.rotate", &json!(orientation.rotate))
                .map_err(|e| format!("Invalid orientation: {e}"))?;
        }
        if self.s_locked.is_some_and(|s| !s.is_finite() || s <= 0.0) {
            return Err("Invalid scale: it must be a positive number".to_owned());
        }
        Ok(())
    }

    fn apply(&self, params: &CalibrationParams) -> CalibrationParams {
        let mut params = params.clone();
        if let Some(orientation) = &self.orientation {
            params.orientation = orientation.clone();
        }
        if let Some(roll_deg) = self.roll_deg {
            params.roll_deg = roll_deg;
        }
        if let Some(s_locked) = self.s_locked {
            params.scale.mode = ScaleMode::Locked;
            params.scale.s_locked = Some(s_locked);
        }
        params
    }
}

/// `POST /api/v1/sessions/{id}/recalibrate` (docs/17 §4.4): `change` or
/// `version_id` (restore), with a scope from the shot `shot_number`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recalibration {
    /// The shot that selects the series (`series`) or the first shot
    /// (`from_shot`). The default is the last valid shot.
    #[serde(default)]
    pub shot_number: Option<usize>,
    pub scope: CorrectionScope,
    #[serde(default)]
    pub change: Option<CalibrationChange>,
    /// An earlier version of the calibration profile of the session.
    #[serde(default)]
    pub version_id: Option<String>,
}

/// Records version `version_id` at the time of each event in the scope.
/// An event of another calibration profile stays: after a target swap, the
/// second face has its own profile (FR-MOD-008).
fn restore_in_scope(
    transaction: &Transaction<'_>,
    id: &str,
    from_us: Option<i64>,
    version_id: &str,
) -> Result<(), String> {
    let known = transaction
        .query_row(
            "SELECT count(*) FROM calibration_version v JOIN session s
            ON s.calibration_profile_id=v.profile_id WHERE v.id=?1 AND s.id=?2",
            params![version_id, id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(error)?;
    if known == 0 {
        return Err(format!(
            "Invalid version: {version_id} is not a version of the calibration profile of the session"
        ));
    }
    let profile: BTreeSet<String> = transaction
        .prepare(
            "SELECT id FROM calibration_version WHERE profile_id=
            (SELECT profile_id FROM calibration_version WHERE id=?1)",
        )
        .map_err(error)?
        .query_map([version_id], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    let events = calibration::session_events(transaction, id)?;
    let restored: Vec<_> = calibration::in_scope(events, from_us, None)
        .into_iter()
        .filter(|event| profile.contains(&event.version_id))
        .map(|event| calibration::CalibrationEvent {
            t_us: event.t_us,
            version_id: version_id.to_owned(),
        })
        .collect();
    if restored.is_empty() {
        return Err(format!(
            "Invalid scope: the scope has no sample of the target of version {version_id}"
        ));
    }
    calibration::insert_events(transaction, id, &restored)?;
    calibration::resolve_all(transaction, id)
}

/// Applies `request` to the stored session `id`. Returns the scope, the
/// new versions, the moved shots and the recompute result.
pub(super) fn run(
    connection: &mut Connection,
    id: &str,
    request: &Recalibration,
) -> Result<Value, String> {
    let transaction = connection.transaction().map_err(error)?;
    let (snapshot, faces) = correction::ended_session(&transaction, id)?;
    match (&request.change, &request.version_id) {
        (Some(change), None) => change.validate()?,
        (None, Some(_)) => {}
        _ => return Err("Invalid recalibration: give either change or version_id".to_owned()),
    }
    if aim::raw_frame(&transaction, id)?.is_none()
        || calibration::session_events(&transaction, id)?.is_empty()
    {
        return Err(NO_RAW.to_owned());
    }
    // The core finds the first shot and the cut of the scope (A2).
    let shots: Vec<CorrectionShot> = snapshot
        .shots
        .iter()
        .filter(|shot| shot.counts_in_statistics())
        .map(|shot| shot.correction_shot())
        .collect();
    let shots = correction::up_to(&shots, request.shot_number);
    let corrected = shots
        .last()
        .filter(|shot| request.shot_number.is_none_or(|n| n == shot.number))
        .ok_or_else(|| format!("Shot {} not found", request.shot_number.unwrap_or(0)))?;
    let position = AimPosition {
        x_mm: corrected.x_mm,
        y_mm: corrected.y_mm,
    };
    let plan = plan_last_shot_correction(
        // The target gives only the size limit, which this job does not use.
        faces.first(),
        AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        },
        shots,
        position,
        request.scope,
    )
    .map_err(|e| format!("Invalid recalibration: {e:?}"))?;

    let versions = match (&request.change, &request.version_id) {
        (Some(change), _) => calibration::derive_in_scope(
            &transaction,
            id,
            plan.from_us,
            None,
            calibration::VersionReason::Manual,
            |params| change.apply(params),
        )?,
        (None, Some(version_id)) => {
            restore_in_scope(&transaction, id, plan.from_us, version_id)?;
            Vec::new()
        }
        (None, None) => Vec::new(),
    };
    let moved = recompute::rederive_positions(&transaction, id, plan.from_us)?
        .ok_or_else(|| NO_RAW.to_owned())?;
    let jobs: i64 = transaction
        .query_row(
            "SELECT count(*) FROM audit_entry WHERE session_id=?1 AND ref LIKE 'recalibrate:%'",
            [id],
            |row| row.get(0),
        )
        .map_err(error)?;
    let payload = json!({
        "scope": plan.scope, "first_shot": plan.first_shot, "from_us": plan.from_us,
        "change": request.change, "version_id": request.version_id,
        "versions": versions.iter().map(|v| v["id"].clone()).collect::<Vec<_>>(),
        "moved_shots": moved,
    });
    transaction
        .execute(
            &format!(
                "INSERT INTO audit_entry(id,session_id,ref,created_utc,actor,action,payload_json)
                VALUES(?1,?2,?3,{NOW_UTC},'station','recalibrate',?4)"
            ),
            params![
                uuid::Uuid::now_v7().to_string(),
                id,
                format!("recalibrate:{jobs}"),
                payload.to_string()
            ],
        )
        .map_err(error)?;
    let recompute =
        recompute::rederive(&transaction, id, correction::stored_control_ms(&snapshot))?;
    transaction.commit().map_err(error)?;
    Ok(json!({
        "scope": plan.scope, "first_shot": plan.first_shot, "from_us": plan.from_us,
        "versions": versions, "moved_shots": moved, "recompute": recompute,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{
        calibration::{CalibrationEvent, NewVersion, VersionReason},
        HistoryStore, HistoryWriter, RawFrame, RawPixels, RecordedPoint, SampleShift, SaveRequest,
    };
    use crate::Snapshot;
    use oosst_core::{geometry::ScaleParams, trace::TracePoint};
    use std::{path::PathBuf, sync::Arc};

    const SESSION: &str = "raw-camera";
    const TARGET: &str = "issf_10m_air_pistol";
    const FRAME: RawFrame = RawFrame {
        width_px: 640,
        height_px: 480,
        auto_px_per_mm: 2.0,
    };

    fn locked(s_locked: f64) -> CalibrationParams {
        CalibrationParams {
            scale: ScaleParams {
                mode: ScaleMode::Locked,
                s_locked: Some(s_locked),
                ..ScaleParams::default()
            },
            ..CalibrationParams::default()
        }
    }

    /// Raw pixel of sample `j` of episode `k`: 4 + 0.2·j px right of the
    /// centre and 2 + 0.1·k px up.
    fn raw(k: i64, j: i64) -> (f64, f64) {
        (319.5 + 4.0 + 0.2 * j as f64, 239.5 - 2.0 - 0.1 * k as f64)
    }

    /// The aim point of a raw pixel with `params` (docs/10 §4.7).
    fn aim(params: &CalibrationParams, (u, v): (f64, f64)) -> (f64, f64) {
        let transform = params.aim_transform(640, 480, None).expect("transform");
        let point = transform.raw_to_aim(u, v).expect("aim");
        (point.x_mm, point.y_mm)
    }

    struct Fixture {
        path: PathBuf,
        store: Arc<HistoryStore>,
        writer: HistoryWriter,
        version: Value,
    }

    /// A camera session with 12 shots, one per second, and 10 raw samples
    /// per episode at 100 ms. Shot k is at sample 5 of episode k. The
    /// stored samples and shots are computed with `stored` (2 px/mm), and
    /// the session records `events` (time, params) of the version
    /// `locked(2)` at t = 0 and of later versions. The session is
    /// `status`.
    async fn session(name: &str, later: &[(i64, CalibrationParams)], status: &str) -> Fixture {
        let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
        let path = folder.join("oosst.db");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        let equipment = store
            .default_equipment_id()
            .expect("read")
            .expect("default");
        let create = async |params: CalibrationParams| {
            writer
                .calibration_version_create(NewVersion {
                    equipment_id: equipment.clone(),
                    target_id: TARGET.to_owned(),
                    reason: VersionReason::Wizard,
                    params,
                })
                .await
                .expect("version")
        };
        let version = create(locked(2.0)).await;
        let mut events = vec![CalibrationEvent {
            t_us: 0,
            version_id: version["id"].as_str().expect("id").to_owned(),
        }];
        for (t_us, params) in later {
            let row = create(params.clone()).await;
            events.push(CalibrationEvent {
                t_us: *t_us,
                version_id: row["id"].as_str().expect("id").to_owned(),
            });
        }
        let stored = locked(2.0);
        let shots = (1..=12_i64)
            .map(|k| {
                let (x, y) = aim(&stored, raw(k, 5));
                serde_json::from_value(json!({
                    "id": k - 1, "episode_start_us": k * 1_000_000,
                    "t_us": k * 1_000_000 + 500_000, "timing_approx": false,
                    "number": k, "x_mm": x, "y_mm": y, "score_int": 10,
                    "score_tenths": 100, "inner_ten": false, "counted_int": 10,
                    "counted_tenths": 100, "series_index": (k - 1) / 10,
                    "source": "audio", "target_id": TARGET,
                }))
                .expect("shot")
            })
            .collect();
        let points = (1..=12_i64)
            .flat_map(|k| {
                let stored = stored.clone();
                (0..10_i64).map(move |j| {
                    let (u, v) = raw(k, j);
                    let (x_mm, y_mm) = aim(&stored, (u, v));
                    RecordedPoint {
                        episode_start_us: k * 1_000_000,
                        point: TracePoint {
                            x_mm,
                            y_mm,
                            t_us: k * 1_000_000 + j * 100_000,
                            seq: (k * 10 + j) as u64,
                            break_before: j == 0,
                            interpolated_join: false,
                        },
                        raw: Some(RawPixels {
                            u_px: u as f32,
                            v_px: v as f32,
                            r_px: 20.0,
                            conf: 230,
                            methods: 3,
                            flags: 1,
                            frame_seq: (k * 10 + j) as u64,
                        }),
                    }
                })
            })
            .collect();
        let snapshot = Snapshot {
            session_id: Some(SESSION.into()),
            status: status.into(),
            title: "Raw camera session".into(),
            target_id: TARGET.into(),
            input_mode: "camera".into(),
            elapsed_us: 14_000_000,
            shots,
            equipment_id: Some(equipment),
            ..Default::default()
        };
        writer
            .commit(SaveRequest {
                points,
                calibration_events: events,
                raw_frame: Some(FRAME),
                ..SaveRequest::new(snapshot)
            })
            .await
            .expect("saved");
        Fixture {
            path,
            store,
            writer,
            version,
        }
    }

    /// (x, y, score_tenths, calib_version_id) of each shot row.
    type Shot = (f64, f64, i64, String);

    impl Fixture {
        fn shots(&self) -> Vec<Shot> {
            Connection::open(&self.path)
                .expect("reader")
                .prepare("SELECT x_mm,y_mm,score_tenths,calib_version_id FROM shot ORDER BY number")
                .and_then(|mut statement| {
                    statement
                        .query_map([], |row| {
                            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                        })?
                        .collect()
                })
                .expect("shots")
        }

        /// (t, x, y) of every stored sample.
        fn samples(&self) -> Vec<(i64, f64, f64)> {
            (1..=12)
                .flat_map(|number| {
                    let shot = self
                        .store
                        .shot(SESSION, number)
                        .expect("read")
                        .expect("shot");
                    shot["points"]
                        .as_array()
                        .expect("points")
                        .iter()
                        .map(|p| {
                            let value = |key: &str| p[key].as_f64().expect("number");
                            (p["t_us"].as_i64().expect("t"), value("x_mm"), value("y_mm"))
                        })
                        .collect::<Vec<_>>()
                })
                .collect()
        }

        async fn recalibrate(&self, request: Value) -> Result<Value, String> {
            let request = serde_json::from_value(request).expect("request");
            self.writer.recalibrate(SESSION.into(), request).await
        }

        fn cleanup(self) {
            if let Some(folder) = self.path.parent() {
                let _ = std::fs::remove_dir_all(folder);
            }
        }
    }

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5
    }

    /// AT-CAL-07 with one change: series 2 (shots 11 and 12) and its
    /// samples get `expected` of their raw pixels; earlier shots and
    /// samples stay; a `manual` version and an audit entry are stored.
    async fn at_cal_07(name: &str, change: Value, expected: impl Fn((f64, f64)) -> (f64, f64)) {
        let fixture = session(name, &[], "ended").await;
        fixture
            .writer
            .recompute(SESSION.into(), 300)
            .await
            .expect("baseline");
        let (shots, samples) = (fixture.shots(), fixture.samples());
        let result = fixture
            .recalibrate(json!({"shot_number": 12, "scope": "series", "change": change}))
            .await
            .expect("recalibrated");
        assert_eq!(result["first_shot"], 11, "{result}");
        let new = &result["versions"][0];
        assert_eq!(new["reason"], "manual");
        assert_eq!(new["parent_id"], fixture.version["id"]);
        for (index, (after, before)) in fixture.shots().iter().zip(&shots).enumerate() {
            let k = index as i64 + 1;
            if k <= 10 {
                assert_eq!(after, before, "shot {k} of series 1 changed");
            } else {
                let want = expected(aim(&locked(2.0), raw(k, 5)));
                assert!(
                    close((after.0, after.1), want),
                    "shot {k}: {after:?} {want:?}"
                );
                assert_eq!(after.3, new["id"].as_str().expect("id"));
            }
        }
        for ((t_us, x, y), before) in fixture.samples().into_iter().zip(samples) {
            if t_us < 11_000_000 {
                assert_eq!((t_us, x, y), before, "sample at {t_us} changed");
            } else {
                let (k, j) = (t_us / 1_000_000, t_us % 1_000_000 / 100_000);
                let want = expected(aim(&locked(2.0), raw(k, j)));
                assert!(close((x, y), want), "sample at {t_us}: ({x}, {y}) {want:?}");
            }
        }
        let audit: i64 = Connection::open(&fixture.path)
            .expect("reader")
            .query_row(
                "SELECT count(*) FROM audit_entry WHERE action='recalibrate' AND ref='recalibrate:0'",
                [],
                |row| row.get(0),
            )
            .expect("audit");
        assert_eq!(audit, 1);
        fixture.cleanup();
    }

    /// FR-CAL-014 AT-CAL-07: a scale change from 2 to 4 px/mm with scope
    /// current series halves the series positions.
    #[tokio::test]
    async fn fr_cal_014_fr_sco_009_at_cal_07_scale_change_recomputes_the_current_series() {
        at_cal_07("at-cal-07-scale", json!({"s_locked": 4.0}), |(x, y)| {
            (x / 2.0, y / 2.0)
        })
        .await;
    }

    /// FR-CAL-014 AT-CAL-07: a roll of 10° with scope current series turns
    /// the series positions: a_rot = (x·cos φ + y·sin φ, −x·sin φ + y·cos φ)
    /// (docs/10 §4.5, AT-CAL-04).
    #[tokio::test]
    async fn fr_cal_014_fr_sco_009_at_cal_07_roll_change_recomputes_the_current_series() {
        let phi = 10.0_f64.to_radians();
        at_cal_07("at-cal-07-roll", json!({"roll_deg": 10.0}), |(x, y)| {
            (
                x * libm::cos(phi) + y * libm::sin(phi),
                -x * libm::sin(phi) + y * libm::cos(phi),
            )
        })
        .await;
    }

    /// FR-CAL-014: the History detail tells if the session has raw
    /// detections, so the UI can show that only a zero correction is
    /// possible before the user applies a recalibration.
    #[tokio::test]
    async fn fr_cal_014_session_detail_reports_raw_detections() {
        let fixture = session("detail", &[], "ended").await;
        let detail = || {
            fixture
                .store
                .session(SESSION)
                .expect("read")
                .expect("session")
        };
        assert_eq!(detail()["raw_detections"], true);
        assert_eq!(
            detail()["calibration_profile_id"],
            fixture.version["profile_id"]
        );
        Connection::open(&fixture.path)
            .expect("writer")
            .execute("UPDATE stream SET meta_json='{}'", [])
            .expect("no raw frame");
        assert_eq!(detail()["raw_detections"], false);
        fixture.cleanup();
    }

    /// FR-CAL-014: the previous version applied with scope whole session
    /// gives the positions and scores from before the change. A session
    /// without raw detections allows only a zero correction.
    #[tokio::test]
    async fn fr_cal_014_restore_the_previous_version() {
        let fixture = session("restore", &[], "ended").await;
        fixture
            .writer
            .recompute(SESSION.into(), 300)
            .await
            .expect("baseline");
        let (shots, samples) = (fixture.shots(), fixture.samples());
        fixture
            .recalibrate(json!({"scope": "session", "change": {"roll_deg": 10.0, "s_locked": 3.0}}))
            .await
            .expect("changed");
        assert_ne!(fixture.shots()[0].0, shots[0].0);
        let restored = fixture
            .recalibrate(json!({"scope": "session", "version_id": fixture.version["id"]}))
            .await
            .expect("restored");
        assert_eq!(restored["versions"], json!([]));
        for (after, before) in fixture.shots().iter().zip(&shots) {
            assert!(
                close((after.0, after.1), (before.0, before.1)),
                "{after:?} {before:?}"
            );
            assert_eq!((after.2, &after.3), (before.2, &before.3));
        }
        for (after, before) in fixture.samples().iter().zip(&samples) {
            assert!(
                close((after.1, after.2), (before.1, before.2)),
                "{after:?} {before:?}"
            );
        }
        let unknown = fixture
            .recalibrate(json!({"scope": "session", "version_id": "unknown"}))
            .await
            .expect_err("unknown version");
        assert!(unknown.starts_with("Invalid version"), "{unknown}");
        Connection::open(&fixture.path)
            .expect("writer")
            .execute("UPDATE stream SET meta_json='{}'", [])
            .expect("no raw frame");
        let refused = fixture
            .recalibrate(json!({"scope": "session", "change": {"roll_deg": 1.0}}))
            .await
            .expect_err("no raw detections");
        assert_eq!(refused, NO_RAW);
        fixture.cleanup();
    }

    /// FR-CAL-014: a restore adds one event for each time that has a version
    /// in force, also after earlier restores.
    #[tokio::test]
    async fn fr_cal_014_each_restore_adds_one_event_for_each_time() {
        let fixture = session("restores", &[(6_000_000, locked(4.0))], "ended").await;
        for count in 1..=4_i64 {
            fixture
                .recalibrate(json!({"scope": "session", "version_id": fixture.version["id"]}))
                .await
                .expect("restored");
            let events: i64 = Connection::open(&fixture.path)
                .expect("reader")
                .query_row("SELECT count(*) FROM calibration_event", [], |row| {
                    row.get(0)
                })
                .expect("count");
            assert_eq!(events, 2 + 2 * count);
        }
        fixture.cleanup();
    }

    /// FR-CAL-014, FR-MOD-008: after a target swap, the second face has the
    /// versions of its own profile. A restore of a version of the first face
    /// does not change the samples of the second face.
    #[tokio::test]
    async fn fr_cal_014_a_restore_does_not_change_the_other_face() {
        let fixture = session("restore-swap", &[], "ended").await;
        let equipment = fixture.store.default_equipment_id().expect("read");
        let second = fixture
            .writer
            .calibration_version_create(NewVersion {
                equipment_id: equipment.expect("default"),
                target_id: "issf_25m_precision_pistol".to_owned(),
                reason: VersionReason::Wizard,
                params: locked(4.0),
            })
            .await
            .expect("version");
        let second = second["id"].as_str().expect("id").to_owned();
        Connection::open(&fixture.path)
            .expect("writer")
            .execute(
                "INSERT INTO calibration_event(id,session_id,t_us,version_id) VALUES('swap',?1,6000000,?2)",
                [SESSION, &second],
            )
            .expect("event of the second face");
        let version = &fixture.version["id"];
        fixture
            .recalibrate(
                json!({"scope": "session", "change": {"roll_deg": 10.0}, "shot_number": 1}),
            )
            .await
            .expect("changed");
        let turned = fixture.shots();
        assert_ne!(turned[4].3, turned[5].3, "one version for each face");
        fixture
            .recalibrate(json!({"scope": "session", "version_id": version}))
            .await
            .expect("restored");
        let after = fixture.shots();
        for (k, shot) in (1..).zip(&after[..5]) {
            assert!(close((shot.0, shot.1), aim(&locked(2.0), raw(k, 5))));
            assert_eq!(json!(shot.3), *version, "first face");
        }
        assert_eq!(after[5..], turned[5..], "second face");
        let refused = fixture
            .recalibrate(json!({"scope": "from_shot", "shot_number": 8, "version_id": version}))
            .await
            .expect_err("only the second face");
        assert!(refused.starts_with("Invalid scope"), "{refused}");
        assert_eq!(fixture.shots(), after);
        fixture.cleanup();
    }

    /// FR-DATA-007: the recompute job recomputes each sample and shot from
    /// the raw detections with the version in force at its time, and
    /// stamps the core version. A retroactive zero correction of the live
    /// session stays: the writer copies the versions in its scope.
    #[tokio::test]
    async fn fr_data_007_recompute_follows_the_calibration_timeline() {
        let fixture = session("timeline", &[(6_000_000, locked(4.0))], "running").await;
        // Live correction of shot 12 by +1 mm with scope series at 13.5 s.
        let mut snapshot: Snapshot = serde_json::from_value(
            fixture
                .store
                .session(SESSION)
                .expect("read")
                .expect("session")["snapshot"]
                .clone(),
        )
        .expect("snapshot");
        for shot in snapshot
            .shots
            .iter_mut()
            .map(Arc::make_mut)
            .filter(|shot| shot.number >= 11)
        {
            shot.x_mm += 1.0;
        }
        snapshot.status = "ended".into();
        fixture
            .writer
            .commit(SaveRequest {
                shifts: vec![SampleShift {
                    from_us: Some(11_000_000),
                    dx_mm: 1.0,
                    dy_mm: 0.0,
                    applied_us: Some(13_500_000),
                }],
                ..SaveRequest::new(snapshot)
            })
            .await
            .expect("corrected");
        let result = fixture
            .writer
            .recompute(SESSION.into(), 300)
            .await
            .expect("recomputed");
        assert_eq!(result["computed_with"], oosst_core::VERSION);
        assert_eq!(result["from_raw"], true);
        // Before 6 s: 2 px/mm; from 6 s: 4 px/mm; from 11 s: also +1 mm.
        let expected = |t_us: i64, (u, v): (f64, f64)| {
            let s = if t_us < 6_000_000 { 2.0 } else { 4.0 };
            let (x, y) = aim(&locked(s), (u, v));
            (x + if t_us >= 11_000_000 { 1.0 } else { 0.0 }, y)
        };
        for (index, shot) in fixture.shots().iter().enumerate() {
            let k = index as i64 + 1;
            let want = expected(k * 1_000_000 + 500_000, raw(k, 5));
            assert!(close((shot.0, shot.1), want), "shot {k}: {shot:?} {want:?}");
        }
        for (t_us, x, y) in fixture.samples() {
            let (k, j) = (t_us / 1_000_000, t_us % 1_000_000 / 100_000);
            let want = expected(t_us, raw(k, j));
            assert!(close((x, y), want), "sample at {t_us}: ({x}, {y}) {want:?}");
        }
        let stamp: String = Connection::open(&fixture.path)
            .expect("reader")
            .query_row("SELECT computed_with FROM session", [], |row| row.get(0))
            .expect("stamp");
        assert_eq!(stamp, oosst_core::VERSION);
        fixture.cleanup();
    }

    /// A shot without a camera frame near its time has the last position
    /// before it. A recompute uses the same sample, so a later change of
    /// the calibration also moves this shot. An approximate position with
    /// an older sample stays.
    #[tokio::test]
    async fn fr_shot_017_recompute_moves_a_shot_without_camera_frames() {
        let fixture = session("no-frames", &[], "ended").await;
        let stored = fixture.store.session(SESSION).expect("read");
        let mut snapshot: Snapshot =
            serde_json::from_value(stored.expect("session")["snapshot"].clone()).expect("snapshot");
        // The last sample is at 12.9 s. Shot 11 has samples near it.
        let shot = Arc::make_mut(snapshot.shots.last_mut().expect("shot 12"));
        (shot.t_us, shot.pos_approx) = (12_950_000, true);
        let request = SaveRequest::new(snapshot);
        fixture.writer.commit(request).await.expect("saved");
        let mut settings = oosst_core::settings::Settings::default();
        settings.trace.interp_max_ms = oosst_core::settings::AutoOr::Value(20);
        Connection::open(&fixture.path)
            .expect("writer")
            .execute(
                "UPDATE session SET settings_json=?1",
                [serde_json::to_string(&settings).expect("settings")],
            )
            .expect("settings of the session");
        fixture
            .recalibrate(json!({
                "shot_number": 12, "scope": "session", "change": {"s_locked": 4.0}
            }))
            .await
            .expect("recalibrated");
        let shots = fixture.shots();
        for (shot, pixels) in [(&shots[10], raw(11, 5)), (&shots[11], raw(12, 9))] {
            let want = aim(&locked(4.0), pixels);
            assert!(close((shot.0, shot.1), want), "{shot:?} {want:?}");
        }
        fixture.cleanup();
    }
}
