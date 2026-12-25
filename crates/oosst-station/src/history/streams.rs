//! The `audio.env.v1` and `sys.perf.v1` streams of a session in `stream`
//! and `stream_chunk` rows (docs/16 §5; FR-DATA-003).
//!
//! The pure core encodes the chunks and decides the chunk boundaries
//! (`UniformChunkWriter`, `ChunkWriter`). This adapter writes the rows as
//! the `aim.v1` adapter does: the open chunk is written at every commit
//! under its final `chunk_index` and replaced until it closes. A pause, an
//! end and a calibration version change close the open chunk.
//!
//! `audio.env.v1` records come with their measured session time. A record
//! more than half a period from its uniform time (a gap, a dropped record or
//! clock drift) closes the chunk and starts a new one at its measured time.
//! The streams of the sensors use the same writer (`sensor_streams`).

use super::{aim, schema::NOW_UTC, SaveRequest};
use oosst_core::{
    settings::{Compression, StorageSettings},
    stream::{
        encode_uniform_chunk, AudioEnvRecord, ChunkWriter, EcgRecord, EncodedChunk, HrBpmRecord,
        HrRrRecord, ImuRecord, Layout, RespRateRecord, RespRecord, StreamError, StreamKind,
        SysPerfRecord, Timed, TimedCodec, TriggerForceRecord, UniformChunkWriter,
    },
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::json;

fn error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn stream_error(error: StreamError) -> String {
    format!("{error:?}")
}

/// One stored stream kind: its core chunk writer and encoder.
pub(super) trait Kind: Copy {
    type Writer: Clone;
    /// `rate_hz` is the rate of a uniform kind.
    fn writer(
        t_us: i64,
        rate_hz: Option<f64>,
        chunk_target_ms: u32,
    ) -> Result<Self::Writer, StreamError>;
    fn push(
        writer: &mut Self::Writer,
        timed: Timed<Self>,
    ) -> Result<Option<EncodedChunk>, StreamError>;
    fn flush(writer: &mut Self::Writer) -> Result<Option<EncodedChunk>, StreamError>;
    fn encode(records: &[Timed<Self>]) -> Result<Vec<u8>, StreamError>;
}

macro_rules! uniform {
    ($($record:ty),*) => {$(
        impl Kind for $record {
            type Writer = UniformChunkWriter<Self>;
            fn writer(
                t_us: i64,
                rate_hz: Option<f64>,
                chunk_target_ms: u32,
            ) -> Result<Self::Writer, StreamError> {
                let rate = rate_hz.ok_or(StreamError::InvalidRate)?;
                UniformChunkWriter::new(t_us, rate, chunk_target_ms)
            }
            fn push(
                writer: &mut Self::Writer,
                timed: Timed<Self>,
            ) -> Result<Option<EncodedChunk>, StreamError> {
                writer.push(timed.record)
            }
            fn flush(writer: &mut Self::Writer) -> Result<Option<EncodedChunk>, StreamError> {
                writer.flush()
            }
            fn encode(records: &[Timed<Self>]) -> Result<Vec<u8>, StreamError> {
                let values: Vec<Self> = records.iter().map(|timed| timed.record).collect();
                encode_uniform_chunk(records.first().map_or(0, |first| first.t_us), &values)
            }
        }
    )*};
}

macro_rules! timed {
    ($($record:ty),*) => {$(
        impl Kind for $record {
            type Writer = ChunkWriter<Self>;
            fn writer(
                _t_us: i64,
                _rate_hz: Option<f64>,
                chunk_target_ms: u32,
            ) -> Result<Self::Writer, StreamError> {
                Ok(ChunkWriter::new(chunk_target_ms))
            }
            fn push(
                writer: &mut Self::Writer,
                timed: Timed<Self>,
            ) -> Result<Option<EncodedChunk>, StreamError> {
                writer.push(timed)
            }
            fn flush(writer: &mut Self::Writer) -> Result<Option<EncodedChunk>, StreamError> {
                writer.flush()
            }
            fn encode(records: &[Timed<Self>]) -> Result<Vec<u8>, StreamError> {
                Self::encode_chunk(records.first().map_or(0, |first| first.t_us), records)
            }
        }
    )*};
}

uniform!(
    AudioEnvRecord,
    ImuRecord,
    RespRecord,
    TriggerForceRecord,
    EcgRecord
);
timed!(SysPerfRecord, HrBpmRecord, HrRrRecord, RespRateRecord);

/// The columns of a new `stream` row.
pub(super) struct NewStream<'a> {
    pub kind: StreamKind,
    pub source: &'a str,
    pub rate_hz: Option<f64>,
    pub meta: &'a str,
    pub clock: &'a str,
}

