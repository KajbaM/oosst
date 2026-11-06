//! D1 for a live frame stream (FR-DET-001, docs/08 §4.1).
//!
//! The [`Detector`] trait cannot return state, but D1's Otsu hysteresis and
//! threshold EMA must carry from frame to frame, and its scratch buffers
//! should be reused so detection never allocates per frame. This adapter
//! keeps both, for one pipeline on one thread.

use super::d1::{clip_roi, D1Report, D1Scratch, D1};
use super::debug::{DebugRequest, DetectorDebug, MaskThumbnail};
use super::{Candidate, Detector, Hints, LumaFrame, Method, Roi, ThresholdState};
use crate::settings::D1Settings;
use std::cell::{Cell, RefCell};

pub struct LiveD1 {
    d1: D1,
    scratch: RefCell<D1Scratch>,
    threshold: Cell<ThresholdState>,
    last_report: Cell<D1Report>,
}

impl LiveD1 {
    pub fn new(settings: D1Settings, ring_line_ratio: Option<f64>) -> Self {
        Self {
            d1: D1::new(settings).with_ring_line_ratio(ring_line_ratio),
            scratch: RefCell::new(D1Scratch::default()),
            threshold: Cell::new(ThresholdState::default()),
            last_report: Cell::new(D1Report::default()),
        }
    }

    /// Replaces the settings, keeping buffers and threshold state.
    pub fn set_settings(&mut self, settings: D1Settings, ring_line_ratio: Option<f64>) {
        self.d1 = D1::new(settings).with_ring_line_ratio(ring_line_ratio);
    }

    /// Threshold state carried into the next frame.
    pub fn threshold_state(&self) -> ThresholdState {
        self.threshold.get()
    }

    /// Diagnostics of the most recent call (level, rejections; A10).
    pub fn last_report(&self) -> D1Report {
        self.last_report.get()
    }
}

impl Detector for LiveD1 {
    fn method(&self) -> Method {
        Method::D1
    }

    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate> {
        let hints = Hints {
            threshold: self.threshold.get(),
            ..*hints
        };
        let mut out = Vec::new();
        let report = match self.scratch.try_borrow_mut() {
            Ok(mut scratch) => self
                .d1
                .detect_with(frame, roi, &hints, &mut scratch, &mut out),
            // Re-entrant use is a caller bug; fall back to fresh buffers
            // rather than panicking on the real-time path.
            Err(_) => self
                .d1
                .detect_with(frame, roi, &hints, &mut D1Scratch::default(), &mut out),
        };
        self.threshold.set(report.threshold);
        self.last_report.set(report);
        out
    }

    /// The mask of the last [`Detector::detect`] call, from the reused
    /// buffers; nothing runs again (FR-DET-012).
    fn debug_detail(
        &self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        _hints: &Hints,
        request: &DebugRequest,
    ) -> DetectorDebug {
        let mask = request
            .mask
            .then(|| {
                self.scratch.try_borrow().ok().map(|scratch| {
                    MaskThumbnail::from_mask(
                        scratch.mask(),
                        clip_roi(frame, roi),
                        request.mask_max_side,
                    )
                })
            })
            .flatten();
        DetectorDebug {
            edges: Vec::new(),
            mask,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::synth::{render, SynthParams};

    #[test]
    fn fr_det_001_live_d1_carries_threshold_state_and_finds_the_disk() {
        let detector = LiveD1::new(D1Settings::default(), None);
        assert_eq!(detector.threshold_state(), ThresholdState::default());
        for k in 0..3 {
            let params = SynthParams {
                width: 200,
                height: 160,
                u: 90.0 + f64::from(k),
                v: 80.3,
                r: 30.0,
                seed: k as u64,
                ..SynthParams::default()
            };
            let image = render(&params);
            let frame = LumaFrame::packed(200, 160, &image).unwrap();
            let found = detector.detect(&frame, &frame.full_roi(), &Hints::default());
            let best = found.first().expect("disk found");
            assert!((best.u - params.u).abs() < 0.1 && (best.v - params.v).abs() < 0.1);
            assert!(detector.threshold_state().level.is_some());
        }
    }
}
