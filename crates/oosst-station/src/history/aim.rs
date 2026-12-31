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

use crate::history::{RecordedFrame, RecordedPoint, SampleShift, SaveRequest};
use oosst_core::{
    settings::{Compression, StorageSettings},
    stream::{AimRecord, ChunkWriter, EncodedChunk, Timed, TimedCodec},
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::json;

use super::schema::NOW_UTC;

mod change;
mod chunk;
mod read;

use change::shift_stream;
pub use change::{raw_frame, rederive_stream, shift_session};
pub use chunk::unpack;
use chunk::{break_marker, frame_record, record};
pub(super) use chunk::{check_chunk, write_chunk};
pub use read::{read_points, read_records, SampleReader};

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
