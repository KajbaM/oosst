//! The sensor samples in the session actor (FR-SEN-001, FR-SEN-004).

use super::Actor;
use crate::{
    history::SensorRecords,
    sensors::{self, SensorBatch, SensorStream},
};
use oosst_core::stream::StreamKind;
use std::{collections::BTreeMap, sync::Arc};

/// Batches of one stream that the actor takes in one tick. A full queue is
/// then empty after 4 ticks, and one tick stays short.
const TAKE_LIMIT: usize = 64;
/// The largest number of samples that wait for the History writer. While
/// writes fail, the actor then leaves the batches in the queues, which drop
/// the oldest ones and count them.
const PENDING_LIMIT: usize = 240_000;

/// The number of the next sample of each stream. A larger number shows a
/// loss.
pub(super) type NextSamples = BTreeMap<(StreamKind, Arc<str>), u64>;

impl Actor {
    /// Empties the queues of the open sensor streams. While the sensors are
    /// off, this is one atomic read.
    pub(super) fn take_sensors(&mut self) {
        let Some(sensors) = self.sensors.clone() else {
            return;
        };
        let streams = sensors.streams();
        if streams.is_empty() {
            return;
        }
        let waiting = &self.pending_streams.sensors;
        let mut waiting: usize = waiting.iter().map(|row| row.batch.samples.len()).sum();
        let offset_us = self
            .clock_origin
            .map(|origin| sensors::time_us(sensors.origin, origin));
        let records = offset_us.filter(|_| self.stores_streams());
        for stream in streams.iter() {
            for _ in 0..TAKE_LIMIT {
                if waiting >= PENDING_LIMIT {
                    return;
                }
                let Some(batch) = stream.pop() else { break };
                let lost_before = self.lost_before(stream, &batch);
                let Some(offset_us) = records else { continue };
                waiting += batch.samples.len();
                self.pending_streams.sensors.push(SensorRecords {
                    stream: Arc::clone(stream),
                    batch,
                    offset_us,
                    lost_before,
                });
            }
        }
    }

    /// The samples that are missing before `batch`. A stream that the actor
    /// sees for the first time has no loss.
    fn lost_before(&mut self, stream: &SensorStream, batch: &SensorBatch) -> u64 {
        let key = (stream.spec.kind, Arc::clone(&stream.device));
        let next = batch.first + batch.samples.len() as u64;
        let expected = self.sensor_next.insert(key, next).unwrap_or(batch.first);
        batch.first.saturating_sub(expected)
    }
}
