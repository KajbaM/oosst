//! The part of the camera frames that arrive damaged (FR-CAP-013, docs/08
//! §2).
//!
//! A frame can lose data on the way from the camera, for example at a bad
//! USB cable, on a full USB link, or in the camera itself. The station does
//! not track such a frame. When many frames are damaged, the trace breaks,
//! and only a change of the cable, the port or the camera mode helps.
//!
//! The station uses the same meter for the frames that a slow computer
//! does not process (FR-CAP-016).

use serde::Serialize;

/// Length of one measurement, µs.
pub const SPAN_US: i64 = 5_000_000;
/// The warning starts at this part of the frames, %.
pub const WARN_PCT: f64 = 5.0;
/// The warning ends below this part of the frames, %. The lower limit
/// prevents a warning that comes and goes.
pub const CLEAR_PCT: f64 = 2.0;

/// The result of one measurement.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct DamageCheck {
    pub frames: u32,
    pub damaged: u32,
    /// Damaged frames as a percentage of all frames.
    pub pct: f64,
    pub warn: bool,
}

/// Counts the damaged frames of each [`SPAN_US`]. Frame times are µs on any
/// monotonic clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct DamageMeter {
    start_us: Option<i64>,
    frames: u32,
    damaged: u32,
    warn: bool,
}

impl DamageMeter {
    /// Adds a frame. The first frame after the end of a measurement gives
    /// its result and starts the next one.
    pub fn push(&mut self, t_us: i64, damaged: bool) -> Option<DamageCheck> {
        let start_us = *self.start_us.get_or_insert(t_us);
        let mut check = None;
        // A time step back starts a new measurement without a result.
        if t_us < start_us || t_us - start_us >= SPAN_US {
            if t_us > start_us && self.frames > 0 {
                let pct = f64::from(self.damaged) * 100.0 / f64::from(self.frames);
                self.warn = pct >= if self.warn { CLEAR_PCT } else { WARN_PCT };
                check = Some(DamageCheck {
                    frames: self.frames,
                    damaged: self.damaged,
                    pct,
                    warn: self.warn,
                });
            }
            self.start_us = Some(t_us);
            (self.frames, self.damaged) = (0, 0);
        }
        self.frames += 1;
        self.damaged += u32::from(damaged);
        check
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The results of `seconds` at 100 fps with `per_100` damaged frames in
    /// each 100 frames.
    fn run(meter: &mut DamageMeter, from_s: i64, seconds: i64, per_100: i64) -> Vec<DamageCheck> {
        (from_s * 100..(from_s + seconds) * 100)
            .filter_map(|i| meter.push(i * 10_000, i % 100 < per_100))
            .collect()
    }

    #[test]
    fn fr_cap_013_warns_from_5_percent_and_stops_below_2_percent() {
        let mut meter = DamageMeter::default();
        let results = [(0, 4), (10, 25), (20, 3), (30, 1)]
            .map(|(from_s, per_100)| run(&mut meter, from_s, 10, per_100));
        // The first frame after 5 s gives the result of the 5 s before it.
        let pct: Vec<f64> = results.iter().flatten().map(|check| check.pct).collect();
        assert_eq!(pct, [4.0, 4.0, 25.0, 25.0, 3.0, 3.0, 1.0]);
        let warn: Vec<bool> = results.iter().flatten().map(|check| check.warn).collect();
        assert_eq!(warn, [false, false, true, true, true, true, false]);
        assert_eq!((results[1][1].frames, results[1][1].damaged), (500, 125));
    }

    #[test]
    fn fr_cap_013_a_time_step_back_starts_a_new_measurement() {
        let mut meter = DamageMeter::default();
        assert_eq!(meter.push(9_000_000, true), None);
        assert_eq!(meter.push(1_000, false), None);
        assert_eq!(meter.push(4_000_000, false), None);
        let check = meter.push(5_001_000, false).expect("result");
        assert_eq!((check.frames, check.damaged), (2, 0));
    }
}
