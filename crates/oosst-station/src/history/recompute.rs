//! Recompute job (FR-DATA-007, docs/16 §6): re-derives the scores, counted
//! values, totals and shot metrics of a stored session from its stored
//! shot positions and trace samples with the current core version, and
//! stamps the result with `computed_with`.
//!
//! The job uses only stored inputs: the raw detections of the `aim.v1`
//! samples with the calibration timeline, shot positions (`shot.x_mm`,
//! `y_mm`), the target definition of each shot and the projectile
//! diameter. The session timeline (rejections, pauses, active time) stays
//! as stored. An active session is not recomputed: its actor owns it (A5).
//!
//! Samples with raw pixels get their aim point again from the version in
//! force at their time (docs/10 §8). Each shot after the cut gets the
//! position of the recomputed samples at the shot time, by the
//! interpolation of the live path (docs/09 §7). A shot without a sample
//! near its time keeps its position.

use super::{aim, analysis_shot, calibration, faces::Faces, read_points, rows, schema::NOW_UTC};
use crate::{session_actor::view::ShotInterp, ShotView, Snapshot};
use oosst_core::{
    audio::FireKind,
    geometry::{
        position_without_frames, shot_position, AimTransform, InterpolationLimits, ShotPosition,
        TimedSample,
    },
    metrics::{shot_metrics, MetricParams},
    session::{resummarize, Shot, ShotId, ShotScore},
};
use rusqlite::{params, Connection, Transaction};
use serde_json::{json, Value};
use std::sync::Arc;

fn error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The ended and recovered sessions that another core version derived
/// (FR-SCO-009), the newest first.
pub(super) fn stale_sessions(connection: &Connection) -> Result<Vec<String>, String> {
    connection
        .prepare(
            "SELECT id FROM session WHERE status IN ('ended','recovered')
            AND coalesce(computed_with,'')!=?1 ORDER BY started_utc DESC",
        )
        .map_err(error)?
        .query_map([oosst_core::VERSION], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)
}

/// The core session shot of a stored shot view.
pub(super) fn core_shot(view: &ShotView, run: usize) -> Shot {
    Shot {
        id: ShotId(view.id),
        t_us: view.t_us,
        run,
        phase_index: view.phase_index,
        kind: view.kind,
        status: view.status,
        out_of_window: view.out_of_window,
        target_id: view.target_id.clone(),
        score: Some(ShotScore {
            score_int: view.score_int,
            score_tenths: view.score_tenths,
            inner_ten: view.inner_ten,
        }),
        position_mm: Some([view.x_mm, view.y_mm]),
        number: view.display_number,
        series_index: view.series_index,
        number_in_series: view.number_in_series,
        window_index: view.window_index,
        slot: None,
        counted_int: view.counted_int,
        counted_tenths: view.counted_tenths,
    }
}

/// Runs the job for session `id` with the control time `control_ms`.
/// Returns the job result (`docs/17` §4 `POST …/recompute`).
///
/// `None` is the automatic job for a session of another core version
/// (FR-SCO-009). Nobody asked for a change, so the session keeps its
/// control time (FR-MET-002) and its `updated_utc`. The range hub compares
/// `updated_utc`: with a new time, each session looks like a session that
/// the user changed on the hub (FR-HUB-007).
pub fn run(
    connection: &mut Connection,
    id: &str,
    control_ms: Option<u32>,
) -> Result<Value, String> {
    let transaction = connection.transaction().map_err(error)?;
    let (control_ms, updated_utc) = match control_ms {
        Some(control_ms) => (control_ms, None),
        None => {
            let snapshot = stored_snapshot(&transaction, id)?;
            let updated: String = transaction
                .query_row("SELECT updated_utc FROM session WHERE id=?1", [id], |row| {
                    row.get(0)
                })
                .map_err(error)?;
            (
                super::correction::stored_control_ms(&snapshot),
                Some(updated),
            )
        }
    };
    let moved = rederive_positions(&transaction, id, None)?;
    let mut result = rederive(&transaction, id, control_ms)?;
    if let Some(updated) = updated_utc {
        transaction
            .execute(
                "UPDATE session SET updated_utc=?2 WHERE id=?1",
                params![id, updated],
            )
            .map_err(error)?;
    }
    result["from_raw"] = json!(moved.is_some());
    transaction.commit().map_err(error)?;
    Ok(result)
}

