//! Tracker tests (FR-DET-007..010, FR-TRK-001/002, docs/08 §1, §3, §6, §7,
//! §10). Detectors here are test doubles: a scripted candidate source and
//! the pre-M2 `detect_dark_circle` prototype on synthetic frames.

use super::synth::{render, SynthParams};
use super::*;
use crate::geometry::AimTransform;
use crate::settings::{CalibrationSettings, OrientationSettings, Settings};
use proptest::prelude::*;
use std::cell::RefCell;

const PERIOD: i64 = 10_000;

/// Returns the candidates set for the current frame whose centre lies in
/// the searched ROI, best first.
struct Scripted {
    next: RefCell<Vec<Candidate>>,
}

impl Scripted {
    fn new() -> Self {
        Self {
            next: RefCell::new(Vec::new()),
        }
    }

    fn set(&self, candidates: Vec<Candidate>) {
        *self.next.borrow_mut() = candidates;
    }
}

impl Detector for Scripted {
    fn method(&self) -> Method {
        Method::D1
    }

    fn detect(&self, _frame: &LumaFrame<'_>, roi: &Roi, _hints: &Hints) -> Vec<Candidate> {
        self.next
            .borrow()
            .iter()
            .filter(|c| {
                !(c.u.is_finite() && c.v.is_finite())
                    || (c.u >= f64::from(roi.x0)
                        && c.u < f64::from(roi.x1)
                        && c.v >= f64::from(roi.y0)
                        && c.v < f64::from(roi.y1))
            })
            .copied()
            .collect()
    }
}

/// `detect_dark_circle` on the ROI crop, in raw-image coordinates (pixel
/// centre = integer index, docs/10 §2), matching `synth`.
struct DarkCircle;

impl Detector for DarkCircle {
    fn method(&self) -> Method {
        Method::D1
    }

    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, _hints: &Hints) -> Vec<Candidate> {
        let mut crop = Vec::with_capacity((roi.width() * roi.height()) as usize);
        for y in roi.y0..roi.y1 {
            crop.extend((roi.x0..roi.x1).map(|x| frame.at(x, y)));
        }
        detect_dark_circle(&crop, roi.width(), roi.height(), 110)
            .map(|d| {
                let (u, v, r) = (
                    d.center_x_px + f64::from(roi.x0),
                    d.center_y_px + f64::from(roi.y0),
                    d.radius_px,
                );
                let border = u - r < f64::from(roi.x0) + 1.0
                    || v - r < f64::from(roi.y0) + 1.0
                    || u + r > f64::from(roi.x1) - 1.0
                    || v + r > f64::from(roi.y1) - 1.0;
                Candidate {
                    u,
                    v,
                    r,
                    confidence: d.confidence,
                    method: Method::D1,
                    quality: Quality {
                        border_touch: border,
                        ..Quality::default()
                    },
                }
            })
            .into_iter()
            .collect()
    }
}

fn cand(u: f64, v: f64, r: f64, confidence: f64) -> Candidate {
    Candidate {
        u,
        v,
        r,
        confidence,
        method: Method::D1,
        quality: Quality::default(),
    }
}

fn config(scale: ScaleHints, spike_filter: bool) -> TrackerConfig {
    let mut settings = Settings::default();
    settings.gate.spike_filter = spike_filter;
    TrackerConfig::from_settings(&settings, PERIOD, scale).unwrap()
}

/// Locked scale, s = 2 px/mm, r_expected = 20 px: the v_max term allows
/// 2000 mm/s · 10 ms · 2 px/mm = 40 px per frame.
const LOCKED: ScaleHints = ScaleHints {
    r_expected: Some(20.0),
    radius_locked: true,
    px_per_mm: Some(2.0),
};

const UNLOCKED: ScaleHints = ScaleHints {
    r_expected: None,
    radius_locked: false,
    px_per_mm: None,
};

struct Run {
    tracker: Tracker,
    det: Scripted,
    width: u32,
    height: u32,
    blank: Vec<u8>,
    k: i64,
    out: Vec<TrackedSample>,
}

impl Run {
    fn new(config: TrackerConfig) -> Self {
        Self::with_size(config, 640, 480)
    }

    fn with_size(config: TrackerConfig, width: u32, height: u32) -> Self {
        Self {
            tracker: Tracker::new(config),
            det: Scripted::new(),
            width,
            height,
            blank: vec![200; (width * height) as usize],
            k: 0,
            out: Vec::new(),
        }
    }

