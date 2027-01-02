use super::*;

/// Samples every 10 ms in [`from_ms`, `to_ms`) at x = `x_mm`.
fn aim(trace: &mut LiveTrace, from_ms: i64, to_ms: i64, x_mm: f64) {
    for tick in from_ms / 10..to_ms / 10 {
        trace.push(x_mm, 0.0, tick * 10_000, tick as u64 + 1);
    }
}

#[test]
fn fr_trk_006_a_trace_takes_more_shots_up_to_the_end_of_the_window() {
    let mut trace = LiveTrace::default();
    trace.set_canvas_bounds(100.0, 100.0);
    aim(&mut trace, 0, 1_000, 0.0);
    trace.shot_in_window(900_000, Some(6_000_000));
    // Not a second time for the same shot or an earlier time.
    assert!(!trace.can_shoot_at(900_000) && !trace.can_shoot_at(800_000));
    aim(&mut trace, 1_000, 4_000, 0.0);
    assert!(!trace.is_held() && trace.can_shoot_at(3_900_000));
    trace.shot_in_window(3_900_000, Some(6_000_000));
    assert_eq!(trace.shot_t_us(), Some(3_900_000));
    assert_eq!(trace.episode_start_us(), Some(0));
    aim(&mut trace, 4_000, 6_000, 0.0);
    assert!(trace.can_shoot_at(5_990_000));
    aim(&mut trace, 6_000, 6_100, 0.0);
    assert!(trace.is_held() && !trace.can_shoot_at(6_090_000));
}

#[test]
fn fr_trk_006_the_last_shot_and_a_target_exit_end_the_trace() {
    let mut trace = LiveTrace::default();
    trace.set_canvas_bounds(100.0, 100.0);
    aim(&mut trace, 0, 1_000, 0.0);
    trace.shot_in_window(500_000, Some(9_000_000));
    trace.shot_in_window(900_000, None);
    aim(&mut trace, 1_000, 2_500, 0.0);
    assert!(trace.is_held());
    // A target exit in the window: the next aim is a new trace.
    let mut trace = LiveTrace::default();
    trace.set_canvas_bounds(100.0, 100.0);
    aim(&mut trace, 0, 1_000, 0.0);
    trace.shot_in_window(900_000, Some(9_000_000));
    aim(&mut trace, 1_000, 3_000, 200.0);
    aim(&mut trace, 3_000, 4_000, 0.0);
    assert_eq!(trace.episode_start_us(), Some(3_000_000));
    assert_eq!(trace.shot_t_us(), None);
    assert!(trace.can_shoot_at(3_900_000));
}

#[test]
fn fr_trk_006_the_window_can_come_after_the_shot() {
    let mut trace = LiveTrace::default();
    aim(&mut trace, 0, 1_000, 0.0);
    trace.shot(900_000);
    trace.shot_in_window(900_000, Some(6_000_000));
    assert_eq!(trace.more_shots_until_us(), Some(6_000_000));
    // A repeated message without the window does not close it.
    trace.shot(900_000);
    assert_eq!(trace.more_shots_until_us(), Some(6_000_000));
}

#[test]
fn fr_rep_005_recorded_episode_has_no_shot() {
    let points: Vec<TracePoint> = (0..50)
        .map(|i| TracePoint {
            x_mm: i as f64 / 10.0,
            y_mm: 0.0,
            t_us: 1_000_000 + i * 10_000,
            seq: i as u64 + 1,
            break_before: i == 0,
            interpolated_join: false,
        })
        .collect();
    let mut trace = LiveTrace::default();
    trace
        .load_recorded_episode(points.clone())
        .expect("episode");
    assert_eq!(trace.shot_t_us(), None);
    assert_eq!(trace.points().len(), 50);
    let render = trace.render();
    assert!(render.finished);
    assert_eq!(render.shot_t_us, None);
    // The same checks as a recorded shot.
    let mut bad = points;
    bad[3].t_us = 0;
    assert!(trace.load_recorded_episode(bad).is_err());
}

