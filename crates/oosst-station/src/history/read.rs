//! The reads of the History view: the list, the progress, a session and a shot.

use super::{
    aim, audio, delay, error, exclusion, faces, read_points, recompute, results, rows, stored,
    stored_metric_params, HistoryStore,
};
use crate::{ShotView, Snapshot};
use oosst_core::analysis::{group_analysis, shot_trace_analysis, AnalysisShot};
use oosst_core::metrics::angles;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::Arc};

impl HistoryStore {
    pub fn sessions(&self) -> Result<Value, String> {
        let connection = self.reader()?;
        let mut sessions = Vec::new();
        listed_sessions(&connection, None, |id, row, snapshot| {
            let snapshot = match snapshot {
                Ok(snapshot) => snapshot,
                Err(problem) => {
                    tracing::warn!(%problem, "unreadable session in the list");
                    sessions.push(stored::unreadable_entry(&connection, id)?);
                    return Ok(());
                }
            };
            let started: String = row.get("started_utc").map_err(error)?;
            let updated: String = row.get("updated_utc").map_err(error)?;
            let lane: Option<String> = row.get("lane").map_err(error)?;
            // The stored copy of the target has the name, also after a delete
            // of the target (FR-REP-013). A damaged copy does not hide the session.
            let target_name: Option<String> = row.get("target_name").ok().flatten();
            let analysis = result_analysis(&snapshot, true);
            sessions.push(json!({"id":snapshot.session_id,"title":snapshot.title,"target_id":snapshot.target_id,
                "target_name":target_name,
                "input_mode":snapshot.input_mode,"status":snapshot.status,"elapsed_us":snapshot.elapsed_us,
                "started_utc":started,"updated_utc":updated,"analysis":analysis,"lane":lane_value(lane),
                "notes":snapshot.notes,"tags":snapshot.tags,"conditions":snapshot.conditions,
                "discipline_id":snapshot.discipline_id,"preset_id":snapshot.preset_id,
                "preset_name":snapshot.preset_name,"shooter_id":snapshot.shooter_id,
                "fire_mode":snapshot.fire_mode.map(oosst_core::audio::SessionFireMode::as_str)}));
            Ok(())
        })?;
        Ok(json!(sessions))
    }

