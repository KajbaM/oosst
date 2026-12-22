//! The measured disc radius of the last 10 s, for the radius stability
//! graph (FR-DET-014, docs/13 §7.3).
//!
//! The vision thread writes one packed value for each valid sample into a
//! fixed ring of atomics, so it never waits (A4). The HTTP handler reads a
//! copy.

use oosst_core::geometry::calibration::{radius_spread, SCALE_LOCK_MAX_SPREAD};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};

/// The time span of the graph, ms.
const WINDOW_MS: u32 = 10_000;
/// The width of one time bin of the answer, ms.
const BIN_MS: u32 = 20;
/// The number of ring slots: 10 s at 400 fps. A faster camera gives a
/// shorter graph.
const SLOTS: usize = 4096;
/// An empty slot. Its radius part is a NaN.
const EMPTY: u64 = u64::MAX;

pub(super) struct RadiusTail {
    /// The time in ms (high half) and the `f32` bits of the radius.
    slots: Box<[AtomicU64]>,
    next: AtomicU64,
}

impl Default for RadiusTail {
    fn default() -> Self {
        Self {
            slots: (0..SLOTS).map(|_| AtomicU64::new(EMPTY)).collect(),
            next: AtomicU64::new(0),
        }
    }
}

impl RadiusTail {
    /// Stores the radius of a valid sample. Only the vision thread calls it.
    pub(super) fn push(&self, at_ms: u32, r_px: f32) {
        let index = self.next.fetch_add(1, Ordering::Relaxed) as usize % SLOTS;
        let packed = u64::from(at_ms) << 32 | u64::from(r_px.to_bits());
        self.slots[index].store(packed, Ordering::Relaxed);
    }

    /// The samples of the window that ends at `now_ms`, in time order.
    fn window(&self, now_ms: u32) -> Vec<(u32, f64)> {
        let from = now_ms.saturating_sub(WINDOW_MS);
        let mut samples: Vec<(u32, f64)> = self
            .slots
            .iter()
            .map(|slot| slot.load(Ordering::Relaxed))
            .map(|packed| ((packed >> 32) as u32, f32::from_bits(packed as u32)))
            .filter(|(at, r)| r.is_finite() && *at >= from && *at <= now_ms)
            .map(|(at, r)| (at, f64::from(r)))
            .collect();
        samples.sort_by_key(|(at, _)| *at);
        samples
    }

    /// The answer of `GET /api/v1/devices/cameras/{id}/radius`: the median,
    /// the spread IQR / median and its limit (FR-CAL-004), and for each bin
    /// of 20 ms the age of its start with the smallest and largest radius.
    pub(super) fn to_json(&self, now_ms: u32) -> Value {
        let samples = self.window(now_ms);
        let radii: Vec<f64> = samples.iter().map(|(_, r)| *r).collect();
        let spread = radius_spread(&radii);
        let mut bins: Vec<(u32, f64, f64)> = Vec::new();
        for (at, r) in samples {
            let bin = at / BIN_MS;
            match bins.last_mut() {
                Some((last, low, high)) if *last == bin => {
                    *low = low.min(r);
                    *high = high.max(r);
                }
                _ => bins.push((bin, r, r)),
            }
        }
        json!({
            "window_ms": WINDOW_MS,
            "bin_ms": BIN_MS,
            "samples": radii.len(),
            "median_px": spread.map(|s| s.median_r_px),
            "spread": spread.map(|s| s.spread),
            "max_spread": SCALE_LOCK_MAX_SPREAD,
            "bins": bins
                .iter()
                .map(|(bin, low, high)| json!([now_ms.saturating_sub(bin * BIN_MS), low, high]))
                .collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_det_014_radius_tail_keeps_the_last_10_s_with_the_extremes() {
        let tail = RadiusTail::default();
        assert_eq!(tail.to_json(5_000)["median_px"], Value::Null);
        assert_eq!(tail.to_json(5_000)["bins"], json!([]));
        // 12 s at 250 fps with the radius 50 px, and one jump to 60 px.
        for k in 0..3_000_u32 {
            let r = if k == 2_000 { 60.0 } else { 50.0 };
            tail.push(k * 4, r);
        }
        let body = tail.to_json(12_000);
        assert_eq!(body["samples"], 2_500, "the first 2 s are too old");
        assert_eq!(body["median_px"], 50.0);
        assert_eq!(body["spread"], 0.0);
        assert_eq!(body["max_spread"], 0.02);
        let bins = body["bins"].as_array().unwrap();
        assert_eq!(bins.len(), 500);
        assert_eq!(bins[0], json!([10_000, 50.0, 50.0]));
        assert_eq!(bins[499], json!([20, 50.0, 50.0]));
        // One frame with a wrong radius stays visible in its bin.
        assert_eq!(bins[300], json!([4_000, 50.0, 60.0]));
        // Without new detections the samples leave the window.
        assert_eq!(tail.to_json(30_000)["samples"], 0);
    }

    #[test]
    fn fr_det_014_a_full_ring_drops_the_oldest_samples() {
        let tail = RadiusTail::default();
        // 1000 fps for 10 s: the ring holds the last 4096 samples.
        for k in 0..10_000_u32 {
            tail.push(k, 40.0);
        }
        let body = tail.to_json(10_000);
        assert_eq!(body["samples"], SLOTS);
        assert_eq!(body["bins"][0][0], 4_100, "the bin of 5904 ms");
    }
}
