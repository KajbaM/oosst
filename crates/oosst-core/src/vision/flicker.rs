//! Flicker detection (FR-PAR-011, docs/06 §5.3). Lights on 50/60 Hz mains
//! and cheap LED drivers modulate the brightness at 100 Hz or 120 Hz. The
//! camera samples the frame mean at its frame rate, so the modulation shows
//! as an aliased oscillation of the frame mean. The detector correlates the
//! frame means with 100 Hz and 120 Hz at the real frame times, which gives
//! the aliased amplitude without a separate alias computation. A frame rate
//! that divides the light frequency sees a constant phase: the modulation
//! is then not visible in the frame means.

use libm::{cos, hypot, sin};
use serde::Serialize;
use std::collections::VecDeque;

/// Light frequencies of 50 Hz and 60 Hz mains, Hz.
pub const LIGHT_HZ: [f64; 2] = [100.0, 120.0];
/// The analysis window, µs.
pub const WINDOW_US: i64 = 2_000_000;
/// The fewest frames and the shortest span for a result.
pub const MIN_FRAMES: usize = 32;
pub const MIN_SPAN_US: i64 = 1_000_000;

/// The strongest light modulation in the window.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FlickerReport {
    /// 100 or 120 Hz.
    pub light_hz: f64,
    /// The frequency at which the frame means oscillate, Hz.
    pub alias_hz: f64,
    /// Modulation amplitude in percent of the mean brightness.
    pub amplitude_pct: f64,
    /// True when `amplitude_pct` is at least the warning limit.
    pub warn: bool,
}

/// Frame means of the last [`WINDOW_US`].
#[derive(Clone, Debug, Default)]
pub struct FlickerDetector {
    samples: VecDeque<(i64, f64)>,
}

impl FlickerDetector {
    /// Adds the mean brightness of a frame at its time. Older samples than
    /// the window, and a non-finite or non-increasing time, are dropped.
    pub fn push(&mut self, t_us: i64, mean: f64) {
        if !mean.is_finite() {
            return;
        }
        if let Some(&(last, _)) = self.samples.back() {
            if t_us <= last {
                return;
            }
        }
        self.samples.push_back((t_us, mean));
        while self
            .samples
            .front()
            .is_some_and(|&(first, _)| t_us - first > WINDOW_US)
        {
            self.samples.pop_front();
        }
    }

    /// Removes all samples, for example after a mode change.
    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// The strongest modulation at [`LIGHT_HZ`], or `None` with too few
    /// frames or a dark image.
    pub fn report(&self, warn_pct: f64) -> Option<FlickerReport> {
        let n = self.samples.len();
        let (first, last) = (self.samples.front()?.0, self.samples.back()?.0);
        if n < MIN_FRAMES || last - first < MIN_SPAN_US {
            return None;
        }
        let mean = self.samples.iter().map(|&(_, value)| value).sum::<f64>() / n as f64;
        if mean < 1.0 {
            return None;
        }
        // The median frame interval gives the camera frame rate. A mean
        // rate would be too low when frames are dropped.
        let mut intervals: Vec<i64> = self
            .samples
            .iter()
            .zip(self.samples.iter().skip(1))
            .map(|(&(a, _), &(b, _))| b - a)
            .collect();
        intervals.sort_unstable();
        let rate_hz = 1e6 / intervals[intervals.len() / 2] as f64;
        LIGHT_HZ
            .iter()
            .map(|&light_hz| {
                let (mut re, mut im) = (0.0, 0.0);
                for &(t_us, value) in &self.samples {
                    let phase =
                        2.0 * core::f64::consts::PI * light_hz * (t_us - first) as f64 / 1e6;
                    re += (value - mean) * cos(phase);
                    im -= (value - mean) * sin(phase);
                }
                let amplitude_pct = 2.0 * hypot(re, im) / n as f64 / mean * 100.0;
                let k = libm::round(light_hz / rate_hz);
                let alias_hz = (light_hz - k * rate_hz).abs();
                FlickerReport {
                    light_hz,
                    alias_hz,
                    amplitude_pct,
                    warn: amplitude_pct >= warn_pct,
                }
            })
            .max_by(|a, b| a.amplitude_pct.total_cmp(&b.amplitude_pct))
    }
}