/// Adds a `stream` row and returns its id.
pub(super) fn insert(
    transaction: &Transaction<'_>,
    session_id: &str,
    stream: &NewStream<'_>,
) -> Result<String, String> {
    let id = uuid::Uuid::now_v7().to_string();
    transaction
        .execute(
            &format!(
                "INSERT INTO stream(id,session_id,kind,source_json,layout,rate_hz,meta_json,clock_json,created_utc)
                VALUES(?1,?2,?3,?4,?5,?6,?7,?8,{NOW_UTC})"
            ),
            params![
                id,
                session_id,
                stream.kind.id(),
                stream.source,
                stream.kind.layout().as_str(),
                stream.rate_hz,
                stream.meta,
                stream.clock,
            ],
        )
        .map_err(error)?;
    Ok(id)
}

/// The chunk writer of one stream row.
#[derive(Clone)]
pub(super) struct Open<R: Kind> {
    session_id: String,
    stream_id: String,
    rate_hz: Option<f64>,
    /// `chunk_index` of the open chunk.
    next_index: i64,
    compress: bool,
    chunk_target_ms: u32,
    writer: Option<R::Writer>,
    /// The records of the open chunk (the writer does not expose them).
    records: Vec<Timed<R>>,
    /// The first time and the number of records of a uniform run without a
    /// gap: they give the time of the next record.
    run: Option<(i64, u64)>,
    /// Calibration version changes that the open chunk has not passed.
    splits: Vec<i64>,
}

impl<R: Kind> Open<R> {
    pub(super) fn new(
        session_id: &str,
        stream_id: String,
        next_index: i64,
        rate_hz: Option<f64>,
        storage: &StorageSettings,
    ) -> Self {
        Self {
            session_id: session_id.to_owned(),
            stream_id,
            rate_hz,
            next_index,
            compress: storage.compress == Compression::Zstd,
            chunk_target_ms: storage.chunk_target_ms,
            writer: None,
            records: Vec::new(),
            run: None,
            splits: Vec::new(),
        }
    }

    fn write(&mut self, transaction: &Transaction<'_>, chunk: &EncodedChunk) -> Result<(), String> {
        aim::write_chunk(
            transaction,
            &self.stream_id,
            self.next_index,
            chunk,
            self.compress,
        )?;
        self.next_index += 1;
        Ok(())
    }

    pub(super) fn push(
        &mut self,
        transaction: &Transaction<'_>,
        mut timed: Timed<R>,
    ) -> Result<(), String> {
        let last_us = self.records.last().map(|last| last.t_us);
        let mut split = false;
        self.splits.retain(|&t_us| {
            let passed = t_us <= timed.t_us;
            split |= passed && last_us.is_some_and(|last| last < t_us);
            !passed
        });
        if split {
            self.close(transaction)?;
        }
        if let Some(rate_hz) = self.rate_hz {
            let period_us = 1e6 / rate_hz;
            let next = self
                .run
                .map(|(start, count)| (start + (count as f64 * period_us).round() as i64, count));
            match next {
                Some((next, count)) if (timed.t_us - next).abs() as f64 <= period_us / 2.0 => {
                    timed.t_us = next;
                    self.run = self.run.map(|(start, _)| (start, count + 1));
                }
                _ => {
                    self.close(transaction)?;
                    self.run = Some((timed.t_us, 1));
                }
            }
        }
        let writer = match self.writer.as_mut() {
            Some(writer) => writer,
            None => self.writer.insert(
                R::writer(timed.t_us, self.rate_hz, self.chunk_target_ms).map_err(stream_error)?,
            ),
        };
        if let Some(closed) = R::push(writer, timed).map_err(stream_error)? {
            self.write(transaction, &closed)?;
            self.records.drain(..closed.n as usize);
        }
        self.records.push(timed);
        Ok(())
    }

    /// Closes the open chunk (pause, end, gap, calibration change).
    pub(super) fn close(&mut self, transaction: &Transaction<'_>) -> Result<(), String> {
        if let Some(mut writer) = self.writer.take() {
            if let Some(closed) = R::flush(&mut writer).map_err(stream_error)? {
                self.write(transaction, &closed)?;
            }
        }
        self.records.clear();
        self.run = None;
        Ok(())
    }