    /// Processes one frame at t = k·PERIOD with the given candidates and
    /// returns how many samples were released.
    fn frame(&mut self, candidates: Vec<Candidate>) -> usize {
        self.det.set(candidates);
        let frame = LumaFrame::packed(self.width, self.height, &self.blank).unwrap();
        let released =
            self.tracker
                .process(&frame, self.k * PERIOD, self.k as u64, &self.det, None);
        self.k += 1;
        self.out.extend(released.iter().copied());
        released.len()
    }

    fn flush(&mut self) {
        let released = self.tracker.flush();
        self.out.extend(released.iter().copied());
    }

    fn sample(&self, seq: u64) -> AimSample {
        self.out
            .iter()
            .find(|s| s.sample.seq == seq)
            .map(|s| s.sample)
            .unwrap()
    }
}

fn assert_counters_add_up(c: &TrackerCounters) {
    assert_eq!(c.processed, c.valid + c.rejected + c.spikes, "{c:?}");
}

#[test]
fn fr_det_009_scripted_one_frame_spike_is_reclassified_and_retracted() {
    let mut run = Run::new(config(LOCKED, true));
    for k in 0..20 {
        run.frame(vec![cand(300.0 + 0.5 * k as f64, 200.0, 20.0, 0.9)]);
    }
    // One frame 30 px away: inside the 40 px jump allowance, so only the
    // spike filter can catch it (docs/08 §10).
    assert_eq!(run.frame(vec![cand(340.0, 200.0, 20.0, 0.9)]), 1);
    assert_eq!(run.frame(vec![cand(310.5, 200.0, 20.0, 0.9)]), 1);
    run.frame(vec![cand(311.0, 200.0, 20.0, 0.9)]);
    let predicted = run.tracker.last_frame().unwrap().predicted.unwrap();
    assert!(
        (predicted.0 - 311.0).abs() < 1.0,
        "predictor not polluted: {predicted:?}"
    );
    run.flush();
    let spike = run.sample(20);
    assert_eq!(
        spike.flags & (flags::SPIKE | flags::REJECTED | flags::VALID),
        flags::SPIKE | flags::REJECTED
    );
    assert!(spike.x_mm.is_nan());
    assert!(run
        .out
        .iter()
        .filter(|s| s.sample.is_valid())
        .all(|s| s.sample.u_px < 320.0));
    let c = run.tracker.counters();
    assert_eq!((c.spikes, c.valid, c.rejected), (1, 22, 0));
    assert_counters_add_up(c);
}

#[test]
fn fr_det_009_held_sample_is_provisional_and_a_spike_retracts_its_seq() {
    let mut run = Run::new(config(LOCKED, true));
    let blank = vec![200; 640 * 480];
    let frame = LumaFrame::packed(640, 480, &blank).unwrap();
    let step = |run: &mut Run, u: f64| {
        run.det.set(vec![cand(u, 200.0, 20.0, 0.9)]);
        let k = run.k;
        run.k += 1;
        let released = run
            .tracker
            .process(&frame, k * PERIOD, k as u64, &run.det, None);
        run.out.extend(released.iter().copied());
        released
    };
    for k in 0..10 {
        let released = step(&mut run, 300.0 + 0.5 * f64::from(k));
        // The new valid sample waits for its look-ahead frame.
        let held = released.held.expect("held sample");
        assert_eq!(held.seq, k as u64);
        assert!(held.is_valid());
        assert_eq!(run.tracker.held().map(|s| s.seq), Some(held.seq));
        assert!(released.iter().all(|s| s.retract_seq.is_none()));
    }
    // Frame 10 is 30 px off the path: it is provisional first.
    let released = step(&mut run, 340.0);
    assert_eq!(released.held.map(|s| s.seq), Some(10));
    // Frame 11 is back on the path: frame 10 is released as a spike.
    let released = step(&mut run, 305.5);
    let spike = released.iter().next().expect("spike released");
    assert_eq!(spike.sample.seq, 10);
    assert_eq!(spike.retract_seq, Some(10));
    assert_ne!(spike.sample.flags & flags::SPIKE, 0);
    assert_eq!(released.held.map(|s| s.seq), Some(11));
    // Rejected samples are not held.
    let released = step(&mut run, f64::NAN);
    assert!(released.held.is_none() && run.tracker.held().is_none());
    // Without the spike filter nothing is held.
    let mut direct = Run::new(config(LOCKED, false));
    direct.det.set(vec![cand(300.0, 200.0, 20.0, 0.9)]);
    let released = direct.tracker.process(&frame, 0, 0, &direct.det, None);
    assert_eq!((released.len(), released.held), (1, None));
}

