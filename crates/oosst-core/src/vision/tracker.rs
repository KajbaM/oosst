//! Per-frame temporal pipeline: timestamp repair, search strategy, Kalman
//! ROI, validity gates, spike suppression and the aiming state machine
//! (FR-DET-007..010, FR-TRK-001/002; docs/08 §1, §3, §6, §7, §8.1).
//!
//! The station calls [`Tracker::process`] once per camera frame with the
//! fused detector. Every frame yields exactly one [`AimSample`] (A10: no
//! silent drops). With `gate.spike_filter` on, a *valid* sample is held for
//! one frame of look-ahead (docs/08 §6.2) and released by the next call;
//! rejected samples are released at once when nothing is held, so output
//! order always equals input order. Call [`Tracker::flush`] at the end of
//! the stream to release the held sample.

use super::aiming::{AimingMachine, AimingState, EpisodeEndReason, EpisodeEvent};
use super::kalman::ConstantVelocityKalman;
pub use super::tracker_io::*;
use super::types::{
    flags, AimSample, Candidate, Detector, Hints, LumaFrame, Purpose, Roi, ThresholdState,
};
use std::collections::VecDeque;

#[path = "rival.rs"]
mod rival;
use rival::RivalWatch;

/// Spike threshold window: median inter-frame step over the last 0.5 s
/// (docs/08 §6.2).
const SPIKE_WINDOW_US: i64 = 500_000;
/// Spike threshold J = max(3 px, 4 × median step) (docs/08 §6.2).
const SPIKE_MIN_J_PX: f64 = 3.0;
const SPIKE_STEP_FACTOR: f64 = 4.0;
/// Upper bound on the step history, so memory stays bounded even with
/// pathological timestamps (≥ 0.5 s at 2000 fps).
const MAX_STEPS: usize = 1_024;

/// A position fix of a (provisionally) valid sample.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fix {
    t_us: i64,
    u: f64,
    v: f64,
    r: f64,
}

impl Fix {
    fn dist(&self, u: f64, v: f64) -> f64 {
        libm::hypot(self.u - u, self.v - v)
    }
}

/// Motion state that a spike reclassification rolls back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Motion {
    kf: Option<ConstantVelocityKalman>,
    last_valid: Option<Fix>,
}

/// A valid sample held for one frame of look-ahead (docs/08 §6.2).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pending {
    sample: AimSample,
    fix: Fix,
    /// Motion before this sample was applied.
    before: Motion,
    /// The immediately preceding frame's fix, if that frame was valid.
    prev: Option<Fix>,
}

/// Search plan of one frame.
#[derive(Clone, Copy, Debug)]
struct Plan {
    mode: SearchMode,
    roi: Roi,
    predicted: Option<(f64, f64)>,
}

/// The temporal vision pipeline (FR-DET-007..010, FR-TRK-001/002).
#[derive(Clone, Debug)]
pub struct Tracker {
    config: TrackerConfig,
    machine: AimingMachine,
    counters: TrackerCounters,
    last_t_us: Option<i64>,
    /// The last frame time before the repair.
    last_frame_t_us: i64,
    /// Repaired times one after the other.
    repairs_in_row: u32,
    last_seq: Option<u64>,
    motion: Motion,
    /// Fix of the previous processed frame if it is (provisionally) valid.
    prev_fix: Option<Fix>,
    pending: Option<Pending>,
    /// (t_us, px) inter-frame steps between adjacent confirmed valid samples.
    steps: VecDeque<(i64, f64)>,
    scratch: Vec<f64>,
    /// The threshold of a disc that the search found, for the next frame
    /// (FR-DET-019).
    threshold: ThresholdState,
    last_frame: Option<FrameReport>,
    rival: RivalWatch,
    /// After a change to another disc, the samples up to this time are not
    /// valid, so the trace breaks (docs/08 §6.3).
    blocked_until_us: Option<i64>,
    /// The place of that disc. The next search prefers it.
    acquire_near: Option<(f64, f64)>,
    /// Time of the last released valid sample and the number of released
    /// samples after it that are not valid (FR-DET-010).
    last_released_valid_us: Option<i64>,
    not_valid_since: u32,
}

