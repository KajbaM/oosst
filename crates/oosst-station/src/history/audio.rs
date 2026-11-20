//! The audio of a stored shot for the History audio lane (FR-REP-003,
//! docs/13 §6.2): the envelope in 10 ms buckets and the sound decisions.

use super::{aim, error};
use oosst_core::stream::{decode_uniform_chunks, AudioEnvRecord};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// One envelope point per bucket of this length.
const BUCKET_US: i64 = 10_000;
/// The level floor of the web meters (dBFS).
const FLOOR_DBFS: f64 = -120.0;

fn dbfs(level: u16) -> f64 {
    if level == 0 {
        return FLOOR_DBFS;
    }
    (20.0 * libm::log10(f64::from(level) / f64::from(u16::MAX))).max(FLOOR_DBFS)
}

/// `{envelope, events}` for [from_us, to_us], or `null` when the session
/// has no `audio.env.v1` stream.
pub(super) fn shot_audio(
    connection: &Connection,
    session_id: &str,
    from_us: i64,
    to_us: i64,
) -> Result<Value, String> {
    let stream: Option<(String, f64)> = connection
        .query_row(
            "SELECT id,rate_hz FROM stream WHERE session_id=?1 AND kind='audio.env.v1'",
            [session_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    let Some((stream, rate_hz)) = stream else {
        return Ok(Value::Null);
    };
    let mut statement = connection
        .prepare_cached(
            "SELECT data FROM stream_chunk WHERE stream_id=?1 AND t1_us>=?2 AND t0_us<=?3
            ORDER BY chunk_index",
        )
        .map_err(error)?;
    let chunks = statement
        .query_map(params![stream, from_us, to_us], |row| {
            row.get::<_, Vec<u8>>(0)
        })
        .map_err(error)?;
    let data = chunks
        .map(|chunk| aim::unpack(&chunk.map_err(error)?))
        .collect::<Result<Vec<_>, String>>()?;
    let records = decode_uniform_chunks::<AudioEnvRecord>(data.iter().map(Vec::as_slice), rate_hz)
        .map_err(|e| format!("Corrupt audio.env.v1 chunk: {e:?}"))?;
    // The maximum level of each bucket, keyed by the bucket start time.
    let mut buckets: BTreeMap<i64, u16> = BTreeMap::new();
    for timed in records {
        if timed.t_us < from_us || timed.t_us > to_us {
            continue;
        }
        let start = from_us + (timed.t_us - from_us) / BUCKET_US * BUCKET_US;
        let level = buckets.entry(start).or_insert(0);
        *level = (*level).max(timed.record.level);
    }
    let envelope: Vec<Value> = buckets
        .into_iter()
        .map(|(t_us, level)| json!({"t_us": t_us, "level_dbfs": dbfs(level)}))
        .collect();
    let mut statement = connection
        .prepare_cached(
            "SELECT t_onset_us,decision,reason FROM sound_event
            WHERE session_id=?1 AND t_onset_us>=?2 AND t_onset_us<=?3 ORDER BY t_onset_us",
        )
        .map_err(error)?;
    let events = statement
        .query_map(params![session_id, from_us, to_us], |row| {
            Ok(json!({
                "t_us": row.get::<_, i64>(0)?,
                "decision": row.get::<_, String>(1)?,
                "reason": row.get::<_, Option<String>>(2)?,
            }))
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    Ok(json!({"envelope": envelope, "events": events}))
}
