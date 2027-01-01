//! Camera context of a shot decision: the decision timing rule
//! (FR-SHOT-006, docs/09 §5.2), the G4 aiming context and the G7 motion
//! confirmation (FR-SHOT-004, docs/09 §5). The station collects the samples
//! from its camera history; the rules live here (A2).
//!
//! All times are µs on one clock; sample lists are sorted by time.

use super::gates::MotionEvidence;
use crate::geometry::TimedSample;

/// Extra wait of the decision timeout (docs/09 §5.2 (b)).
pub const DECISION_TIMEOUT_EXTRA_US: i64 = 50_000;
/// The largest extra wait for a sample whose frame the camera already gave
/// (docs/09 §5.2 (b)). The decode of a large frame can need this time.
pub const LATE_SAMPLE_WAIT_US: i64 = 500_000;
/// G7 (b): tracking needed before the lost frames.
pub const MOTION_MIN_TRACKING_US: i64 = 100_000;
/// G7 (b): consecutive rejected or lost frames.
pub const MOTION_MIN_LOST_FRAMES: u32 = 2;

/// Why the decision was made (docs/09 §5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionTrigger {
    /// (a) an aim sample at or after the required time arrived.
    AimSample,
    /// (b) the timeout passed; the decision uses the data available.
    Timeout,
}

/// When a candidate can be decided (docs/09 §5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionTiming {
    /// An aim sample with `t ≥` this decides (a).
    pub aim_after_us: i64,
    /// The decision is forced at this time (b).
    pub timeout_us: i64,
}

impl DecisionTiming {
    /// `t_shot` plus the G7 confirmation window when G7 is on; timeout at
    /// `t_shot + max(interp_max, confirm_window if G7) + 50 ms`.
    pub fn new(t_shot_us: i64, g7: bool, confirm_window_us: i64, interp_max_us: i64) -> Self {
        let confirm = if g7 { confirm_window_us.max(0) } else { 0 };
        Self {
            aim_after_us: t_shot_us + confirm,
            timeout_us: t_shot_us + interp_max_us.max(confirm) + DECISION_TIMEOUT_EXTRA_US,
        }
    }

    /// Whether to decide now, given the newest aim sample time (valid or
    /// not), the time when the camera gave its newest frame, and the
    /// current time. A frame after the required time gives a sample soon,
    /// so the timeout then waits for it.
    pub fn due(
        &self,
        latest_aim_us: Option<i64>,
        latest_frame_us: Option<i64>,
        now_us: i64,
    ) -> Option<DecisionTrigger> {
        if latest_aim_us.is_some_and(|t| t >= self.aim_after_us) {
            return Some(DecisionTrigger::AimSample);
        }
        let late = latest_frame_us.is_some_and(|t| t >= self.aim_after_us);
        let wait_us = if late { LATE_SAMPLE_WAIT_US } else { 0 };
        (now_us >= self.timeout_us + wait_us).then_some(DecisionTrigger::Timeout)
    }
}

/// Why G4 failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AimingFailure {
    /// No valid sample at or before the shot.
    NotVisibleBefore,
    /// Valid tracking before the shot is shorter than required or broken
    /// by a gap longer than `gap_break`.
    ShortTracking,
}

/// The time limits of [`aiming_context`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AimingLimits {
    /// Tracking time that the shot needs (`shot.min_tracking_before_ms`).
    pub required_us: i64,
    /// Longest gap between valid samples (`trace.gap_break_ms`).
    pub gap_break_us: i64,
    /// Longest gap without any frame (`trace.trace_gap_ms`, the gap that
    /// ends an aiming episode).
    pub stall_max_us: i64,
}