impl Tracker {
    pub fn new(config: TrackerConfig) -> Self {
        Self {
            machine: AimingMachine::new(config.aiming),
            config,
            counters: TrackerCounters::default(),
            last_t_us: None,
            last_frame_t_us: 0,
            repairs_in_row: 0,
            last_seq: None,
            motion: Motion::default(),
            prev_fix: None,
            pending: None,
            steps: VecDeque::with_capacity(MAX_STEPS),
            scratch: Vec::with_capacity(MAX_STEPS),
            threshold: ThresholdState::default(),
            last_frame: None,
            rival: RivalWatch::default(),
            blocked_until_us: None,
            acquire_near: None,
            last_released_valid_us: None,
            not_valid_since: 0,
        }
    }

    /// Applies new settings live (FR-DET-013); tracking state is kept.
    pub fn set_config(&mut self, config: TrackerConfig) {
        self.machine.set_config(config.aiming);
        self.config = config;
    }

    pub fn config(&self) -> &TrackerConfig {
        &self.config
    }

    pub fn state(&self) -> AimingState {
        self.machine.state()
    }

    pub fn counters(&self) -> &TrackerCounters {
        &self.counters
    }

    /// The last frame's search mode, ROI and prediction (docs/08 §8.2).
    pub fn last_frame(&self) -> Option<&FrameReport> {
        self.last_frame.as_ref()
    }

    /// Processes one frame (docs/08 §1, §3, §6). `t_us` is mid-exposure on
    /// the session clock, `seq` the driver sequence number. `acquirer` is
    /// used for full-frame searches (acquire and re-acquire, typically D3);
    /// `None` uses `detector` on the full frame.
    pub fn process(
        &mut self,
        frame: &LumaFrame<'_>,
        t_us: i64,
        seq: u64,
        detector: &dyn Detector,
        acquirer: Option<&dyn Detector>,
    ) -> Released {
        let mut base_flags = 0;
        let t = self.repair_time(t_us, &mut base_flags);
        self.count_sequence(seq);
        if !self.config.scale.radius_locked {
            base_flags |= flags::SCALE_UNLOCKED;
        }

        let plan = self.plan(frame, t);
        let mut report = FrameReport {
            seq,
            t_us: t,
            mode: plan.mode,
            roi: plan.roi,
            predicted: plan.predicted,
            reacquired: false,
        };
        let mut spike = false;
        let full_frame = acquirer.unwrap_or(detector);
        let first = match plan.mode {
            SearchMode::Track => detector,
            SearchMode::Acquire => full_frame,
        };
        let blocked = self.blocked_until_us.is_some_and(|until| t <= until);
        let mut outcome = if blocked {
            Outcome::BLOCKED
        } else {
            self.attempt(frame, &plan.roi, plan.predicted, first, t, &mut spike)
        };
        let mut acquired = plan.mode == SearchMode::Acquire && !blocked;
        if plan.mode == SearchMode::Track && outcome.reasons != 0 {
            report.reacquired = true;
            self.counters.reacquire_attempts += 1;
            let roi = frame.full_roi();
            let retry = self.attempt(frame, &roi, plan.predicted, full_frame, t, &mut spike);
            // Report the full-frame result when it found something.
            if retry.candidate.is_some() || outcome.candidate.is_none() {
                outcome = retry;
                acquired = true;
            }
        }
        let rival = (plan.mode == SearchMode::Track)
            .then(|| self.find_rival(frame, t, &outcome, acquirer))
            .flatten();
        if let Some(rival) = rival {
            self.acquire_near = Some((rival.u, rival.v));
            self.counters.rival_changes += 1;
            self.motion = Motion::default();
            self.blocked_until_us = Some(t.saturating_add(self.config.limits.gap_break_us));
            outcome = Outcome::BLOCKED;
        }
        if acquired {
            self.counters.acquire_frames += 1;
            base_flags |= flags::ACQUIRE;
        }
        self.last_frame = Some(report);
        self.threshold = ThresholdState {
            level: outcome
                .candidate
                .filter(|_| acquired && outcome.reasons == 0)
                .and_then(|disc| disc.quality.middle),
        };

        let mut sample = blank_sample(t, seq, base_flags);
        let mut fix = None;
        if let Some(c) = outcome.candidate {
            sample.u_px = c.u as f32;
            sample.v_px = c.v as f32;
            sample.r_px = c.r as f32;
            sample.conf = (c.confidence.clamp(0.0, 1.0) * 255.0).round() as u8;
            // The fused candidate has the mask of all methods that made it
            // (docs/08 §5); a single detector gives only its own bit.
            sample.methods = c.quality.methods | c.method.bit();
            if c.quality.border_touch {
                sample.flags |= flags::BORDER;
            }
            if outcome.reasons == 0 {
                fix = Some(Fix {
                    t_us: t,
                    u: c.u,
                    v: c.v,
                    r: c.r,
                });
            }
        }

        let mut released = Released::default();
        if let Some(pending) = self.pending.take() {
            let item = if spike {
                self.finish_spike(pending.sample)
            } else {
                self.confirm(&pending)
            };
            released.push(item);
        }

        let before = self.motion;
        let prev = if spike { None } else { self.prev_fix };
        match (fix, outcome.candidate) {
            (Some(fix), Some(c)) => {
                sample.flags |= flags::VALID;
                self.apply_valid(fix, c.confidence, plan.mode);
                self.prev_fix = Some(fix);
                let pending = Pending {
                    sample,
                    fix,
                    before,
                    prev,
                };
                if self.config.gate.spike_filter {
                    self.pending = Some(pending);
                    released.held = Some(self.provisional(&pending));
                    released.held_interpolated_join = self.would_join(&pending.sample);
                } else {
                    released.push(self.confirm(&pending));
                }
            }
            _ => {
                sample.flags |= flags::REJECTED | outcome.reasons;
                self.prev_fix = None;
                released.push(self.finish_rejected(sample));
            }
        }
        released
    }

