use super::*;
use crate::score_shot;
use crate::trace::LiveTrace;

const TICK_US: i64 = 33_333;

fn targets() -> Vec<Target> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../oosst-spec/data/targets");
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .expect("targets directory")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    assert!(paths.len() >= 5, "all built-in targets are covered");
    paths
        .iter()
        .map(|path| Target::load(&std::fs::read_to_string(path).expect("read")).expect("target"))
        .collect()
}

fn target(id: &str) -> Target {
    targets()
        .into_iter()
        .find(|target| target.id == id)
        .expect("target id")
}

fn canvas(target: &Target) -> (f64, f64) {
    let mut trace = LiveTrace::default();
    trace.configure_target(target);
    let render = trace.render(false);
    (render.canvas_half_width_mm, render.canvas_half_height_mm)
}

fn outside(target: &Target, aim: &AimPosition) -> bool {
    let (half_width, half_height) = canvas(target);
    aim.x_mm.abs() > half_width || aim.y_mm.abs() > half_height
}

#[test]
fn fr_sim_001_motion_is_deterministic_smooth_and_continuous_across_cycles() {
    for target in targets() {
        let (outer, width) = scale(&target);
        let mut previous = simulator_aim(&target, 0);
        let (mut path_step, mut hold_step): (f64, f64) = (0.0, 0.0);
        for index in 1..=40 * SIMULATOR_CYCLE_US / 10_000 {
            let t_us = index * 10_000;
            let aim = simulator_aim(&target, t_us);
            assert_eq!(aim, simulator_aim(&target, t_us), "pure function of time");
            assert!(aim.x_mm.is_finite() && aim.y_mm.is_finite());
            let step = libm::hypot(aim.x_mm - previous.x_mm, aim.y_mm - previous.y_mm);
            let cycle = simulator_cycle(simulator_cycle_index(t_us));
            if t_us > cycle.hold_start_us && t_us <= cycle.lift_start_us {
                hold_step = hold_step.max(step);
            } else {
                path_step = path_step.max(step);
            }
            previous = aim;
        }
        // The old motion was only bounded by 3 % of the outer radius per
        // axis per 10 ms. Approach and lift scale with the target size; the
        // hold, shot and recoil kick scale with the ring width.
        assert!(
            path_step < 0.017 * outer + 0.06 * width,
            "{}: approach/lift 10 ms step {path_step} mm",
            target.id
        );
        assert!(
            hold_step < 0.2 * width,
            "{}: hold 10 ms step {hold_step} mm",
            target.id
        );
        // Around every cycle boundary and every phase change the motion has
        // no jump: 1 ms steps stay tiny.
        for index in 0..40 {
            let cycle = simulator_cycle(index);
            for mark in [
                cycle.start_us.max(1),
                cycle.approach_start_us.max(1),
                cycle.hold_start_us,
                cycle.shot_us,
                cycle.lift_start_us,
                cycle.parked_us,
                cycle.end_us,
            ] {
                let before = simulator_aim(&target, mark - 1000);
                let after = simulator_aim(&target, mark + 1000);
                let jump = libm::hypot(after.x_mm - before.x_mm, after.y_mm - before.y_mm);
                assert!(
                    jump < 0.004 * outer + 0.05 * width,
                    "{}: jump {jump}",
                    target.id
                );
            }
        }
    }
}