    /// One entry per listed session for the progress view (FR-HIST-002…004,
    /// docs/11 §6): totals, series, mean radius and the mean of each stored
    /// shot metric of the valid shots.
    pub fn progress(&self) -> Result<Value, String> {
        let connection = self.reader()?;
        // A direction has one row for each value: its mean is not the sum
        // divided by the number (docs/11 §4).
        let directions: Vec<String> = angles::DIRECTIONS
            .iter()
            .map(|(key, _)| format!("'{key}'"))
            .collect();
        let mut means = connection
            .prepare(&format!(
                "SELECT m.key,coalesce(s.fire_mode,?3)='cartridge',sum(m.value),count(m.value)
                FROM shot_metric m JOIN shot s ON s.id=m.shot_id
                WHERE s.session_id=?1 AND s.status='valid' AND s.kind=?2
                GROUP BY 1,2,CASE WHEN m.key IN ({}) THEN m.value END ORDER BY 1,2,3",
                directions.join(",")
            ))
            .map_err(error)?;
        let mut entries = Vec::new();
        listed_sessions(&connection, None, |id, row, snapshot| {
            // The session list shows a session that cannot be read (A10).
            let snapshot = match snapshot {
                Ok(snapshot) => snapshot,
                Err(problem) => {
                    tracing::warn!(%problem, "unreadable session not in the progress view");
                    return Ok(());
                }
            };
            let started: String = row.get("started_utc").map_err(error)?;
            let analysis = result_analysis(&snapshot, false);
            let kind = result_kind(&snapshot)
                .and_then(|kind| serde_json::to_value(kind).ok()?.as_str().map(str::to_owned));
            // The training volume counts each shot fired (FR-HIST-004).
            let counted = snapshot.shots.iter().filter(|s| s.counts_in_results());
            let shots = counted.count();
            // FR-SHOT-015: the dry shots of these shots.
            let dry_shots = snapshot
                .shots
                .iter()
                .filter(|shot| {
                    shot.counts_in_results()
                        && shot.fire_mode == Some(oosst_core::audio::FireMode::Dry)
                })
                .count();
            let fire_mode = snapshot
                .fire_mode
                .and_then(oosst_core::audio::SessionFireMode::single)
                .map(oosst_core::audio::FireMode::as_str);
            let sums = means
                .query_map(params![id, kind, fire_mode], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })
                .map_err(error)?
                .filter_map(Result::ok);
            let metrics = metric_means(sums);
            entries.push(json!({
                "id": id, "title": snapshot.title, "date": started.get(..10).unwrap_or_default(),
                "started_utc": started,
                "shooter_id": snapshot.shooter_id, "discipline_id": snapshot.discipline_id,
                "preset_id": snapshot.preset_id, "preset_name": snapshot.preset_name,
                // FR-HIST-006: a simulated session is no training.
                "input_mode": snapshot.input_mode,
                "fire_mode": snapshot.fire_mode.map(oosst_core::audio::SessionFireMode::as_str),
                "dry_shots": dry_shots,
                "shots": shots, "result_shots": analysis.shots, "total_tenths": analysis.total_tenths,
                "average_tenths": analysis.average_tenths, "series_tenths": analysis.series_tenths,
                // FR-SCO-010: the same values in whole points.
                "total_int": analysis.total_int, "average_int": analysis.average_int,
                "series_int": result_series_int(&snapshot),
                "mean_radius_mm": result_mean_radius(&snapshot), "complete": snapshot.status == "ended",
                "metrics": metrics,
            }));
            Ok(())
        })?;
        Ok(json!(entries))
    }

    pub fn session(&self, id: &str) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        session_detail(&connection, id)
    }

    pub fn session_metrics(&self, id: &str, control_ms: u32) -> Result<Option<Value>, String> {
        metrics_rows(&self.reader()?, id, control_ms, None)
    }

    #[cfg(test)]
    pub fn shot(&self, id: &str, number: usize) -> Result<Option<Value>, String> {
        self.shot_with_control(id, number, oosst_core::metrics::default_control_ms())
    }

    pub fn shot_with_control(
        &self,
        id: &str,
        number: usize,
        control_ms: u32,
    ) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        let Some((snapshot, faces)) = session_with_faces(&connection, id)? else {
            return Ok(None);
        };
        let Some(shot) = snapshot.shots.iter().find(|shot| shot.number == number) else {
            return Ok(None);
        };
        let samples = aim::SampleReader::new(&connection, id)?;
        let points = read_points(&samples, shot)?;
        let analysis = shot_trace_analysis(&points, &analysis_shot(shot), shot.t_us);
        let target = faces.of(shot).ok_or_else(|| unknown_face(shot))?;
        let params = stored_metric_params(&connection, id, control_ms)?;
        let index = snapshot
            .shots
            .iter()
            .position(|other| other.number == number)
            .unwrap_or_default();
        let center = snapshot_centers(&snapshot, &params)[index];
        let previous = crate::session_actor::view::previous_shot_us(&snapshot.shots, shot.t_us);
        let metrics = oosst_core::metrics::shot_metrics(
            &points,
            target,
            &analysis_shot(shot),
            shot.t_us,
            previous,
            center,
            &params.for_fire_mode(snapshot.shot_fire_mode(shot)),
        );
        let timeline = oosst_core::metrics::timeline(&points, target, shot.t_us);
        let shift = oosst_core::metrics::shift_curve(&points, target, shot.t_us);
        // `now_us` is the session clock of `t_us` (0 in sessions recorded
        // before it existed, which used the active time as clock).
        let audio = audio::shot_audio(
            &connection,
            id,
            shot.episode_start_us,
            shot.t_us.saturating_add(samples.post_shot_us),
        )?;
        let complete = snapshot.status != "running"
            || shot.followthrough_complete
            || snapshot.now_us.max(snapshot.elapsed_us)
                > shot.t_us.saturating_add(samples.post_shot_us);
        Ok(Some(
            json!({"shot":shot,"points":points,"analysis":analysis,"metrics":metrics,"timeline":timeline,"shift":shift,"complete":complete,"audio":audio}),
        ))
    }
}

/// The SQL of the `lane` object of a session (FR-PAR-019): name and
/// number from `settings_json`, or null when the session has no
/// settings snapshot.
pub(super) const LANE_SQL: &str = "CASE WHEN json_valid(settings_json) THEN json_object(
    'name',json_extract(settings_json,'$.station.lane_name'),
    'number',json_extract(settings_json,'$.station.lane_number')) END";

