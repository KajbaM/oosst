//! The `aim.v1` stream of a session in `stream` and `stream_chunk` rows
//! (docs/16 §4.4, §5; FR-DATA-002, FR-DATA-003, NFR-REL-001).
//!
//! The pure core (`oosst_core::stream`) decides chunk boundaries and
//! encodes. This adapter compresses payloads with zstd when
//! `storage.compress = zstd`, writes rows and reads them back.
//!
//! Crash safety: the open chunk is written at every commit (at least every
//! `storage.stream_flush_ms`) under its final `chunk_index` and replaced
//! until it closes. A crash loses only samples that were not committed.
//!
//! The station records one record for each processed camera frame (A9):
//! the samples of the traces, and the other frames with their flags. A
//! valid sample that no trace has gets the flag `OFF_TRACE`. A trace break
//! before a sample is a record with the flag `REJECTED` only (x and y NaN)
//! at the time of that sample (docs/16 §5.3). A rejected frame always has a
//! reason flag too, so it is not a break.

use crate::history::{RawFrame, RecordedFrame, RecordedPoint, SampleShift, SaveRequest};
use crate::protocol::AimRecord as LiveRecord;
use oosst_core::{
    geometry::{AimPosition, TimedSample},
    settings::{Compression, StorageSettings},
    stream::{
        decode_uniform_chunk, AimRecord, AudioEnvRecord, ChunkHeader, ChunkWriter, EncodedChunk,
        StreamKind, Timed, TimedCodec, FLAG_PAYLOAD_ZSTD,
    },
    trace::TracePoint,
    vision::flags,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::json;

use super::schema::NOW_UTC;

const FLAG_VALID: u16 = flags::VALID;
const FLAG_REJECTED: u16 = flags::REJECTED;
/// The reason flags of a sample without a place on the target.
const REASONS: u16 = flags::SPIKE
    | flags::REJ_CONFIDENCE
    | flags::REJ_RADIUS
    | flags::REJ_JUMP
    | flags::REJ_NO_CANDIDATE;
/// Upper bound of one decompressed chunk (512 records of 28 bytes need
/// about 14 kB); larger values are corrupt.
const MAX_CHUNK_BYTES: usize = 16 << 20;

fn error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[derive(Clone)]
struct OpenStream {
    session_id: String,
    stream_id: String,
    /// `chunk_index` of the open chunk.
    next_index: i64,
    writer: ChunkWriter<AimRecord>,
    chunk_target_ms: u32,
    /// Time of the last record of the stream in this process.
    last_us: Option<i64>,
    /// The records of the open chunk (the writer does not expose them).
    records: Vec<Timed<AimRecord>>,
    episode_start_us: Option<i64>,
    compress: bool,
    /// The stream has its raw frame.
    raw_frame: bool,
}

/// The aim stream writer of the history writer thread.
#[derive(Clone, Default)]
pub struct AimStreams {
    open: Option<OpenStream>,
    /// Session and times of calibration version changes that the open
    /// chunk has not passed yet. A chunk never spans a change.
    splits: Vec<(String, i64)>,
}

fn record(recorded: &RecordedPoint) -> AimRecord {
    let point = &recorded.point;
    // Samples without a camera detection have no raw values. Their
    // confidence is full and their method mask is 0 (docs/16 §5.3).
    let (u_px, v_px, r_px) = recorded.raw.map_or((f32::NAN, f32::NAN, 0.0), |raw| {
        (raw.u_px, raw.v_px, raw.r_px)
    });
    AimRecord {
        x_mm: point.x_mm as f32,
        y_mm: point.y_mm as f32,
        u_px,
        v_px,
        // Fixed point r × 32; NaN gives 0 (docs/16 §5.3).
        r_px_x32: (r_px * 32.0).round() as u16,
        conf_x255: recorded.raw.map_or(255, |raw| raw.conf),
        methods: recorded.raw.map_or(0, |raw| raw.methods),
        flags: recorded
            .raw
            .map_or(FLAG_VALID, |raw| stored_flags(raw.flags) | FLAG_VALID),
        // The camera frame number, as in the interpolation record of a
        // shot. A sample without a camera has its own number.
        frame_seq: (recorded.raw.map_or(point.seq, |raw| raw.frame_seq) & 0xFFFF) as u16,
    }
}

/// The flag bits of a tracker sample without the bits of the live channel.
fn stored_flags(flags: u16) -> u16 {
    flags & !flags::RESERVED
}

/// The record of a frame that is not in a trace.
fn frame_record(frame: &RecordedFrame) -> AimRecord {
    let raw = &frame.raw;
    let flags = stored_flags(raw.flags);
    let flags = if flags & FLAG_VALID != 0 {
        flags | flags::OFF_TRACE
    } else if flags & REASONS == 0 {
        // A record without a reason would be a break marker.
        flags | flags::REJ_NO_CANDIDATE
    } else {
        flags
    };
    let (x_mm, y_mm) = frame
        .aim_mm
        .map_or((f32::NAN, f32::NAN), |(x, y)| (x as f32, y as f32));
    AimRecord {
        x_mm,
        y_mm,
        u_px: raw.u_px,
        v_px: raw.v_px,
        r_px_x32: AimRecord::quantize_radius_px(f64::from(raw.r_px)),
        conf_x255: raw.conf,
        methods: raw.methods,
        flags,
        frame_seq: (raw.frame_seq & 0xFFFF) as u16,
    }
}

/// True for the marker of a trace break before the next sample.
fn is_break(record: &AimRecord) -> bool {
    record.flags == FLAG_REJECTED
}

fn break_marker(point: &RecordedPoint) -> AimRecord {
    AimRecord {
        x_mm: f32::NAN,
        y_mm: f32::NAN,
        u_px: f32::NAN,
        v_px: f32::NAN,
        r_px_x32: 0,
        conf_x255: 0,
        methods: 0,
        flags: FLAG_REJECTED,
        ..record(point)
    }
}

/// Compresses the payload of an encoded chunk (header flag bit 0).
fn pack(data: &[u8], compress: bool) -> Result<(Vec<u8>, &'static str), String> {
    if !compress {
        return Ok((data.to_vec(), "raw"));
    }
    let (mut header, payload) = ChunkHeader::parse(data).map_err(|e| format!("{e:?}"))?;
    header.flags |= FLAG_PAYLOAD_ZSTD;
    let mut out = header.to_bytes().to_vec();
    out.extend(zstd::bulk::compress(payload, 3).map_err(error)?);
    Ok((out, "zstd"))
}

/// Returns the chunk with an uncompressed payload (flag bit 0 cleared), as
/// the core decoders and REST clients expect.
pub fn unpack(data: &[u8]) -> Result<Vec<u8>, String> {
    let (mut header, payload) = ChunkHeader::parse(data).map_err(|e| format!("{e:?}"))?;
    if header.flags & FLAG_PAYLOAD_ZSTD == 0 {
        return Ok(data.to_vec());
    }
    let expected = (header.n as usize).saturating_mul(usize::from(header.record_size));
    let capacity = if header.record_size == 0 {
        MAX_CHUNK_BYTES
    } else {
        expected.min(MAX_CHUNK_BYTES)
    };
    let payload = zstd::bulk::decompress(payload, capacity)
        .map_err(|e| format!("Corrupt zstd stream chunk: {e}"))?;
    header.flags &= !FLAG_PAYLOAD_ZSTD;
    let mut out = header.to_bytes().to_vec();
    out.extend(payload);
    Ok(out)
}

fn decode(data: &[u8]) -> Result<Vec<Timed<AimRecord>>, String> {
    AimRecord::decode_chunk(&unpack(data)?).map_err(|e| format!("Corrupt aim.v1 chunk: {e:?}"))
}

/// Checks that a stored chunk of the stream `kind` decodes (FR-DATA-005) and
/// returns the time of its first and of its last record. The views read the
/// records of `aim.v1` and `audio.env.v1`. For the other kinds, a check of
/// the header and the compression is sufficient; the two times are then the
/// start of the chunk.
pub(super) fn check_chunk(
    kind: &str,
    rate_hz: Option<f64>,
    data: &[u8],
) -> Result<(i64, i64), String> {
    let data = unpack(data)?;
    let (header, _) = ChunkHeader::parse(&data).map_err(|e| format!("{e:?}"))?;
    let last_us = if kind == StreamKind::Aim.id() {
        let records =
            AimRecord::decode_chunk(&data).map_err(|e| format!("Corrupt aim.v1 chunk: {e:?}"))?;
        records.iter().map(|record| record.t_us).max()
    } else if kind == StreamKind::AudioEnv.id() {
        let rate_hz = rate_hz.ok_or("no rate")?;
        let records = decode_uniform_chunk::<AudioEnvRecord>(&data, rate_hz)
            .map_err(|problem| problem.to_string())?;
        records.last().map(|record| record.t_us)
    } else {
        None
    };
    Ok((header.t0_us, last_us.unwrap_or(header.t0_us)))
}

pub(super) fn write_chunk(
    transaction: &Transaction<'_>,
    stream_id: &str,
    index: i64,
    chunk: &EncodedChunk,
    compress: bool,
) -> Result<(), String> {
    let (data, codec) = pack(&chunk.data, compress)?;
    transaction
        .prepare_cached(
            "INSERT INTO stream_chunk(stream_id,chunk_index,t0_us,t1_us,n,codec,calib_version_id,data)
            VALUES(?1,?2,?3,?4,?5,?6,(SELECT e.version_id FROM calibration_event e JOIN stream s
                ON s.session_id=e.session_id WHERE s.id=?1 AND e.t_us<=?3
                ORDER BY e.t_us DESC,e.rowid DESC LIMIT 1),?7)
            ON CONFLICT(stream_id,chunk_index) DO UPDATE SET
            t0_us=excluded.t0_us,t1_us=excluded.t1_us,n=excluded.n,codec=excluded.codec,data=excluded.data",
        )
        .map_err(error)?
        .execute(params![
            stream_id, index, chunk.t0_us, chunk.t1_us, chunk.n, codec, data
        ])
        .map_err(error)?;
    Ok(())
}

impl OpenStream {
    fn push(
        &mut self,
        transaction: &Transaction<'_>,
        timed: Timed<AimRecord>,
    ) -> Result<(), String> {
        if let Some(closed) = self.writer.push(timed).map_err(|e| format!("{e:?}"))? {
            write_chunk(
                transaction,
                &self.stream_id,
                self.next_index,
                &closed,
                self.compress,
            )?;
            self.next_index += 1;
            self.records.drain(..closed.n as usize);
        }
        self.records.push(timed);
        self.last_us = Some(timed.t_us);
        Ok(())
    }

    /// Closes the open chunk before `t_us` when a calibration version
    /// change is between its last record and `t_us` (FR-CAL-015).
    fn split(
        &mut self,
        transaction: &Transaction<'_>,
        splits: &mut Vec<(String, i64)>,
        t_us: i64,
    ) -> Result<(), String> {
        let last_us = self.records.last().map(|timed| timed.t_us);
        let passed = splits.iter().filter(|(_, at)| *at <= t_us).count();
        let split = splits
            .drain(..passed)
            .any(|(_, at)| last_us.is_some_and(|last_us| last_us < at));
        if split {
            self.close(transaction)?;
        }
        Ok(())
    }

    /// Adds a trace sample, with a break marker when it starts a new part
    /// of the trace.
    fn push_point(
        &mut self,
        transaction: &Transaction<'_>,
        splits: &mut Vec<(String, i64)>,
        point: &RecordedPoint,
    ) -> Result<(), String> {
        let t_us = point.point.t_us;
        self.split(transaction, splits, t_us)?;
        if self
            .episode_start_us
            .is_some_and(|start| start != point.episode_start_us)
        {
            self.close(transaction)?;
        }
        if self.last_us.is_some_and(|last_us| t_us < last_us) {
            // A frame of a camera with a wrong time stamp came before. The
            // trace sample stays: it starts a chunk of its own.
            self.close(transaction)?;
            self.writer = ChunkWriter::new(self.chunk_target_ms);
        }
        self.episode_start_us = Some(point.episode_start_us);
        if point.point.break_before {
            let record = break_marker(point);
            self.push(transaction, Timed { t_us, record })?;
        }
        let record = record(point);
        self.push(transaction, Timed { t_us, record })
    }

    /// Adds a frame that is not in a trace. A frame that is older than the
    /// last record is not stored and is logged (A10).
    fn push_frame(
        &mut self,
        transaction: &Transaction<'_>,
        splits: &mut Vec<(String, i64)>,
        frame: &RecordedFrame,
    ) -> Result<(), String> {
        let t_us = frame.t_us;
        if let Some(last_us) = self.last_us.filter(|last_us| t_us < *last_us) {
            tracing::warn!(t_us, last_us, "camera frame out of time order not stored");
            return Ok(());
        }
        self.split(transaction, splits, t_us)?;
        let record = frame_record(frame);
        self.push(transaction, Timed { t_us, record })
    }

    /// Closes the open chunk (episode boundary, pause, correction, end).
    fn close(&mut self, transaction: &Transaction<'_>) -> Result<(), String> {
        if let Some(closed) = self.writer.flush().map_err(|e| format!("{e:?}"))? {
            write_chunk(
                transaction,
                &self.stream_id,
                self.next_index,
                &closed,
                self.compress,
            )?;
            self.next_index += 1;
        }
        self.records.clear();
        Ok(())
    }

    /// Writes the open chunk under its final index (≤ 1 s loss).
    fn flush_open(&self, transaction: &Transaction<'_>) -> Result<(), String> {
        let (Some(first), Some(last)) = (self.records.first(), self.records.last()) else {
            return Ok(());
        };
        let data =
            AimRecord::encode_chunk(first.t_us, &self.records).map_err(|e| format!("{e:?}"))?;
        let chunk = EncodedChunk {
            t0_us: first.t_us,
            t1_us: last.t_us,
            n: u32::try_from(self.records.len()).map_err(error)?,
            data,
        };
        write_chunk(
            transaction,
            &self.stream_id,
            self.next_index,
            &chunk,
            self.compress,
        )
    }

    /// Moves stored samples by a retroactive correction (FR-CAL-014).
    fn shift(&mut self, transaction: &Transaction<'_>, shift: &SampleShift) -> Result<(), String> {
        self.close(transaction)?;
        shift_stream(transaction, &self.stream_id, shift)
    }
}

/// Moves the valid samples of one stored stream by a retroactive zero
/// correction (FR-CAL-014, docs/10 §6.7).
fn shift_stream(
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

impl AimStreams {
    /// Drops the open chunk of a deleted session (its rows are gone).
    pub fn forget(&mut self, session_id: &str) {
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.session_id == session_id)
        {
            self.open = None;
        }
    }

    /// Adds a session's new samples in the save transaction. `status` is
    /// the session status after the save: a pause or an end closes the open
    /// chunk (docs/16 §5.1).
    pub fn write(
        &mut self,
        transaction: &Transaction<'_>,
        request: &SaveRequest,
    ) -> Result<(), String> {
        let SaveRequest {
            snapshot,
            points,
            frames,
            shifts,
            calibration_events: calibration,
            raw_frame,
            settings,
            ..
        } = request;
        let storage = &settings.storage;
        let Some(session_id) = snapshot.session_id.as_deref() else {
            return Ok(());
        };
        self.splits.retain(|(session, _)| session == session_id);
        self.splits.extend(
            calibration
                .iter()
                .map(|event| (session_id.to_owned(), event.t_us)),
        );
        let (input_mode, status) = (snapshot.input_mode.as_str(), snapshot.status.as_str());
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.session_id != session_id)
        {
            if let Some(mut previous) = self.open.take() {
                previous.close(transaction)?;
            }
        }
        if self.open.is_none() && !(points.is_empty() && frames.is_empty()) {
            self.open = Some(open_stream(transaction, session_id, input_mode, storage)?);
        }
        let Some(open) = self.open.as_mut() else {
            return Ok(());
        };
        if let Some(frame) = raw_frame.as_ref().filter(|_| !open.raw_frame) {
            // One raw frame per session: the first one stays.
            transaction
                .execute(
                    "UPDATE stream SET meta_json=json_set(meta_json,'$.raw_frame',json(?2))
                    WHERE id=?1 AND json_extract(meta_json,'$.raw_frame') IS NULL",
                    params![open.stream_id, serde_json::to_string(frame).map_err(error)?],
                )
                .map_err(error)?;
            open.raw_frame = true;
        }
        for shift in shifts {
            open.shift(transaction, shift)?;
        }
        // The trace samples and the other frames, in time order.
        let mut frames = frames.iter().peekable();
        for point in points {
            while let Some(frame) = frames.next_if(|frame| frame.t_us <= point.point.t_us) {
                open.push_frame(transaction, &mut self.splits, frame)?;
            }
            open.push_point(transaction, &mut self.splits, point)?;
        }
        for frame in frames {
            open.push_frame(transaction, &mut self.splits, frame)?;
        }
        match status {
            "paused" => open.close(transaction)?,
            "running" | "created" => open.flush_open(transaction)?,
            _ => {
                open.close(transaction)?;
                self.open = None;
            }
        }
        Ok(())
    }
}