#[test]
fn nfr_perf_015_a_full_trace_drops_its_oldest_samples_in_one_step() {
    let mut trace = LiveTrace::default();
    let mut push = |count: usize| {
        for _ in 0..count {
            let next = trace.latest_point().map_or(0, |point| point.seq) + 1;
            trace.push(0.0, 0.0, next as i64 * 10_000, next);
        }
        let state = trace.render_state();
        (state.points, state.first_t_us)
    };
    assert_eq!(push(MAX_POINTS), (MAX_POINTS, Some(10_000)));
    let kept = MAX_POINTS + 1 - DROP_POINTS;
    let first = Some((DROP_POINTS as i64 + 1) * 10_000);
    assert_eq!(push(1), (kept, first));
    // The next samples only extend the trace, so the view appends them.
    assert_eq!(push(DROP_POINTS - 1), (MAX_POINTS, first));
}

#[test]
fn nfr_perf_015_the_state_is_the_render_without_segments() {
    let mut trace = LiveTrace::default();
    for index in 0..5_i64 {
        trace.push(index as f64, 0.0, index * 10_000, index as u64 + 1);
    }
    trace.shot(20_000);
    let mut render = trace.render();
    assert_eq!(render.segments.len(), 4);
    render.segments.clear();
    let json = |render: &TraceRender| serde_json::to_string(render).expect("JSON");
    assert_eq!(json(&trace.render_state()), json(&render));
}

#[test]
fn fr_cal_014_translate_from_moves_samples_in_scope_and_the_ghost() {
    let mut trace = LiveTrace::default();
    trace.push(0.0, 0.0, 0, 1);
    trace.push(1.0, 0.0, 10_000, 2);
    trace.translate_from(2.0, -1.0, Some(10_000));
    let points = trace.points();
    assert_eq!((points[0].x_mm, points[0].y_mm), (0.0, 0.0));
    assert_eq!((points[1].x_mm, points[1].y_mm), (3.0, -1.0));
    trace.shot(10_000);
    trace.observe_absence(2_000_000);
    trace.advance(3_500_000);
    trace.push(0.0, 0.0, 3_600_000, 3);
    trace.translate_from(1.0, 1.0, None);
    assert_eq!(trace.points()[0].x_mm, 1.0);
    let ghost = trace.render().ghost_segments;
    assert_eq!(ghost[0].from.x_mm, 1.0);
    trace.translate_from(f64::NAN, 0.0, None);
    assert_eq!(trace.points()[0].x_mm, 1.0);
}

#[test]
fn fr_live_002_segments_bridging_missing_samples_are_interpolated() {
    let mut trace = LiveTrace::default();
    // 10 ms samples; the sample at 30 ms is missing (detection dropout
    // shorter than the 40 ms gap break).
    for (index, t_us) in [0, 10_000, 20_000, 40_000, 50_000].into_iter().enumerate() {
        trace.push(index as f64, 0.0, t_us, index as u64 + 1);
    }
    let render = trace.render();
    let flags: Vec<_> = render.segments.iter().map(|s| s.interpolated).collect();
    assert_eq!(flags, [false, false, true, false]);
    // Replay keeps the flag on the clipped segment.
    let replay = trace.render_at(30_000);
    assert!(replay.segments.last().expect("segment").interpolated);
    // A single connected pair has nothing to compare with.
    let mut pair = LiveTrace::default();
    pair.push(0.0, 0.0, 0, 1);
    pair.push(1.0, 0.0, 20_000, 2);
    assert!(!pair.render().segments[0].interpolated);
    // A gap longer than `trace.interp_max_ms` (2.5 periods) but shorter
    // than the gap break stays connected and is not interpolated.
    let mut long = LiveTrace::default();
    for (index, t_us) in [0, 10_000, 20_000, 50_000, 60_000].into_iter().enumerate() {
        long.push(index as f64, 0.0, t_us, index as u64 + 1);
    }
    let render = long.render();
    assert_eq!(render.segments.len(), 4);
    assert!(render.segments.iter().all(|segment| !segment.interpolated));
}