#[test]
fn fr_det_010_short_gaps_mark_an_interpolated_join_and_long_gaps_do_not() {
    // 100 fps: interp_max 25 ms bridges one missing frame (20 ms), not two.
    let mut run = Run::new(config(LOCKED, false));
    let on = |k: i64| vec![cand(300.0 + 0.5 * k as f64, 200.0, 20.0, 0.9)];
    for k in 0..6 {
        run.frame(on(k));
    }
    run.frame(vec![]); // 6: no candidate
    run.frame(on(7));
    run.frame(vec![]); // 8
    run.frame(vec![]); // 9
    run.frame(on(10));
    run.frame(on(11));
    let joins: Vec<u64> = run
        .out
        .iter()
        .filter(|s| s.interpolated_join)
        .map(|s| s.sample.seq)
        .collect();
    assert_eq!(joins, [7]);
    // The longer gap (30 ms) is joined solid: it is shorter than
    // gap_break (40 ms), so no new segment starts.
    let ten = run.out.iter().find(|s| s.sample.seq == 10).unwrap();
    assert!(!ten.segment_start && !ten.interpolated_join);
    // The metric samples interpolate exactly the marked gap.
    let samples: Vec<AimSample> = run.out.iter().map(|s| s.sample).collect();
    let metric = super::gaps::metric_samples(&samples, &run.tracker.config().limits);
    let fills: Vec<u64> = metric
        .iter()
        .filter(|s| s.flags & flags::INTERPOLATED != 0)
        .map(|s| s.seq)
        .collect();
    assert_eq!(fills, [6]);
}

/// FR-DET-009, FR-DET-010: the held sample predicts the interpolated join
/// of its later release, so a provisional sample is drawn as it will be.
#[test]
fn fr_det_009_held_sample_predicts_its_interpolated_join() {
    let mut run = Run::new(config(LOCKED, true));
    let blank = vec![200; 640 * 480];
    let frame = LumaFrame::packed(640, 480, &blank).unwrap();
    let mut predicted = Vec::new();
    for k in 0..14_i64 {
        let candidates = match k {
            6 | 9 | 10 => vec![],
            _ => vec![cand(300.0 + 0.5 * k as f64, 200.0, 20.0, 0.9)],
        };
        run.det.set(candidates);
        let released = run
            .tracker
            .process(&frame, k * PERIOD, k as u64, &run.det, None);
        run.out.extend(released.iter().copied());
        if let Some(held) = released.held {
            predicted.push((held.seq, released.held_interpolated_join));
        }
    }
    run.flush();
    let actual: Vec<(u64, bool)> = run
        .out
        .iter()
        .filter(|s| s.sample.is_valid())
        .map(|s| (s.sample.seq, s.interpolated_join))
        .collect();
    assert_eq!(predicted, actual);
    assert!(actual.contains(&(7, true)));
}

#[test]
fn fr_det_009_spike_during_steady_motion_is_caught() {
    // 3 px/frame sway: the original §6.2 neighbour test (‖k+1 − k−1‖ <
    // J/2 = 2·step) sat exactly on its boundary and missed this spike.
    let mut run = Run::new(config(LOCKED, true));
    for k in 0..12 {
        let u = 300.0 + 3.0 * f64::from(k);
        let u = if k == 8 { u + 25.0 } else { u };
        run.frame(vec![cand(u, 200.0, 20.0, 0.9)]);
    }
    run.flush();
    assert!(
        run.sample(8).flags & flags::SPIKE != 0,
        "{:?}",
        run.sample(8)
    );
    let c = run.tracker.counters();
    assert_eq!((c.spikes, c.valid), (1, 11));
}

#[test]
fn fr_det_009_spike_filter_delays_valid_samples_by_one_frame_only() {
    let mut on = Run::new(config(LOCKED, true));
    let mut off = Run::new(config(LOCKED, false));
    for run in [&mut on, &mut off] {
        run.frame(vec![cand(300.0, 200.0, 20.0, 0.9)]);
    }
    assert_eq!(on.out.len(), 0, "held for look-ahead");
    assert_eq!(off.out.len(), 1);
    assert_eq!(on.frame(vec![]), 2, "held valid + this rejected");
    assert_eq!(on.out[0].sample.seq, 0);
    // Filter off: the one-frame jump stays valid.
    off.frame(vec![cand(340.0, 200.0, 20.0, 0.9)]);
    off.frame(vec![cand(300.0, 200.0, 20.0, 0.9)]);
    assert!(off.sample(1).is_valid());
    // A real step that stays is not a spike.
    let mut step = Run::new(config(LOCKED, true));
    for u in [300.0, 300.5, 330.0, 330.5, 331.0] {
        step.frame(vec![cand(u, 200.0, 20.0, 0.9)]);
    }
    step.flush();
    assert!(step.out.iter().all(|s| s.sample.is_valid()));
}

