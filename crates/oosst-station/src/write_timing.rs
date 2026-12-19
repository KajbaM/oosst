//! The largest durations of the History writes and of the actor waits for
//! them (NFR-REL-002, change `history-write-timing`). These values are
//! diagnostics only. They change no behaviour.

use serde::Serialize;
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

/// The length of one bucket of [`WindowMax`].
pub const WINDOW: Duration = Duration::from_secs(5);

/// The low bits of a packed value keep the kind index plus 1. The value 0
/// means "no value".
const KIND_BITS: u32 = 8;
const KIND_MASK: u64 = (1 << KIND_BITS) - 1;

/// The last duration, the largest duration of the last 5 s and the largest
/// duration since start, each with its kind.
///
/// Two buckets rotate by the time index `elapsed / WINDOW`. Only one thread
/// records (the History writer thread or the session actor, A5). A read
/// only loads the atomics, so it never resets a value, and all clients
/// read the same values (A6). The window value covers the current and the
/// previous bucket: at least the last 5 s and at most the last 10 s.
pub struct WindowMax {
    origin: Instant,
    last: AtomicU64,
    total: AtomicU64,
    buckets: [AtomicU64; 2],
    indexes: [AtomicU64; 2],
}

impl Default for WindowMax {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
            last: AtomicU64::new(0),
            total: AtomicU64::new(0),
            buckets: [AtomicU64::new(0), AtomicU64::new(0)],
            indexes: [AtomicU64::new(0), AtomicU64::new(0)],
        }
    }
}

/// The diagnostics view of a [`WindowMax`]. Each value is `None` before the
/// first record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WindowMaxReport {
    pub last_us: Option<u64>,
    pub window_max_us: Option<u64>,
    pub window_max_kind: Option<&'static str>,
    pub max_us: Option<u64>,
    pub max_kind: Option<&'static str>,
}

impl WindowMax {
    fn index(&self, at: Instant) -> u64 {
        at.saturating_duration_since(self.origin).as_secs() / WINDOW.as_secs()
    }

    /// Records one duration of the kind with the index `kind` at `at`. Call
    /// it from one thread only.
    pub fn record(&self, at: Instant, duration: Duration, kind: u8) {
        let us = u64::try_from(duration.as_micros())
            .unwrap_or(u64::MAX)
            .min(u64::MAX >> KIND_BITS);
        let packed = (us << KIND_BITS) | (u64::from(kind).min(KIND_MASK - 1) + 1);
        self.last.store(packed, Ordering::Relaxed);
        self.total.fetch_max(packed, Ordering::Relaxed);
        let index = self.index(at);
        let slot = usize::from(index % 2 == 1);
        if self.indexes[slot].load(Ordering::Acquire) != index {
            // Clear the old bucket before a reader can see the new index.
            self.buckets[slot].store(0, Ordering::Relaxed);
            self.indexes[slot].store(index, Ordering::Release);
        }
        self.buckets[slot].fetch_max(packed, Ordering::Relaxed);
    }

    /// The values at `now`. `kinds` names the kind indexes.
    pub fn report(&self, now: Instant, kinds: &[&'static str]) -> WindowMaxReport {
        let index = self.index(now);
        let window = self
            .buckets
            .iter()
            .zip(&self.indexes)
            .filter(|(_, slot)| {
                let slot = slot.load(Ordering::Acquire);
                slot == index || slot + 1 == index
            })
            .map(|(bucket, _)| bucket.load(Ordering::Relaxed))
            .max()
            .unwrap_or(0);
        let (window_max_us, window_max_kind) = decode(window, kinds);
        let (max_us, max_kind) = decode(self.total.load(Ordering::Relaxed), kinds);
        WindowMaxReport {
            last_us: decode(self.last.load(Ordering::Relaxed), kinds).0,
            window_max_us,
            window_max_kind,
            max_us,
            max_kind,
        }
    }
}

fn decode(packed: u64, kinds: &[&'static str]) -> (Option<u64>, Option<&'static str>) {
    let tag = packed & KIND_MASK;
    if tag == 0 {
        return (None, None);
    }
    let kind = usize::try_from(tag - 1)
        .ok()
        .and_then(|index| kinds.get(index).copied())
        .unwrap_or("unknown");
    (Some(packed >> KIND_BITS), Some(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [&str; 2] = ["full", "light"];

    #[test]
    fn nfr_rel_002_window_max_keeps_the_largest_value_and_its_kind() {
        let max = WindowMax::default();
        assert_eq!(max.report(max.origin, &KINDS), WindowMaxReport::default());
        max.record(max.origin, Duration::from_micros(0), 1);
        max.record(max.origin, Duration::from_millis(400), 0);
        max.record(max.origin + WINDOW / 2, Duration::from_micros(900), 1);
        let report = max.report(max.origin + WINDOW / 2, &KINDS);
        assert_eq!(report.last_us, Some(900));
        assert_eq!(report.window_max_us, Some(400_000));
        assert_eq!(report.window_max_kind, Some("full"));
        assert_eq!(report.max_us, Some(400_000));
        assert_eq!(report.max_kind, Some("full"));
    }

    #[test]
    fn nfr_rel_002_window_max_rotates_and_a_read_does_not_reset() {
        let max = WindowMax::default();
        let at = |windows: u32| max.origin + WINDOW * windows;
        max.record(at(0), Duration::from_millis(1956), 0);
        // A read does not reset the value: a second client reads the same.
        let first = max.report(at(1), &KINDS);
        assert_eq!(first, max.report(at(1), &KINDS));
        assert_eq!(first.window_max_us, Some(1_956_000));
        // In the next bucket, the previous bucket still counts.
        max.record(at(1), Duration::from_millis(3), 1);
        assert_eq!(max.report(at(1), &KINDS).window_max_us, Some(1_956_000));
        // Two buckets later the old value is out of the window, but it
        // stays the largest value since start.
        max.record(at(2), Duration::from_millis(2), 1);
        let late = max.report(at(2), &KINDS);
        assert_eq!(late.window_max_us, Some(3_000));
        assert_eq!(late.window_max_kind, Some("light"));
        assert_eq!(late.max_us, Some(1_956_000));
        assert_eq!(late.max_kind, Some("full"));
        // Without records, the window is empty after two buckets.
        let idle = max.report(at(4), &KINDS);
        assert_eq!(idle.window_max_us, None);
        assert_eq!(idle.last_us, Some(2_000));
    }
}