#[test]
fn fr_det_010_flagged_join_is_an_interpolated_segment() {
    use crate::vision::flags::{INTERP_JOIN, VALID};
    // A single pair has no median interval, so only the flag marks it.
    let mut trace = LiveTrace::default();
    trace.push_flagged(0.0, 0.0, 0, 1, VALID);
    trace.push_flagged(1.0, 0.0, 30_000, 2, VALID | INTERP_JOIN);
    trace.push_flagged(2.0, 0.0, 40_000, 3, VALID);
    let flags: Vec<_> = trace
        .render()
        .segments
        .iter()
        .map(|s| s.interpolated)
        .collect();
    assert_eq!(flags, [true, false]);
    // The flag never joins across a polyline break.
    let mut broken = LiveTrace::default();
    broken.push_flagged(0.0, 0.0, 0, 1, VALID);
    broken.push_flagged(1.0, 0.0, 500_000, 2, VALID | INTERP_JOIN);
    assert!(broken.render().segments.is_empty());
    assert!(!broken.points()[1].interpolated_join);
}

#[test]
fn fr_live_002_gap_break_setting_bridges_short_detection_dropouts() {
    // 10 ms samples, then an 80 ms dropout (e.g. a few rejected frames).
    let run = |gap: Option<i64>| {
        let mut trace = LiveTrace::default();
        trace.set_gap_break_us(gap);
        for (k, t) in [0, 10, 20, 30, 110, 120].into_iter().enumerate() {
            trace.push(0.1 * k as f64, 0.0, t * 1000, k as u64 + 1);
        }
        trace.points.iter().filter(|p| p.break_before).count()
    };
    assert_eq!(run(None), 2, "auto (40 ms) breaks at the dropout");
    assert_eq!(run(Some(150_000)), 1, "150 ms bridges it");
    assert_eq!(run(Some(0)), 2, "non-positive means auto");
}

#[test]
fn fr_par_002_time_colors_follow_exact_interval_boundaries() {
    let shot = Some(2_000_000);
    for (at, color) in [
        (999_999, "#29a34a"),
        (1_000_000, "#f2c230"),
        (1_750_000, "#2687ed"),
        (2_000_000, "#ed3939"),
        (3_000_000, "#d83bd2"),
    ] {
        assert_eq!(time_color(at, shot), color);
    }
    assert_eq!(time_color(4_000_000, shot), "#d83bd2");
    assert_eq!(time_color(4_000_000, None), "#29a34a");
}

#[test]
fn fr_par_002_splits_segments_at_color_interval_edges() {
    let mut trace = LiveTrace::default();
    trace.push(0.0, 0.0, 1_740_000, 1);
    trace.push(2.0, 0.0, 1_760_000, 2);
    trace.shot(2_000_000);
    let render = trace.render();
    assert_eq!(render.segments.len(), 2);
    assert_eq!(render.segments[0].color, "#f2c230");
    assert_eq!(render.segments[1].color, "#2687ed");
    assert_eq!(render.segments[0].to.t_us, 1_750_000);
    assert_eq!(render.segments[0].to.x_mm, 1.0);
    assert_eq!(render.segments[1].from.x_mm, 1.0);
}

#[test]
fn fr_live_002_recolors_pre_shot_and_retains_followthrough_before_reset() {
    let mut trace = LiveTrace::default();
    for index in 0..=70 {
        trace.push(index as f64, 0.0, index * 50_000, index as u64 + 1);
    }
    trace.shot(2_000_000);
    let render = trace.render();
    for color in ["#29a34a", "#f2c230", "#2687ed", "#ed3939", "#d83bd2"] {
        assert!(render.segments.iter().any(|segment| segment.color == color));
    }
    assert_eq!(render.points, 71);
    trace.push(71.0, 0.0, 3_550_000, 72);
    let render = trace.render();
    assert_eq!(render.points, 71);
    assert_eq!(render.shot_t_us, Some(2_000_000));
    assert_eq!(render.phase, "waiting_for_exit");
    trace.set_target_radius(100.0);
    trace.push(110.0, 0.0, 3_600_000, 73);
    trace.push(110.0, 0.0, 5_100_000, 74);
    assert_eq!(trace.render().phase, "waiting_for_return");
    trace.push(50.0, 0.0, 5_150_000, 75);
    let render = trace.render();
    assert_eq!(render.points, 1);
    assert_eq!(render.ghost_points, 71);
    assert_eq!(render.shot_t_us, None);
    trace.shot(5_150_000);
    trace.advance(6_700_000);
    assert_eq!(trace.render().ghost_points, 0);
}