/// Mean of every `step`-th pixel of every `step`-th row of a luma plane, so
/// the per-frame cost stays small (A4).
pub fn subsampled_mean(luma: &[u8], width: usize, height: usize, step: usize) -> Option<f64> {
    let step = step.max(1);
    if width == 0 || height == 0 || luma.len() < width * height {
        return None;
    }
    let (mut sum, mut count) = (0_u64, 0_u64);
    for row in (0..height).step_by(step) {
        let line = &luma[row * width..row * width + width];
        for value in line.iter().step_by(step) {
            sum += u64::from(*value);
            count += 1;
        }
    }
    Some(sum as f64 / count as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frame means at `fps` for `seconds` with a light at `light_hz` and a
    /// modulation of `amplitude` (fraction of 150 grey levels).
    fn run(fps: f64, seconds: f64, light_hz: f64, amplitude: f64) -> FlickerDetector {
        let mut detector = FlickerDetector::default();
        let frames = (fps * seconds) as i64;
        for index in 0..frames {
            let t_us = libm::round(index as f64 * 1e6 / fps) as i64;
            let t = t_us as f64 / 1e6;
            let mean =
                150.0 * (1.0 + amplitude * sin(2.0 * core::f64::consts::PI * light_hz * t + 0.3));
            detector.push(t_us, mean);
        }
        detector
    }

    #[test]
    fn fr_par_011_flicker_at_100_hz_shows_at_its_alias() {
        // 90 fps sees 100 Hz at 10 Hz.
        let report = run(90.0, 2.0, 100.0, 0.05).report(2.0).expect("report");
        assert_eq!(report.light_hz, 100.0);
        assert!((report.alias_hz - 10.0).abs() < 0.01, "{report:?}");
        assert!((report.amplitude_pct - 5.0).abs() < 0.2, "{report:?}");
        assert!(report.warn);
        // 250 fps sees 120 Hz directly.
        let report = run(250.0, 2.0, 120.0, 0.03).report(2.0).expect("report");
        assert_eq!(report.light_hz, 120.0);
        assert!((report.amplitude_pct - 3.0).abs() < 0.2, "{report:?}");
    }

    #[test]
    fn fr_par_011_dropped_frames_keep_the_alias() {
        // 100 fps with every eighth frame dropped: the mean rate is 87.5 fps,
        // but the frame interval stays 10 ms, so 120 Hz shows at 20 Hz.
        let full = run(100.0, 2.0, 120.0, 0.05);
        let mut detector = FlickerDetector::default();
        for (index, &(t_us, mean)) in full.samples.iter().enumerate() {
            if index % 8 != 3 {
                detector.push(t_us, mean);
            }
        }
        let report = detector.report(2.0).expect("report");
        assert_eq!(report.light_hz, 120.0);
        assert!((report.alias_hz - 20.0).abs() < 0.01, "{report:?}");
        assert!((report.amplitude_pct - 5.0).abs() < 0.5, "{report:?}");
    }

    #[test]
    fn fr_par_011_steady_light_and_hidden_flicker_do_not_warn() {
        let steady = run(100.0, 2.0, 100.0, 0.0).report(2.0).expect("report");
        assert!(steady.amplitude_pct < 0.01 && !steady.warn, "{steady:?}");
        // 100 fps samples a 100 Hz modulation at the same phase: not visible.
        let hidden = run(100.0, 2.0, 100.0, 0.05).report(2.0).expect("report");
        assert!(hidden.amplitude_pct < 0.5 && !hidden.warn, "{hidden:?}");
        // A small modulation stays below the limit.
        let small = run(90.0, 2.0, 100.0, 0.01).report(2.0).expect("report");
        assert!(!small.warn, "{small:?}");
    }

    #[test]
    fn fr_par_011_needs_one_second_and_32_frames() {
        assert_eq!(run(90.0, 0.9, 100.0, 0.05).report(2.0), None);
        assert_eq!(run(20.0, 1.5, 100.0, 0.05).report(2.0), None);
        let mut detector = run(90.0, 3.0, 100.0, 0.05);
        // The window keeps 2 s; an old time is dropped.
        detector.push(0, 1.0);
        assert!(detector.report(2.0).is_some());
        detector.clear();
        assert_eq!(detector.report(2.0), None);
    }

    #[test]
    fn fr_par_011_subsampled_mean() {
        let luma: Vec<u8> = (0..16).map(|value| value as u8).collect();
        assert_eq!(subsampled_mean(&luma, 4, 4, 1), Some(7.5));
        // Rows 0 and 2, columns 0 and 2: 0, 2, 8, 10.
        assert_eq!(subsampled_mean(&luma, 4, 4, 2), Some(5.0));
        assert_eq!(subsampled_mean(&luma, 5, 4, 1), None);
    }
}