    /// The held sample as a client may draw it before the look-ahead
    /// confirms it (FR-DET-009).
    fn provisional(&self, pending: &Pending) -> AimSample {
        let mut sample = pending.sample;
        if let Some(transform) = &self.config.transform {
            fill_mm(&mut sample, transform);
        }
        sample
    }

    /// The valid sample that waits for its look-ahead frame, if any.
    pub fn held(&self) -> Option<AimSample> {
        self.pending
            .as_ref()
            .map(|pending| self.provisional(pending))
    }

    /// Releases the held sample without look-ahead (end of stream).
    pub fn flush(&mut self) -> Released {
        let mut released = Released::default();
        if let Some(pending) = self.pending.take() {
            released.push(self.confirm(&pending));
        }
        released
    }

    /// Ends the open episode for an external reason (post-shot window,
    /// pause, session end; docs/08 §7). Flushes the held sample first so
    /// it belongs to the ending episode.
    pub fn end_episode(
        &mut self,
        t_us: i64,
        reason: EpisodeEndReason,
    ) -> (Released, Option<EpisodeEvent>) {
        let released = self.flush();
        (released, self.machine.end_episode(t_us, reason))
    }

    /// docs/08 §1: a non-monotonic timestamp becomes prev + nominal period.
    /// After two repairs in a row, frame times that increase show that an
    /// earlier time was too late. Then the step is half a period, until the
    /// sample times are the frame times again. With a full period, each
    /// later sample would keep the delay.
    fn repair_time(&mut self, t_us: i64, sample_flags: &mut u16) -> i64 {
        let t = match self.last_t_us {
            Some(prev) if t_us <= prev => {
                *sample_flags |= flags::TS_REPAIRED;
                self.counters.ts_repaired += 1;
                self.repairs_in_row = self.repairs_in_row.saturating_add(1);
                let period = self.config.frame_period_us.max(1);
                let catch_up = self.repairs_in_row > 2 && t_us > self.last_frame_t_us;
                let step = if catch_up { period / 2 } else { period };
                prev.saturating_add(step.max(1))
            }
            _ => {
                self.repairs_in_row = 0;
                t_us
            }
        };
        self.last_frame_t_us = t_us;
        self.last_t_us = Some(t);
        t
    }

