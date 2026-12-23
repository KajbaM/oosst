//! Tests of the tap-test and zeroing steps (FR-CAL-006, FR-CAL-010; docs/09 §6.2,
//! docs/10 §6.6).

use super::{
    video_onset_us, TapProblem, Wizard, WizardError, WizardSample, WizardStep, TAP_REPEAT_ADVICE,
};
use crate::geometry::CalibrationParams;
use crate::simulator::render::FrameRenderer;
use crate::simulator::scenario::Scenario;
use crate::simulator::sound::scheduled_sounds;
use crate::simulator::trajectory::Trajectory;
use crate::Target;

const AP: &str = include_str!("../../../../data/targets/issf_10m_air_pistol.json");
const TAPS: &str = include_str!("../../../../testdata/scenarios/cal_taps.json");
const TAPS_8: &str = include_str!("../../../../testdata/scenarios/cal_taps_8.json");
const BLACK_MM: f64 = 59.5;

fn sample(t_us: i64, u: f64, v: f64) -> WizardSample {
    WizardSample {
        t_us,
        raw_u_px: u,
        raw_v_px: v,
        r_px: 50.0,
    }
}

/// Frames at 100 fps. The aim is still at (100, 100) px until `start_us`,
/// then it moves in +u at `speed` px/ms. `noise` alternates the v value of
/// the frames before `audio_us`.
fn synthetic(start_us: i64, speed: f64, audio_us: i64, noise: f64) -> Vec<WizardSample> {
    (0..200)
        .map(|frame| {
            let t_us = frame * 10_000;
            let moved = (t_us - start_us).max(0) as f64 / 1000.0 * speed;
            let jitter = if t_us < audio_us && frame % 2 == 0 {
                noise
            } else if t_us < audio_us {
                -noise
            } else {
                0.0
            };
            sample(t_us, 100.0 + moved, 100.0 + jitter)
        })
        .collect()
}

#[test]
fn fr_cal_006_video_onset_is_interpolated_between_frames() {
    // The shake starts at 1.195 s at 0.1 px/ms, between the frames at
    // 1.190 s and 1.200 s (0.5 px).
    let samples = synthetic(1_195_000, 0.1, 1_190_000, 0.0);
    let onset = video_onset_us(&samples, 1_190_000).expect("onset");
    assert!((onset - 1_195_000).abs() <= 1, "{onset}");

    // The noise of the aim does not change the onset.
    let samples = synthetic(1_195_000, 0.1, 1_190_000, 0.05);
    let onset = video_onset_us(&samples, 1_190_000).expect("onset");
    assert!((onset - 1_195_000).abs() <= 100, "{onset}");

    // The sound is late: the shake starts 30 ms before it (a negative
    // offset).
    let onset = video_onset_us(&samples, 1_225_000).expect("onset");
    assert!((onset - 1_195_000).abs() <= 100, "{onset}");

    // A slow motion of 0.25 px per frame is not a shake.
    let slow = synthetic(1_195_000, 0.025, 1_190_000, 0.0);
    assert_eq!(video_onset_us(&slow, 1_190_000), Err(TapProblem::NoShake));
    // No motion after the tap: no onset.
    let still = synthetic(i64::MAX / 2, 0.0, 1_190_000, 0.0);
    assert_eq!(video_onset_us(&still, 1_190_000), Err(TapProblem::NoShake));
    // No still aim before the tap: no onset.
    assert_eq!(
        video_onset_us(&samples[100..], 1_000_000),
        Err(TapProblem::NoStillAim)
    );
}

/// 1.4 s of a swaying aim, in px at 1.7 px/mm. The sway has a standard
/// deviation of 2 mm, a tremor of 0.15 mm at 9.5 Hz and a pulse of 0.3 mm.
/// The shake starts at `start_us`: 10 ms to `jolt_mm` and 100 ms back.
fn swaying(phase: usize, fps: i64, start_us: i64, jolt_mm: f64) -> Vec<WizardSample> {
    let wave = |hz: f64, mm: f64, turn: f64, t_us: i64| {
        let angle = std::f64::consts::TAU * (hz * t_us as f64 / 1e6 + turn);
        1.7 * mm * libm::sin(angle)
    };
    let turn = phase as f64 * 0.618;
    let period_us = 1_000_000 / fps;
    (0..fps * 14 / 10)
        .map(|frame| {
            let t_us = frame * period_us + phase as i64 * 977 % period_us;
            let ms = (t_us - start_us) as f64 / 1000.0;
            let jolt = if ms <= 0.0 {
                0.0
            } else if ms < 10.0 {
                ms / 10.0
            } else {
                (1.0 - (ms - 10.0) / 100.0).max(0.0)
            };
            let axis = |k: f64| {
                wave(0.4, 2.0, turn * k, t_us)
                    + wave(0.9, 1.6, turn * k * 1.7, t_us)
                    + wave(1.7, 1.2, turn * k * 2.3, t_us)
                    + wave(9.5, 0.15, turn * k, t_us)
                    + wave(1.2, 0.3, turn, t_us)
            };
            sample(
                t_us,
                320.0 + axis(1.0),
                240.0 + axis(3.1) + 1.7 * jolt_mm * jolt,
            )
        })
        .collect()
}

