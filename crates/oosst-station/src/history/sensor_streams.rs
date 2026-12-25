//! The sensor streams of a session in `stream` and `stream_chunk` rows
//! (docs/16 §4.4, §5; FR-SEN-004).
//!
//! Each device and kind has one stream row. The chunk writer is the writer
//! of `audio.env.v1`: the open chunk goes into the library with each
//! commit, so a crash loses no more than the aim stream does. The row also
//! keeps the clock segments (`clock_json`), which give the device time of
//! each sample again (A9), and the number of lost samples (`meta_json`).

use super::{
    streams::{insert, NewStream, Open},
    SaveRequest, SensorRecords,
};
use crate::sensors::{BatchClock, Samples, SensorStream};
use oosst_core::{
    sensor::clock::{ClockLog, ClockSegment},
    settings::StorageSettings,
    stream::{
        EcgRecord, HrBpmRecord, HrRrRecord, ImuRecord, RespRateRecord, RespRecord, StreamKind,
        TriggerForceRecord,
    },
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{json, Map, Value};
use std::{collections::BTreeMap, sync::Arc};

/// The key of the lost samples in `meta_json`.
const LOST: &str = "lost_samples";

macro_rules! writers {
    ($($kind:ident($record:ty)),* $(,)?) => {
        #[derive(Clone)]
        enum Writer {
            $($kind(Open<$record>)),*
        }

        impl Writer {
            fn new(
                stream: &SensorStream,
                session_id: &str,
                stream_id: String,
                next_index: i64,
                storage: &StorageSettings,
            ) -> Option<Self> {
                let rate_hz = stream.spec.rate_hz;
                match stream.spec.kind {
                    $(StreamKind::$kind => Some(Self::$kind(Open::new(
                        session_id, stream_id, next_index, rate_hz, storage,
                    ))),)*
                    _ => None,
                }
            }

            /// Adds the samples from the session start on.
            fn push(
                &mut self,
                transaction: &Transaction<'_>,
                samples: &Samples,
                offset_us: i64,
            ) -> Result<(), String> {
                match (self, samples) {
                    $((Self::$kind(writer), Samples::$kind(rows)) => {
                        for row in rows {
                            let mut row = *row;
                            row.t_us -= offset_us;
                            if row.t_us >= 0 {
                                writer.push(transaction, row)?;
                            }
                        }
                        Ok(())
                    })*
                    // The queue of a stream has samples of its kind only.
                    _ => Ok(()),
                }
            }

            fn close(&mut self, transaction: &Transaction<'_>) -> Result<(), String> {
                match self { $(Self::$kind(writer) => writer.close(transaction)),* }
            }

            fn flush_open(&self, transaction: &Transaction<'_>) -> Result<(), String> {
                match self { $(Self::$kind(writer) => writer.flush_open(transaction)),* }
            }
        }
    };
}

writers!(
    HrBpm(HrBpmRecord),
    HrRr(HrRrRecord),
    Imu(ImuRecord),
    Resp(RespRecord),
    RespRate(RespRateRecord),
    TriggerForce(TriggerForceRecord),
    Ecg(EcgRecord),
);

#[derive(Clone)]
struct OpenSensor {
    stream_id: String,
    writer: Writer,
    log: ClockLog,
    /// The segments of a writer that ended before the session.
    earlier: Vec<Value>,
    clock: BatchClock,
    meta: Map<String, Value>,
    lost: u64,
    /// The row does not have the newest clock and loss.
    changed: bool,
}

impl OpenSensor {
    fn open(
        transaction: &Transaction<'_>,
        session_id: &str,
        storage: &StorageSettings,
        records: &SensorRecords,
    ) -> Result<Option<Self>, String> {
        let stream = &records.stream;
        let clock = session_clock(records);
        let existing: Option<(String, String, String, Option<i64>)> = transaction
            .query_row(
                "SELECT s.id,s.meta_json,s.clock_json,
                    (SELECT max(chunk_index) FROM stream_chunk c WHERE c.stream_id=s.id)
                FROM stream s WHERE s.session_id=?1 AND s.kind=?2
                    AND json_extract(s.source_json,'$.device_id')=?3
                    AND json_extract(s.source_json,'$.firmware') IS ?4 AND s.rate_hz IS ?5",
                params![
                    session_id,
                    stream.spec.kind.id(),
                    &*stream.device,
                    stream.firmware,
                    stream.spec.rate_hz
                ],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        let (mut meta, mut earlier, mut lost) = (stream.spec.meta.clone(), Vec::new(), 0);
        let (stream_id, next_index) = match existing {
            Some((id, old_meta, old_clock, last)) => {
                let old_meta: Value = serde_json::from_str(&old_meta).unwrap_or_default();
                lost = old_meta[LOST].as_u64().unwrap_or(0);
                let old_clock: Value = serde_json::from_str(&old_clock).unwrap_or_default();
                earlier = old_clock["segments"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                (id, last.map_or(0, |last| last + 1))
            }
            None => {
                let source = json!({
                    "adapter": stream.transport,
                    "device_id": &*stream.device,
                    "name": stream.device_name,
                    "firmware": stream.firmware,
                });
                let new = NewStream {
                    kind: stream.spec.kind,
                    source: &source.to_string(),
                    rate_hz: stream.spec.rate_hz,
                    meta: "{}",
                    clock: "{}",
                };
                (insert(transaction, session_id, &new)?, 0)
            }
        };
        meta.insert(LOST.to_owned(), json!(lost));
        let writer = Writer::new(stream, session_id, stream_id.clone(), next_index, storage);
        Ok(writer.map(|writer| Self {
            stream_id,
            writer,
            log: ClockLog::default(),
            earlier,
            clock,
            meta,
            lost,
            changed: true,
        }))
    }

    fn push(
        &mut self,
        transaction: &Transaction<'_>,
        records: &SensorRecords,
    ) -> Result<(), String> {
        self.clock = session_clock(records);
        self.changed |= self.log.add(self.clock.segment);
        if records.lost_before > 0 {
            // A loss is always a chunk break, also when the times fit.
            self.writer.close(transaction)?;
            self.lost += records.lost_before;
            self.meta.insert(LOST.to_owned(), json!(self.lost));
            self.changed = true;
        }
        self.writer
            .push(transaction, &records.batch.samples, records.offset_us)
    }

    fn save_row(&mut self, transaction: &Transaction<'_>) -> Result<(), String> {
        if !std::mem::take(&mut self.changed) {
            return Ok(());
        }
        let mut clock = self.log.to_json(&self.clock.stats);
        if !self.earlier.is_empty() {
            let mut segments = self.earlier.clone();
            if let Some(new) = clock["segments"].as_array_mut() {
                segments.append(new);
            }
            clock["segments"] = Value::Array(segments);
        }
        transaction
            .execute(
                "UPDATE stream SET meta_json=?2,clock_json=?3 WHERE id=?1",
                params![
                    self.stream_id,
                    Value::Object(self.meta.clone()).to_string(),
                    clock.to_string()
                ],
            )
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

/// The clock of the batch with session times.
fn session_clock(records: &SensorRecords) -> BatchClock {
    let BatchClock { segment, mut stats } = records.batch.clock;
    stats.offset_us -= records.offset_us;
    BatchClock {
        segment: ClockSegment {
            t_us: segment.t_us - records.offset_us,
            ..segment
        },
        stats,
    }
}

/// The sensor writers of the open session.
#[derive(Clone, Default)]
pub(super) struct SensorStreams {
    session_id: String,
    open: BTreeMap<(StreamKind, Arc<str>), OpenSensor>,
}

impl SensorStreams {
    /// Adds the new batches of a session in the save transaction. Does
    /// nothing in a session without a sensor.
    pub(super) fn write(
        &mut self,
        transaction: &Transaction<'_>,
        request: &SaveRequest,
    ) -> Result<(), String> {
        let records = &request.streams.sensors;
        if records.is_empty() && self.open.is_empty() {
            return Ok(());
        }
        let Some(session_id) = request.snapshot.session_id.as_deref() else {
            return Ok(());
        };
        if self.session_id != session_id {
            self.close(transaction)?;
            self.open.clear();
            session_id.clone_into(&mut self.session_id);
        }
        for records in records {
            let stream = &records.stream;
            let key = (stream.spec.kind, Arc::clone(&stream.device));
            if let Some(open) = self.open.get_mut(&key) {
                open.push(transaction, records)?;
                continue;
            }
            let storage = &request.settings.storage;
            if let Some(mut open) = OpenSensor::open(transaction, session_id, storage, records)? {
                open.push(transaction, records)?;
                self.open.insert(key, open);
            }
        }
        match request.snapshot.status.as_str() {
            "running" | "created" => {
                for open in self.open.values_mut() {
                    open.writer.flush_open(transaction)?;
                    open.save_row(transaction)?;
                }
            }
            status => {
                self.close(transaction)?;
                if status != "paused" {
                    self.open.clear();
                }
            }
        }
        Ok(())
    }

    fn close(&mut self, transaction: &Transaction<'_>) -> Result<(), String> {
        for open in self.open.values_mut() {
            open.writer.close(transaction)?;
            open.save_row(transaction)?;
        }
        Ok(())
    }

    /// Drops the open chunks of a deleted session (its rows are gone).
    pub(super) fn forget(&mut self, session_id: &str) {
        if self.session_id == session_id {
            *self = Self::default();
        }
    }
}