/// The stored snapshot of a session that is not active.
fn stored_snapshot(transaction: &Transaction<'_>, id: &str) -> Result<Snapshot, String> {
    let (text, status): (String, String) = transaction
        .query_row(
            "SELECT snapshot_json,status FROM session WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => "Session not found".to_owned(),
            other => other.to_string(),
        })?;
    if matches!(status.as_str(), "created" | "running" | "paused") {
        return Err("Session is active: recompute it after it ends".to_owned());
    }
    super::stored::parse(transaction, id, &text)
}

/// The median interval of consecutive samples (the frame period).
fn frame_period_us(samples: &[TimedSample]) -> i64 {
    let mut intervals: Vec<i64> = samples
        .windows(2)
        .map(|pair| pair[1].t_us - pair[0].t_us)
        .filter(|interval| *interval > 0)
        .collect();
    intervals.sort_unstable();
    intervals
        .get(intervals.len() / 2)
        .copied()
        .unwrap_or(33_333)
}

/// Recomputes the samples at or after `from_us` (all when `None`) and the
/// shots at or after it from the raw detections, with the calibration
/// version in force at each time (FR-CAL-014, FR-DATA-007). Returns the
/// numbers of the shots that moved, or `None` when the session has no raw
/// detections or no calibration events.
pub(super) fn rederive_positions(
    transaction: &Transaction<'_>,
    id: &str,
    from_us: Option<i64>,
) -> Result<Option<Vec<usize>>, String> {
    let mut snapshot = stored_snapshot(transaction, id)?;
    let Some((stream_id, frame)) = aim::raw_frame(transaction, id)? else {
        return Ok(None);
    };
    let events = calibration::session_events(transaction, id)?;
    let timeline = events
        .iter()
        .map(|event| {
            event
                .params
                .aim_transform(frame.width_px, frame.height_px, Some(frame.auto_px_per_mm))
                .map(|transform| (event.t_us, transform))
                .map_err(|e| format!("Calibration version {}: {e:?}", event.version_id))
        })
        .collect::<Result<Vec<(i64, AimTransform)>, String>>()?;
    if timeline.is_empty() {
        return Ok(None);
    }
    // The last event at or before t wins (docs/16 §4.7a).
    let transform_at = |t_us: i64| {
        let (_, transform) = timeline.iter().rev().find(|(at, _)| *at <= t_us)?;
        Some(transform)
    };
    let aim_at = |t_us: i64, u: f64, v: f64| transform_at(t_us)?.raw_to_aim(u, v).ok();
    let scale_at = |t_us: i64| transform_at(t_us).map(|transform| transform.px_per_mm);
    let samples = aim::rederive_stream(transaction, &stream_id, from_us, aim_at)?;
    if samples.is_empty() {
        return Ok(None);
    }
    let settings = super::stored_session_settings(transaction, id)?.unwrap_or_default();
    let limits = InterpolationLimits::resolve(&settings.trace, frame_period_us(&samples))
        .map_err(|e| format!("{e:?}"))?;
    let mut moved = Vec::new();
    for index in 0..snapshot.shots.len() {
        // FR-SHOT-016: the correction is for live shots only.
        let correct_recoil = settings.trace.recoil_correction
            && snapshot.shot_fire_kind(&snapshot.shots[index]) == FireKind::Live;
        let shot = Arc::make_mut(&mut snapshot.shots[index]);
        if from_us.is_some_and(|from| shot.t_us < from) {
            continue;
        }
        let Some(px_per_mm) = scale_at(shot.t_us) else {
            continue;
        };
        let recoil_scale = correct_recoil.then_some(px_per_mm);
        let position = shot_position(&samples, shot.t_us, limits, recoil_scale).map(|position| {
            // FR-SHOT-017: the live decision found no frame between the last
            // sample and this shot, so the stored frames are not necessary.
            let without_frames = position == ShotPosition::Unscored && shot.pos_approx;
            without_frames
                .then(|| position_without_frames(&samples, &[], shot.t_us))
                .flatten()
                .unwrap_or(position)
        });
        // `aim.v1` keeps the low 16 bits of the frame seq: keep the high
        // bits of the stored record.
        let interp = position
            .as_ref()
            .ok()
            .and_then(ShotInterp::of)
            .map(|new| match shot.interp {
                Some(old) => ShotInterp {
                    seq_a: unwrap_seq(old.seq_a, new.seq_a),
                    seq_b: unwrap_seq(old.seq_b, new.seq_b),
                    ..new
                },
                None => new,
            });
        let (u, v, approx) = match position {
            Ok(ShotPosition::Interpolated { x, y, .. }) => (x, y, false),
            Ok(ShotPosition::Approx { x, y, .. }) => (x, y, true),
            _ => continue,
        };
        let Some(position) = aim_at(shot.t_us, u, v) else {
            continue;
        };
        if (position.x_mm, position.y_mm, approx) != (shot.x_mm, shot.y_mm, shot.pos_approx) {
            moved.push(shot.number);
        }
        shot.x_mm = position.x_mm;
        shot.y_mm = position.y_mm;
        shot.pos_approx = approx;
        shot.interp = interp;
    }
    transaction
        .execute(
            "UPDATE session SET snapshot_json=?2 WHERE id=?1",
            params![id, super::stored::text(&snapshot)?],
        )
        .map_err(error)?;
    // `rederive` reads the moved shots again (`session-shots-from-rows` D3).
    super::stored::sync_shots(transaction, id, &snapshot)?;
    Ok(Some(moved))
}