#[test]
fn fr_live_002_unshot_trace_stays_opaque_until_return() {
    let mut trace = LiveTrace::default();
    trace.set_target_radius(10.0);
    trace.push(0.0, 0.0, 0, 1);
    trace.push(1.0, 0.0, 30_000, 2);
    trace.push(20.0, 0.0, 60_000, 3);
    trace.push(20.0, 0.0, 90_000, 4);
    let held = trace.render();
    assert_eq!(held.points, 2);
    assert_eq!(held.ghost_points, 0);
    trace.push(0.0, 0.0, 120_000, 5);
    assert_eq!(trace.render().points, 3);
    trace.push(20.0, 0.0, 150_000, 6);
    trace.push(20.0, 0.0, 1_650_000, 7);
    assert_eq!(trace.render().points, 3);
    trace.push(0.0, 0.0, 1_700_000, 8);
    let next = trace.render();
    assert_eq!(next.points, 1);
    assert_eq!(next.ghost_points, 3);
}

#[test]
fn fr_par_001_replay_clips_at_playhead_without_mutating_held_trace() {
    let mut trace = LiveTrace::default();
    trace.push(0.0, 0.0, 0, 1);
    trace.push(10.0, 0.0, 100_000, 2);
    trace.shot(100_000);
    trace.advance(1_700_000);
    let replay = trace.render_at(50_000);
    assert_eq!(replay.head.expect("head").x_mm, 5.0);
    assert_eq!(trace.render().head.expect("held head").x_mm, 10.0);
    assert!(!trace.can_shoot_at(2_000_000));
    trace.observe_absence(2_000_000);
    trace.advance(3_500_000);
    trace.push(0.0, 0.0, 3_600_000, 3);
    assert!(trace.can_shoot_at(3_600_000));
}

#[test]
fn fr_live_002_rearm_requires_continuous_time_outside_entire_rectangular_canvas() {
    let target: crate::Target = serde_json::from_str(include_str!(
        "../../../../data/targets/issf_10m_air_pistol.json"
    ))
    .expect("target");
    let mut trace = LiveTrace::default();
    trace.configure_target(&target);
    let scoring_radius = target
        .rings
        .iter()
        .map(|ring| ring.diameter_mm / 2.0)
        .fold(0.0, f64::max);
    let edge = trace.canvas_half_width;
    trace.push(0.0, 0.0, 0, 1);
    trace.shot(0);
    trace.advance(2_000_000);
    trace.push(scoring_radius * 1.1, 0.0, 2_100_000, 2);
    trace.push(edge * 0.9, edge * 0.9, 4_000_000, 3);
    assert_eq!(trace.render().phase, "waiting_for_exit");
    trace.push(edge + 1.0, 0.0, 4_100_000, 4);
    trace.push(0.0, 0.0, 5_000_000, 5);
    assert!(!trace.can_shoot_at(5_000_000));
    trace.push(0.0, edge + 1.0, 5_100_000, 6);
    trace.push(0.0, edge + 1.0, 6_599_999, 7);
    assert_eq!(trace.render().phase, "outside_dwell");
    trace.push(0.0, 0.0, 6_600_000, 8);
    assert!(trace.can_shoot_at(6_600_000));
    assert_eq!(trace.render().ghost_points, 1);
}

/// A trace with a shot at 0 s whose post-shot window has ended.
fn held_trace() -> LiveTrace {
    let mut trace = LiveTrace::default();
    trace.set_canvas_bounds(10.0, 10.0);
    trace.push(0.0, 0.0, 0, 1);
    trace.shot(0);
    trace.advance(post_shot_us() + 1);
    trace
}

