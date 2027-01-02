//! Audio clock model (FR-CAP-010, docs/09 §2.1).
//!
//! Maps a sample index `n` to the host clock: `t(n) = a + b·n`, fitted by
//! robust least squares over the (period start index, host timestamp) pairs
//! of the last 10 s. Pairs more than 2 ms from the line are excluded. This
//! removes callback scheduling jitter and tracks the drift between the sound
//! card crystal and the host clock. A stamp can only be late: when the
//! system gives several periods in one wake, only the last one has the
//! correct stamp. Thus the line goes through the earliest large group of
//! stamps. The RMS residual of the inliers is the
//! fit-quality diagnostic (target ≤ 0.5 ms).
//!
//! Time is injected (A1, A7): the caller passes host timestamps in µs.

use std::collections::VecDeque;

/// Sliding window of the fit (docs/09 §2.1).
pub const CLOCK_WINDOW_US: i64 = 10_000_000;
/// Pairs further than this from the line are outliers (docs/09 §2.1).
pub const CLOCK_OUTLIER_US: f64 = 2_000.0;
/// Below this index span the slope is not fitted; the nominal sample period
/// is used instead (a short span would amplify jitter into the slope).
const MIN_SLOPE_SPAN_S: f64 = 0.5;
/// Consecutive outliers that mean the host clock jumped (suspend, device
/// restart): the window restarts from them. They must also span
/// [`RESYNC_SPAN_S`]: the late periods of one wake are not a clock jump.
const RESYNC_OUTLIERS: usize = 8;
const RESYNC_SPAN_S: f64 = 0.1;
/// The first line goes through the earliest group of stamps that has at
/// least this part of the pairs of the largest group.
const EARLY_GROUP: f64 = 0.5;
/// Upper bound of stored pairs (10 s of 2.5 ms periods); older pairs are
/// dropped first, so memory is fixed after construction.
const MAX_PAIRS: usize = 4096;

/// The current fit `t(n) = origin_us + offset_us + slope·(n − origin_index)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockFit {
    pub origin_index: u64,
    pub origin_us: i64,
    pub offset_us: f64,
    /// µs per sample.
    pub slope_us: f64,
}

/// Fit diagnostics exposed by the station (`/api/v1/audio` `clock`).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct ClockStats {
    /// RMS residual of the inliers, µs (`None` before two periods).
    pub residual_rms_us: Option<f64>,
    /// Crystal drift against the host clock, ppm (`None` until the slope is
    /// fitted over ≥ 0.5 s).
    pub drift_ppm: Option<f64>,
    /// Pairs in the window.
    pub pairs: u32,
    /// Pairs excluded as outliers in the current window.
    pub outliers: u32,
    /// Times the window restarted after a host clock jump.
    pub resyncs: u64,
}

/// Robust linear sample-index → host-time model (FR-CAP-010).
#[derive(Clone, Debug)]
pub struct AudioClock {
    nominal_slope_us: f64,
    min_span: f64,
    resync_span: f64,
    pairs: VecDeque<(u64, i64)>,
    /// The number of pairs that left the window (wrapping). The pair at
    /// position `p` of `pairs` has the id `removed + p`.
    removed: u32,
    /// The pair ids in the order of their intercepts at the last fit. The
    /// order changes little from one period to the next, so the sort of the
    /// next fit is one pass.
    order: Vec<u32>,
    /// The intercepts in the sequence of `order`.
    intercepts: Vec<f64>,
    /// The pairs relative to the first pair, as the fit uses them.
    points: Vec<(f64, f64)>,
    fit: Option<ClockFit>,
    /// The first sample after the last jump, and the line before it.
    before_jump: Option<(u64, ClockFit)>,
    stats: ClockStats,
    consecutive_outliers: usize,
}

impl AudioClock {
    pub fn new(sample_rate: u32) -> Result<Self, String> {
        if sample_rate == 0 {
            return Err("Audio sample rate must be positive".into());
        }
        Ok(Self {
            nominal_slope_us: 1e6 / f64::from(sample_rate),
            min_span: MIN_SLOPE_SPAN_S * f64::from(sample_rate),
            resync_span: RESYNC_SPAN_S * f64::from(sample_rate),
            pairs: VecDeque::with_capacity(MAX_PAIRS),
            removed: 0,
            order: Vec::with_capacity(MAX_PAIRS),
            intercepts: Vec::with_capacity(MAX_PAIRS),
            points: Vec::with_capacity(MAX_PAIRS),
            fit: None,
            before_jump: None,
            stats: ClockStats::default(),
            consecutive_outliers: 0,
        })
    }