    /// docs/08 §1: sequence gaps are dropped frames.
    fn count_sequence(&mut self, seq: u64) {
        match self.last_seq {
            Some(prev) if seq > prev => self.counters.dropped_frames += seq - prev - 1,
            Some(_) => self.counters.seq_anomalies += 1,
            None => {}
        }
        self.last_seq = Some(self.last_seq.map_or(seq, |prev| prev.max(seq)));
    }

    fn r_track(&self) -> Option<f64> {
        self.config
            .scale
            .r_expected
            .or(self.motion.last_valid.map(|fix| fix.r))
            .filter(|r| r.is_finite() && *r > 0.0)
    }

    /// docs/08 §3: track if a valid detection is at most `acquire_after_ms`
    /// old, else acquire on the full frame.
    fn plan(&self, frame: &LumaFrame<'_>, t: i64) -> Plan {
        let recent = self
            .motion
            .last_valid
            .is_some_and(|fix| t.saturating_sub(fix.t_us) <= self.config.acquire_after_us());
        match (recent, self.motion.kf, self.r_track()) {
            (true, Some(kf), Some(r)) => {
                let (u, v) = kf.predict(t);
                let half = self.config.tracking.roi_factor * r;
                Plan {
                    mode: SearchMode::Track,
                    roi: Roi::around(u, v, half, frame.width, frame.height),
                    predicted: Some((u, v)),
                }
            }
            _ => Plan {
                mode: SearchMode::Acquire,
                roi: frame.full_roi(),
                predicted: self.acquire_near,
            },
        }
    }

    /// One detector call plus gating (docs/08 §6.1). Also decides whether
    /// the held sample is a spike (§6.2), rolling the motion state back
    /// before gating this frame so the spike cannot bias the jump gate.
    fn attempt(
        &mut self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        predicted: Option<(f64, f64)>,
        detector: &dyn Detector,
        t: i64,
        spike: &mut bool,
    ) -> Outcome {
        let mut predicted = predicted;
        let candidate = if roi.is_empty() {
            None
        } else {
            let hints = Hints {
                r_expected: self.config.scale.r_expected,
                radius_locked: self.config.scale.radius_locked,
                predicted,
                initial: None,
                purpose: Purpose::Follow,
                threshold: self.threshold,
            };
            let candidates = detector.detect(frame, roi, &hints);
            let finite = candidates.iter().find(|c| is_finite(c)).copied();
            if finite.is_none() && !candidates.is_empty() {
                self.counters.non_finite_candidates += 1;
            }
            finite
        };
        let Some(c) = candidate else {
            return Outcome {
                candidate: None,
                reasons: flags::REJ_NO_CANDIDATE,
            };
        };
        let shape = self.shape_reasons(&c);
        if !*spike && shape == 0 && self.is_spike(&c) {
            *spike = true;
            if let Some(pending) = self.pending {
                self.motion = pending.before;
                predicted = predicted.and_then(|_| self.motion.kf.map(|kf| kf.predict(t)));
            }
        }
        Outcome {
            candidate: Some(c),
            reasons: shape | self.jump_reason(&c, predicted, t, frame.width),
        }
    }

    /// Confidence and radius gates (docs/08 §6.1 items 1–2).
    fn shape_reasons(&self, c: &Candidate) -> u16 {
        let gate = &self.config.gate;
        let mut reasons = 0;
        // NaN confidences never get here (`is_finite`).
        if c.confidence < gate.min_confidence {
            reasons |= flags::REJ_CONFIDENCE;
        }
        if let (true, Some(r_exp)) = (
            self.config.scale.radius_locked,
            self.config.scale.r_expected,
        ) {
            let deviation = (c.r - r_exp).abs() / r_exp;
            if r_exp > 0.0 && (deviation.is_nan() || deviation > gate.radius_pct / 100.0) {
                reasons |= flags::REJ_RADIUS;
            }
        }
        reasons
    }

