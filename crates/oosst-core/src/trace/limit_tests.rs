//! The limits of the live trace: the value at the limit and the next one.

use super::*;
use crate::vision::flags::INTERP_JOIN;

/// A trace on a canvas of ±100 mm.
fn trace() -> LiveTrace {
    let mut trace = LiveTrace::default();
    trace.set_canvas_bounds(100.0, 100.0);
    trace
}

/// Samples in the centre, each `step_us`, with the next sequence numbers.
fn push(trace: &mut LiveTrace, count: i64, step_us: i64) {
    for _ in 0..count {
        let (t_us, seq) = trace.last_input.unwrap_or((-step_us, 0));
        trace.push(0.0, 0.0, t_us + step_us, seq + 1);
    }
}

/// Joins a next sample after `gap_us`. Returns whether the path breaks.
fn breaks(trace: &mut LiveTrace, gap_us: i64) -> bool {
    push(trace, 1, gap_us);
    trace.latest_point().expect("point").break_before
}

#[test]
fn fr_trk_002_the_edge_of_the_canvas_is_inside() {
    let mut trace = LiveTrace::default();
    assert!(!trace.outside_canvas(1e6, 1e6), "no target yet");
    trace.set_canvas_bounds(100.0, 50.0);
    // Wrong bounds change nothing.
    for (width, height) in [
        (f64::NAN, 10.0),
        (10.0, f64::NAN),
        (f64::INFINITY, 10.0),
        (10.0, f64::INFINITY),
        (0.0, 10.0),
        (10.0, 0.0),
        (-10.0, 10.0),
        (10.0, -10.0),
    ] {
        trace.set_canvas_bounds(width, height);
    }
    trace.set_target_radius(0.0);
    assert!(!trace.outside_canvas(100.0, -50.0));
    assert!(trace.outside_canvas(100.1, 0.0) && trace.outside_canvas(-100.1, 0.0));
    assert!(trace.outside_canvas(0.0, 50.1) && trace.outside_canvas(0.0, -50.1));
}

#[test]
fn fr_live_002_samples_that_are_not_valid_add_no_point() {
    let mut trace = trace();
    assert!(trace.is_empty());
    trace.push(f64::NAN, 0.0, 0, 1);
    trace.push(0.0, f64::INFINITY, 0, 2);
    trace.push(0.0, 0.0, -1, 3);
    assert!(trace.is_empty());
    trace.push(0.0, 0.0, 10_000, 4);
    assert!(!trace.is_empty());
    // An earlier time, an old number, and the same number.
    trace.push(0.0, 0.0, 9_999, 5);
    trace.push(0.0, 0.0, 20_000, 3);
    trace.push(0.0, 0.0, 20_000, 4);
    assert_eq!(trace.points().len(), 1);
    // Two frames can have the same time.
    trace.push(0.0, 0.0, 10_000, 5);
    assert_eq!(trace.points().len(), 2);
}

#[test]
fn fr_live_002_the_gap_break_is_longer_than_its_setting() {
    for (gap_us, broken) in [(50_000, false), (50_001, true)] {
        let mut trace = trace();
        trace.set_gap_break_us(Some(50_000));
        push(&mut trace, 5, 10_000);
        assert_eq!(breaks(&mut trace, gap_us), broken, "{gap_us}");
    }
}

/// The automatic gap break is 3.5 times the median of the last 31 sample
/// intervals, at least 40 ms.
#[test]
fn fr_live_002_the_automatic_gap_break_follows_the_sample_rate() {
    // 10 ms and then 30 ms: after 15 of 31 the median is 10 ms, after 16 it
    // is 30 ms, so the gap break is 40 ms and then 105 ms.
    for (slow, gap_us, broken) in [
        (15, 40_000, false),
        (15, 40_001, true),
        (16, 105_000, false),
        (16, 105_001, true),
    ] {
        let mut trace = trace();
        push(&mut trace, 50, 10_000);
        push(&mut trace, slow, 30_000);
        assert_eq!(breaks(&mut trace, gap_us), broken, "{slow} {gap_us}");
    }
    // Samples with the same time are no interval of 0.
    let mut trace = trace();
    for _ in 0..10 {
        push(&mut trace, 1, 20_000);
        push(&mut trace, 2, 0);
    }
    assert!(!breaks(&mut trace, 70_000));
}

#[test]
fn fr_trk_006_the_window_includes_its_last_time() {
    let mut trace = trace();
    push(&mut trace, 91, 10_000);
    trace.shot_in_window(900_000, Some(6_000_000));
    trace.advance(6_000_000);
    assert!(!trace.is_held());
    trace.advance(6_000_001);
    assert!(trace.is_held());
}