/// The decision of a shot comes some time after the shot. Recoil or a
/// camera stall can take the target away before the decision.
#[test]
fn fr_trk_002_a_target_loss_after_the_shot_does_not_reject_the_shot() {
    let aimed = || {
        let mut trace = LiveTrace::default();
        trace.set_canvas_bounds(10.0, 10.0);
        for (seq, t_us) in (0_i64..100).map(|k| (k as u64, k * 10_000)) {
            trace.push(0.0, 0.0, t_us, seq);
        }
        trace
    };
    // The target is lost at 1.0 s.
    let mut lost = aimed();
    lost.observe_absence(1_000_000);
    // The aim leaves the canvas at 1.0 s.
    let mut left = aimed();
    left.push(0.0, 20.0, 1_000_000, 100);
    for (name, mut trace) in [("lost", lost), ("left", left)] {
        assert!(trace.can_shoot_at(985_000), "{name}: before the loss");
        assert!(!trace.can_shoot_at(1_000_000), "{name}: at the loss");
        assert!(!trace.can_shoot_at(1_050_000), "{name}: after the loss");
        trace.shot(985_000);
        assert_eq!(trace.shot_t_us(), Some(985_000), "{name}");
        // The loss still re-arms the trace for the next shot.
        trace.advance(2_600_000);
        trace.push(0.0, 0.0, 2_700_000, 101);
        assert!(trace.can_shoot_at(2_700_000), "{name}: next shot");
    }
}

/// With the shortest hold, a loss right after the shot does not end the
/// trace before the decision of the shot. The hold after the shot is
/// still the setting.
#[test]
fn fr_trk_002_a_short_outside_hold_waits_for_the_shot_decision() {
    let mut trace = LiveTrace::default();
    trace.set_canvas_bounds(10.0, 10.0);
    trace
        .set_settings(TraceSettings {
            outside_hold_ms: 100,
        })
        .expect("shortest hold");
    for (seq, t_us) in (0_i64..100).map(|k| (k as u64, k * 10_000)) {
        trace.push(0.0, 0.0, t_us, seq);
    }
    for t_us in (1_000_000..=1_150_000).step_by(10_000) {
        trace.observe_absence(t_us);
    }
    assert!(
        trace.can_shoot_at(985_000),
        "decision 165 ms after the shot"
    );
    trace.shot(985_000);
    trace.advance(985_000 + post_shot_us() + 1);
    assert!(!trace.is_held(), "the loss re-arms the trace");
    trace.push(0.0, 0.0, 2_700_000, 100);
    assert!(trace.can_shoot_at(2_700_000));

    // Without a shot, the loss ends the trace after the decision time.
    for t_us in (2_710_000..=3_020_000).step_by(10_000) {
        trace.observe_absence(t_us);
    }
    assert!(!trace.can_shoot_at(2_700_000));
}

#[test]
fn fr_trk_002_is_held_until_target_loss_rearms() {
    let mut trace = held_trace();
    assert!(trace.is_held());
    trace.observe_absence(2_000_000);
    trace.push(0.0, 0.0, 2_500_000, 2);
    assert!(trace.is_held(), "a short loss keeps the hold");
    trace.observe_absence(2_600_000);
    trace.advance(4_100_000);
    assert!(!trace.is_held(), "1.5 s without the target");
    trace.push(0.0, 0.0, 4_200_000, 3);
    assert!(!trace.is_held() && trace.can_shoot_at(4_200_000));
    assert!(!LiveTrace::default().is_held());
}

/// Scenario "Late frames of a loss give its start": a stall is reported with
/// the time of the report. The frames that come later show that the loss
/// started before it, so the whole loss counts for the hold.
#[test]
fn fr_trk_002_late_frames_move_the_loss_back() {
    // No target in the late frames, and then an aim outside the canvas.
    for outside in [false, true] {
        let mut trace = held_trace();
        trace.observe_absence(2_500_000);
        let mut seq = 2;
        for t_us in (2_000_000..3_600_000).step_by(10_000) {
            if outside {
                trace.push(1_000.0, 0.0, t_us, seq);
                seq += 1;
            } else {
                trace.observe_absence(t_us);
            }
        }
        trace.push(0.0, 0.0, 3_600_000, seq);
        assert!(!trace.is_held(), "1.6 s away, outside {outside}");
        assert!(trace.can_shoot_at(3_600_000), "outside {outside}");
    }
}