#[test]
fn fr_det_009_one_frame_impostor_30px_away_never_appears_in_output() {
    // docs/08 §10 on synthetic frames: the disk drifts 1 px/frame; on one
    // frame the dark disk appears 30 px away (an impostor blob).
    let base = SynthParams {
        width: 320,
        height: 240,
        u: 120.0,
        v: 120.0,
        r: 20.0,
        noise_sigma: 2.0,
        ..SynthParams::default()
    };
    let mut tracker = Tracker::new(config(LOCKED, true));
    let mut out = Vec::new();
    let truth = |k: i64| 120.0 + k as f64;
    for k in 0..16_i64 {
        let params = SynthParams {
            u: if k == 10 { truth(k) + 30.0 } else { truth(k) },
            seed: k as u64,
            ..base.clone()
        };
        let data = render(&params);
        let frame = LumaFrame::packed(320, 240, &data).unwrap();
        out.extend(
            tracker
                .process(&frame, k * PERIOD, k as u64, &DarkCircle, None)
                .iter()
                .copied(),
        );
    }
    out.extend(tracker.flush().iter().copied());
    assert_eq!(out.len(), 16);
    let impostor = out[10].sample;
    assert!(!impostor.is_valid() && impostor.flags & (flags::SPIKE | flags::REJECTED) != 0);
    for (k, s) in out.iter().enumerate().filter(|(_, s)| s.sample.is_valid()) {
        assert!(
            (f64::from(s.sample.u_px) - truth(k as i64)).abs() < 1.0,
            "frame {k}: {:?}",
            s.sample
        );
    }
    assert_eq!(out.iter().filter(|s| s.sample.is_valid()).count(), 15);
    // The 30 px blob lies outside the track ROI, is found by the same-frame
    // full-frame re-acquire, passes the 40 px jump gate and is then
    // reclassified by the look-ahead.
    assert_eq!(impostor.flags & flags::SPIKE, flags::SPIKE);
    assert_eq!(tracker.counters().spikes, 1);
    assert_counters_add_up(tracker.counters());
}

#[test]
fn fr_det_008_fr_det_014_each_gate_rejects_with_its_reason_flag() {
    let mut run = Run::new(config(LOCKED, true));
    let track = |run: &mut Run, n: usize| {
        for _ in 0..n {
            run.frame(vec![cand(300.0, 200.0, 20.0, 0.9)]);
        }
    };
    track(&mut run, 3);
    run.frame(vec![cand(300.0, 200.0, 20.0, 0.3)]); // seq 3
    track(&mut run, 2);
    run.frame(vec![cand(300.0, 200.0, 25.0, 0.9)]); // seq 6: +25 % radius
    track(&mut run, 2);
    run.frame(vec![cand(345.0, 200.0, 20.0, 0.9)]); // seq 9: 45 px > 40 px
    track(&mut run, 2);
    run.frame(vec![]); // seq 12
    run.frame(vec![cand(300.0, 200.0, 30.0, 0.1)]); // seq 13: two reasons
    track(&mut run, 1);
    run.flush();
    let expect = [
        (3, flags::REJ_CONFIDENCE),
        (6, flags::REJ_RADIUS),
        (9, flags::REJ_JUMP),
        (12, flags::REJ_NO_CANDIDATE),
        (13, flags::REJ_CONFIDENCE | flags::REJ_RADIUS),
    ];
    for (seq, reasons) in expect {
        let s = run.sample(seq);
        assert_eq!(
            s.flags & 0x0F03,
            flags::REJECTED | reasons,
            "seq {seq}: {:#06x}",
            s.flags
        );
        assert!(s.x_mm.is_nan() && s.y_mm.is_nan());
    }
    // Rejected candidates keep their raw detection for diagnostics (A9).
    assert_eq!(run.sample(9).u_px, 345.0);
    assert!(run.sample(12).u_px.is_nan());
    let c = run.tracker.counters();
    assert_eq!(run.out.len() as u64, c.processed);
    assert_eq!((c.rejected, c.valid, c.spikes), (5, 10, 0));
    assert_eq!(
        (
            c.rej_confidence,
            c.rej_radius,
            c.rej_jump,
            c.rej_no_candidate
        ),
        (2, 2, 1, 1)
    );
    assert_counters_add_up(c);
}

/// FR-DET-014: a disc of blank paper is not a target with a low confidence.
#[test]
fn fr_det_014_a_faint_disc_counts_as_no_target() {
    let mut run = Run::new(config(LOCKED, true));
    for confidence in [0.0, 0.02, 0.08, 0.4, 0.9] {
        run.frame(vec![cand(300.0, 200.0, 20.0, confidence)]);
    }
    run.frame(vec![]);
    run.flush();
    let c = run.tracker.counters();
    assert_eq!(
        (c.rej_confidence, c.rej_faint, c.rej_no_candidate, c.valid),
        (4, 2, 1, 1)
    );
    assert_counters_add_up(c);
}