    /// Adds the host time of the first sample of one capture period and
    /// refits the model. Pairs whose index does not increase are ignored.
    pub fn observe(&mut self, first_index: u64, host_us: i64) {
        if self
            .pairs
            .back()
            .is_some_and(|&(index, _)| first_index <= index)
        {
            return;
        }
        if let Some(fit) = self.fit {
            let residual = host_us as f64 - self.predict(fit, first_index);
            if residual.abs() > CLOCK_OUTLIER_US {
                self.consecutive_outliers += 1;
            } else {
                self.consecutive_outliers = 0;
            }
            let keep = self.consecutive_outliers.saturating_sub(1);
            let span = self
                .pairs
                .len()
                .checked_sub(keep)
                .and_then(|first| self.pairs.get(first))
                .map_or(0.0, |&(index, _)| signed_delta(first_index, index));
            if self.consecutive_outliers >= RESYNC_OUTLIERS && span >= self.resync_span {
                // The host clock jumped: keep only the recent run of
                // outliers.
                self.remove_oldest(self.pairs.len().saturating_sub(keep));
                let first = self.pairs.front().map_or(first_index, |pair| pair.0);
                self.before_jump = Some((first, fit));
                self.consecutive_outliers = 0;
                self.stats.resyncs += 1;
            }
        }
        if self.pairs.len() == MAX_PAIRS {
            self.remove_oldest(1);
        }
        self.order
            .push(self.removed.wrapping_add(self.pairs.len() as u32));
        self.pairs.push_back((first_index, host_us));
        let expired = self
            .pairs
            .iter()
            .take_while(|&&(_, t)| host_us - t > CLOCK_WINDOW_US)
            .count();
        self.remove_oldest(expired);
        self.refit();
    }

    /// Host time of sample `index`, µs; `None` before the first period. A
    /// sample before the last jump keeps the line before the jump.
    pub fn t_us(&self, index: u64) -> Option<i64> {
        let fit = match self.before_jump {
            Some((first, before)) if index < first => before,
            _ => self.fit?,
        };
        Some(libm::round(self.predict(fit, index)) as i64)
    }

    /// False while the newest stamps are not on the line. Then the system
    /// gave them late, or the input lost sound and the line will jump. The
    /// next stamps tell which one it is, after 0.1 s and 8 periods at the
    /// latest. The time of a sound that is complete now can change until
    /// then.
    pub fn is_settled(&self) -> bool {
        self.consecutive_outliers == 0
    }

    pub fn fit(&self) -> Option<ClockFit> {
        self.fit
    }

    pub fn stats(&self) -> ClockStats {
        self.stats
    }

    /// Removes the `count` oldest pairs from the window.
    fn remove_oldest(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        self.pairs.drain(..count);
        self.removed = self.removed.wrapping_add(count as u32);
        let (removed, len) = (self.removed, self.pairs.len() as u32);
        self.order.retain(|id| id.wrapping_sub(removed) < len);
    }

    pub fn reset(&mut self) {
        self.pairs.clear();
        self.order.clear();
        self.fit = None;
        self.before_jump = None;
        self.stats = ClockStats {
            resyncs: self.stats.resyncs,
            ..ClockStats::default()
        };
        self.consecutive_outliers = 0;
    }

    fn predict(&self, fit: ClockFit, index: u64) -> f64 {
        let dn = signed_delta(index, fit.origin_index);
        fit.origin_us as f64 + fit.offset_us + fit.slope_us * dn
    }

