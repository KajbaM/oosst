//! Delivered frame rate and the low-rate warning (FR-CAP-012, docs/10
//! §6.2, docs/13 §7.5 step 1).
//!
//! A UVC camera with auto-exposure priority makes the exposure longer in
//! low light and so delivers fewer frames than the mode requests. The
//! station measures the delivered rate over a sliding window and warns
//! when it is below `ui.footer.fps_warn_pct` (default 95 %) of the
//! requested rate.
//!
//! A camera that delivers more frames than the mode requests did not
//! apply the frame rate of the mode (for example a UVC driver that kept
//! its default interval). The station warns when the delivered rate is
//! above `200 - fps_warn_pct` % (default 105 %) of the requested rate.

use serde::Serialize;
use std::collections::VecDeque;

/// Width of the measurement window, µs.
pub const WINDOW_US: i64 = 2_000_000;
/// The window must span at least this time before a rate is reported, µs.
pub const MIN_SPAN_US: i64 = 1_000_000;
/// Upper limit of stored frame times (2 s at 1000 fps).
const MAX_FRAMES: usize = 2048;

/// Sliding-window frame-rate meter. Frame times are µs on any monotonic
/// clock. The meter keeps at most [`MAX_FRAMES`] times and allocates only
/// when it is created.
#[derive(Clone, Debug)]
pub struct RateMeter {
    times: VecDeque<i64>,
}

impl Default for RateMeter {
    fn default() -> Self {
        Self {
            times: VecDeque::with_capacity(MAX_FRAMES),
        }
    }
}

impl RateMeter {
    /// Adds the time of one delivered frame. A time before the newest time
    /// starts a new window (for example after a reopen).
    pub fn push(&mut self, t_us: i64) {
        if self.times.back().is_some_and(|&last| t_us < last) {
            self.times.clear();
        }
        if self.times.len() == MAX_FRAMES {
            self.times.pop_front();
        }
        self.times.push_back(t_us);
        while self
            .times
            .front()
            .is_some_and(|&first| t_us - first > WINDOW_US)
        {
            self.times.pop_front();
        }
    }

    /// Delivered frames per second over the window, when the window spans
    /// at least [`MIN_SPAN_US`].
    pub fn fps(&self) -> Option<f64> {
        let (first, last) = (*self.times.front()?, *self.times.back()?);
        let span = last - first;
        if span < MIN_SPAN_US {
            return None;
        }
        Some((self.times.len() - 1) as f64 * 1e6 / span as f64)
    }
}

/// The result of [`check_rate`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RateCheck {
    pub requested_fps: f64,
    pub delivered_fps: f64,
    /// Delivered as a percentage of requested.
    pub delivered_pct: f64,
    /// True when the delivered rate is below `warn_pct` of the requested
    /// rate.
    pub low: bool,
    /// True when the delivered rate is above `200 - warn_pct` % of the
    /// requested rate.
    pub high: bool,
}

/// Compares the delivered rate with the requested rate (FR-CAP-012).
pub fn check_rate(requested_fps: f64, delivered_fps: f64, warn_pct: f64) -> Option<RateCheck> {
    if !(requested_fps.is_finite() && requested_fps > 0.0 && delivered_fps.is_finite()) {
        return None;
    }
    let delivered_pct = delivered_fps / requested_fps * 100.0;
    Some(RateCheck {
        requested_fps,
        delivered_fps,
        delivered_pct,
        low: delivered_pct < warn_pct,
        high: delivered_pct > 200.0 - warn_pct,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_cap_012_meter_measures_the_delivered_rate_over_the_window() {
        let mut meter = RateMeter::default();
        for index in 0..30 {
            meter.push(index * 33_333);
        }
        assert_eq!(meter.fps(), None, "the window is shorter than 1 s");
        for index in 30..300 {
            meter.push(index * 33_333);
        }
        let fps = meter.fps().expect("rate");
        assert!((fps - 30.0).abs() < 0.01, "{fps}");
        // The camera halves its rate (auto-exposure priority).
        let start = 300 * 33_333;
        for index in 0..60 {
            meter.push(start + index * 66_667);
        }
        let fps = meter.fps().expect("rate");
        assert!((fps - 15.0).abs() < 0.01, "{fps}");
        meter.push(0);
        assert_eq!(meter.fps(), None, "a time step back starts again");
    }

    #[test]
    fn fr_cap_012_warns_below_the_threshold() {
        let check = check_rate(30.0, 28.0, 95.0).expect("check");
        assert!(check.low);
        assert!((check.delivered_pct - 93.333).abs() < 0.001);
        assert!(!check_rate(30.0, 29.0, 95.0).expect("check").low);
        assert!(!check_rate(30.0, 30.5, 95.0).expect("check").low);
        assert_eq!(check_rate(0.0, 30.0, 95.0), None);
        assert_eq!(check_rate(30.0, f64::NAN, 95.0), None);
    }

    #[test]
    fn fr_cap_012_warns_above_the_mirrored_threshold() {
        // 120 fps delivered for a 60 fps mode: the mode rate did not apply.
        let check = check_rate(60.0, 120.0, 95.0).expect("check");
        assert!(check.high);
        assert!(!check.low);
        assert!((check.delivered_pct - 200.0).abs() < 1e-9);
        // 105 % is the limit at the default 95 %.
        assert!(check_rate(30.0, 32.0, 95.0).expect("check").high);
        assert!(!check_rate(30.0, 31.5, 95.0).expect("check").high);
        assert!(!check_rate(30.0, 30.5, 95.0).expect("check").high);
        assert!(!check_rate(30.0, 28.0, 95.0).expect("check").high);
        // A lower threshold widens both limits.
        assert!(!check_rate(30.0, 32.0, 90.0).expect("check").high);
    }

    #[test]
    fn fr_cap_012_meter_keeps_a_bounded_number_of_frames() {
        let mut meter = RateMeter::default();
        for index in 0..5000 {
            meter.push(index * 500);
        }
        assert!(meter.times.len() <= MAX_FRAMES);
        let fps = meter.fps().expect("rate");
        assert!((fps - 2000.0).abs() < 1.0, "{fps}");
    }
}