/// The `lane` value of a row: the JSON text of [`LANE_SQL`].
pub(super) fn lane_value(text: Option<String>) -> Value {
    text.and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

/// The snapshot text of a row of [`listed_sessions`]. A row with another
/// column that a list cannot read is an unreadable session too.
pub(super) fn readable_text<'row>(row: &'row rusqlite::Row<'_>) -> Result<&'row str, String> {
    for column in ["started_utc", "updated_utc"] {
        row.get_ref(column)
            .map_err(error)?
            .as_str()
            .map_err(|problem| format!("{column}: {problem}"))?;
    }
    row.get_ref("snapshot_json")
        .map_err(error)?
        .as_str()
        .map_err(error)
}

/// Gives each session that is not deleted to `entry`, the newest first: its
/// id, its row and its snapshot without the parts that a list does not use
/// (`stored::parse_for_list`). It holds one session at a time in the memory
/// (NFR-PERF-013). `range` limits the start time of the sessions.
pub(super) fn listed_sessions(
    connection: &Connection,
    range: Option<&results::ResultRange>,
    mut entry: impl FnMut(&str, &rusqlite::Row<'_>, Result<Snapshot, String>) -> Result<(), String>,
) -> Result<(), String> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT id,snapshot_json,started_utc,updated_utc,{LANE_SQL} AS lane,
            CASE WHEN json_valid(target_json) THEN json_extract(target_json,'$.name') END
                AS target_name
            FROM session
            WHERE status!='discarded' AND (?1 IS NULL OR started_utc>=?1)
            AND (?2 IS NULL OR started_utc<?2) ORDER BY started_utc DESC,id DESC"
        ))
        .map_err(error)?;
    let (from, to) = range.map(|range| (&range.from, &range.to)).unzip();
    let mut rows = statement.query([from, to]).map_err(error)?;
    while let Some(row) = rows.next().map_err(error)? {
        let id: String = match row.get(0) {
            Ok(id) => id,
            Err(problem) => {
                tracing::warn!(%problem, "a session without a readable id is not in the list");
                continue;
            }
        };
        let snapshot = readable_text(row).and_then(|text| {
            let mut snapshot = stored::parse_for_list(connection, &id, text)?;
            snapshot.label_older_shots();
            Ok(snapshot)
        });
        entry(&id, row, snapshot)?;
    }
    Ok(())
}

/// The metrics of the shots of a stored session, from its stored samples
/// (FR-MET-002, FR-DATA-007): all shots, or only the shots `numbers`. The
/// History metrics read and the live session (`HistoryWriter::shot_metrics`)
/// use it.
pub(super) fn metrics_rows(
    connection: &Connection,
    id: &str,
    control_ms: u32,
    numbers: Option<&[usize]>,
) -> Result<Option<Value>, String> {
    let Some((snapshot, faces)) = session_with_faces(connection, id)? else {
        return Ok(None);
    };
    let params = stored_metric_params(connection, id, control_ms)?;
    let centers = snapshot_centers(&snapshot, &params);
    let samples = aim::SampleReader::new(connection, id)?;
    let mut rows = Vec::new();
    for (index, shot) in snapshot.shots.iter().enumerate() {
        if numbers.is_some_and(|numbers| !numbers.contains(&shot.number)) {
            continue;
        }
        let Some(target) = faces.of(shot) else {
            rows.push(json!({"number":shot.number,"metrics":shot.metrics}));
            continue;
        };
        let points = read_points(&samples, shot)?;
        let metrics = oosst_core::metrics::shot_metrics(
            &points,
            target,
            &analysis_shot(shot),
            shot.t_us,
            crate::session_actor::view::previous_shot_us(&snapshot.shots, shot.t_us),
            centers[index],
            &params.for_fire_mode(snapshot.shot_fire_mode(shot)),
        );
        rows.push(json!({"number":shot.number,"metrics":metrics}));
    }
    Ok(Some(
        json!({"control_ms":control_ms,"definitions":oosst_core::metrics::definitions(),"rows":rows}),
    ))
}

/// The answer for a shot on a custom target that the library does not have.
pub(super) fn unknown_face(shot: &crate::session_actor::ShotView) -> String {
    format!("Target {} is not in the library", shot.target_id)
}

/// The snapshot of the stored session `id` with the values that a reader
/// needs for an older session, and its faces. `None` for an unknown session.
pub(super) fn session_with_faces(
    connection: &Connection,
    id: &str,
) -> Result<Option<(Snapshot, faces::Faces)>, String> {
    let Some(mut snapshot) = stored::read(connection, id)? else {
        return Ok(None);
    };
    snapshot.label_older_shots();
    let target: String = connection
        .query_row("SELECT target_json FROM session WHERE id=?1", [id], |row| {
            row.get(0)
        })
        .map_err(error)?;
    let faces = faces::Faces::load(&target, &snapshot)?;
    Ok(Some((snapshot, faces)))
}

