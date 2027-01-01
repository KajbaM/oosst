//! FR-MOD-005 timeline preview (docs/12 §6): the preview comes from the
//! schedule builder of the engine, so the preview and the engine agree.

use super::tests_support::*;
use super::*;
use crate::settings::SessionSettings;
use std::collections::BTreeMap;

fn fixed(us: i64) -> TimeRange {
    TimeRange {
        min_us: us,
        max_us: us,
    }
}

/// `(value, at)` of every signal with a known time, in preview order.
fn signal_times(timeline: &PresetTimeline) -> Vec<(String, TimeRange)> {
    timeline
        .signals
        .iter()
        .filter_map(|s| s.at.map(|at| (s.value.clone(), at)))
        .collect()
}

#[test]
fn fr_mod_005_timeline_total_of_fixed_durations() {
    let timeline = preset_timeline(&preset("issf_10m_ap_qualification"), "session_target");
    assert_eq!(timeline.total, fixed(5400 * S));
    assert!(!timeline.open_ended);
    let starts: Vec<TimeRange> = timeline.steps.iter().map(|s| s.start).collect();
    assert_eq!(starts, vec![fixed(0), fixed(900 * S)]);
    let durations: Vec<Option<TimeRange>> = timeline.steps.iter().map(|s| s.duration).collect();
    assert_eq!(durations, vec![Some(fixed(900 * S)), Some(fixed(4500 * S))]);
    assert_eq!(
        signal_times(&timeline),
        vec![
            ("preparation_and_sighting_begins".into(), fixed(0)),
            ("thirty_seconds".into(), fixed(870 * S)),
            ("match_begins".into(), fixed(900 * S)),
            ("ten_minutes".into(), fixed(4800 * S)),
            ("five_minutes".into(), fixed(5100 * S)),
        ]
    );

    // Precision stage: 180 s, 1 × (20 + 7 + 240) s, 6 × 267 s + 5 × 60 s.
    let precision = preset_timeline(&preset("issf_25m_pistol_precision_stage"), "x");
    assert_eq!(precision.total, fixed(2349 * S));
    assert!(!precision.open_ended);
    let series = &precision.steps[2];
    assert_eq!(series.windows.len(), 6);
    assert_eq!(series.windows[1].open, fixed((267 + 60 + 27) * S));
    assert_eq!(series.windows[1].close, fixed((267 + 60 + 267) * S));

    // The full 25 m event adds a target swap: it waits for the shooter.
    let full = preset_timeline(&preset("issf_25m_pistol_full"), "x");
    assert!(full.open_ended);
    assert_eq!(full.total, fixed((2349 + 180 + 77 + 762) * S));
    let swap = &full.steps[3];
    assert_eq!(swap.kind, StepKind::TargetSwap);
    assert_eq!(swap.duration, None);
    assert_eq!(swap.target_id, "issf_25m_rapid_fire_pistol");
    assert_eq!(full.steps[4].start, fixed(2349 * S));
    assert!(full
        .signals
        .iter()
        .any(|s| s.step == 3 && s.value == "change_target" && s.at == Some(fixed(2349 * S))));
}

#[test]
fn fr_mod_005_timeline_random_durations_have_min_and_max() {
    // 10 × (ready 0, attention 4..8 s, open 10 s), with 10 s between.
    let drill = preset("drill_shot_after_beep");
    let timeline = preset_timeline(&drill, "session_target");
    assert_eq!(
        timeline.total,
        TimeRange {
            min_us: 230 * S,
            max_us: 270 * S,
        }
    );
    let windows = &timeline.steps[0].windows;
    assert_eq!(windows.len(), 10);
    assert_eq!(
        windows[0].open,
        TimeRange {
            min_us: 4 * S,
            max_us: 8 * S,
        }
    );
    assert_eq!(
        windows[1].open,
        TimeRange {
            min_us: 28 * S,
            max_us: 36 * S,
        }
    );
    let beeps: Vec<TimeRange> = timeline
        .signals
        .iter()
        .filter(|s| s.value == "short")
        .filter_map(|s| s.at)
        .collect();
    assert_eq!(beeps.len(), 10);
    assert_eq!(beeps[0], windows[0].open);

    // The engine draws each random duration inside the preview range.
    let mut sim = Sim::new("drill_shot_after_beep");
    sim.cmd(0, Command::Start);
    let schedule = sim
        .log
        .iter()
        .find_map(|e| match e {
            Effect::ScheduleResolved { schedule, .. } => Some(schedule.clone()),
            _ => None,
        })
        .expect("schedule");
    for (slot, window) in schedule.slots.iter().zip(windows) {
        assert!(window.open.min_us <= slot.open_us && slot.open_us <= window.open.max_us);
        assert!(window.close.min_us <= slot.close_us && slot.close_us <= window.close.max_us);
    }
    assert!(timeline.total.min_us <= schedule.end_us && schedule.end_us <= timeline.total.max_us);
}