/// FR-DET-013: a changed gate applies to the next frame, and the tracker
/// keeps its state, its open episode and its counters.
#[test]
fn fr_det_013_set_config_applies_to_the_next_frame_and_keeps_the_state() {
    let mut run = Run::new(config(LOCKED, false));
    let candidate = || vec![cand(300.0, 200.0, 20.0, 0.6)];
    for _ in 0..10 {
        run.frame(candidate());
    }
    let state = run.tracker.state();
    assert_eq!(state, AimingState::Tracking);

    let mut settings = Settings::default();
    settings.gate.spike_filter = false;
    settings.gate.min_confidence = 0.7;
    let strict = TrackerConfig::from_settings(&settings, PERIOD, LOCKED).unwrap();
    run.tracker.set_config(strict);
    assert_eq!(run.tracker.state(), state);
    assert_eq!(run.tracker.counters().processed, 10);

    run.frame(candidate()); // seq 10: the same detection is now too weak
    assert_ne!(run.sample(9).flags & flags::VALID, 0);
    assert_ne!(run.sample(10).flags & flags::REJ_CONFIDENCE, 0);
    run.tracker.set_config(config(LOCKED, false));
    run.frame(candidate()); // seq 11
    assert_ne!(run.sample(11).flags & flags::VALID, 0);
    run.flush();
    let started = run.out.iter().filter(|s| s.started.is_some()).count();
    let ended = run.out.iter().filter(|s| s.ended.is_some()).count();
    assert_eq!((started, ended), (1, 0), "one episode, still open");
    assert_eq!(run.tracker.state(), state);
}

#[test]
fn fr_det_008_jump_allowance_needs_the_scale_and_grows_with_time() {
    // Without a scale only `gate.jump_pct` of the 640 px frame applies
    // (measured against the Kalman prediction); SCALE_UNLOCKED is set and
    // the radius gate is off.
    let mut run = Run::new(config(UNLOCKED, false));
    let jump = Settings::default().gate.jump_px(640);
    run.frame(vec![cand(300.0, 200.0, 20.0, 0.9)]);
    run.frame(vec![cand(300.0 + jump - 0.5, 200.0, 60.0, 0.9)]);
    // The predictor now expects ≈ 300 + 2·(jump − 0.5); jumping back to
    // 300 is more than `jump` away from the prediction.
    run.frame(vec![cand(300.0, 200.0, 20.0, 0.9)]);
    assert!(run.sample(1).is_valid());
    assert_eq!(run.sample(2).flags & flags::REJ_JUMP, flags::REJ_JUMP);
    assert!(run
        .out
        .iter()
        .all(|s| s.sample.flags & flags::SCALE_UNLOCKED != 0));
    // With s = 2 px/mm: 50 px fails after 10 ms (40 px) but passes after
    // two rejected frames (Δt = 30 ms → 120 px).
    let mut run = Run::new(config(LOCKED, false));
    run.frame(vec![cand(300.0, 200.0, 20.0, 0.9)]);
    run.frame(vec![cand(350.0, 200.0, 20.0, 0.9)]);
    run.frame(vec![]);
    run.frame(vec![cand(350.0, 200.0, 20.0, 0.9)]);
    assert_eq!(run.sample(1).flags & flags::REJ_JUMP, flags::REJ_JUMP);
    assert!(run.sample(3).is_valid());
    assert!(run
        .out
        .iter()
        .all(|s| s.sample.flags & flags::SCALE_UNLOCKED == 0));
}

/// "Jump tolerance relative to the image width": `gate.jump_pct` 3
/// without a scale allows 38.4 px at 1280 px and 19.2 px at 640 px.
#[test]
fn fr_det_008_jump_gate_scales_with_frame_width() {
    assert_eq!(Settings::default().gate.jump_pct, 3.0);
    for (width, height, limit) in [(1280, 720, 38.4), (640, 480, 19.2)] {
        for (step, rejected) in [(limit - 0.1, false), (limit + 0.1, true)] {
            let mut run = Run::with_size(config(UNLOCKED, false), width, height);
            run.frame(vec![cand(300.0, 200.0, 20.0, 0.9)]);
            run.frame(vec![cand(300.0 + step, 200.0, 20.0, 0.9)]);
            run.flush();
            assert!(run.sample(0).is_valid());
            assert_eq!(
                run.sample(1).flags & flags::REJ_JUMP != 0,
                rejected,
                "width {width} px, step {step} px"
            );
        }
    }
}

