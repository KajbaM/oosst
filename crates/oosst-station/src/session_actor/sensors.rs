//! The sensor samples in the session actor (FR-SEN-001).

use super::Actor;

/// Batches of one stream that the actor takes in one tick. A full queue is
/// then empty after 4 ticks, and one tick stays short.
const TAKE_LIMIT: usize = 64;

impl Actor {
    /// Empties the queues of the open sensor streams. While the sensors are
    /// off, this is one atomic read.
    pub(super) fn take_sensors(&mut self) {
        let Some(sensors) = self.sensors.as_ref() else {
            return;
        };
        let streams = sensors.streams();
        for stream in streams.iter() {
            for _ in 0..TAKE_LIMIT {
                if stream.pop().is_none() {
                    break;
                }
            }
        }
    }
}