#[test]
fn fr_trk_002_a_trace_without_samples_or_after_its_end_takes_no_shot() {
    let mut trace = trace();
    trace.shot(0);
    assert_eq!(trace.shot_t_us(), None);
    push(&mut trace, 10, 10_000);
    trace.end_episode();
    trace.shot(50_000);
    assert_eq!(trace.shot_t_us(), None);
}

/// The aim leaves the target in the post-shot time and comes back: the
/// trace keeps the follow-through to its end, and the next aim is a new
/// trace.
#[test]
fn fr_trk_004_a_target_exit_in_the_post_shot_time_does_not_end_the_trace() {
    let mut trace = trace();
    trace
        .set_settings(TraceSettings {
            outside_hold_ms: 300,
        })
        .expect("settings");
    push(&mut trace, 91, 10_000);
    trace.shot(900_000);
    for tick in 91..140 {
        trace.push(200.0, 0.0, tick * 10_000, tick as u64 + 1);
    }
    assert!(trace.left_target && !trace.finished, "outside");
    push(&mut trace, 10, 10_000);
    assert!(trace.left_target && !trace.finished, "back");
    trace.advance(900_000 + post_shot_us() + 1);
    assert!(trace.finished && !trace.is_held());
    push(&mut trace, 1, 1_000_000);
    assert_eq!(trace.shot_t_us(), None, "a new trace");
}

/// A late report of a loss from before the shot is no exit after the shot.
#[test]
fn fr_trk_002_a_loss_before_the_shot_is_no_exit_after_it() {
    let mut trace = trace();
    push(&mut trace, 91, 10_000);
    trace.shot(900_000);
    trace.observe_absence(899_999);
    assert!(!trace.currently_outside && trace.outside_since.is_none());
    trace.observe_absence(900_000);
    assert!(trace.currently_outside && trace.outside_since == Some(900_000));
}

/// A new value of `trace.outside_hold_ms` starts the time of the present
/// loss again. The same value does not.
#[test]
fn fr_live_002_only_a_new_hold_time_starts_the_loss_again() {
    let loss_after = |hold_ms: u32| {
        let mut trace = trace();
        push(&mut trace, 10, 10_000);
        trace.shot(50_000);
        trace.observe_absence(100_000);
        trace.advance(400_000);
        trace
            .set_settings(TraceSettings {
                outside_hold_ms: hold_ms,
            })
            .expect("settings");
        trace.outside_since
    };
    let present = TraceSettings::default().outside_hold_ms;
    assert_eq!(loss_after(present), Some(100_000));
    assert_eq!(loss_after(present + 100), Some(400_000));
}

#[test]
fn fr_trk_002_the_limits_of_a_held_run() {
    let held = |gap_us: i64, flags: u16| {
        let mut trace = trace();
        trace.set_trace_gap_us(Some(300_000));
        trace.set_gap_break_us(Some(50_000));
        push(&mut trace, 1, 10_000);
        trace.shot(0);
        trace.advance(post_shot_us() + 1);
        trace.push(0.0, 0.0, 3_000_000, 2);
        trace.push_flagged(0.0, 0.0, 3_000_000 + gap_us, 3, flags);
        let runs = trace.held_runs();
        let last = runs.last().and_then(|run| run.points.back());
        let last = last.expect("sample");
        (runs.len(), last.break_before, last.interpolated_join)
    };
    assert_eq!(held(50_000, 0), (1, false, false));
    assert_eq!(held(50_000, INTERP_JOIN), (1, false, true));
    assert_eq!(held(50_001, INTERP_JOIN), (1, true, false));
    assert_eq!(held(300_000, 0), (1, true, false));
    assert_eq!(held(300_001, 0), (2, true, false));
}

#[test]
fn fr_trk_002_an_older_sample_or_a_repeated_number_does_not_enter_the_trace() {
    let mut trace = LiveTrace::default();
    trace.push(0.0, 0.0, 1_000_000, 10);
    // An older time, an equal number, an older number: each one alone.
    for (t_us, seq) in [(999_999, 11), (1_010_000, 10), (1_010_000, 9)] {
        trace.push(1.0, 1.0, t_us, seq);
        assert_eq!(trace.points.len(), 1, "{t_us} µs, number {seq}");
    }
    // Two samples can have the same time.
    trace.push(1.0, 1.0, 1_000_000, 11);
    trace.push(1.0, 1.0, 1_010_000, 12);
    assert_eq!(trace.points.len(), 3);
}