/// The frame seq with the low 16 bits `low` that is nearest to `anchor`.
fn unwrap_seq(anchor: u64, low: u64) -> u64 {
    let delta = (low as u16).wrapping_sub(anchor as u16) as i16;
    anchor.wrapping_add_signed(i64::from(delta))
}

/// Derives the metrics of each shot from the stored samples, with the core
/// centres (docs/11 §2.2). A shot on an unknown face keeps its metrics.
fn derive_metrics(
    transaction: &Transaction<'_>,
    id: &str,
    snapshot: &mut Snapshot,
    faces: &Faces,
    params: &MetricParams,
) -> Result<(), String> {
    let centers = super::snapshot_centers(snapshot, params);
    let samples = aim::SampleReader::new(transaction, id)?;
    let mut metrics = Vec::new();
    for (index, view) in snapshot.shots.iter().enumerate() {
        let Some(target) = faces.of(view) else {
            metrics.push(view.metrics.clone());
            continue;
        };
        let points = read_points(&samples, view)?;
        let previous = crate::session_actor::view::previous_shot_us(&snapshot.shots, view.t_us);
        let values = shot_metrics(
            &points,
            target,
            &analysis_shot(view),
            view.t_us,
            previous,
            centers[index],
            &params.for_fire_mode(snapshot.shot_fire_mode(view)),
        );
        metrics.push(Some(serde_json::to_value(values).map_err(error)?));
    }
    for (view, values) in snapshot.shots.iter_mut().map(Arc::make_mut).zip(metrics) {
        view.metrics = values;
    }
    Ok(())
}

/// Derives the stored metrics again after the status or the kind of a shot
/// changed (FR-SES-005, FR-SES-011): the group centres, the series centres
/// and the shot intervals of the other shots depend on it. The control time
/// stays. A session without stored metrics stays without them.
pub(super) fn refresh_metrics(
    transaction: &Transaction<'_>,
    id: &str,
    snapshot: &mut Snapshot,
    faces: &Faces,
) -> Result<(), String> {
    if snapshot.shots.iter().all(|shot| shot.metrics.is_none()) {
        return Ok(());
    }
    let control_ms = super::correction::stored_control_ms(snapshot);
    let params = super::stored_metric_params(transaction, id, control_ms)?;
    derive_metrics(transaction, id, snapshot, faces, &params)
}

