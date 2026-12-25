//! The sensor samples in the session actor (FR-SEN-001, FR-SEN-004,
//! FR-SEN-005).

use super::Actor;
use crate::{
    access::Class,
    history::SensorRecords,
    sensors::{self, LiveFrame, LiveStream},
    ServerEvent,
};
use oosst_core::stream::StreamKind;
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc, time::Instant};

/// Batches of one stream that the actor takes in one tick. A full queue is
/// then empty after 4 ticks, and one tick stays short.
const TAKE_LIMIT: usize = 64;
/// The largest number of samples that wait for the History writer. While
/// writes fail, the actor then leaves the batches in the queues, which drop
/// the oldest ones and count them.
const PENDING_LIMIT: usize = 240_000;

/// What the actor keeps for each sensor stream.
#[derive(Default)]
struct Taken {
    /// The number of the next sample. A larger number shows a loss. `None`
    /// before the first batch, which has no loss.
    next: Option<u64>,
    live: LiveStream,
}

/// The sensor streams that the actor knows.
#[derive(Default)]
pub(super) struct SensorState {
    streams: BTreeMap<(StreamKind, Arc<str>), Taken>,
    /// The clock origin of the live frames.
    origin: Option<Instant>,
}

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
        let mut state = std::mem::take(&mut self.sensor_state);
        if state.origin != self.clock_origin {
            state.origin = self.clock_origin;
            state.streams.values_mut().for_each(|s| s.live.clear());
        }
        let waiting = &self.pending_streams.sensors;
        let mut waiting: usize = waiting.iter().map(|row| row.batch.samples.len()).sum();
        let offset_us = self
            .clock_origin
            .map(|origin| sensors::time_us(sensors.origin, origin));
        let stores = self.stores_streams();
        let live_max_hz = self.settings.sensors.live_max_hz;
        for stream in streams.iter() {
            let key = (stream.spec.kind, Arc::clone(&stream.device));
            let taken = state.streams.entry(key).or_default();
            for _ in 0..TAKE_LIMIT {
                if waiting >= PENDING_LIMIT {
                    break;
                }
                let Some(batch) = stream.pop() else { break };
                let expected = taken.next.unwrap_or(batch.first);
                let lost_before = batch.first.saturating_sub(expected);
                taken.next = Some(batch.first + batch.samples.len() as u64);
                // Without a session clock, no client can use a time.
                let Some(offset_us) = offset_us else { continue };
                let place = (offset_us, lost_before);
                taken
                    .live
                    .add(stream, &batch, place, live_max_hz, |f| self.send_frame(f));
                if stores {
                    waiting += batch.samples.len();
                    self.pending_streams.sensors.push(SensorRecords {
                        stream: Arc::clone(stream),
                        batch,
                        offset_us,
                        lost_before,
                    });
                }
            }
            if let Some(frame) = taken.live.take(stream) {
                self.send_frame(frame);
            }
        }
        self.sensor_state = state;
    }

    fn send_frame(&self, frame: LiveFrame) {
        let physiology = frame.kind.is_physiology();
        let _ = self.events.send(ServerEvent {
            kind: "sensor",
            ch: frame.channel,
            seq: 0,
            t_us: frame.t_us,
            data: Value::Null,
            audience: if physiology {
                Class::Owner
            } else {
                Class::Public
            },
            text: None,
            frame: Some(frame.bytes.into()),
            session_id: None,
        });
    }
}
