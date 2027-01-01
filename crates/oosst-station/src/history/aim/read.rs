//! The reads of stored aim samples (FR-DATA-002, NFR-PERF-017).

use super::chunk::{decode, is_break, FLAG_VALID};
use super::error;
use crate::protocol::AimRecord as LiveRecord;
use oosst_core::{trace::TracePoint, vision::flags};
use rusqlite::{params, Connection, OptionalExtension};

/// The `aim.v1` stream id of a session, if it has one.
fn stream_id(connection: &Connection, session_id: &str) -> Result<Option<String>, String> {
    connection
        .query_row(
            "SELECT id FROM stream WHERE session_id=?1 AND kind='aim.v1'",
            [session_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(error)
}

/// Each stored record in [from_us, to_us], also a record without a
/// position, as a live record. `None` when the session has no aim stream.
pub fn read_records(
    connection: &Connection,
    session_id: &str,
    from_us: i64,
    to_us: i64,
) -> Result<Option<Vec<LiveRecord>>, String> {
    let Some(stream) = stream_id(connection, session_id)? else {
        return Ok(None);
    };
    let mut statement = connection
        .prepare(
            "SELECT data FROM stream_chunk WHERE stream_id=?1 AND t1_us>=?2 AND t0_us<=?3
            ORDER BY chunk_index",
        )
        .map_err(error)?;
    let chunks = statement
        .query_map(params![stream, from_us, to_us], |row| {
            row.get::<_, Vec<u8>>(0)
        })
        .map_err(error)?;
    let mut records = Vec::new();
    for chunk in chunks {
        for timed in decode(&chunk.map_err(error)?)? {
            if (from_us..=to_us).contains(&timed.t_us) {
                records.push(LiveRecord {
                    t_us: timed.t_us,
                    x_mm: timed.record.x_mm,
                    y_mm: timed.record.y_mm,
                    flags: timed.record.flags,
                    conf: timed.record.conf_x255,
                    methods: timed.record.methods,
                });
            }
        }
    }
    Ok(Some(records))
}

/// The chunks of a time range between two chunk numbers. The primary key
/// finds the first one, and the chunks before it are not read.
const CHUNKS_OF_RANGE: &str = "SELECT data FROM stream_chunk
    WHERE stream_id=?1 AND chunk_index BETWEEN ?2 AND ?3 AND t1_us>=?4 AND t0_us<=?5
    ORDER BY chunk_index";

/// The number and the times of a stored chunk.
struct ChunkTimes {
    index: i64,
    t0_us: i64,
    t1_us: i64,
}

/// The stored trace samples of one session, for a reader of many time
/// ranges (NFR-PERF-017).
///
/// It reads the times of all chunks one time. Then each range reads only the
/// chunks from its first to its last one. This is correct for each length
/// and each order of the chunks: an imported session can have a long chunk,
/// and the start times go back after a wrong time stamp of a camera. Thus
/// the start of a range gives no lower limit for `t0_us`.
pub struct SampleReader<'a> {
    pub(in crate::history) connection: &'a Connection,
    pub(in crate::history) session_id: &'a str,
    /// The id and the chunks of the `aim.v1` stream, if the session has one.
    stream: Option<(String, Vec<ChunkTimes>)>,
    /// `trace.post_shot_ms` of the stored session, µs (FR-TRK-004).
    pub(in crate::history) post_shot_us: i64,
}

/// `trace.post_shot_ms` of the stored session settings in µs, or the schema
/// default.
fn post_shot_us(connection: &Connection, session_id: &str) -> Result<i64, String> {
    let stored: Option<i64> = connection
        .query_row(
            "SELECT CASE WHEN json_valid(settings_json)
                THEN CAST(json_extract(settings_json,'$.trace.post_shot_ms') AS INTEGER) END
                FROM session WHERE id=?1",
            [session_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(error)?
        .flatten();
    Ok(stored
        .filter(|ms| *ms > 0)
        .map_or_else(oosst_core::trace::post_shot_us, |ms| {
            ms.saturating_mul(1000)
        }))
}

impl<'a> SampleReader<'a> {
    pub fn new(connection: &'a Connection, session_id: &'a str) -> Result<Self, String> {
        let stream = match stream_id(connection, session_id)? {
            Some(id) => {
                let chunks = connection
                    .prepare_cached(
                        "SELECT chunk_index,t0_us,t1_us FROM stream_chunk WHERE stream_id=?1",
                    )
                    .map_err(error)?
                    .query_map([&id], |row| {
                        Ok(ChunkTimes {
                            index: row.get(0)?,
                            t0_us: row.get(1)?,
                            t1_us: row.get(2)?,
                        })
                    })
                    .map_err(error)?
                    .collect::<Result<_, _>>()
                    .map_err(error)?;
                Some((id, chunks))
            }
            None => None,
        };
        Ok(Self {
            connection,
            session_id,
            stream,
            post_shot_us: post_shot_us(connection, session_id)?,
        })
    }

    /// Decoded trace samples in [from_us, to_us]. `None` when the session has
    /// no aim stream (version-1 sessions keep `aim_sample` rows).
    pub fn points(&self, from_us: i64, to_us: i64) -> Result<Option<Vec<TracePoint>>, String> {
        let Some((stream, chunks)) = &self.stream else {
            return Ok(None);
        };
        let numbers = chunks
            .iter()
            .filter(|chunk| chunk.t1_us >= from_us && chunk.t0_us <= to_us)
            .map(|chunk| chunk.index);
        let Some((first, last)) = numbers.fold(None, |range, index| match range {
            Some((first, last)) => Some((index.min(first), index.max(last))),
            None => Some((index, index)),
        }) else {
            return Ok(Some(Vec::new()));
        };
        let mut statement = self
            .connection
            .prepare_cached(CHUNKS_OF_RANGE)
            .map_err(error)?;
        let chunks = statement
            .query_map(params![stream, first, last, from_us, to_us], |row| {
                row.get::<_, Vec<u8>>(0)
            })
            .map_err(error)?;
        trace_points(chunks, from_us, to_us).map(Some)
    }
}

/// The trace samples of one range, as [`SampleReader::points`].
pub fn read_points(
    connection: &Connection,
    session_id: &str,
    from_us: i64,
    to_us: i64,
) -> Result<Option<Vec<TracePoint>>, String> {
    SampleReader::new(connection, session_id)?.points(from_us, to_us)
}

/// The trace samples in [from_us, to_us] of stored chunks.
fn trace_points(
    chunks: impl Iterator<Item = rusqlite::Result<Vec<u8>>>,
    from_us: i64,
    to_us: i64,
) -> Result<Vec<TracePoint>, String> {
    let mut points = Vec::new();
    let mut pending_break = false;
    let mut seq: Option<u64> = None;
    for chunk in chunks {
        for timed in decode(&chunk.map_err(error)?)? {
            if timed.t_us < from_us || timed.t_us > to_us {
                continue;
            }
            let record = timed.record;
            // Frame sequence numbers are stored as their low 16 bits. A
            // break marker has the number of the sample after it.
            let next = seq.map_or(u64::from(record.frame_seq), |previous| {
                previous + u64::from(record.frame_seq.wrapping_sub(previous as u16))
            });
            seq = Some(next);
            if is_break(&record) {
                pending_break = true;
                continue;
            }
            // The other frames are not a part of the trace.
            if record.flags & FLAG_VALID == 0
                || record.flags & flags::OFF_TRACE != 0
                || !record.x_mm.is_finite()
            {
                continue;
            }
            // A camera that starts again can repeat a number.
            let next = points
                .last()
                .map_or(next, |last: &TracePoint| next.max(last.seq + 1));
            points.push(TracePoint {
                x_mm: f64::from(record.x_mm),
                y_mm: f64::from(record.y_mm),
                t_us: timed.t_us,
                seq: next,
                break_before: std::mem::take(&mut pending_break),
                interpolated_join: false,
            });
        }
    }
    Ok(points)
}