    /// Writes the open chunk under its final index (≤ 1 s loss).
    pub(super) fn flush_open(&self, transaction: &Transaction<'_>) -> Result<(), String> {
        let (Some(first), Some(last)) = (self.records.first(), self.records.last()) else {
            return Ok(());
        };
        let chunk = EncodedChunk {
            t0_us: first.t_us,
            t1_us: last.t_us,
            n: u32::try_from(self.records.len()).map_err(error)?,
            data: R::encode(&self.records).map_err(stream_error)?,
        };
        aim::write_chunk(
            transaction,
            &self.stream_id,
            self.next_index,
            &chunk,
            self.compress,
        )
    }
}

fn open<R: Kind>(
    transaction: &Transaction<'_>,
    session_id: &str,
    storage: &StorageSettings,
    new: &NewStream<'_>,
) -> Result<Open<R>, String> {
    let existing: Option<(String, Option<i64>)> = transaction
        .query_row(
            "SELECT s.id,(SELECT max(chunk_index) FROM stream_chunk c WHERE c.stream_id=s.id)
            FROM stream s WHERE s.session_id=?1 AND s.kind=?2",
            params![session_id, new.kind.id()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    let (stream_id, next_index) = match existing {
        Some((id, last)) => (id, last.map_or(0, |last| last + 1)),
        None => (insert(transaction, session_id, new)?, 0),
    };
    Ok(Open::new(
        session_id,
        stream_id,
        next_index,
        // `sys.perf.v1` has a nominal rate, and a time in each record.
        new.rate_hz.filter(|_| new.kind.layout() == Layout::Uniform),
        storage,
    ))
}

fn write_kind<R: Kind>(
    slot: &mut Option<Open<R>>,
    transaction: &Transaction<'_>,
    request: &SaveRequest,
    records: &[Timed<R>],
    kind: StreamKind,
    meta: fn() -> serde_json::Value,
) -> Result<(), String> {
    let snapshot = &request.snapshot;
    let Some(session_id) = snapshot.session_id.as_deref() else {
        return Ok(());
    };
    if slot
        .as_ref()
        .is_some_and(|open| open.session_id != session_id)
    {
        if let Some(mut previous) = slot.take() {
            previous.close(transaction)?;
        }
    }
    if slot.is_none() && !records.is_empty() {
        let new = NewStream {
            kind,
            source: r#"{"adapter":"oosst-station"}"#,
            rate_hz: kind.nominal_rate_hz(),
            meta: &meta().to_string(),
            clock: &json!({"offset_us": 0, "drift_ppm": 0.0, "method": "session_clock", "residual_us": 0})
                .to_string(),
        };
        *slot = Some(open(
            transaction,
            session_id,
            &request.settings.storage,
            &new,
        )?);
    }
    let Some(stream) = slot.as_mut() else {
        return Ok(());
    };
    stream
        .splits
        .extend(request.calibration_events.iter().map(|event| event.t_us));
    for timed in records {
        stream.push(transaction, *timed)?;
    }
    match snapshot.status.as_str() {
        "paused" => stream.close(transaction)?,
        "running" | "created" => stream.flush_open(transaction)?,
        _ => {
            stream.close(transaction)?;
            *slot = None;
        }
    }
    Ok(())
}

/// The `audio.env.v1`, `sys.perf.v1` and sensor writers of the history
/// writer.
#[derive(Clone, Default)]
pub struct AuxStreams {
    audio_env: Option<Open<AudioEnvRecord>>,
    perf: Option<Open<SysPerfRecord>>,
    sensors: super::sensor_streams::SensorStreams,
}

impl AuxStreams {
    /// Adds a session's new records in the save transaction.
    pub fn write(
        &mut self,
        transaction: &Transaction<'_>,
        request: &SaveRequest,
    ) -> Result<(), String> {
        write_kind(
            &mut self.audio_env,
            transaction,
            request,
            &request.streams.audio_env,
            StreamKind::AudioEnv,
            || json!({"units": {"level": "full_scale/65535"}, "bin": "max"}),
        )?;
        write_kind(
            &mut self.perf,
            transaction,
            request,
            &request.streams.perf,
            StreamKind::SysPerf,
            || {
                json!({"units": {"cap_fps": "1/s", "proc_fps": "1/s", "cpu": "%", "lat_ms_p50": "ms",
                    "lat_ms_p95": "ms"}, "source": "perf"})
            },
        )?;
        self.sensors.write(transaction, request)
    }

    /// Drops the open chunks of a deleted session (its rows are gone).
    pub fn forget(&mut self, session_id: &str) {
        self.sensors.forget(session_id);
        if self
            .audio_env
            .as_ref()
            .is_some_and(|open| open.session_id == session_id)
        {
            self.audio_env = None;
        }
        if self
            .perf
            .as_ref()
            .is_some_and(|open| open.session_id == session_id)
        {
            self.perf = None;
        }
    }
}