#[test]
fn fr_cap_003_timestamps_are_repaired_and_dropped_frames_counted() {
    let mut tracker = Tracker::new(config(LOCKED, false));
    let det = Scripted::new();
    let blank = vec![200; 64 * 64];
    let frame = LumaFrame::packed(64, 64, &blank).unwrap();
    let mut out = Vec::new();
    for (t, seq) in [
        (0, 0),
        (10_000, 1),
        (5_000, 2),
        (20_000, 5),
        (40_000, 5),
        (50_000, 6),
    ] {
        out.extend(
            tracker
                .process(&frame, t, seq, &det, None)
                .iter()
                .map(|s| s.sample),
        );
    }
    let times: Vec<i64> = out.iter().map(|s| s.t_us).collect();
    assert_eq!(times, [0, 10_000, 20_000, 30_000, 40_000, 50_000]);
    let repaired: Vec<bool> = out
        .iter()
        .map(|s| s.flags & flags::TS_REPAIRED != 0)
        .collect();
    assert_eq!(repaired, [false, false, true, true, false, false]);
    let c = tracker.counters();
    assert_eq!(
        (c.ts_repaired, c.dropped_frames, c.seq_anomalies),
        (2, 2, 1)
    );
    assert_eq!(c.rej_no_candidate, 6, "no target is still a sample (A10)");
}

/// One frame has a time that is 25 ms too late, for example its arrival time
/// after a wrong driver time. The sample times come back to the frame times.
#[test]
fn fr_cap_003_one_late_time_does_not_delay_the_later_samples() {
    let mut tracker = Tracker::new(config(LOCKED, false));
    let det = Scripted::new();
    let blank = vec![200; 64 * 64];
    let frame = LumaFrame::packed(64, 64, &blank).unwrap();
    let mut times = Vec::new();
    for k in 0..20 {
        let late = if k == 2 { 25_000 } else { 0 };
        let released = tracker.process(&frame, k * 10_000 + late, k as u64, &det, None);
        times.extend(released.iter().map(|s| s.sample.t_us));
    }
    assert!(times.windows(2).all(|pair| pair[0] < pair[1]), "{times:?}");
    assert_eq!(times[2..6], [45_000, 55_000, 65_000, 70_000]);
    assert_eq!(times[9..], (9..20).map(|k| k * 10_000).collect::<Vec<_>>());
    assert_eq!(tracker.counters().ts_repaired, 6);
}

/// Renders the disk at (u, v), or blank paper when `u` is `None`.
fn synth_frame(u: Option<(f64, f64)>, seed: u64) -> Vec<u8> {
    let params = SynthParams {
        width: 320,
        height: 240,
        r: 20.0,
        noise_sigma: 2.0,
        seed,
        ..SynthParams::default()
    };
    match u {
        Some((u, v)) => render(&SynthParams { u, v, ..params }),
        None => render(&SynthParams {
            u: -1e3,
            v: -1e3,
            ..params
        }),
    }
}

#[test]
fn fr_det_007_roi_follows_a_moving_disk_and_reacquires_after_loss() {
    let mut tracker = Tracker::new(config(LOCKED, true));
    let at = |k: i64| (60.0 + 3.0 * k as f64, 100.0 + 1.5 * k as f64);
    let mut out = Vec::new();
    let mut step = |tracker: &mut Tracker, k: i64, pos: Option<(f64, f64)>| {
        let data = synth_frame(pos, k as u64);
        let frame = LumaFrame::packed(320, 240, &data).unwrap();
        out.extend(
            tracker
                .process(&frame, k * PERIOD, k as u64, &DarkCircle, None)
                .iter()
                .copied(),
        );
        *tracker.last_frame().unwrap()
    };
    let first = step(&mut tracker, 0, Some(at(0)));
    assert_eq!(first.mode, SearchMode::Acquire);
    for k in 1..30 {
        let report = step(&mut tracker, k, Some(at(k)));
        assert_eq!(report.mode, SearchMode::Track, "frame {k}");
        assert!(!report.reacquired);
        let (u, v) = at(k);
        let roi = report.roi;
        assert!(roi.width() < 100 && f64::from(roi.x0) < u && u < f64::from(roi.x1));
        assert!(f64::from(roi.y0) < v && v < f64::from(roi.y1));
        if k > 5 {
            let (pu, pv) = report.predicted.unwrap();
            assert!((pu - u).abs() < 1.0 && (pv - v).abs() < 1.0, "frame {k}");
        }
    }
    // The disk leaves the frame: track + same-frame re-acquire until
    // acquire_after_ms has passed, then acquire mode.
    let acquire_after = i64::from(Settings::default().tracking.acquire_after_ms) * 1_000;
    let last_valid = 29;
    let mut k = 30;
    while k * PERIOD - last_valid * PERIOD <= acquire_after {
        let report = step(&mut tracker, k, None);
        assert_eq!(report.mode, SearchMode::Track, "frame {k}");
        assert!(report.reacquired);
        k += 1;
    }
    for _ in 0..5 {
        assert_eq!(step(&mut tracker, k, None).mode, SearchMode::Acquire);
        k += 1;
    }
    // It returns somewhere else: acquired on the first frame.
    let back = (250.0, 60.0);
    let returned = k;
    step(&mut tracker, k, Some(back));
    k += 1;
    let report = step(&mut tracker, k, Some(back));
    assert_eq!(report.mode, SearchMode::Track);
    out.extend(tracker.flush().iter().copied());
    let s = out
        .iter()
        .find(|s| s.sample.seq == returned as u64)
        .unwrap()
        .sample;
    assert!(s.is_valid() && s.flags & flags::ACQUIRE != 0);
    assert!((f64::from(s.u_px) - back.0).abs() < 1.0);
    let lost: Vec<&TrackedSample> = out
        .iter()
        .filter(|s| (30..returned as u64).contains(&s.sample.seq))
        .collect();
    assert!(lost
        .iter()
        .all(|s| s.sample.flags & flags::REJ_NO_CANDIDATE != 0));
    assert!(out[1..30].iter().all(|s| s.sample.is_valid()));
    let c = tracker.counters();
    assert_eq!(c.processed, out.len() as u64);
    assert_counters_add_up(c);
}