#[test]
fn fr_sim_001_cycle_timeline_is_ordered_and_varies() {
    let mut shot_offsets = std::collections::BTreeSet::new();
    for index in 0..300 {
        let cycle = simulator_cycle(index);
        assert_eq!(cycle, simulator_cycle(index));
        assert_eq!(cycle.end_us - cycle.start_us, SIMULATOR_CYCLE_US);
        assert!(cycle.start_us <= cycle.approach_start_us);
        assert!(cycle.approach_start_us < cycle.hold_start_us);
        assert!(
            cycle.hold_start_us + 1_000_000 <= cycle.shot_us,
            "shot inside the hold"
        );
        assert!(cycle.shot_us + crate::trace::post_shot_us() < cycle.lift_start_us);
        assert!(cycle.lift_start_us < cycle.parked_us);
        assert!(cycle.parked_us + 1_000_000 <= cycle.end_us);
        assert_eq!(simulator_cycle_index(cycle.shot_us), index);
        if index > 0 {
            assert_eq!(simulator_cycle(index - 1).end_us, cycle.start_us);
        }
        shot_offsets.insert((cycle.shot_us - cycle.start_us) / 100_000);
    }
    assert!(shot_offsets.len() > 15, "shot timing varies between cycles");
}

#[test]
fn fr_sim_001_session_starts_on_canvas_and_parks_outside_it_every_cycle() {
    for target in targets() {
        let (half_width, half_height) = canvas(&target);
        assert!(half_width > 0.0 && half_height > 0.0);
        // A manual shot right after start has an on-target trace.
        assert!(
            !outside(&target, &simulator_aim(&target, 0)),
            "{}",
            target.id
        );
        let park = simulator_aim(&target, simulator_cycle(1).start_us);
        assert!(
            park.y_mm > half_height * 1.1,
            "{}: park {park:?}",
            target.id
        );
        // Continuous off-canvas time between consecutive shots exceeds the
        // default re-arm time with margin.
        let default_hold_us =
            i64::from(crate::settings::TraceSettings::default().outside_hold_ms) * 1000;
        for index in 0..60 {
            let shot = simulator_cycle(index).shot_us;
            let next_shot = simulator_cycle(index + 1).shot_us;
            assert!(!outside(&target, &simulator_aim(&target, shot)));
            let mut longest = 0;
            let mut run_start = None;
            let mut t_us = shot;
            while t_us <= next_shot {
                if outside(&target, &simulator_aim(&target, t_us)) {
                    let start = *run_start.get_or_insert(t_us);
                    longest = longest.max(t_us - start);
                } else {
                    run_start = None;
                }
                t_us += 10_000;
            }
            assert!(
                longest >= default_hold_us + 500_000,
                "{} cycle {index}: off canvas {longest} µs",
                target.id
            );
        }
    }
}

#[test]
fn fr_sim_001_trace_gate_accepts_every_planned_automatic_shot() {
    for target in targets() {
        let mut trace = LiveTrace::default();
        trace.configure_target(&target);
        let mut seq = 0;
        let mut accepted = Vec::new();
        let mut last_us = 0;
        let mut now_us = 0;
        while now_us < 30 * SIMULATOR_CYCLE_US {
            trace.advance(now_us);
            if let Some(shot_us) = simulator_shot_due(last_us, now_us) {
                let aim = simulator_aim(&target, shot_us);
                seq += 1;
                trace.push(aim.x_mm, aim.y_mm, shot_us, seq);
                assert!(trace.can_shoot_at(shot_us), "{} at {shot_us}", target.id);
                trace.shot(shot_us);
                accepted.push(shot_us);
            }
            let aim = simulator_aim(&target, now_us);
            seq += 1;
            trace.push(aim.x_mm, aim.y_mm, now_us, seq);
            last_us = now_us;
            now_us += TICK_US;
        }
        let planned: Vec<_> = (0..30)
            .map(|index| simulator_cycle(index).shot_us)
            .filter(|shot| *shot < now_us - TICK_US)
            .collect();
        assert_eq!(accepted, planned, "{}", target.id);
    }
}

#[test]
fn fr_sim_001_shot_due_reports_each_planned_shot_once() {
    let mut due = Vec::new();
    let mut previous = 0;
    for tick in 1..=3000 {
        let now = tick * TICK_US;
        due.extend(simulator_shot_due(previous, now));
        assert_eq!(simulator_shot_due(now, now), None);
        previous = now;
    }
    let planned: Vec<_> = (0..12)
        .map(|index| simulator_cycle(index).shot_us)
        .filter(|shot| *shot <= previous)
        .collect();
    assert_eq!(due, planned);
    assert!(due.len() >= 9);
    assert_eq!(simulator_shot_due(-5, 0), None);
}