#[test]
fn fr_trk_002_held_samples_form_runs() {
    let mut trace = held_trace();
    trace.set_trace_gap_us(Some(1_000_000));
    let points = |trace: &LiveTrace, run: usize| -> Vec<(i64, bool)> {
        trace.held_runs()[run]
            .points
            .iter()
            .map(|p| (p.t_us, p.break_before))
            .collect()
    };
    trace.push(1.0, 0.0, 2_000_000, 2);
    trace.push(1.0, 0.0, 2_010_000, 3);
    // A gap longer than the gap break and shorter than the trace gap.
    trace.push(1.0, 0.0, 2_500_000, 4);
    // A sample outside the canvas and a target loss add no point.
    trace.push(50.0, 0.0, 2_510_000, 5);
    trace.push(1.0, 0.0, 2_520_000, 6);
    trace.observe_absence(2_530_000);
    trace.push(1.0, 0.0, 2_540_000, 7);
    // A gap longer than the trace gap starts a new run.
    trace.push(1.0, 0.0, 3_600_000, 8);
    assert_eq!(trace.held_runs().len(), 2);
    assert_eq!(trace.held_runs()[0].start_us, 2_000_000);
    assert_eq!(
        points(&trace, 0),
        [
            (2_000_000, true),
            (2_010_000, false),
            (2_500_000, true),
            (2_520_000, true),
            (2_540_000, true)
        ]
    );
    assert_eq!(trace.held_runs()[1].start_us, 3_600_000);
    assert_eq!(points(&trace, 1), [(3_600_000, true)]);
    // The live render does not draw the held samples.
    assert_eq!(trace.render().points, 1);
    assert_eq!(trace.render().phase, "waiting_for_exit");
    // FR-CAL-014: a correction moves the held samples in scope.
    trace.translate_from(2.0, 1.0, Some(2_500_000));
    let run = &trace.held_runs()[0].points;
    assert_eq!((run[1].x_mm, run[2].x_mm, run[2].y_mm), (1.0, 3.0, 1.0));
    // The re-arm clears the held runs.
    trace.observe_absence(3_700_000);
    trace.advance(5_200_000);
    trace.push(0.0, 0.0, 5_300_000, 9);
    assert!(trace.held_runs().is_empty());
    trace.reset();
    assert!(trace.held_runs().is_empty());
}

#[test]
fn fr_trk_002_held_runs_are_bounded() {
    let mut trace = held_trace();
    let total = MAX_POINTS as i64 + 5;
    for k in 0..total {
        trace.push(0.0, 0.0, 2_000_000 + k * 10_000, k as u64 + 2);
    }
    let runs = trace.held_runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].points.len(), MAX_POINTS);
    assert_eq!(runs[0].start_us, 2_000_000, "the run keeps its start");
    assert_eq!(runs[0].points[0].t_us, 2_050_000, "the oldest go first");
}

#[test]
fn fr_live_002_rearm_duration_is_configurable_and_checked() {
    let mut trace = LiveTrace::default();
    trace.set_canvas_bounds(10.0, 20.0);
    assert!(trace
        .set_settings(TraceSettings {
            outside_hold_ms: 99
        })
        .is_err());
    trace
        .set_settings(TraceSettings {
            outside_hold_ms: 2000,
        })
        .expect("settings");
    trace.push(0.0, 0.0, 0, 1);
    trace.shot(0);
    trace.observe_absence(2_000_000);
    trace.advance(3_999_999);
    assert_eq!(trace.render().phase, "outside_dwell");
    trace.advance(4_000_000);
    assert_eq!(trace.render().phase, "waiting_for_return");
    trace.push(0.0, 0.0, 4_100_000, 2);
    assert!(trace.can_shoot_at(4_100_000));
    trace.reset();
    assert_eq!(trace.render().outside_required_us, 2_000_000);
}

#[test]
fn fr_det_009_retracted_provisional_sample_is_removed_and_breaks_the_path() {
    let mut trace = LiveTrace::default();
    trace.push(0.0, 0.0, 0, 1);
    trace.push(0.1, 0.0, 10_000, 2);
    trace.push(9.0, 9.0, 20_000, 3);
    assert!(trace.retract(3));
    assert!(!trace.retract(3));
    trace.push(0.3, 0.0, 30_000, 4);
    let seqs: Vec<u64> = trace.points.iter().map(|point| point.seq).collect();
    assert_eq!(seqs, [1, 2, 4]);
    assert!(trace.points[2].break_before);
    assert!(trace.retract(2));
    assert!(trace.points[1].break_before);
    assert_eq!(trace.points[1].seq, 4);
}