#[test]
fn fr_trk_002_tracker_emits_episode_boundaries_with_trace_gap() {
    let mut run = Run::new(config(LOCKED, true));
    let acq = Settings::default().tracking.acq_frames as usize;
    let trace_gap = i64::from(Settings::default().trace.trace_gap_ms) * 1_000;
    for _ in 0..10 {
        run.frame(vec![cand(300.0, 200.0, 20.0, 0.9)]);
    }
    let lost_frames = trace_gap / PERIOD + 2;
    for _ in 0..lost_frames {
        run.frame(vec![]);
    }
    run.flush();
    let started: Vec<_> = run.out.iter().filter_map(|s| s.started).collect();
    let ended: Vec<_> = run.out.iter().filter_map(|s| s.ended).collect();
    assert_eq!(
        started,
        [EpisodeEvent::Started {
            index: 0,
            start_t_us: 0,
            start_seq: 0
        }]
    );
    assert!(run.out[acq - 1].started.is_some());
    let [EpisodeEvent::Ended {
        end_t_us,
        reason,
        valid_samples,
        ..
    }] = ended[..]
    else {
        panic!("one end: {ended:?}");
    };
    assert_eq!(
        (end_t_us, reason, valid_samples),
        (9 * PERIOD, EpisodeEndReason::TargetLost, 10)
    );
    assert_eq!(run.tracker.state(), AimingState::NoTarget);
    // HOLD_LOST came first, after gap_break.
    assert!(run.out.iter().any(|s| s.state == AimingState::HoldLost));
    assert!(run.out[0].segment_start && !run.out[1].segment_start);
}

/// Lost frames while the gun is on the target lower the tracking quality.
/// The time with the gun away from the target does not.
#[test]
fn fr_trk_005_only_lost_frames_in_the_aim_count() {
    let trace_gap = i64::from(Settings::default().trace.trace_gap_ms) * 1_000;
    let away = trace_gap / PERIOD;
    for (lost, counted) in [(0, 0), (1, 1), (20, 20), (away - 1, away - 1), (away, 0)] {
        let mut run = Run::new(config(LOCKED, true));
        let mut frames = |count: i64, found: bool| {
            for _ in 0..count {
                let disc = found.then(|| cand(300.0, 200.0, 20.0, 0.9));
                run.frame(disc.into_iter().collect());
            }
            run.tracker.counters().lost_in_aim
        };
        // The gun is not on the target yet.
        frames(30, false);
        frames(10, true);
        assert_eq!(frames(lost, false), 0, "the loss did not end");
        assert_eq!(frames(10, true), counted as u64, "{lost} lost frames");
    }
}

#[test]
fn fr_trk_002_end_episode_flushes_the_held_sample_first() {
    let mut run = Run::new(config(LOCKED, true));
    for _ in 0..4 {
        run.frame(vec![cand(300.0, 200.0, 20.0, 0.9)]);
    }
    let (released, ended) = run
        .tracker
        .end_episode(40_000, EpisodeEndReason::SessionEnd);
    assert_eq!(released.len(), 1);
    assert!(matches!(
        ended,
        Some(EpisodeEvent::Ended {
            valid_samples: 4,
            reason: EpisodeEndReason::SessionEnd,
            ..
        })
    ));
}