    fn refit(&mut self) {
        let Some(&(origin_index, origin_us)) = self.pairs.front() else {
            self.fit = None;
            return;
        };
        self.points.clear();
        self.points.extend(
            self.pairs
                .iter()
                .map(|&(index, t)| (signed_delta(index, origin_index), (t - origin_us) as f64)),
        );
        // Robust start: the nominal slope with the intercept of the earliest
        // large group of stamps, so late periods cannot drag the first line.
        self.sort_intercepts();
        let mut offset = early_group_median(&self.intercepts);
        let mut slope = self.nominal_slope_us;
        let mut slope_fitted = false;
        for _ in 0..3 {
            let (mut n, mut sx, mut sy) = (0.0, 0.0, 0.0);
            let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
            for &(x, y) in &self.points {
                if (y - (offset + slope * x)).abs() <= CLOCK_OUTLIER_US {
                    n += 1.0;
                    sx += x;
                    sy += y;
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
            if n < 1.0 {
                break;
            }
            let (mx, my) = (sx / n, sy / n);
            slope_fitted = max_x - min_x >= self.min_span;
            let (new_offset, new_slope) = if slope_fitted {
                let (mut sxx, mut sxy) = (0.0, 0.0);
                for &(x, y) in &self.points {
                    if (y - (offset + slope * x)).abs() <= CLOCK_OUTLIER_US {
                        sxx += (x - mx) * (x - mx);
                        sxy += (x - mx) * (y - my);
                    }
                }
                let b = if sxx > 0.0 {
                    sxy / sxx
                } else {
                    self.nominal_slope_us
                };
                (my - b * mx, b)
            } else {
                (my - self.nominal_slope_us * mx, self.nominal_slope_us)
            };
            let converged = (new_offset - offset).abs() < 1e-3 && (new_slope - slope).abs() < 1e-12;
            offset = new_offset;
            slope = new_slope;
            if converged {
                break;
            }
        }
        let (mut inliers, mut sum_sq) = (0_u32, 0.0);
        for &(x, y) in &self.points {
            let residual = y - (offset + slope * x);
            if residual.abs() <= CLOCK_OUTLIER_US {
                inliers += 1;
                sum_sq += residual * residual;
            }
        }
        self.fit = Some(ClockFit {
            origin_index,
            origin_us,
            offset_us: offset,
            slope_us: slope,
        });
        let pairs = self.pairs.len() as u32;
        self.stats = ClockStats {
            residual_rms_us: (pairs >= 2 && inliers > 0)
                .then(|| libm::sqrt(sum_sq / f64::from(inliers))),
            drift_ppm: slope_fitted.then_some((slope / self.nominal_slope_us - 1.0) * 1e6),
            pairs,
            outliers: pairs - inliers,
            resyncs: self.stats.resyncs,
        };
    }

    /// Fills `intercepts` with `y − nominal slope · x` of all points, sorted.
    /// It starts from the order of the last fit and moves each value that is
    /// not in its place (insertion sort), usually only the newest one.
    fn sort_intercepts(&mut self) {
        self.intercepts.clear();
        for k in 0..self.order.len() {
            let id = self.order[k];
            let (x, y) = self.points[id.wrapping_sub(self.removed) as usize];
            let value = y - self.nominal_slope_us * x;
            let place = match self.intercepts.last() {
                Some(last) if last.total_cmp(&value).is_gt() => self
                    .intercepts
                    .partition_point(|other| other.total_cmp(&value).is_le()),
                _ => k,
            };
            self.intercepts.insert(place, value);
            if place < k {
                self.order.copy_within(place..k, place + 1);
                self.order[place] = id;
            }
        }
    }
}

fn signed_delta(index: u64, origin: u64) -> f64 {
    if index >= origin {
        (index - origin) as f64
    } else {
        -((origin - index) as f64)
    }
}

/// Median of the earliest group of the sorted `values`. A group is all
/// values in a range of 2 × [`CLOCK_OUTLIER_US`]. The groups with fewer than
/// [`EARLY_GROUP`] of the values of the largest group do not count.
/// `values` must not be empty.
fn early_group_median(values: &[f64]) -> f64 {
    let mut largest = 0;
    let mut end = 0;
    for first in 0..values.len() {
        end = group_end(values, first, end);
        largest = largest.max(end - first);
        // Each later group ends at the same value, so it is smaller.
        if end == values.len() {
            break;
        }
    }
    let mut first = 0;
    end = group_end(values, 0, 0);
    while ((end - first) as f64) < EARLY_GROUP * largest as f64 {
        first += 1;
        end = group_end(values, first, end);
    }
    median(&values[first..end])
}

/// The end of the group that starts at `first`, from a known index `end`
/// that is not after it.
fn group_end(values: &[f64], first: usize, mut end: usize) -> usize {
    while end < values.len() && values[end] <= values[first] + 2.0 * CLOCK_OUTLIER_US {
        end += 1;
    }
    end
}

/// Median of the sorted `values`; the mean of the middle pair for an even
/// count. `values` must not be empty.
fn median(values: &[f64]) -> f64 {
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::ChaCha8Rng;
    use rand_core::{Rng, SeedableRng};

    fn jitter(rng: &mut ChaCha8Rng, amplitude_us: f64) -> f64 {
        (f64::from(rng.next_u32()) / f64::from(u32::MAX) * 2.0 - 1.0) * amplitude_us
    }

    #[test]
    fn fr_cap_010_clock_model_removes_jitter_and_tracks_drift() {
        for rate in [44_100_u32, 48_000] {
            let mut clock = AudioClock::new(rate).expect("clock");
            assert_eq!(clock.t_us(0), None);
            let mut rng = ChaCha8Rng::seed_from_u64(7);
            // 50 ppm fast crystal, 1 s host offset, ±1 ms callback jitter
            // and one 30 ms scheduling stall every 100 periods.
            let true_t = |n: u64| 1_000_000.0 + n as f64 * 1e6 / f64::from(rate) * (1.0 + 50e-6);
            for period in 0..2_400_u64 {
                let n = period * 256;
                let mut host = true_t(n) + jitter(&mut rng, 1_000.0);
                if period % 100 == 50 {
                    host += 30_000.0;
                }
                clock.observe(n, libm::round(host) as i64);
            }
            let stats = clock.stats();
            let rms = stats.residual_rms_us.expect("residual");
            // Uniform ±1 ms jitter has RMS 577 µs; the stalls are excluded.
            assert!(rms < 650.0, "rms {rms}");
            assert!(stats.outliers >= 10, "{stats:?}");
            let drift = stats.drift_ppm.expect("drift");
            // ±1 ms uniform jitter over 10 s leaves a slope σ of ≈ 5 ppm.
            assert!((drift - 50.0).abs() < 20.0, "drift {drift}");
            // Mapped time is far better than any single callback stamp.
            let n = 2_399 * 256;
            let mapped = clock.t_us(n).expect("mapped") as f64;
            assert!(
                (mapped - true_t(n)).abs() < 100.0,
                "error {}",
                mapped - true_t(n)
            );
            // Samples inside a period are mapped by the same line.
            let inside = clock.t_us(n + 100).expect("mapped") as f64;
            assert!((inside - true_t(n + 100)).abs() < 100.0);
        }
    }

    /// FR-CAP-010 "Residual limit" (docs/09 §2.1): the residual is the RMS
    /// jitter of the host stamps. A uniform jitter of ±0.8 ms (RMS 462 µs)
    /// is inside the 0.5 ms limit of the diagnostic, ±1 ms (577 µs) is not.
    #[test]
    fn fr_cap_010_the_residual_is_the_rms_jitter_of_the_host_stamps() {
        for (amplitude_us, inside_limit) in [(400.0, true), (800.0, true), (1_000.0, false)] {
            let mut clock = AudioClock::new(48_000).expect("clock");
            let mut rng = ChaCha8Rng::seed_from_u64(11);
            for period in 0..2_400_u64 {
                let n = period * 256;
                let host = n as f64 * 1e6 / 48_000.0 + jitter(&mut rng, amplitude_us);
                clock.observe(n, libm::round(host) as i64);
            }
            let rms = clock.stats().residual_rms_us.expect("residual");
            let expected = amplitude_us / libm::sqrt(3.0);
            assert!((rms / expected - 1.0).abs() < 0.05, "{rms} vs {expected}");
            assert_eq!(rms <= 500.0, inside_limit, "{amplitude_us}: {rms}");
        }
    }

    /// FR-CAP-010 "Periods that come together": the system gives 2, 3 or 4
    /// periods of 5 ms in one wake. Each stamp is the arrival minus one
    /// period, so only the last period of a wake has the correct stamp.
    #[test]
    fn fr_cap_010_periods_of_one_wake_give_the_time_of_the_last_period() {
        for in_one_wake in [1_u64, 2, 3, 4] {
            let mut clock = AudioClock::new(48_000).expect("clock");
            let mut rng = ChaCha8Rng::seed_from_u64(5);
            let true_t = |n: u64| n as f64 * 1e6 / 48_000.0 * (1.0 + 40e-6);
            let mut largest: f64 = 0.0;
            for wake in 0..2_400 / in_one_wake {
                let arrival = true_t((wake + 1) * in_one_wake * 240) + jitter(&mut rng, 300.0);
                for period in 0..in_one_wake {
                    let n = (wake * in_one_wake + period) * 240;
                    clock.observe(n, libm::round(arrival - 5_000.0) as i64);
                }
                let n = wake * in_one_wake * 240;
                if wake > 100 {
                    let error = clock.t_us(n).expect("mapped") as f64 - true_t(n);
                    largest = largest.max(error.abs());
                }
            }
            assert!(largest < 200.0, "{in_one_wake}: error {largest} µs");
            assert_eq!(clock.stats().resyncs, 0, "{in_one_wake}");
            let drift = clock.stats().drift_ppm.expect("drift");
            assert!((drift - 40.0).abs() < 20.0, "{in_one_wake}: drift {drift}");
        }
    }

    /// FR-CAP-010 "One long wake": 12 periods that come together after a
    /// stall of 60 ms are not a jump of the host clock.
    #[test]
    fn fr_cap_010_the_periods_after_a_stall_do_not_restart_the_fit() {
        let mut clock = AudioClock::new(48_000).expect("clock");
        for period in 0..1_000_u64 {
            let on_time = period as i64 * 5_000;
            let late = if (500..512).contains(&period) {
                (511 - period as i64) * 5_000
            } else {
                0
            };
            clock.observe(period * 240, on_time + late);
        }
        assert_eq!(clock.stats().resyncs, 0);
        assert_eq!(clock.stats().outliers, 11);
        assert_eq!(clock.t_us(1_000 * 240), Some(5_000_000));
    }

    /// The fit uses the periods of the last 10 s, and the one that is exactly
    /// 10 s old.
    #[test]
    fn fr_cap_010_the_window_has_the_last_ten_seconds() {
        let mut clock = AudioClock::new(48_000).expect("clock");
        for period in 0..=150_u64 {
            clock.observe(period * 4_800, period as i64 * 100_000);
        }
        assert_eq!(clock.stats().pairs, 101);
        // A period after a pause of 4 s: each period before its window leaves.
        clock.observe(190 * 4_800, 19_000_000);
        assert_eq!(clock.stats().pairs, 62);
    }

    #[test]
    fn fr_cap_010_clock_model_uses_nominal_slope_until_half_a_second() {
        let mut clock = AudioClock::new(48_000).expect("clock");
        clock.observe(0, 5_000);
        assert_eq!(clock.t_us(0), Some(5_000));
        assert_eq!(clock.t_us(48), Some(6_000));
        assert_eq!(clock.stats().drift_ppm, None);
        assert_eq!(clock.stats().residual_rms_us, None);
        clock.observe(256, 10_333);
        // Mean intercept of the two stamps with the nominal slope.
        assert_eq!(clock.t_us(0), Some(5_000));
        assert!(clock.stats().residual_rms_us.is_some());
        // Non-increasing indices are ignored.
        clock.observe(256, 99_999);
        assert_eq!(clock.stats().pairs, 2);
        assert!(AudioClock::new(0).is_err());
    }

    #[test]
    fn fr_cap_010_clock_model_resyncs_after_a_host_clock_jump_and_slides() {
        let mut clock = AudioClock::new(48_000).expect("clock");
        let mut n = 0_u64;
        let mut t = 0_i64;
        for _ in 0..500 {
            clock.observe(n, t);
            n += 480;
            t += 10_000;
        }
        // The host clock jumps by 5 s (e.g. suspend).
        t += 5_000_000;
        for _ in 0..20 {
            clock.observe(n, t);
            n += 480;
            t += 10_000;
        }
        assert_eq!(clock.stats().resyncs, 1);
        assert_eq!(clock.t_us(n), Some(t));
        // The window keeps only the last 10 s of pairs.
        for _ in 0..2_000 {
            clock.observe(n, t);
            n += 480;
            t += 10_000;
        }
        assert!(clock.stats().pairs <= 1_001);
        assert_eq!(clock.stats().outliers, 0);
        clock.reset();
        assert_eq!(clock.t_us(n), None);
        assert_eq!(clock.stats().resyncs, 1);
    }

    /// Lost sound (a busy computer): the sample index goes on without a hole,
    /// and the stamps are later by the lost time.
    #[test]
    fn fr_cap_010_the_clock_model_restarts_soon_after_lost_sound() {
        let mut clock = AudioClock::new(48_000).expect("clock");
        // 256 samples of 48 kHz, in µs.
        let time = |period: u64| (period * 256 * 1_000_000 / 48_000) as i64;
        for period in 0..2_000 {
            clock.observe(period * 256, time(period));
        }
        assert_eq!(clock.stats().resyncs, 0);
        const LOST_US: i64 = 160_000;
        let mut restarted = None;
        for period in 2_000..4_000 {
            clock.observe(period * 256, time(period) + LOST_US);
            if clock.stats().resyncs == 1 && restarted.is_none() {
                restarted = Some(time(period) - time(2_000));
            }
        }
        assert!(
            restarted.is_some_and(|after| after < 150_000),
            "{restarted:?}"
        );
        assert_eq!(clock.stats().resyncs, 1);
        let error = clock.t_us(4_000 * 256).expect("fit") - time(4_000) - LOST_US;
        assert!(error.abs() <= 2, "{error}");
    }

    /// The time of a sound near lost sound. The clock is not sure until the
    /// restart. Then a sound before the hole has the line before it, and a
    /// sound after the hole has the new line.
    #[test]
    fn fr_cap_010_a_sound_near_lost_sound_has_its_true_time() {
        const HOLE: u64 = 400;
        const LOST_US: i64 = 160_000;
        let time = |index: u64| (index * 1_000_000 / 48_000) as i64;
        let mut clock = AudioClock::new(48_000).expect("clock");
        for period in 0..HOLE {
            clock.observe(period * 256, time(period * 256));
            assert!(clock.is_settled());
        }
        let mut waited = 0;
        loop {
            let first = (HOLE + waited) * 256;
            clock.observe(first, time(first) + LOST_US);
            if clock.is_settled() {
                break;
            }
            waited += 1;
            assert!(waited < 30, "the clock is not sure after 30 periods");
        }
        assert!(waited > 0);
        let hole = HOLE * 256;
        for (index, lost) in [
            (hole - 4_800, 0),
            (hole - 1, 0),
            (hole, LOST_US),
            (hole + 1_100, LOST_US),
        ] {
            let error = clock.t_us(index).expect("time") - time(index) - lost;
            assert!(error.abs() <= 2, "sample {index}: {error} µs");
        }
        // Late stamps of one stall: the clock is sure again without a jump.
        let first = (HOLE + waited + 1) * 256;
        clock.observe(first, time(first) + LOST_US + 30_000);
        assert!(!clock.is_settled());
        clock.observe(first + 256, time(first + 256) + LOST_US);
        assert!(clock.is_settled());
        assert_eq!(clock.stats().resyncs, 1);
        clock.reset();
        assert!(clock.is_settled());
        assert_eq!(clock.t_us(0), None);
    }

    /// The intercepts of the fit after a full sort of the window: the
    /// reference for the order that the clock keeps from fit to fit.
    fn sorted_from_scratch(clock: &AudioClock) -> Vec<f64> {
        let &(origin_index, origin_us) = clock.pairs.front().expect("pairs");
        let mut values: Vec<f64> = clock
            .pairs
            .iter()
            .map(|&(index, t)| {
                (t - origin_us) as f64 - clock.nominal_slope_us * signed_delta(index, origin_index)
            })
            .collect();
        values.sort_unstable_by(f64::total_cmp);
        values
    }

    /// NFR-PERF-003: the kept order gives the same bits as a full sort of
    /// the window, also with late periods, equal stamps, periods in one wake,
    /// a full window, clock jumps and a reset.
    #[test]
    fn nfr_perf_003_kept_order_equals_a_full_sort_of_the_window() {
        for (rate, period) in [(44_100_u32, 256_u64), (48_000, 240), (48_000, 48)] {
            let mut clock = AudioClock::new(rate).expect("clock");
            let mut rng = ChaCha8Rng::seed_from_u64(u64::from(rate) + period);
            let mut jump_us = 0.0;
            for k in 0..14_000_u64 {
                let n = k * period;
                if k == 9_000 {
                    jump_us += 3e6;
                }
                if k == 12_000 {
                    clock.reset();
                }
                let mut host = n as f64 * 1e6 / f64::from(rate) * (1.0 + 60e-6) + jump_us;
                host += match k % 97 {
                    0..=3 => 5_000.0 * (4 - k % 97) as f64,
                    4..=30 => 0.0,
                    _ => jitter(&mut rng, 900.0),
                };
                clock.observe(n, libm::round(host) as i64);
                if k % 7 == 0 || k > 8_990 && k < 9_100 {
                    let expected = sorted_from_scratch(&clock);
                    assert_eq!(clock.intercepts.len(), expected.len(), "period {k}");
                    assert!(
                        clock
                            .intercepts
                            .iter()
                            .zip(&expected)
                            .all(|(kept, full)| kept.to_bits() == full.to_bits()),
                        "period {k}"
                    );
                }
            }
            assert!(clock.stats().resyncs >= 1);
        }
    }
}