pub(super) fn session_detail(connection: &Connection, id: &str) -> Result<Option<Value>, String> {
    // `raw_detections`: a recalibration can recompute the session from its
    // raw detections (a raw frame and calibration events, docs/10 §8).
    // Sessions without them allow only a zero correction (FR-CAL-014).
    type Row = (
        String,
        String,
        String,
        String,
        Option<String>,
        bool,
        Option<String>,
    );
    let row: Option<Row> = connection
        .query_row(
            &format!(
                "SELECT snapshot_json,target_json,started_utc,updated_utc,calibration_profile_id,
            EXISTS(SELECT 1 FROM stream WHERE session_id=?1 AND kind='aim.v1'
                AND json_extract(meta_json,'$.raw_frame') IS NOT NULL)
            AND EXISTS(SELECT 1 FROM calibration_event WHERE session_id=?1),{LANE_SQL}
            FROM session WHERE id=?1"
            ),
            [id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            },
        )
        .optional()
        .map_err(error)?;
    let Some((text, target, started, updated, profile_id, raw_detections, lane)) = row else {
        return Ok(None);
    };
    let mut snapshot = stored::parse(connection, id, &text)?;
    snapshot.label_older_shots();
    // A session stored before the shots had the size of a full series.
    if snapshot.shots.iter().any(|shot| shot.series_size.is_none()) {
        let preset = exclusion::StoredPreset::for_display(connection, id);
        for shot in &mut snapshot.shots {
            if shot.series_size.is_none() {
                Arc::make_mut(shot).series_size =
                    preset.full_series(shot.phase_index, shot.window_index);
            }
        }
    }
    let mut target: Value = serde_json::from_str(&target).map_err(error)?;
    // The effective diameter scored the shots (FR-SCO-006), so the metrics,
    // the drawings, the exports and the report of the session use it.
    let first = target["id"].as_str().unwrap_or_default();
    if let Some(mm) = faces::first_projectile(first, &snapshot) {
        target["default_projectile_diameter_mm"] = json!(mm);
    }
    let analysis = result_analysis(&snapshot, true);
    let shot_delays = delay::stored_delays(connection, id, &snapshot);
    let timing = oosst_core::metrics::timing_analysis(
        &snapshot
            .shots
            .iter()
            .filter(|shot| shot.counts_in_results())
            .map(|shot| shot.t_us)
            .collect::<Vec<_>>(),
    );
    Ok(Some(
        json!({"snapshot":snapshot,"target":target,"analysis":analysis,
        "timing":timing,"started_utc":started,"updated_utc":updated,
        "calibration_profile_id":profile_id,"raw_detections":raw_detections,
        "shot_delays_us":shot_delays,
        "lane":lane_value(lane)}),
    ))
}

/// The mean of each metric from its key, recoil flag, sum and count. The
/// recoil moves the aim after the shot, so the follow-through values of
/// such shots do not count (docs/11 §2.5).
pub(super) fn metric_means(
    sums: impl Iterator<Item = (String, Option<bool>, Option<f64>, i64)>,
) -> BTreeMap<String, f64> {
    let mut totals: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let mut directions: BTreeMap<String, (angles::AngleSum, f64)> = BTreeMap::new();
    for (key, recoil, sum, count) in sums {
        let left_out = recoil == Some(true) && oosst_core::metrics::is_follow_through(&key);
        let (Some(sum), false) = (sum, left_out || key == "control_ms") else {
            continue;
        };
        let count = count as f64;
        if let Some(period) = angles::period_deg(&key) {
            let (direction, _) = directions
                .entry(key)
                .or_insert_with(|| (<_>::default(), period));
            direction.add(sum / count, count, period);
        } else {
            let total = totals.entry(key).or_default();
            *total = (total.0 + sum, total.1 + count);
        }
    }
    let means = totals
        .into_iter()
        .map(|(key, (sum, count))| (key, sum / count));
    let directions = directions
        .into_iter()
        .filter_map(|(key, (sum, period))| Some((key, sum.mean(period)?)));
    means.chain(directions).collect()
}