#[test]
fn fr_live_002_pause_loss_and_sequence_gaps_never_connect_unrelated_traces() {
    let mut trace = LiveTrace::default();
    trace.push(0.0, 0.0, 0, 1);
    trace.push(1.0, 0.0, 33_333, 2);
    trace.break_path();
    trace.push(2.0, 0.0, 66_666, 3);
    assert_eq!(trace.render().segments.len(), 1);
    trace.push(3.0, 0.0, 99_999, 5);
    assert_eq!(trace.render().segments.len(), 1);
    trace.end_episode();
    assert_eq!(trace.render().points, 4);
    trace.push(4.0, 0.0, 133_332, 6);
    assert_eq!(trace.render().points, 1);
    trace.push(5.0, 0.0, 1_700_000, 7);
    assert_eq!(trace.render().points, 2);
    trace.reset();
    assert_eq!(trace.render().points, 0);
}

/// `trace.post_shot_ms` sets the length of the trace after the shot. A value
/// that is not positive gives the default.
#[test]
fn fr_trk_004_the_post_shot_time_ends_the_trace() {
    let held_at = |post_shot: Option<i64>| {
        let mut trace = LiveTrace::default();
        trace.set_post_shot_us(post_shot);
        aim(&mut trace, 0, 1_000, 0.0);
        trace.shot(900_000);
        (91..400)
            .map(|tick| tick * 10_000)
            .find(|t_us| {
                trace.push(0.0, 0.0, *t_us + 90_000, *t_us as u64);
                trace.is_held()
            })
            .map(|t_us| t_us + 90_000)
    };
    assert_eq!(held_at(Some(300_000)), Some(1_210_000));
    let default = held_at(None);
    assert_eq!(default, Some(900_000 + post_shot_us() + 10_000));
    assert_eq!(held_at(Some(0)), default);
}

/// `trace.trace_gap_ms`: a value that is not positive gives the default.
#[test]
fn fr_trk_002_a_trace_gap_of_zero_gives_the_default() {
    let runs = |gap: Option<i64>| {
        let mut trace = held_trace();
        trace.set_trace_gap_us(gap);
        let start = trace.latest_point().expect("point").t_us + 2_000_000;
        for index in 0..20 {
            trace.push(0.0, 0.0, start + index * 10_000, 10_000 + index as u64);
        }
        trace.held_runs().len()
    };
    assert_eq!(runs(None), 1);
    assert_eq!(runs(Some(0)), 1);
    assert_eq!(runs(Some(5_000)), 20);
}

/// A damaged record gives an error and does not change the trace.
#[test]
fn fr_rep_005_a_damaged_record_does_not_load() {
    let point = |x_mm: f64, y_mm: f64, t_us: i64, seq: u64| TracePoint {
        x_mm,
        y_mm,
        t_us,
        seq,
        break_before: false,
        interpolated_join: false,
    };
    let good = vec![point(1.0, 2.0, 0, 1), point(2.0, 3.0, 10, 2)];
    let mut trace = LiveTrace::default();
    assert!(trace.load_recorded(good.clone(), 0).is_ok());
    for (name, points, shot_us) in [
        ("shot before the start", good.clone(), -1),
        ("x", vec![point(f64::NAN, 0.0, 0, 1)], 0),
        ("y", vec![point(0.0, f64::INFINITY, 0, 1)], 0),
        ("time below 0", vec![point(0.0, 0.0, -1, 1)], 0),
        (
            "time goes back",
            vec![point(0.0, 0.0, 10, 1), point(0.0, 0.0, 9, 2)],
            0,
        ),
        (
            "same number",
            vec![point(0.0, 0.0, 10, 1), point(0.0, 0.0, 20, 1)],
            0,
        ),
    ] {
        assert!(trace.load_recorded(points, shot_us).is_err(), "{name}");
        assert_eq!(trace.points().len(), 2, "{name}");
    }
    // Two samples can have the same time.
    let equal = vec![point(0.0, 0.0, 10, 1), point(0.0, 0.0, 10, 2)];
    assert!(trace.load_recorded(equal, 0).is_ok());
}