/// Re-derives the session in `transaction` and adds the `rescore` audit
/// entry. The shot correction of a stored session (FR-CAL-011) uses it in
/// its own transaction.
pub(super) fn rederive(
    transaction: &Transaction<'_>,
    id: &str,
    control_ms: u32,
) -> Result<Value, String> {
    let params = super::stored_metric_params(transaction, id, control_ms)?;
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
    if matches!(status.as_str(), "created" | "running" | "paused") {
        return Err("Session is active: recompute it after it ends".to_owned());
    }
    let mut snapshot = super::stored::parse(transaction, id, &text)?;
    let faces = Faces::load(&target_json, &snapshot)?;
    let preset = super::exclusion::StoredPreset::read(transaction, id)?;
    let mut changed = Vec::new();
    let mut core_shots = Vec::new();
    let runs: Vec<usize> = snapshot
        .shots
        .iter()
        .map(|view| rows::shot_run(&snapshot, view))
        .collect();
    let shots = snapshot.shots.iter_mut().map(Arc::make_mut);
    for (view, run) in shots.zip(runs) {
        let mut shot = core_shot(view, run);
        // A shot on an unknown face keeps its score: the score of another
        // face is wrong.
        let score = faces.of(view).and_then(|target| {
            let projectile = target.default_projectile_diameter_mm;
            oosst_core::score_shot(target, view.x_mm, view.y_mm, projectile).ok()
        });
        if let Some(score) = score {
            let score = ShotScore::from(&score);
            match preset.stored_policy(view.phase_index) {
                Some(policy) => shot.rescore_with(score, policy),
                None => shot.rescore(score),
            }
        }
        let new = shot.score.unwrap_or(ShotScore {
            score_int: view.score_int,
            score_tenths: view.score_tenths,
            inner_ten: view.inner_ten,
        });
        if (new.score_int, new.score_tenths, new.inner_ten)
            != (view.score_int, view.score_tenths, view.inner_ten)
            || (shot.counted_int, shot.counted_tenths) != (view.counted_int, view.counted_tenths)
        {
            changed.push(view.number);
        }
        view.score_int = new.score_int;
        view.score_tenths = new.score_tenths;
        view.inner_ten = new.inner_ten;
        view.counted_int = shot.counted_int;
        view.counted_tenths = shot.counted_tenths;
        core_shots.push(shot);
    }
    if let Some(summary) = snapshot.summary.as_ref() {
        snapshot.summary = Some(resummarize(summary, &core_shots));
    }
    derive_metrics(transaction, id, &mut snapshot, &faces, &params)?;
    let text = super::stored::text(&snapshot)?;
    let summary = snapshot
        .summary
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(error)?;
    transaction
        .execute(
            &format!(
                "UPDATE session SET snapshot_json=?2,summary_json=?3,computed_with=?4,updated_utc={NOW_UTC}
                WHERE id=?1"
            ),
            params![id, text, summary, oosst_core::VERSION],
        )
        .map_err(error)?;
    rows::sync(
        transaction,
        id,
        &snapshot,
        &rows::Extra::default(),
        &mut rows::RowCache::default(),
    )?;
    let jobs: i64 = transaction
        .query_row(
            "SELECT count(*) FROM audit_entry WHERE session_id=?1 AND ref LIKE 'recompute:%'",
            [id],
            |row| row.get(0),
        )
        .map_err(error)?;
    let result = json!({
        "session_id": id,
        "computed_with": oosst_core::VERSION,
        "control_ms": control_ms,
        "shots": snapshot.shots.len(),
        "changed_shots": changed,
    });
    transaction
        .execute(
            &format!(
                "INSERT INTO audit_entry(id,session_id,ref,created_utc,actor,action,payload_json)
                VALUES(?1,?2,?3,{NOW_UTC},'station','rescore',?4)"
            ),
            params![
                uuid::Uuid::now_v7().to_string(),
                id,
                format!("recompute:{jobs}"),
                result.to_string()
            ],
        )
        .map_err(error)?;
    Ok(result)
}