#[test]
fn fr_cal_006_the_sway_of_a_shooter_does_not_hide_the_taps() {
    // The displacement rule found 20 to 45 % of these taps, and it did not
    // find a shake before the sound.
    let audio_us = 1_000_000;
    for fps in [60, 100, 250] {
        for offset_us in [-20_000, 12_000] {
            let mut deltas: Vec<i64> = (0..100)
                .filter_map(|phase| {
                    let samples = swaying(phase, fps, audio_us + offset_us, 3.0);
                    video_onset_us(&samples, audio_us).ok()
                })
                .map(|onset| onset - audio_us - offset_us)
                .collect();
            assert!(deltas.len() >= 95, "{fps} fps: {} of 100", deltas.len());
            deltas.sort_unstable();
            let median = deltas[deltas.len() / 2];
            let limit = if fps == 60 { 2_500 } else { 1_000 };
            assert!(
                median.abs() <= limit,
                "{fps} fps, {offset_us} µs: median error {median} µs"
            );
        }
        // Without a tap, the sway is not a shake.
        let wrong = (0..100)
            .filter(|&phase| video_onset_us(&swaying(phase, fps, 0, 0.0), audio_us).is_ok())
            .count();
        assert!(wrong <= 5, "{fps} fps: {wrong} of 100 without a tap");
    }
}

#[test]
fn fr_cal_006_lost_frames_at_the_shake_give_no_onset() {
    // Frames at 100 fps. The shake starts at 1.195 s, between the frames at
    // 1.190 s and 1.200 s.
    let samples = synthetic(1_195_000, 0.1, 1_190_000, 0.0);
    let without = |from_us: i64, to_us: i64| -> Vec<WizardSample> {
        samples
            .iter()
            .copied()
            .filter(|s| s.t_us < from_us || s.t_us > to_us)
            .collect()
    };
    // One lost frame at the crossing: the onset does not change.
    let onset = video_onset_us(&without(1_210_000, 1_210_000), 1_190_000).expect("onset");
    assert!((onset - 1_195_000).abs() <= 1, "{onset}");
    // Two lost frames at the crossing: the onset can be 30 ms wrong.
    assert_eq!(
        video_onset_us(&without(1_200_000, 1_210_000), 1_190_000),
        Err(TapProblem::FramesLost)
    );
    // Lost frames before the baseline ends or after the onset do no harm.
    for (from_us, to_us) in [(1_000_000, 1_070_000), (1_230_000, 1_300_000)] {
        let onset = video_onset_us(&without(from_us, to_us), 1_190_000).expect("onset");
        assert!((onset - 1_195_000).abs() <= 1, "{onset}");
    }
    // Most intervals of the baseline have lost frames: the limit is still
    // 25 ms at 100 fps.
    let sparse: Vec<_> = samples
        .iter()
        .copied()
        .filter(|s| s.t_us < 1_000_000 || (s.t_us / 10_000) % 3 == 0 || s.t_us == 1_100_000)
        .collect();
    assert_eq!(
        video_onset_us(&sparse, 1_190_000),
        Err(TapProblem::FramesLost)
    );
    // A still aim with a gap: the shake can be in the gap.
    let still = synthetic(i64::MAX / 2, 0.0, 1_190_000, 0.0);
    let gap: Vec<_> = still
        .into_iter()
        .filter(|s| !(1_200_000..=1_300_000).contains(&s.t_us))
        .collect();
    assert_eq!(video_onset_us(&gap, 1_190_000), Err(TapProblem::FramesLost));
    // The frames stop before the end of the search and come again after it,
    // or do not come again.
    let still = synthetic(i64::MAX / 2, 0.0, 1_190_000, 0.0);
    for back_us in [1_400_000, i64::MAX] {
        let mut stop = still.clone();
        stop.retain(|s| s.t_us <= 1_200_000);
        stop.extend((back_us < i64::MAX).then(|| sample(back_us, 100.0, 100.0)));
        assert_eq!(
            video_onset_us(&stop, 1_190_000),
            Err(TapProblem::FramesLost)
        );
    }
    // The shake starts at 1.195 s and ends in the gap. The way back after
    // the gap is not the onset.
    let mut back = still;
    for s in &mut back {
        let since_us = s.t_us - 1_195_000;
        s.raw_u_px += match since_us {
            ..=0 => 0.0,
            1..=10_000 => 5.1 * since_us as f64 / 10_000.0,
            _ => (5.1 - 5.1 * (since_us - 10_000) as f64 / 100_000.0).max(0.0),
        };
    }
    back.retain(|s| !(1_200_000..=1_270_000).contains(&s.t_us));
    assert_eq!(
        video_onset_us(&back, 1_190_000),
        Err(TapProblem::FramesLost)
    );
}