/// G4 aiming context (docs/09 §5): valid samples cover `required_us` before
/// `t_shot` without a gap longer than `gap_break_us`. `valid` holds only
/// valid samples. Visibility at `t_shot` (± `interp_max`) is the shot
/// position's `unscored` case (`geometry::shot_position`).
///
/// `frames_us` holds the time of each frame, with or without a target. A
/// gap without frames does not show that the gun left the target, so it
/// does not end the tracking. Its time does not count as tracking
/// (FR-SHOT-017).
pub fn aiming_context(
    valid: &[TimedSample],
    frames_us: &[i64],
    t_shot_us: i64,
    limits: AimingLimits,
) -> Result<(), AimingFailure> {
    let last_before = valid
        .iter()
        .rposition(|sample| sample.t_us <= t_shot_us)
        .ok_or(AimingFailure::NotVisibleBefore)?;
    // The camera can also give no frame just before the shot.
    let mut stalled_us = stall_time(
        frames_us,
        valid[last_before].t_us,
        t_shot_us,
        limits.gap_break_us,
    );
    for index in (0..=last_before).rev() {
        let to = valid[index].t_us;
        if t_shot_us - to - stalled_us >= limits.required_us {
            return Ok(());
        }
        let Some(from) = index.checked_sub(1).map(|previous| valid[previous].t_us) else {
            break;
        };
        if to - from > limits.gap_break_us {
            let stall_us = stall_time(frames_us, from, to, limits.gap_break_us);
            if to - from - stall_us > limits.gap_break_us || stall_us > limits.stall_max_us {
                break;
            }
            stalled_us += stall_us;
        }
    }
    Err(AimingFailure::ShortTracking)
}

/// The time between two valid samples in which no frame came: the sum of
/// the frame intervals longer than `gap_break_us`.
fn stall_time(frames_us: &[i64], from: i64, to: i64, gap_break_us: i64) -> i64 {
    let mut previous = from;
    let mut stall_us = 0;
    let between = frames_us.iter().copied().filter(|t| (from..to).contains(t));
    for t in between.chain([to]) {
        if t - previous > gap_break_us {
            stall_us += t - previous;
        }
        previous = t;
    }
    stall_us
}

/// One processed camera frame for G7.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionSample {
    pub t_us: i64,
    /// Raw (pre-gate) detection in nominal mm (pixels / scale), when the
    /// frame had a detection, even a rejected one.
    pub raw_mm: Option<[f64; 2]>,
    pub valid: bool,
}

/// G7 parameters (appendix A `shot.confirm_*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionParams {
    pub window_us: i64,
    pub speed_mm_s: f64,
    pub frame_period_us: i64,
    pub gap_break_us: i64,
}