    /// Jump gate (docs/08 §6.1 item 3, FR-DET-008): ‖c − c_pred‖ ≤
    /// max(`gate.jump_pct` · W / 100, v_max · Δt · s), W the frame `width`,
    /// Δt since the last valid sample. Without a scale only the `jump_pct`
    /// term applies; without a prediction (acquire) there is no jump gate.
    fn jump_reason(&self, c: &Candidate, predicted: Option<(f64, f64)>, t: i64, width: u32) -> u16 {
        let (Some((pu, pv)), Some(last)) = (predicted, self.motion.last_valid) else {
            return 0;
        };
        let gate = &self.config.gate;
        let dt_s = t.saturating_sub(last.t_us).max(0) as f64 * 1e-6;
        let speed = self
            .config
            .scale
            .px_per_mm
            .filter(|s| s.is_finite() && *s > 0.0)
            .map_or(0.0, |s| gate.v_max_mm_s * dt_s * s);
        let allowed = gate.jump_px(width).max(speed);
        if libm::hypot(c.u - pu, c.v - pv) <= allowed {
            0
        } else {
            flags::REJ_JUMP
        }
    }

    /// docs/08 §6.2: the held sample k is a spike if it lies more than J
    /// from the midpoint of its neighbours k−1 and k+1, while the
    /// neighbours lie within J of each other. Measuring against the
    /// midpoint makes the rule invariant to steady motion (Q-TRK-2).
    fn is_spike(&mut self, next: &Candidate) -> bool {
        let Some(pending) = self.pending else {
            return false;
        };
        let Some(prev) = pending.prev else {
            return false;
        };
        let j = self.spike_threshold();
        let k = pending.fix;
        let (mid_u, mid_v) = ((prev.u + next.u) * 0.5, (prev.v + next.v) * 0.5);
        k.dist(mid_u, mid_v) > j && prev.dist(next.u, next.v) < j
    }

    /// J = max(3 px, 4 × median inter-frame step over the 0.5 s before the
    /// held sample).
    fn spike_threshold(&mut self) -> f64 {
        let Some(pending) = self.pending else {
            return SPIKE_MIN_J_PX;
        };
        let since = pending.fix.t_us.saturating_sub(SPIKE_WINDOW_US);
        while self.steps.front().is_some_and(|&(t, _)| t < since) {
            self.steps.pop_front();
        }
        self.scratch.clear();
        self.scratch
            .extend(self.steps.iter().map(|&(_, step)| step));
        if self.scratch.is_empty() {
            return SPIKE_MIN_J_PX;
        }
        let mid = self.scratch.len() / 2;
        let (_, median, _) = self.scratch.select_nth_unstable_by(mid, f64::total_cmp);
        SPIKE_MIN_J_PX.max(SPIKE_STEP_FACTOR * *median)
    }

    /// Track mode (including a same-frame re-acquire, which passed the jump
    /// gate) updates the predictor; acquire mode restarts it.
    fn apply_valid(&mut self, fix: Fix, confidence: f64, mode: SearchMode) {
        let q = self.config.kf.q;
        match (self.motion.kf.as_mut(), mode) {
            (Some(kf), SearchMode::Track) => kf.update(fix.t_us, fix.u, fix.v, confidence, q),
            _ => {
                self.motion.kf = Some(ConstantVelocityKalman::new(
                    fix.t_us, fix.u, fix.v, confidence,
                ));
            }
        }
        self.motion.last_valid = Some(fix);
        self.acquire_near = None;
    }

    /// The held sample survived look-ahead: record its step and release it.
    fn confirm(&mut self, pending: &Pending) -> TrackedSample {
        if let Some(prev) = pending.prev {
            if self.steps.len() >= MAX_STEPS {
                self.steps.pop_front();
            }
            self.steps
                .push_back((pending.fix.t_us, prev.dist(pending.fix.u, pending.fix.v)));
        }
        self.counters.valid += 1;
        let sample = self.provisional(pending);
        self.release(sample)
    }