/// Two frames come 1 ms apart after a stall of the driver. The noise of the
/// detection gives a high speed, but no shake.
#[test]
fn fr_cal_006_a_short_frame_interval_is_not_a_shake() {
    let mut samples = synthetic(i64::MAX / 2, 0.0, 1_190_000, 0.0);
    let at = samples.partition_point(|s| s.t_us <= 1_210_000);
    let last = samples[at - 1];
    samples.insert(
        at,
        sample(last.t_us + 1_000, last.raw_u_px + 0.05, last.raw_v_px),
    );
    assert_eq!(
        video_onset_us(&samples, 1_190_000),
        Err(TapProblem::NoShake)
    );
}

/// The frames and the sound onsets of the tap scenario, with script time 0
/// at `origin_us` of session time.
fn tap_scenario(origin_us: i64) -> (Vec<WizardSample>, Vec<i64>, [u32; 2]) {
    scenario_taps(TAPS, origin_us)
}

/// The frames and the sound onsets of a tap scenario text.
fn scenario_taps(text: &str, origin_us: i64) -> (Vec<WizardSample>, Vec<i64>, [u32; 2]) {
    let scenario = Scenario::from_json(text).expect("scenario");
    let target = Target::load(AP).expect("target");
    let trajectory =
        Trajectory::new(&scenario, target.black.diameter_mm).with_script_origin(origin_us);
    let renderer = FrameRenderer::new(&scenario, &target);
    let period_us = libm::round(scenario.frame_period_us()) as i64;
    let end_us = scenario.duration_us() + origin_us;
    let samples = (0..=end_us / period_us)
        .map(|frame| {
            let t_us = frame * period_us;
            let (u, v) = renderer.disk_centre_px(&trajectory.aim_at(t_us));
            WizardSample {
                t_us,
                raw_u_px: u,
                raw_v_px: v,
                r_px: renderer.radius_px(),
            }
        })
        .collect();
    let onsets = scheduled_sounds(&scenario, &trajectory)
        .iter()
        .map(|sound| sound.onset_us)
        .collect();
    (samples, onsets, scenario.resolution)
}

/// Feeds the frames in time order. Each tap reaches the wizard 60 ms after
/// its sound onset, as from the audio path.
fn run_taps(wizard: &mut Wizard, samples: &[WizardSample], onsets: &[i64]) {
    let mut next = 0;
    for sample in samples {
        while next < onsets.len() && onsets[next] + 60_000 <= sample.t_us {
            wizard.tap(onsets[next]);
            next += 1;
        }
        wizard.feed(*sample);
    }
}

fn tap_wizard(size: [u32; 2]) -> Wizard {
    Wizard::single(
        WizardStep::TapTest,
        CalibrationParams::default(),
        size[0],
        size[1],
        BLACK_MM,
    )
}