/// G7 motion confirmation within [t_shot, t_shot + window] (docs/09 §5):
/// (a) the maximum raw detection speed exceeds `speed_mm_s`, or (b) ≥ 2
/// consecutive frames are rejected or lost after ≥ 100 ms of continuous
/// tracking. Lost frames are inferred from time gaps of more than one
/// frame period, including after the last frame up to the window end (the
/// caller evaluates once the window has passed, docs/09 §5.2).
pub fn motion_evidence(
    samples: &[MotionSample],
    t_shot_us: i64,
    params: MotionParams,
) -> MotionEvidence {
    let end = t_shot_us + params.window_us;
    let period = params.frame_period_us.max(1);
    // (a) raw speed between consecutive frames ending inside the window.
    let mut max_speed = 0.0_f64;
    for pair in samples.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.t_us < t_shot_us || b.t_us > end || b.t_us <= a.t_us {
            continue;
        }
        if let (Some(pa), Some(pb)) = (a.raw_mm, b.raw_mm) {
            let distance = libm::hypot(pb[0] - pa[0], pb[1] - pa[1]);
            let speed = distance / ((b.t_us - a.t_us) as f64 / 1e6);
            max_speed = max_speed.max(speed);
        }
    }
    if max_speed > params.speed_mm_s {
        return MotionEvidence::Speed { mm_s: max_speed };
    }
    // (b) runs of rejected or missing frames inside (t_shot, end].
    let tracked_before = |t: i64| -> bool {
        let Some(last) = samples.iter().rposition(|s| s.valid && s.t_us < t) else {
            return false;
        };
        if t - samples[last].t_us > params.gap_break_us {
            return false;
        }
        let mut first = last;
        let mut previous = samples[last].t_us;
        for index in (0..last).rev() {
            let sample = samples[index];
            if !sample.valid {
                continue;
            }
            if previous - sample.t_us > params.gap_break_us {
                break;
            }
            first = index;
            previous = sample.t_us;
        }
        samples[last].t_us - samples[first].t_us >= MOTION_MIN_TRACKING_US
    };
    let mut best = 0_u32;
    let mut run = 0_u32;
    let mut run_ok = false;
    let lose = |t: i64, run: &mut u32, run_ok: &mut bool| {
        if t > t_shot_us && t <= end {
            if *run == 0 {
                *run_ok = tracked_before(t);
            }
            *run += 1;
        }
    };
    let mut previous: Option<i64> = None;
    for sample in samples {
        if let Some(previous) = previous {
            let missing = (sample.t_us - previous + period / 2) / period - 1;
            for k in 1..=missing.max(0) {
                lose(previous + k * period, &mut run, &mut run_ok);
            }
        }
        if sample.t_us > t_shot_us && sample.t_us <= end {
            if sample.valid {
                if run_ok {
                    best = best.max(run);
                }
                run = 0;
            } else {
                lose(sample.t_us, &mut run, &mut run_ok);
            }
        }
        previous = Some(sample.t_us);
    }
    if let Some(last) = previous {
        let mut t = last + period;
        while t <= end {
            lose(t, &mut run, &mut run_ok);
            t += period;
        }
    }
    if run_ok {
        best = best.max(run);
    }
    if best >= MOTION_MIN_LOST_FRAMES {
        MotionEvidence::LostAfterTracking { frames: best }
    } else {
        MotionEvidence::None {
            max_speed_mm_s: max_speed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{shot_position, shot_time_us, InterpolationLimits, ShotPosition};

    const PERIOD: i64 = 10_000;

    fn params() -> MotionParams {
        MotionParams {
            window_us: 60_000,
            speed_mm_s: 300.0,
            frame_period_us: PERIOD,
            gap_break_us: 40_000,
        }
    }

    /// Steady tracking at 100 fps from −500 ms to `until`, small wobble.
    fn steady(until: i64) -> Vec<MotionSample> {
        (-50..)
            .map(|k| k * PERIOD)
            .take_while(|t| *t <= until)
            .map(|t| MotionSample {
                t_us: t,
                raw_mm: Some([0.5 * libm::sin(t as f64 / 1e5), 0.0]),
                valid: true,
            })
            .collect()
    }

    #[test]
    fn fr_shot_006_decision_waits_for_the_frame_after_t_shot_or_times_out() {
        let timing = DecisionTiming::new(1_000_000, false, 60_000, 25_000);
        assert_eq!(timing.aim_after_us, 1_000_000);
        assert_eq!(timing.timeout_us, 1_075_000);
        assert_eq!(timing.due(Some(999_000), None, 1_010_000), None);
        assert_eq!(
            timing.due(Some(1_004_000), None, 1_010_000),
            Some(DecisionTrigger::AimSample)
        );
        assert_eq!(timing.due(None, None, 1_074_999), None);
        assert_eq!(
            timing.due(None, None, 1_075_000),
            Some(DecisionTrigger::Timeout)
        );
        // With G7 the confirmation window must be covered first.
        let g7 = DecisionTiming::new(1_000_000, true, 60_000, 25_000);
        assert_eq!(g7.aim_after_us, 1_060_000);
        assert_eq!(g7.timeout_us, 1_110_000);
        assert_eq!(g7.due(Some(1_050_000), None, 1_100_000), None);
        assert_eq!(
            g7.due(Some(1_060_000), None, 1_100_000),
            Some(DecisionTrigger::AimSample)
        );
    }

    #[test]
    fn fr_shot_006_the_timeout_waits_for_a_frame_in_the_pipeline() {
        let timing = DecisionTiming::new(1_000_000, false, 60_000, 25_000);
        // The camera gave a frame after the shot, but its sample is late.
        let frame = Some(1_010_000);
        assert_eq!(timing.due(Some(990_000), frame, 1_075_000), None);
        assert_eq!(timing.due(Some(990_000), frame, 1_574_999), None);
        assert_eq!(
            timing.due(Some(1_004_000), frame, 1_200_000),
            Some(DecisionTrigger::AimSample)
        );
        // The wait has a limit.
        assert_eq!(
            timing.due(Some(990_000), frame, 1_575_000),
            Some(DecisionTrigger::Timeout)
        );
        // The camera stopped before the shot: no late sample can come.
        assert_eq!(
            timing.due(Some(990_000), Some(999_999), 1_075_000),
            Some(DecisionTrigger::Timeout)
        );
    }

    /// The default limits at 100 fps with `required_ms` of tracking.
    fn aiming_limits(required_ms: i64) -> AimingLimits {
        AimingLimits {
            required_us: required_ms * 1000,
            gap_break_us: 40_000,
            stall_max_us: 1_500_000,
        }
    }

    fn valid(times: &[i64]) -> Vec<TimedSample> {
        times
            .iter()
            .enumerate()
            .map(|(seq, &t)| TimedSample {
                seq: seq as u64,
                t_us: t,
                x: 0.0,
                y: 0.0,
            })
            .collect()
    }

    #[test]
    fn fr_shot_004_g4_requires_continuous_tracking_before_the_shot() {
        let times: Vec<i64> = (0..=40).map(|k| k * PERIOD).collect();
        let samples = valid(&times);
        assert_eq!(
            aiming_context(&samples, &times, 305_000, aiming_limits(300)),
            Ok(())
        );
        assert_eq!(
            aiming_context(&samples, &times, 250_000, aiming_limits(300)),
            Err(AimingFailure::ShortTracking)
        );
        // 60 ms of frames without the target, 100 ms before the shot,
        // break the context.
        let holed: Vec<i64> = times
            .iter()
            .copied()
            .filter(|t| !(200_000..260_000).contains(t))
            .collect();
        assert_eq!(
            aiming_context(&valid(&holed), &times, 305_000, aiming_limits(300)),
            Err(AimingFailure::ShortTracking)
        );
        assert_eq!(
            aiming_context(&valid(&times[20..]), &times, 100_000, aiming_limits(0)),
            Err(AimingFailure::NotVisibleBefore)
        );
        assert_eq!(
            aiming_context(&samples, &times, 305_000, aiming_limits(0)),
            Ok(())
        );
    }

    #[test]
    fn fr_shot_017_missing_frames_do_not_end_the_tracking() {
        let result = |frames: &[i64], target: &dyn Fn(i64) -> bool, t_shot: i64| {
            let seen: Vec<i64> = frames.iter().copied().filter(|t| target(*t)).collect();
            aiming_context(&valid(&seen), frames, t_shot, aiming_limits(300))
        };
        let short = Err(AimingFailure::ShortTracking);
        let all = |_: i64| true;
        let times: Vec<i64> = (0..=300).map(|k| k * PERIOD).collect();
        let without = |from: i64, to: i64| -> Vec<i64> {
            let kept = times.iter().copied().filter(|t| !(from..to).contains(t));
            kept.collect()
        };
        // No frames from 200 ms to 260 ms: the time of the stall (70 ms,
        // from frame to frame) does not count.
        let stall = without(200_000, 260_000);
        assert_eq!(result(&stall, &all, 365_000), short);
        assert_eq!(result(&stall, &all, 375_000), Ok(()));
        // The limit of a stall is the gap that ends an aiming episode.
        assert_eq!(
            result(&without(500_000, 1_990_000), &all, 2_100_000),
            Ok(())
        );
        assert_eq!(result(&without(500_000, 2_010_000), &all, 2_100_000), short);
        // Frames without the target in the same gap: the gun left it.
        let away = |t: i64| !(150_000..260_000).contains(&t);
        assert_eq!(result(&stall, &away, 500_000), short);
        // A stall that lasts until the shot does not count as tracking.
        let until_shot: Vec<i64> = (0..=30).map(|k| k * PERIOD).collect();
        assert_eq!(result(&until_shot, &all, 500_000), Ok(()));
        let short_hold: Vec<i64> = (0..=29).map(|k| k * PERIOD).collect();
        assert_eq!(result(&short_hold, &all, 500_000), short);
        // The gun left the target before a stall: only the time after counts.
        let raised = |t: i64| t >= 260_000;
        assert_eq!(result(&stall, &raised, 500_000), short);
        assert_eq!(result(&stall, &raised, 565_000), Ok(()));
    }

    /// AT-SHOT-09: a bang without recoil motion (neighbour) → no_recoil.
    #[test]
    fn fr_shot_004_nfr_acc_007_at_shot_09_no_recoil_without_motion() {
        let samples = steady(200_000);
        let evidence = motion_evidence(&samples, 0, params());
        assert!(!evidence.confirmed(), "{evidence:?}");
        let MotionEvidence::None { max_speed_mm_s } = evidence else {
            panic!("expected no evidence");
        };
        assert!(max_speed_mm_s < 300.0);
    }

    /// AT-SHOT-10: recoil throws the target out of the frame 8 ms after
    /// t_shot → accepted by G7 condition (b).
    #[test]
    fn fr_shot_004_nfr_acc_007_at_shot_10_target_leaving_the_frame_confirms_recoil() {
        // Frames at −500..0 ms valid; from 8 ms on the frames are rejected
        // (no candidate) or not delivered at all.
        let mut samples = steady(0);
        for t in [8_000, 18_000] {
            samples.push(MotionSample {
                t_us: t,
                raw_mm: None,
                valid: false,
            });
        }
        assert_eq!(
            motion_evidence(&samples, 0, params()),
            MotionEvidence::LostAfterTracking { frames: 6 }
        );
        // Frames simply stop arriving: inferred lost frames count too.
        let lost = steady(0);
        assert!(motion_evidence(&lost, 0, params()).confirmed());
        // Without ≥ 100 ms of tracking before, losses do not confirm.
        let short: Vec<_> = lost.into_iter().filter(|s| s.t_us > -50_000).collect();
        assert!(!motion_evidence(&short, 0, params()).confirmed());
        // A single rejected frame among valid ones is not enough.
        let mut single = steady(100_000);
        let index = single.iter().position(|s| s.t_us == 20_000).expect("frame");
        single[index].valid = false;
        single[index].raw_mm = None;
        assert!(!motion_evidence(&single, 0, params()).confirmed());
    }

    #[test]
    fn fr_shot_004_g7_raw_speed_condition_a() {
        // The raw detection jumps 30 mm in one 10 ms frame (3000 mm/s),
        // rejected by the tracker's jump gate but still raw evidence.
        let mut samples = steady(100_000);
        let index = samples
            .iter()
            .position(|s| s.t_us == 20_000)
            .expect("frame");
        samples[index].raw_mm = Some([30.0, 0.0]);
        samples[index].valid = false;
        let evidence = motion_evidence(&samples, 0, params());
        let MotionEvidence::Speed { mm_s } = evidence else {
            panic!("expected speed evidence, got {evidence:?}");
        };
        assert!(mm_s > 2_900.0);
        // Motion that ended before t_shot does not count.
        let late = motion_evidence(&samples, 35_000, params());
        assert!(!late.confirmed(), "{late:?}");
    }

    /// AT-SHOT-07: shot time halfway between samples at (0,0) and (1,0)
    /// gives (0.5, 0); the time is onset + A/V offset + fire-mode delay.
    #[test]
    fn fr_shot_007_at_shot_07_position_halfway_between_samples() {
        let samples = [
            TimedSample {
                seq: 1,
                t_us: 1_000_000,
                x: 0.0,
                y: 0.0,
            },
            TimedSample {
                seq: 2,
                t_us: 1_010_000,
                x: 1.0,
                y: 0.0,
            },
        ];
        let t_shot = shot_time_us(990_000, 14_000, 1_000);
        assert_eq!(t_shot, 1_005_000);
        let limits = InterpolationLimits {
            gap_break_us: 40_000,
            interp_max_us: 25_000,
        };
        let ShotPosition::Interpolated { x, y, weight, .. } =
            shot_position(&samples, t_shot, limits, None).expect("position")
        else {
            panic!("not interpolated");
        };
        assert!((x - 0.5).abs() < 1e-12 && y.abs() < 1e-12);
        assert!((weight - 0.5).abs() < 1e-12);
    }
}
