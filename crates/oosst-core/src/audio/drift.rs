//! Live-fire A/V drift monitor (FR-SHOT-014, docs/09 §6.4).
//!
//! The A/V offset moves a shot sound to the clock of the camera. The tap
//! test measures it once. When the offset is correct, the recoil of a live
//! shot starts 0 to 10 ms after the shot time. The monitor measures this
//! time for each live shot. When the median of the last 10 shots is more
//! than 5 ms outside that range, the offset is not correct any more, and
//! the station suggests a new tap test.

use std::collections::VecDeque;

/// Shots in the median.
pub const DRIFT_SHOTS: usize = 10;
/// The recoil of a live shot starts 0 to this time after the shot, µs.
pub const RECOIL_EXPECTED_US: i64 = 10_000;
/// The median can be this time outside the expected range, µs.
pub const DRIFT_LIMIT_US: i64 = 5_000;
/// The search for the recoil starts this time before the shot and ends
/// this time after it, µs. So the monitor also finds an offset that is too
/// large: the recoil then starts before the shot time.
pub const RECOIL_SEARCH_US: i64 = 50_000;
/// Time before the search that gives the still aim, µs (docs/09 §6.2).
const BASELINE_US: i64 = 200_000;
/// Fewest samples in the baseline.
const MIN_BASELINE_SAMPLES: usize = 5;
/// The threshold is at least this multiple of σ of the still aim (docs/09
/// §6.2).
const SIGMA_FACTOR: f64 = 6.0;
/// Smallest displacement that is recoil, nominal mm. The noise of the
/// detection is below 0.1 mm.
const MIN_DISPLACEMENT_MM: f64 = 1.0;
/// The largest frame period that gives a usable time, µs. The recoil
/// starts at any time between two frames, so a longer period makes the
/// median less exact than the limit.
const MAX_FRAME_PERIOD_US: i64 = 20_000;

/// One valid aim sample: time in µs and position in nominal mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftSample {
    pub t_us: i64,
    pub x_mm: f64,
    pub y_mm: f64,
}

/// The start of the recoil near `t_us`, from the valid samples in time
/// order (docs/09 §6.4). The still aim is the mean of the 200 ms before the
/// search. The recoil starts after the last still frame:
///
/// - before a frame that is displaced by more than max(6σ, 1 mm) and that
///   moved faster than `speed_mm_s` (gate G7, `shot.confirm_speed_mm_s`), or
/// - before 2 or more missing frames: the target left the frame.
///
/// The hold and the follow-through of a dry shot are slower. The result is
/// the middle between the last still frame and the next frame: recoil is
/// fast, so the displacement does not show when the motion started. `None`
/// without a still aim, without recoil, and for a frame period above 20 ms.
pub fn recoil_onset_us(samples: &[DriftSample], t_us: i64, speed_mm_s: f64) -> Option<i64> {
    let search_from = t_us - RECOIL_SEARCH_US;
    let search_to = t_us + RECOIL_SEARCH_US;
    let start = samples.partition_point(|s| s.t_us < search_from - BASELINE_US);
    let end = samples.partition_point(|s| s.t_us < search_from);
    let baseline = samples.get(start..end)?;
    if baseline.len() < MIN_BASELINE_SAMPLES {
        return None;
    }
    let n = baseline.len() as f64;
    let mean_x = baseline.iter().map(|s| s.x_mm).sum::<f64>() / n;
    let mean_y = baseline.iter().map(|s| s.y_mm).sum::<f64>() / n;
    let distance = |s: &DriftSample| libm::hypot(s.x_mm - mean_x, s.y_mm - mean_y);
    let variance = baseline
        .iter()
        .map(|s| distance(s) * distance(s))
        .sum::<f64>()
        / n;
    let threshold = (SIGMA_FACTOR * libm::sqrt(variance)).max(MIN_DISPLACEMENT_MM);
    let mut periods: Vec<i64> = baseline
        .windows(2)
        .map(|pair| pair[1].t_us - pair[0].t_us)
        .collect();
    periods.sort_unstable();
    let period = *periods.get(periods.len() / 2)?;
    if !(1..=MAX_FRAME_PERIOD_US).contains(&period) {
        return None;
    }
    // Two missing frames give a gap of 3 periods.
    let lost_us = period * 5 / 2;
    let mut still = baseline[baseline.len() - 1];
    for sample in &samples[end..] {
        let gap_us = sample.t_us - still.t_us;
        if gap_us <= 0 {
            continue;
        }
        let moved_mm = libm::hypot(sample.x_mm - still.x_mm, sample.y_mm - still.y_mm);
        let fast = moved_mm / (gap_us as f64 / 1e6) > speed_mm_s;
        let onset = if gap_us > lost_us {
            still.t_us + period / 2
        } else if fast && distance(sample) > threshold {
            still.t_us + gap_us / 2
        } else {
            still = *sample;
            continue;
        };
        return (onset <= search_to).then_some(onset);
    }
    // The samples end during the search: the target did not come back.
    (still.t_us + lost_us < search_to).then_some(still.t_us + period / 2)
}