/// The engine ends a step at its limit, so a signal after the last window
/// never comes. The preview of random durations does not show it.
#[test]
fn fr_mod_005_timeline_random_durations_without_a_signal_after_the_end() {
    let mut drill = preset("drill_shot_after_beep");
    drill.phases[0].signals.push(Signal {
        at: SignalAnchor::WindowClose,
        offset_s: 5.0,
        signal_type: SignalType::Voice,
        value: "scan".into(),
    });
    let config = SessionConfig {
        created_us: 0,
        target_id: "session_target".into(),
        seed: 7,
    };
    let (state, log) = SessionState::new(drill.clone(), &SessionSettings::default(), config)
        .expect("valid preset");
    let mut sim = Sim { state, log };
    sim.cmd(0, Command::Start);
    for second in 1..=300 {
        sim.tick(second * S);
    }
    let played = sim
        .log
        .iter()
        .filter(|e| matches!(e, Effect::Cue { value, .. } if value == "scan"))
        .count();
    let shown = preset_timeline(&drill, "session_target")
        .signals
        .iter()
        .filter(|s| s.value == "scan")
        .count();
    assert_eq!((played, shown), (9, 9));
}

type CueKey = (usize, SignalType, String, bool, i64);

#[test]
fn fr_mod_005_timeline_signal_times_match_the_engine_cues() {
    let mut checked = 0;
    for (id, _) in PRESETS {
        let timeline = preset_timeline(&preset(id), "session_target");
        let random = timeline
            .signals
            .iter()
            .filter_map(|s| s.offset)
            .any(|o| o.min_us != o.max_us);
        if random {
            continue;
        }
        // Run the engine without shots. End each step without a time limit
        // 5 s after its start, and confirm each target swap.
        let mut sim = Sim::new(id);
        if sim.state.status == SessionStatus::Created {
            sim.cmd(S, Command::Start);
        }
        let mut guard = 0;
        while sim.state.status == SessionStatus::Running {
            guard += 1;
            assert!(guard < 1000, "{id}: the engine does not finish");
            let Some(step) = sim.state.current_step else {
                break;
            };
            let t = sim.state.now_us + 5 * S;
            match &timeline.steps[step].duration {
                Some(_) => {
                    sim.tick(sim.state.now_us + 24 * 3600 * S);
                }
                None if timeline.steps[step].kind == StepKind::TargetSwap => {
                    sim.cmd(t, Command::ConfirmTargetSwap);
                }
                None => {
                    sim.tick(t);
                    sim.cmd(t, Command::NextPhase);
                }
            }
        }
        let starts: BTreeMap<usize, i64> = phase_starts(&sim.log)
            .into_iter()
            .map(|(step, _, t)| (step, t))
            .collect();
        let ends: BTreeMap<usize, i64> = phase_ends(&sim.log)
            .into_iter()
            .map(|(step, _, t)| (step, t))
            .collect();
        assert_eq!(starts.len(), timeline.steps.len(), "{id}: plan steps");
        let mut engine: Vec<CueKey> = sim
            .log
            .iter()
            .filter_map(|e| match e {
                Effect::Cue {
                    step,
                    signal_type,
                    value,
                    implicit,
                    t_us,
                } => Some((
                    *step,
                    *signal_type,
                    value.clone(),
                    *implicit,
                    t_us - starts[step],
                )),
                _ => None,
            })
            .collect();
        let mut preview: Vec<CueKey> = timeline
            .signals
            .iter()
            .map(|s| {
                // A signal without a time comes at the end of its step.
                let offset = s
                    .offset
                    .map_or(ends[&s.step] - starts[&s.step], |o| o.min_us);
                (s.step, s.signal_type, s.value.clone(), s.implicit, offset)
            })
            .collect();
        engine.sort();
        preview.sort();
        assert_eq!(preview, engine, "{id}: preview signals and engine cues");
        checked += 1;
    }
    assert_eq!(
        checked,
        PRESETS.len() - 1,
        "only one bundled preset is random"
    );
}