fn open_stream(
    transaction: &Transaction<'_>,
    session_id: &str,
    input_mode: &str,
    storage: &StorageSettings,
) -> Result<OpenStream, String> {
    let existing: Option<(String, Option<i64>)> = transaction
        .query_row(
            "SELECT s.id,(SELECT max(chunk_index) FROM stream_chunk c WHERE c.stream_id=s.id)
            FROM stream s WHERE s.session_id=?1 AND s.kind='aim.v1'",
            [session_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    let (stream_id, next_index) = match existing {
        Some((id, last)) => (id, last.map_or(0, |last| last + 1)),
        None => {
            let id = uuid::Uuid::now_v7().to_string();
            transaction
                .execute(
                    &format!(
                        "INSERT INTO stream(id,session_id,kind,source_json,layout,rate_hz,meta_json,clock_json,created_utc)
                        VALUES(?1,?2,'aim.v1',?3,'irregular',NULL,?4,?5,{NOW_UTC})"
                    ),
                    params![
                        id,
                        session_id,
                        json!({"input_mode": input_mode, "adapter": "oosst-station"}).to_string(),
                        json!({"units": {"x_mm": "mm", "y_mm": "mm"}, "recorded": "processed_frames"}).to_string(),
                        json!({"offset_us": 0, "drift_ppm": 0.0, "method": "session_clock", "residual_us": 0}).to_string(),
                    ],
                )
                .map_err(error)?;
            (id, 0)
        }
    };
    Ok(OpenStream {
        session_id: session_id.to_owned(),
        stream_id,
        next_index,
        writer: ChunkWriter::new(storage.chunk_target_ms),
        chunk_target_ms: storage.chunk_target_ms,
        last_us: None,
        records: Vec::new(),
        episode_start_us: None,
        compress: storage.compress == Compression::Zstd,
        raw_frame: false,
    })
}

/// The `aim.v1` stream id of a session, if it has one.
pub fn stream_id(connection: &Connection, session_id: &str) -> Result<Option<String>, String> {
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
    pub(super) connection: &'a Connection,
    pub(super) session_id: &'a str,
    /// The id and the chunks of the `aim.v1` stream, if the session has one.
    stream: Option<(String, Vec<ChunkTimes>)>,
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
