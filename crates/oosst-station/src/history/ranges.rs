//! Reads of a part of a stored session: the aim samples of a time range and
//! the statistics of a series or a phase (docs/17 §4.5, §4.6; FR-NET-008).

use super::{aim, error, metrics_rows, session_detail, HistoryStore};
use crate::protocol::AimRecord;
use crate::session_actor::view::Snapshot;
use oosst_core::{
    session::ShotKind,
    session_stats::{
        session_statistics, shots_of_series, MetricRow, SessionShot, SessionStatistics,
        SessionStatsOptions,
    },
    vision::flags,
};
use rusqlite::{params, Connection, OptionalExtension};

/// The part of a session that the statistics cover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Session,
    /// `series[].number` of the statistics of the session with the same
    /// shot kinds.
    Series(usize),
    /// The id of a phase row of the session.
    Phase(String),
}

/// The answer of [`HistoryStore::part_statistics`].
pub enum PartStatistics {
    NoSession,
    /// The session does not have the series or the phase.
    NoPart,
    Found(Box<SessionStatistics>),
}

impl HistoryStore {
    /// The aim samples with `from_us` ≤ time ≤ `to_us` in time order, as
    /// live records (docs/17 §3.5.1). A sample without a position is a
    /// record with the flag `REJECTED`. `None` for an unknown session.
    pub fn aim_records(
        &self,
        id: &str,
        from_us: i64,
        to_us: i64,
    ) -> Result<Option<Vec<AimRecord>>, String> {
        let connection = self.reader()?;
        let known: Option<i64> = connection
            .query_row("SELECT 1 FROM session WHERE id=?1", [id], |row| row.get(0))
            .optional()
            .map_err(error)?;
        if known.is_none() {
            return Ok(None);
        }
        match aim::read_records(&connection, id, from_us, to_us)? {
            Some(records) => Ok(Some(records)),
            None => version_1_records(&connection, id, from_us, to_us).map(Some),
        }
    }

    /// The statistics of the shots of `scope` whose kind is in `kinds`
    /// (FR-MET-005). The core calculates them (A2) from the shots that
    /// count in the results and from their metrics with the control time
    /// `control_ms`.
    pub fn part_statistics(
        &self,
        id: &str,
        scope: &Scope,
        kinds: &[ShotKind],
        control_ms: u32,
    ) -> Result<PartStatistics, String> {
        let connection = self.reader()?;
        let Some(detail) = session_detail(&connection, id)? else {
            return Ok(PartStatistics::NoSession);
        };
        let snapshot: Snapshot =
            serde_json::from_value(detail["snapshot"].clone()).map_err(error)?;
        let mut shots = snapshot
            .shots
            .iter()
            .filter(|shot| shot.counts_in_results() && kinds.contains(&shot.kind))
            // The core reads the shot JSON of the station unchanged.
            .map(|shot| serde_json::from_value(serde_json::to_value(shot)?))
            .collect::<Result<Vec<SessionShot>, serde_json::Error>>()
            .map_err(error)?;
        let options = SessionStatsOptions::default();
        match scope {
            Scope::Session => {}
            Scope::Series(number) => {
                shots = shots_of_series(&shots, options.series_size, *number);
                if shots.is_empty() {
                    return Ok(PartStatistics::NoPart);
                }
            }
            Scope::Phase(phase) => {
                let Some(run) = phase_run(&connection, id, phase)? else {
                    return Ok(PartStatistics::NoPart);
                };
                shots.retain(|shot| shot.run.unwrap_or(0) == run);
            }
        }
        let numbers: Vec<usize> = shots.iter().map(|shot| shot.number as usize).collect();
        let rows = metrics_rows(&connection, id, control_ms, Some(&numbers))?
            .map(|mut metrics| metrics["rows"].take())
            .unwrap_or_default();
        let rows: Vec<MetricRow> = serde_json::from_value(rows).map_err(error)?;
        let statistics = session_statistics(&shots, &rows, &options)?;
        Ok(PartStatistics::Found(Box::new(statistics)))
    }
}

/// The engine run of a phase row of the session (docs/16 `phase.index`).
fn phase_run(connection: &Connection, id: &str, phase: &str) -> Result<Option<usize>, String> {
    connection
        .query_row(
            "SELECT \"index\" FROM phase WHERE id=?1 AND session_id=?2",
            params![phase, id],
            |row| row.get::<_, u32>(0),
        )
        .optional()
        .map_err(error)
        .map(|run| run.map(|run| run as usize))
}

/// The samples of a version-1 session (`aim_sample` rows). A trace break
/// before a sample is a record without a position at the time of the
/// sample, as in a new session (docs/21 Q-DATA-5).
fn version_1_records(
    connection: &Connection,
    id: &str,
    from_us: i64,
    to_us: i64,
) -> Result<Vec<AimRecord>, String> {
    let mut statement = connection
        .prepare(
            "SELECT t_us,x_mm,y_mm,break_before FROM aim_sample
            WHERE session_id=?1 AND t_us>=?2 AND t_us<=?3 ORDER BY t_us,seq",
        )
        .map_err(error)?;
    let rows = statement
        .query_map(params![id, from_us, to_us], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, f64>(2)?,
                row.get::<_, bool>(3)?,
            ))
        })
        .map_err(error)?;
    let mut records = Vec::new();
    for row in rows {
        let (t_us, x_mm, y_mm, break_before) = row.map_err(error)?;
        let sample = AimRecord {
            t_us,
            x_mm: x_mm as f32,
            y_mm: y_mm as f32,
            flags: flags::VALID,
            conf: 255,
            methods: 0,
        };
        if break_before {
            records.push(AimRecord {
                x_mm: f32::NAN,
                y_mm: f32::NAN,
                flags: flags::REJECTED,
                conf: 0,
                ..sample
            });
        }
        records.push(sample);
    }
    Ok(records)
}