/// The recoil times of the last live shots with one A/V offset.
#[derive(Clone, Debug, Default)]
pub struct DriftMonitor {
    /// The A/V offset of the shots, µs.
    av_offset_us: Option<i64>,
    delays_us: VecDeque<i64>,
    suggested: bool,
}

impl DriftMonitor {
    /// Adds a live shot: the A/V offset of its decision, and the time from
    /// its sound on the camera clock to the start of its recoil. Returns
    /// the median when the monitor suggests a new tap test for the first
    /// time with this offset. A new offset starts the monitor again.
    pub fn add(&mut self, av_offset_us: i64, delay_us: i64) -> Option<i64> {
        if self.av_offset_us != Some(av_offset_us) {
            *self = Self {
                av_offset_us: Some(av_offset_us),
                ..Self::default()
            };
        }
        self.delays_us.push_back(delay_us);
        if self.delays_us.len() > DRIFT_SHOTS {
            self.delays_us.pop_front();
        }
        let median = self.median_us().filter(|median| {
            !(-DRIFT_LIMIT_US..=RECOIL_EXPECTED_US + DRIFT_LIMIT_US).contains(median)
        })?;
        (!std::mem::replace(&mut self.suggested, true)).then_some(median)
    }

    /// The median of the last [`DRIFT_SHOTS`] shots; `None` before that
    /// number of shots.
    pub fn median_us(&self) -> Option<i64> {
        if self.delays_us.len() < DRIFT_SHOTS {
            return None;
        }
        let mut sorted: Vec<i64> = self.delays_us.iter().copied().collect();
        sorted.sort_unstable();
        let middle = sorted.len() / 2;
        Some((sorted[middle - 1] + sorted[middle]).div_euclid(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default of `shot.confirm_speed_mm_s`.
    const SPEED: f64 = 300.0;

    /// 100 fps samples from −400 ms to +200 ms about the shot at 0, with a
    /// small wobble. `phase_us` moves the frames. The recoil starts at
    /// `onset_us` and moves the aim by `speed` mm per ms.
    fn shot(phase_us: i64, onset_us: i64, speed: f64) -> Vec<DriftSample> {
        (-40..20)
            .map(|k| {
                let t_us = k * 10_000 + phase_us;
                let moved = ((t_us - onset_us).max(0)) as f64 / 1000.0 * speed;
                DriftSample {
                    t_us,
                    x_mm: 0.1 * libm::sin(k as f64),
                    y_mm: moved,
                }
            })
            .collect()
    }

    #[test]
    fn fr_shot_014_recoil_starts_between_two_frames() {
        // Frames at 3 ms and 13 ms; the recoil starts at 4 ms.
        assert_eq!(
            recoil_onset_us(&shot(3_000, 4_000, 5.0), 0, SPEED),
            Some(8_000)
        );
        // Recoil before the shot time: the A/V offset is too large.
        assert_eq!(
            recoil_onset_us(&shot(3_000, -26_000, 5.0), 0, SPEED),
            Some(-22_000)
        );
        // No recoil, and the slow motion of a dry shot (200 mm/s).
        assert_eq!(recoil_onset_us(&shot(3_000, 0, 0.0), 0, SPEED), None);
        assert_eq!(recoil_onset_us(&shot(3_000, 0, 0.2), 0, SPEED), None);
        // Recoil after the search window.
        assert_eq!(recoil_onset_us(&shot(3_000, 80_000, 5.0), 0, SPEED), None);
    }

    #[test]
    fn fr_shot_014_a_target_that_leaves_the_frame_is_recoil() {
        let mut samples = shot(3_000, 4_000, 5.0);
        // The target is back after 150 ms.
        samples.retain(|s| s.t_us <= 3_000 || s.t_us > 150_000);
        assert_eq!(recoil_onset_us(&samples, 0, SPEED), Some(8_000));
        // The target does not come back.
        samples.retain(|s| s.t_us <= 3_000);
        assert_eq!(recoil_onset_us(&samples, 0, SPEED), Some(8_000));
    }

    #[test]
    fn fr_shot_014_no_time_without_a_still_aim_or_at_a_low_frame_rate() {
        let samples = shot(3_000, 4_000, 5.0);
        assert_eq!(recoil_onset_us(&samples[33..], 0, SPEED), None);
        assert_eq!(recoil_onset_us(&[], 0, SPEED), None);
        let slow: Vec<_> = samples.iter().copied().step_by(3).collect();
        assert_eq!(recoil_onset_us(&slow, 0, SPEED), None);
    }

    /// 200 fps samples from −400 ms to +200 ms about the shot at 0. The aim
    /// holds at (20, −30) mm and its x changes by ±0.5 mm, so σ is 0.5 mm
    /// and the threshold is 3 mm. One frame at 5 ms is `up_mm` higher.
    fn noisy_hold(up_mm: f64) -> Vec<DriftSample> {
        (-80..40)
            .map(|k| DriftSample {
                t_us: k * 5_000,
                x_mm: 20.0 + if k % 2 == 0 { 0.5 } else { -0.5 },
                y_mm: if k == 1 { -30.0 + up_mm } else { -30.0 },
            })
            .collect()
    }

    #[test]
    fn fr_shot_014_the_recoil_is_larger_than_six_sigma_of_the_hold() {
        // The distance in x is 0.5 mm, in y 2.9 and 3.1 mm: 2.94 and 3.14 mm.
        assert_eq!(recoil_onset_us(&noisy_hold(2.9), 0, SPEED), None);
        assert_eq!(recoil_onset_us(&noisy_hold(3.1), 0, SPEED), Some(2_500));
        // A motion before the 200 ms of the still aim does not count.
        let mut samples = noisy_hold(3.1);
        for sample in samples.iter_mut().filter(|s| s.t_us < -250_000) {
            sample.x_mm += 40.0;
        }
        assert_eq!(recoil_onset_us(&samples, 0, SPEED), Some(2_500));
    }

    #[test]
    fn fr_shot_014_five_frames_are_a_still_aim_and_two_short_periods_are_no_rate() {
        // Five frames at 10 ms before the search.
        let samples = shot(0, 4_000, 5.0);
        let first = samples.partition_point(|s| s.t_us < -100_000);
        assert_eq!(
            recoil_onset_us(&samples[first..], 0, SPEED),
            recoil_onset_us(&samples, 0, SPEED)
        );
        assert_eq!(recoil_onset_us(&samples[first + 1..], 0, SPEED), None);
        // Two frames came 1 ms after another frame. The usual period stays
        // 10 ms, so the next frame is not a frame after a loss.
        let mut samples = shot(0, 4_000, 5.0);
        for t_us in [-200_000, -150_000] {
            let index = samples.partition_point(|s| s.t_us <= t_us);
            let extra = DriftSample {
                t_us: t_us + 1_000,
                ..samples[index - 1]
            };
            samples.insert(index, extra);
        }
        assert_eq!(recoil_onset_us(&samples, 0, SPEED), Some(5_000));
    }

    /// The frames have each phase, so the middle of the two frames has no
    /// bias: the median of 10 shots is the real time within 1 ms.
    #[test]
    fn fr_shot_014_median_of_ten_shots_has_no_frame_bias() {
        for real in [2_000_i64, 12_000, 25_000] {
            let mut monitor = DriftMonitor::default();
            for k in 0..10 {
                let onset = recoil_onset_us(&shot(k * 1_000 + 500, real, 20.0), 0, SPEED);
                monitor.add(0, onset.expect("recoil"));
            }
            let median = monitor.median_us().expect("10 shots");
            assert!((median - real).abs() <= 1_000, "{real}: {median}");
        }
    }

    #[test]
    fn fr_shot_014_suggests_a_tap_test_once_when_the_median_drifts() {
        let mut monitor = DriftMonitor::default();
        // Within 0 to 10 ms ± 5 ms: no suggestion.
        for delay in [-5_000, 15_000].repeat(10) {
            assert_eq!(monitor.add(0, delay), None);
        }
        let mut monitor = DriftMonitor::default();
        for _ in 0..9 {
            assert_eq!(monitor.add(0, 15_001), None);
        }
        assert_eq!(monitor.add(0, 15_001), Some(15_001));
        assert_eq!(monitor.add(0, 15_001), None, "only once");
        // A new offset (a new tap test) starts the monitor again.
        for _ in 0..9 {
            assert_eq!(monitor.add(12_000, -5_001), None);
        }
        assert_eq!(monitor.add(12_000, -5_001), Some(-5_001));
        // One wrong shot does not move the median.
        let mut monitor = DriftMonitor::default();
        for k in 0..20 {
            assert_eq!(
                monitor.add(0, if k % 5 == 0 { 45_000 } else { 4_000 }),
                None
            );
        }
    }
}
