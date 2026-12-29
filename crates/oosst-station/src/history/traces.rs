//! The recorded samples of the shots of a stored session.

use super::{aim, error, stored, HistoryStore};
use crate::ShotView;
use oosst_core::trace::TracePoint;
use rusqlite::params;
use serde_json::{json, Value};

/// A trace that ends more than this time before its shot is not the trace
/// of the shot, µs. A shot position needs a sample at most
/// `trace.interp_max_ms` (200 ms at most) before the shot.
pub(super) const TRACE_END_BEFORE_SHOT_US: i64 = 1_000_000;

/// The recorded samples of a shot's episode through its follow-through.
///
/// Before 2026-11-17 the station did not store the samples near a sound
/// that a rejection had held, and a promoted shot (FR-SHOT-011) got the
/// episode of the previous shot. The samples of the shot do not exist, so
/// the result is empty and not the trace of another shot (FR-REP-002).
pub(super) fn read_points(
    samples: &aim::SampleReader<'_>,
    shot: &ShotView,
) -> Result<Vec<TracePoint>, String> {
    let points = read_episode_points(samples, shot)?;
    let ends_before_the_shot = points
        .last()
        .is_some_and(|point| point.t_us < shot.t_us.saturating_sub(TRACE_END_BEFORE_SHOT_US));
    Ok(if ends_before_the_shot {
        Vec::new()
    } else {
        points
    })
}

/// The recorded samples from the start of the shot's episode through the
/// follow-through of the shot.
pub(super) fn read_episode_points(
    samples: &aim::SampleReader<'_>,
    shot: &ShotView,
) -> Result<Vec<TracePoint>, String> {
    let end_us = shot.t_us.saturating_add(oosst_core::trace::post_shot_us());
    if let Some(points) = samples.points(shot.episode_start_us, end_us)? {
        return Ok(points);
    }
    // Version-1 sessions keep their samples in `aim_sample`.
    let mut statement = samples
        .connection
        .prepare_cached(
            "SELECT x_mm,y_mm,t_us,seq,break_before FROM aim_sample
        WHERE session_id=?1 AND episode_start_us=?2 AND t_us<=?3 ORDER BY t_us,seq",
        )
        .map_err(error)?;
    let points = statement
        .query_map(
            params![samples.session_id, shot.episode_start_us, end_us],
            |row| {
                Ok(TracePoint {
                    x_mm: row.get(0)?,
                    y_mm: row.get(1)?,
                    t_us: row.get(2)?,
                    seq: {
                        let seq: i64 = row.get(3)?;
                        u64::try_from(seq)
                            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(3, seq))?
                    },
                    break_before: row.get(4)?,
                    interpolated_join: false,
                })
            },
        )
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    Ok(points)
}

/// Most shots in one traces request (FR-REP-004, FR-PAR-004).
pub const MAX_TRACE_SHOTS: usize = 200;

/// Largest window before or after the shot of a traces request (ms).
pub const MAX_TRACE_WINDOW_MS: i64 = 10_000;

/// The reason a traces query is not valid, or `None`.
pub fn traces_query_error(numbers: &[usize], before_ms: i64, after_ms: i64) -> Option<String> {
    if numbers.is_empty() {
        return Some("No shot requested".into());
    }
    if numbers.len() > MAX_TRACE_SHOTS {
        return Some(format!("At most {MAX_TRACE_SHOTS} shots"));
    }
    if !(0..=MAX_TRACE_WINDOW_MS).contains(&before_ms)
        || !(0..=MAX_TRACE_WINDOW_MS).contains(&after_ms)
    {
        return Some(format!("The window must be 0 to {MAX_TRACE_WINDOW_MS} ms"));
    }
    None
}

impl HistoryStore {
    /// The trace of each shot `numbers` in [t − before_ms, t + after_ms]
    /// (FR-REP-004, FR-PAR-004). `None` for an unknown session; an error
    /// that contains "not found" for an unknown shot.
    pub fn traces(
        &self,
        id: &str,
        numbers: &[usize],
        before_ms: i64,
        after_ms: i64,
    ) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        let Some(snapshot) = stored::read(&connection, id)? else {
            return Ok(None);
        };
        let samples = aim::SampleReader::new(&connection, id)?;
        let mut traces = Vec::new();
        for number in numbers {
            let shot = snapshot
                .shots
                .iter()
                .find(|shot| shot.number == *number)
                .ok_or_else(|| format!("Shot {number} not found"))?;
            let (from, to) = (shot.t_us - before_ms * 1000, shot.t_us + after_ms * 1000);
            let points: Vec<_> = read_points(&samples, shot)?
                .into_iter()
                .filter(|point| point.t_us >= from && point.t_us <= to)
                .collect();
            traces.push(
                json!({"number": shot.number, "t_us": shot.t_us, "x_mm": shot.x_mm,
                "y_mm": shot.y_mm, "points": points}),
            );
        }
        Ok(Some(json!({ "traces": traces })))
    }
}
