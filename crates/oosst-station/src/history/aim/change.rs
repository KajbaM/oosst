//! The changes of stored aim samples: a zero correction and a new
//! computation from the raw detections (FR-CAL-014, docs/10 §6.7, §8).

use super::chunk::{decode, write_chunk, FLAG_VALID};
use super::error;
use crate::history::{RawFrame, SampleShift};
use oosst_core::{
    geometry::{AimPosition, TimedSample},
    stream::{AimRecord, ChunkHeader, EncodedChunk, Timed, TimedCodec, FLAG_PAYLOAD_ZSTD},
    vision::flags,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

/// Moves the valid samples of one stored stream by a retroactive zero
/// correction (FR-CAL-014, docs/10 §6.7).
pub(super) fn shift_stream(
    transaction: &Transaction<'_>,
    stream_id: &str,
    shift: &SampleShift,
) -> Result<(), String> {
    let rows: Vec<(i64, Vec<u8>)> = transaction
        .prepare(
            "SELECT chunk_index,data FROM stream_chunk WHERE stream_id=?1 AND (?2 IS NULL OR t1_us>=?2)",
        )
        .map_err(error)?
        .query_map(params![stream_id, shift.from_us], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    for (index, data) in rows {
        let mut records = decode(&data)?;
        for timed in &mut records {
            let moves = shift.from_us.is_none_or(|from| timed.t_us >= from);
            if moves && timed.record.flags & FLAG_VALID != 0 {
                timed.record.x_mm = (f64::from(timed.record.x_mm) + shift.dx_mm) as f32;
                timed.record.y_mm = (f64::from(timed.record.y_mm) + shift.dy_mm) as f32;
            }
        }
        rewrite_chunk(transaction, stream_id, index, &data, &records)?;
    }
    Ok(())
}

/// Writes changed records of a stored chunk under the same index and with
/// the same compression.
fn rewrite_chunk(
    transaction: &Transaction<'_>,
    stream_id: &str,
    index: i64,
    data: &[u8],
    records: &[Timed<AimRecord>],
) -> Result<(), String> {
    let (Some(first), Some(last)) = (records.first(), records.last()) else {
        return Ok(());
    };
    let chunk = EncodedChunk {
        t0_us: first.t_us,
        t1_us: last.t_us,
        n: u32::try_from(records.len()).map_err(error)?,
        data: AimRecord::encode_chunk(first.t_us, records).map_err(|e| format!("{e:?}"))?,
    };
    let compressed = ChunkHeader::parse(data)
        .map(|(header, _)| header.flags & FLAG_PAYLOAD_ZSTD != 0)
        .unwrap_or(false);
    write_chunk(transaction, stream_id, index, &chunk, compressed)
}

/// The `aim.v1` stream of a session and its raw frame
/// (`meta_json.raw_frame`). `None` when the samples have no raw frame:
/// version-1 traces, simulator input and samples recorded before raw
/// detections were stored.
pub fn raw_frame(
    connection: &Connection,
    session_id: &str,
) -> Result<Option<(String, RawFrame)>, String> {
    let row: Option<(String, Option<String>)> = connection
        .query_row(
            "SELECT id,json_extract(meta_json,'$.raw_frame') FROM stream
            WHERE session_id=?1 AND kind='aim.v1'",
            [session_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    let Some((stream_id, Some(frame))) = row else {
        return Ok(None);
    };
    let frame = serde_json::from_str(&frame).map_err(error)?;
    Ok(Some((stream_id, frame)))
}

/// Recomputes the aim point of each valid sample with raw pixels at or
/// after `from_us` (all when `None`) with `aim(t_us, u, v)` (FR-CAL-014,
/// FR-DATA-007, docs/10 §8). Returns all valid raw samples in time order,
/// in raw pixels, for the shot positions.
pub fn rederive_stream(
    transaction: &Transaction<'_>,
    stream_id: &str,
    from_us: Option<i64>,
    aim: impl Fn(i64, f64, f64) -> Option<AimPosition>,
) -> Result<Vec<TimedSample>, String> {
    let rows: Vec<(i64, Vec<u8>)> = transaction
        .prepare(
            "SELECT chunk_index,data FROM stream_chunk WHERE stream_id=?1 ORDER BY chunk_index",
        )
        .map_err(error)?
        .query_map([stream_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    let mut samples = Vec::new();
    for (index, data) in rows {
        let mut records = decode(&data)?;
        let mut changed = false;
        for timed in &mut records {
            let record = &mut timed.record;
            if record.flags & FLAG_VALID == 0
                || !record.u_px.is_finite()
                || !record.v_px.is_finite()
            {
                continue;
            }
            let (u, v) = (f64::from(record.u_px), f64::from(record.v_px));
            // The shot position uses the trace samples only.
            if record.flags & flags::OFF_TRACE == 0 {
                samples.push(TimedSample {
                    seq: u64::from(record.frame_seq),
                    t_us: timed.t_us,
                    x: u,
                    y: v,
                });
            }
            if from_us.is_some_and(|from| timed.t_us < from) {
                continue;
            }
            if let Some(point) = aim(timed.t_us, u, v) {
                let (x_mm, y_mm) = (point.x_mm as f32, point.y_mm as f32);
                changed |= (x_mm, y_mm) != (record.x_mm, record.y_mm);
                record.x_mm = x_mm;
                record.y_mm = y_mm;
            }
        }
        if changed {
            rewrite_chunk(transaction, stream_id, index, &data, &records)?;
        }
    }
    samples.sort_by_key(|sample| sample.t_us);
    Ok(samples)
}

/// Moves the stored samples of an ended session by a retroactive zero
/// correction (FR-CAL-011, docs/10 §6.7): the `aim.*` streams, and the
/// version-1 `aim_sample` rows. A zero translation is the only change that
/// version-1 traces accept (docs/16 §4.7a).
pub fn shift_session(
    transaction: &Transaction<'_>,
    session_id: &str,
    shift: &SampleShift,
) -> Result<(), String> {
    let streams: Vec<String> = transaction
        .prepare("SELECT id FROM stream WHERE session_id=?1 AND kind LIKE 'aim.%' ORDER BY id")
        .map_err(error)?
        .query_map([session_id], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    for stream_id in streams {
        shift_stream(transaction, &stream_id, shift)?;
    }
    transaction
        .execute(
            "UPDATE aim_sample SET x_mm=x_mm+?2,y_mm=y_mm+?3 WHERE session_id=?1 AND (?4 IS NULL OR t_us>=?4)",
            params![session_id, shift.dx_mm, shift.dy_mm, shift.from_us],
        )
        .map_err(error)?;
    Ok(())
}