#[test]
fn fr_cal_006_tap_test_accepts_a_consistent_offset() {
    // 6 taps, the video 12 ms after the sound with a jitter of 1 ms. The
    // frame phase changes with the script origin.
    for origin_us in [0, 1_000, 2_500, 3_700] {
        let (samples, onsets, size) = tap_scenario(origin_us);
        assert_eq!(onsets.len(), 6);
        let mut wizard = tap_wizard(size);
        run_taps(&mut wizard, &samples, &onsets);
        let view = wizard.view().tap_test.expect("tap test");
        assert_eq!(view.taps.len(), 6, "{view:?}");
        assert!(view.taps.iter().all(|tap| tap.video_onset_us.is_some()));
        let result = view.result.expect("result");
        assert_eq!(result.taps, 6);
        assert!(
            (result.av_offset_us - 12_000).abs() <= 1_000,
            "origin {origin_us}: {result:?}"
        );
        assert!(result.mad_us <= 1_000, "the MAD is reported: {result:?}");
        assert!(result.accepted);
        assert_eq!(result.warning, None);
        wizard.accept().expect("accept");
        assert!(wizard.is_finished());
        assert_eq!(wizard.params().av_offset_us, result.av_offset_us as i32);
        assert!(wizard.changed());
    }
}

#[test]
fn at_shot_06_tap_test_with_8_taps_gives_the_offset_within_half_a_millisecond() {
    // docs/09 §11 AT-SHOT-06: 8 synthetic taps, the video onset 12.0 ms after
    // the audio onset with a jitter of up to 1 ms. The offset is 12.0 ± 0.5 ms
    // at each frame phase.
    for origin_us in [0, 1_000, 2_500, 3_700] {
        let (samples, onsets, size) = scenario_taps(TAPS_8, origin_us);
        assert_eq!(onsets.len(), 8);
        let mut wizard = tap_wizard(size);
        run_taps(&mut wizard, &samples, &onsets);
        let result = wizard
            .view()
            .tap_test
            .and_then(|view| view.result)
            .expect("result");
        assert_eq!(result.taps, 8);
        assert!(
            (result.av_offset_us - 12_000).abs() <= 500,
            "origin {origin_us}: {result:?}"
        );
        assert!(result.accepted, "{result:?}");
    }
}

#[test]
fn fr_cal_006_tap_test_rejects_inconsistent_taps() {
    let (samples, onsets, size) = tap_scenario(0);

    // Fewer than 5 taps.
    let mut wizard = tap_wizard(size);
    assert_eq!(wizard.accept(), Err(WizardError::NoResult));
    run_taps(&mut wizard, &samples, &onsets[..4]);
    let result = wizard.view().tap_test.and_then(|view| view.result);
    let result = result.expect("result");
    assert_eq!(result.taps, 4);
    assert!(!result.accepted);
    assert_eq!(result.warning, Some(TAP_REPEAT_ADVICE));
    assert_eq!(wizard.accept(), Err(WizardError::Rejected));
    assert_eq!(wizard.params(), &CalibrationParams::default());
    assert!(!wizard.is_finished());

    // A MAD above 3 ms: the sound onsets scatter by up to 9 ms. The taps
    // stay at least 1 s apart.
    let scatter = [-8_000, -4_000, 0, 4_000, 8_000, 9_000];
    let scattered: Vec<i64> = onsets.iter().zip(scatter).map(|(t, d)| t + d).collect();
    let mut wizard = tap_wizard(size);
    run_taps(&mut wizard, &samples, &scattered);
    let result = wizard.view().tap_test.and_then(|view| view.result);
    let result = result.expect("result");
    assert_eq!(result.taps, 6);
    assert!(result.mad_us > 3_000, "{result:?}");
    assert!(!result.accepted);
    assert_eq!(wizard.accept(), Err(WizardError::Rejected));
    assert_eq!(wizard.params(), &CalibrationParams::default());

    // Retry clears the taps, so the user repeats the step.
    wizard.retry().expect("retry");
    let view = wizard.view().tap_test.expect("tap test");
    assert!(view.taps.is_empty() && view.result.is_none());

    // A second sound less than 1 s after a tap is not a new tap.
    let mut wizard = tap_wizard(size);
    assert!(wizard.tap(onsets[0]));
    assert!(!wizard.tap(onsets[0] + 300_000));
}