#[test]
fn fr_cal_001_valid_samples_get_calibrated_mm_when_a_transform_is_set() {
    let mut cfg = config(LOCKED, false);
    let transform = AimTransform::from_settings(
        &OrientationSettings::default(),
        &CalibrationSettings::default(),
        640,
        480,
        2.0,
    )
    .unwrap();
    cfg.transform = Some(transform.clone());
    let mut run = Run::new(cfg);
    let (u0, v0) = transform.oriented_centre();
    run.frame(vec![cand(u0 + 10.0, v0, 20.0, 0.9)]);
    run.frame(vec![cand(u0 + 10.0, v0, 20.0, 0.1)]);
    let s = run.sample(0);
    assert_eq!((s.x_mm, s.y_mm), (-5.0, 0.0));
    let r = run.sample(1);
    assert!(r.x_mm.is_nan() && r.y_mm.is_nan());
    let mut copy = r;
    fill_mm(&mut copy, &transform);
    assert!(copy.x_mm.is_nan());
}

/// A random frame: candidate list (possibly empty or non-finite), the
/// timestamp step (may be ≤ 0) and the sequence step (may be 0).
/// (candidates as (u, v, r, confidence), Δt µs, Δseq).
type RandomFrame = (Vec<(f64, f64, f64, f64)>, i64, u64);

fn frame_strategy() -> impl Strategy<Value = RandomFrame> {
    let coord = prop_oneof![
        8 => 0.0..640.0_f64,
        1 => Just(f64::NAN),
        1 => Just(f64::INFINITY),
    ];
    let candidate = (coord, 0.0..480.0_f64, 5.0..40.0_f64, 0.0..1.0_f64);
    (
        prop::collection::vec(candidate, 0..3),
        -5_000..30_000_i64,
        0..3_u64,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn fr_det_008_every_frame_yields_exactly_one_ordered_sample(
        frames in prop::collection::vec(frame_strategy(), 1..120),
        spike_filter in any::<bool>(),
        locked in any::<bool>(),
    ) {
        let scale = if locked { LOCKED } else { UNLOCKED };
        let mut tracker = Tracker::new(config(scale, spike_filter));
        let det = Scripted::new();
        let blank = vec![200; 640 * 480];
        let frame = LumaFrame::packed(640, 480, &blank).unwrap();
        let (mut t, mut seq) = (0_i64, 0_u64);
        let mut out = Vec::new();
        let mut input_seqs = Vec::new();
        for (candidates, dt, dseq) in &frames {
            t += dt;
            seq += dseq;
            input_seqs.push(seq);
            det.set(candidates.iter().map(|&(u, v, r, c)| cand(u, v, r, c)).collect());
            out.extend(tracker.process(&frame, t, seq, &det, None).iter().copied());
        }
        out.extend(tracker.flush().iter().copied());
        prop_assert_eq!(out.len(), frames.len());
        let seqs: Vec<u64> = out.iter().map(|s| s.sample.seq).collect();
        prop_assert_eq!(seqs, input_seqs);
        for pair in out.windows(2) {
            prop_assert!(pair[0].sample.t_us < pair[1].sample.t_us);
        }
        for s in out.iter().map(|s| s.sample) {
            prop_assert_eq!(s.flags & flags::RESERVED, 0);
            prop_assert!(s.is_valid() != (s.flags & flags::REJECTED != 0));
            if s.is_valid() {
                prop_assert!(s.u_px.is_finite() && s.v_px.is_finite() && s.r_px.is_finite());
                prop_assert_eq!(s.flags & 0x0F04, 0, "valid samples carry no reasons");
            }
        }
        let c = tracker.counters();
        prop_assert_eq!(c.processed, frames.len() as u64);
        prop_assert_eq!(c.processed, c.valid + c.rejected + c.spikes);
    }
}

/// FR-DET-005: the sample has the mask of all methods that made the fused
/// position, and a single detector gives its own bit.
#[test]
fn fr_det_005_the_sample_has_the_methods_of_the_fused_detection() {
    let mut run = Run::new(config(LOCKED, false));
    let mut fused = cand(320.0, 240.0, 20.0, 0.9);
    fused.method = Method::D2;
    fused.quality.methods = Method::D1.bit() | Method::D2.bit();
    run.frame(vec![fused]);
    run.frame(vec![cand(320.0, 240.0, 20.0, 0.9)]);
    let methods: Vec<u8> = run.out.iter().map(|out| out.sample.methods).collect();
    assert_eq!(methods, [3, 1]);
}