struct Stats {
    mean_tenths: f64,
    sd_tenths: f64,
    tens: f64,
    high_tens: usize,
    eight_to_ten: f64,
    seven_or_less: f64,
}

fn score_stats(target: &Target, cycles: u64) -> Stats {
    let scores: Vec<_> = (0..cycles)
        .map(|index| {
            let aim = simulator_aim(target, simulator_cycle(index).shot_us);
            score_shot(
                target,
                aim.x_mm,
                aim.y_mm,
                target.default_projectile_diameter_mm,
            )
            .expect("score")
        })
        .collect();
    let n = scores.len() as f64;
    let mean = scores
        .iter()
        .map(|s| f64::from(s.score_tenths))
        .sum::<f64>()
        / n;
    let variance = scores
        .iter()
        .map(|s| (f64::from(s.score_tenths) - mean) * (f64::from(s.score_tenths) - mean))
        .sum::<f64>()
        / n;
    let share =
        |test: &dyn Fn(u8) -> bool| scores.iter().filter(|s| test(s.score_int)).count() as f64 / n;
    Stats {
        mean_tenths: mean,
        sd_tenths: libm::sqrt(variance),
        tens: share(&|score| score == 10),
        high_tens: scores.iter().filter(|s| s.score_tenths >= 105).count(),
        eight_to_ten: share(&|score| score >= 8),
        seven_or_less: share(&|score| score <= 7),
    }
}

#[test]
fn fr_sim_001_shot_scores_look_like_a_trained_shooter() {
    for id in [
        "issf_10m_air_pistol",
        "issf_10m_air_rifle",
        "issf_50m_rifle",
    ] {
        let stats = score_stats(&target(id), 200);
        eprintln!(
            "{id}: mean {:.2} sd {:.2} tens {:.2} 10.5+ {} 8-10 {:.2} <=7 {:.3}",
            stats.mean_tenths / 10.0,
            stats.sd_tenths / 10.0,
            stats.tens,
            stats.high_tens,
            stats.eight_to_ten,
            stats.seven_or_less
        );
        assert!((95.0..=99.0).contains(&stats.mean_tenths), "{id}: mean");
        assert!(stats.sd_tenths > 4.0, "{id}: scores spread");
        assert!((0.25..=0.65).contains(&stats.tens), "{id}: share of tens");
        assert!(stats.high_tens >= 10, "{id}: some 10.5+");
        assert!(stats.eight_to_ten >= 0.9, "{id}: mostly 8-10");
        assert!(stats.seven_or_less <= 0.05, "{id}: 7 or worse is rare");
    }
}

#[test]
fn fr_sim_001_hold_is_slow_compared_with_the_rings() {
    let target = target("issf_10m_air_pistol");
    let (_, width) = scale(&target);
    let mut total_speed = 0.0;
    let mut samples = 0.0;
    for index in 0..50 {
        let cycle = simulator_cycle(index);
        let mut previous = simulator_aim(&target, cycle.shot_us - 1_000_000);
        for t_us in (cycle.shot_us - 990_000..=cycle.shot_us).step_by(10_000) {
            let aim = simulator_aim(&target, t_us);
            total_speed += libm::hypot(aim.x_mm - previous.x_mm, aim.y_mm - previous.y_mm) / 0.01;
            samples += 1.0;
            previous = aim;
        }
    }
    let mean_speed = total_speed / samples;
    eprintln!("mean speed last second {mean_speed:.1} mm/s (w {width})");
    assert!(mean_speed < 3.0 * width && mean_speed > 0.5 * width);
}