#[test]
fn fr_cal_010_at_cal_06_wizard_mpi_zero_from_calibration_shots() {
    let base = CalibrationParams {
        zero_mm: [0.5, -0.5],
        ..CalibrationParams::default()
    };
    let mut wizard =
        Wizard::single(WizardStep::Zeroing, base, 640, 480, BLACK_MM).with_zeroing(3, 24.0);
    assert!(!wizard.tap(1_000_000), "only the tap test uses taps");
    assert!(wizard.wants_shots());
    assert_eq!(wizard.accept(), Err(WizardError::NoResult));
    assert!(wizard.shot(1.0, 1.0) && wizard.shot(3.0, 1.0));
    let view = wizard.view().zeroing.expect("zeroing");
    assert_eq!((view.required, view.shots.len()), (3, 2));
    assert!(view.result.is_none());
    assert!(wizard.shot(2.0, 4.0));
    assert!(!wizard.wants_shots());
    assert!(!wizard.shot(9.0, 9.0), "the step has its shots");
    let result = wizard.view().zeroing.and_then(|view| view.result);
    let result = result.expect("result");
    // AT-CAL-06: the zero changes by (−2, −2) mm.
    assert_eq!(result.mpi_mm, [2.0, 2.0]);
    assert_eq!(result.delta_mm, [-2.0, -2.0]);
    assert_eq!(result.zero_mm, [-1.5, -2.5]);
    assert!(!result.large && result.warning.is_none());
    wizard.accept().expect("accept");
    assert_eq!(wizard.params().zero_mm, [-1.5, -2.5]);

    // A change of more than the ring-8 radius gives a warning (FR-PAR-012).
    let mut wizard = Wizard::single(
        WizardStep::Zeroing,
        CalibrationParams::default(),
        640,
        480,
        BLACK_MM,
    )
    .with_zeroing(1, 24.0);
    for _ in 0..3 {
        wizard.shot(30.0, 0.0);
    }
    let view = wizard.view().zeroing.expect("zeroing");
    assert_eq!(view.required, 3, "at least 3 shots");
    let result = view.result.expect("result");
    assert!(result.large);
    assert_eq!(result.warning, Some(super::LARGE_ZERO_ADVICE));
}

#[test]
fn fr_cal_006_other_sounds_do_not_block_the_taps() {
    // The script starts 1 s after the first detection of the step.
    let (samples, onsets, size) = tap_scenario(1_000_000);
    // A sound from before the step, and a shot of a neighbour 0.4 s before
    // each tap. The neighbour does not move the aim.
    let mut sounds = vec![-300_000];
    for onset in &onsets {
        sounds.extend([onset - 400_000, *onset]);
    }
    let mut wizard = tap_wizard(size);
    run_taps(&mut wizard, &samples, &sounds);
    let view = wizard.view().tap_test.expect("tap test");
    assert_eq!(view.ignored, 1, "the sound before the step: {view:?}");
    let found: Vec<i64> = view
        .taps
        .iter()
        .filter(|tap| tap.problem.is_none())
        .map(|tap| tap.audio_onset_us)
        .collect();
    assert_eq!(found, onsets);
    assert_eq!(view.taps.len(), 12);
    let result = view.result.expect("result");
    assert_eq!(result.taps, 6);
    assert!(result.accepted, "{result:?}");

    // 16 sounds without a shake do not use up the 10 taps.
    let (samples, onsets, size) = tap_scenario(20_000_000);
    let mut sounds: Vec<i64> = (1..=16).map(|n| n * 1_100_000).collect();
    sounds.extend(&onsets);
    let mut wizard = tap_wizard(size);
    run_taps(&mut wizard, &samples, &sounds);
    let view = wizard.view().tap_test.expect("tap test");
    let failed = view.taps.iter().filter(|tap| tap.problem.is_some());
    assert_eq!(failed.count(), 10, "the list stays short: {view:?}");
    assert_eq!(view.ignored, 6, "the removed sounds are counted: {view:?}");
    assert_eq!(view.result.expect("result").taps, 6);
}

#[test]
fn fr_cal_006_the_frame_rate_gives_no_systematic_error() {
    // The shake is 10 ms long. At 60 fps it is shorter than one frame
    // interval. The mean over all frame phases stays 12 ms. A line between the
    // two frames gave 7.4 ms at 60 fps and 10.5 ms at 125 fps.
    for fps in [60, 100, 125, 250] {
        let text = TAPS.replace("\"fps\": 250", &format!("\"fps\": {fps}"));
        let mut deltas = Vec::new();
        for phase in 0..40 {
            let (samples, onsets, size) = scenario_taps(&text, 1_000_000 + phase * 977);
            let mut wizard = tap_wizard(size);
            run_taps(&mut wizard, &samples, &onsets);
            let view = wizard.view().tap_test.expect("tap test");
            deltas.extend(view.taps.iter().filter_map(|tap| tap.delta_us));
        }
        assert_eq!(deltas.len(), 240, "{fps} fps: each tap has an onset");
        let mean = deltas.iter().sum::<i64>() / 240;
        assert!((mean - 12_000).abs() <= 1_000, "{fps} fps: mean {mean} µs");
    }
}