    fn finish_spike(&mut self, mut sample: AimSample) -> TrackedSample {
        sample.flags = (sample.flags & !flags::VALID) | flags::SPIKE | flags::REJECTED;
        sample.x_mm = f32::NAN;
        sample.y_mm = f32::NAN;
        self.counters.spikes += 1;
        let mut item = self.release(sample);
        item.retract_seq = Some(sample.seq);
        item
    }

    fn finish_rejected(&mut self, sample: AimSample) -> TrackedSample {
        let c = &mut self.counters;
        c.rejected += 1;
        let count = |bit: u16| u64::from(sample.flags & bit != 0);
        c.rej_confidence += count(flags::REJ_CONFIDENCE);
        // The sample keeps the confidence in steps of 1/255.
        if f64::from(sample.conf) < FAINT_CONFIDENCE * 255.0 {
            c.rej_faint += count(flags::REJ_CONFIDENCE);
        }
        c.rej_radius += count(flags::REJ_RADIUS);
        c.rej_jump += count(flags::REJ_JUMP);
        c.rej_no_candidate += count(flags::REJ_NO_CANDIDATE);
        self.release(sample)
    }

    /// docs/08 §6.3: a valid sample that does not start a segment joins
    /// the previous valid sample across frames without a valid sample,
    /// within `interp_max`.
    fn joins(&self, sample: &AimSample, segment_start: bool) -> bool {
        sample.is_valid()
            && !segment_start
            && self.not_valid_since > 0
            && self.last_released_valid_us.is_some_and(|last| {
                sample.t_us.saturating_sub(last) <= self.config.limits.interp_max_us
            })
    }

    /// The join of the held sample if the next call releases it as valid
    /// (FR-DET-009, FR-DET-010). Nothing is released between the hold and
    /// that release, so a copy of the aiming machine gives the result.
    fn would_join(&self, sample: &AimSample) -> bool {
        let segment_start = self.machine.clone().observe(sample).segment_start;
        self.joins(sample, segment_start)
    }

    fn release(&mut self, sample: AimSample) -> TrackedSample {
        self.counters.processed += 1;
        let observation = self.machine.observe(&sample);
        if observation.segment_start {
            self.counters.segments += 1;
        }
        let interpolated_join = self.joins(&sample, observation.segment_start);
        if sample.is_valid() {
            // After a longer time, the gun was away from the target.
            let trace_gap_us = self.config.aiming.trace_gap_us;
            let in_aim = |last: i64| sample.t_us.saturating_sub(last) <= trace_gap_us;
            if self.last_released_valid_us.is_some_and(in_aim) {
                self.counters.lost_in_aim += u64::from(self.not_valid_since);
            }
            self.last_released_valid_us = Some(sample.t_us);
            self.not_valid_since = 0;
        } else {
            self.not_valid_since = self.not_valid_since.saturating_add(1);
        }
        TrackedSample {
            sample,
            state: observation.state,
            segment_start: observation.segment_start,
            ended: observation.ended,
            started: observation.started,
            retract_seq: None,
            interpolated_join,
        }
    }
}

/// Result of one detector call after gating.
#[derive(Clone, Copy, Debug)]
struct Outcome {
    candidate: Option<Candidate>,
    /// `REJ_*` bits; 0 = passes every gate.
    reasons: u16,
}

impl Outcome {
    /// No position in the time after a change to another disc.
    const BLOCKED: Self = Self {
        candidate: None,
        reasons: flags::REJ_JUMP,
    };
}

fn is_finite(c: &Candidate) -> bool {
    c.u.is_finite() && c.v.is_finite() && c.r.is_finite() && !c.confidence.is_nan()
}

fn blank_sample(t_us: i64, seq: u64, sample_flags: u16) -> AimSample {
    AimSample {
        t_us,
        seq,
        x_mm: f32::NAN,
        y_mm: f32::NAN,
        u_px: f32::NAN,
        v_px: f32::NAN,
        r_px: f32::NAN,
        conf: 0,
        methods: 0,
        flags: sample_flags,
    }
}

#[cfg(test)]
#[path = "rival_tests.rs"]
mod rival_tests;