/// The totals and the group values of the result of a session
/// (FR-SCO-005, docs/11 §6): its match shots, else its practice shots, with
/// the counted values and the series of the session summary. Sighters do
/// not count. A session with only sighters shows its sighters when
/// `sighters` is set.
pub(super) fn result_analysis(
    snapshot: &Snapshot,
    sighters: bool,
) -> oosst_core::analysis::GroupAnalysis {
    let kind = result_kind(snapshot);
    let mut analysis = group_analysis(&result_shots(snapshot, sighters));
    if kind.is_some() {
        let series = result_series(snapshot);
        analysis.set_series(
            series
                .iter()
                .map(|totals| u64::from(totals.total_tenths))
                .collect(),
        );
    }
    analysis
}

/// The totals of the series with result shots (FR-SES-007). A session that
/// a crash ended has no summary: the series numbers of its shots give the
/// series. The oldest sessions have no series numbers, so they have series
/// of the default size.
pub(super) fn result_series(snapshot: &Snapshot) -> Vec<oosst_core::session::Totals> {
    let kind = result_kind(snapshot);
    let rows = match &snapshot.summary {
        Some(summary) => summary.series.clone(),
        None => {
            let views = snapshot.shots.iter();
            let mut shots: Vec<_> = views
                .map(|view| recompute::core_shot(view, rows::shot_run(snapshot, view)))
                .collect();
            if shots.iter().all(|shot| shot.series_index == 0) {
                let results = shots
                    .iter_mut()
                    .filter(|shot| shot.status.counts_in_statistics() && Some(shot.kind) == kind);
                for (index, shot) in results.enumerate() {
                    let full = index / oosst_core::session_stats::DEFAULT_SERIES_SIZE;
                    shot.series_index = u32::try_from(full + 1).unwrap_or(u32::MAX);
                }
            }
            oosst_core::session::series_rows_of(&shots)
        }
    };
    rows.into_iter()
        .filter(|row| Some(row.kind) == kind && row.totals.shots > 0)
        .map(|row| row.totals)
        .collect()
}

/// The shots of [`result_analysis`].
pub(super) fn result_shots(snapshot: &Snapshot, sighters: bool) -> Vec<AnalysisShot> {
    let kind = result_kind(snapshot);
    snapshot
        .shots
        .iter()
        .filter(|shot| shot.counts_in_results())
        .filter(|shot| kind.map_or(sighters, |kind| shot.kind == kind))
        .map(|shot| analysis_shot(shot))
        .collect()
}

/// The mean radius of the result shots on one target (FR-MET-004, docs/11
/// §4): the positions on two targets do not make one group. After a target
/// swap, it is the target of the last result shot.
fn result_mean_radius(snapshot: &Snapshot) -> Option<f64> {
    let kind = result_kind(snapshot)?;
    let counted: Vec<&ShotView> = snapshot
        .shots
        .iter()
        .map(AsRef::as_ref)
        .filter(|shot: &&ShotView| shot.counts_in_results() && shot.kind == kind)
        .collect();
    let target = &counted.last()?.target_id;
    let shots: Vec<_> = counted
        .iter()
        .filter(|shot| shot.target_id == *target)
        .map(|shot| analysis_shot(shot))
        .collect();
    group_analysis(&shots).mean_radius_mm
}

/// The series totals of [`result_analysis`] in whole points (FR-SCO-010), in
/// the same order.
pub(super) fn result_series_int(snapshot: &Snapshot) -> Vec<u64> {
    result_series(snapshot)
        .iter()
        .map(|totals| u64::from(totals.total_int))
        .collect()
}

/// The kind of the result shots of a session (FR-SCO-005).
pub(super) fn result_kind(snapshot: &Snapshot) -> Option<oosst_core::session::ShotKind> {
    let counted = snapshot
        .shots
        .iter()
        .filter(|shot| shot.counts_in_results());
    oosst_core::session::ShotKind::of_result(counted.map(|shot| shot.kind))
}

pub(super) fn analysis_shot(shot: &ShotView) -> AnalysisShot {
    AnalysisShot {
        x_mm: shot.x_mm,
        y_mm: shot.y_mm,
        score_int: shot.score_int,
        score_tenths: shot.score_tenths,
        inner_ten: shot.inner_ten,
        counted_int: Some(shot.counted_int),
        counted_tenths: Some(shot.counted_tenths),
    }
}

/// The core centres of each shot of `snapshot`, in shot order (FR-MET-002).
pub(crate) fn snapshot_centers(
    snapshot: &Snapshot,
    params: &oosst_core::metrics::MetricParams,
) -> Vec<oosst_core::metrics::ShotCenters> {
    oosst_core::metrics::shot_centers(
        &crate::session_actor::view::center_shots(&snapshot.shots),
        params.ten_a_center,
    )
}
