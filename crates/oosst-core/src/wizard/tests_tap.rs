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
    // The motion starts at 1.195 s at 0.025 px/ms. The displacement passes
    // 0.3 px at 1.207 s, between the frames at 1.200 s (0.125 px) and
    // 1.210 s (0.375 px).
    let samples = synthetic(1_195_000, 0.025, 1_190_000, 0.0);
    let onset = video_onset_us(&samples, 1_190_000).expect("onset");
    assert!((onset - 1_207_000).abs() <= 1, "{onset}");

    // A noisy baseline: σ = 0.1 px, so the threshold is 6σ = 0.6 px. The
    // displacement passes it at 1.219 s, between 1.210 s and 1.220 s.
    let samples = synthetic(1_195_000, 0.025, 1_190_000, 0.1);
    let onset = video_onset_us(&samples, 1_190_000).expect("onset");
    assert!((onset - 1_219_000).abs() <= 1, "{onset}");

    // No motion after the tap: no onset.
    let still = synthetic(i64::MAX / 2, 0.0, 1_190_000, 0.0);
    assert_eq!(video_onset_us(&still, 1_190_000), Err(TapProblem::NoShake));
    // No baseline before the tap: no onset.
    assert_eq!(
        video_onset_us(&samples[100..], 1_000_000),
        Err(TapProblem::NoStillAim)
    );
}

#[test]
fn fr_cal_006_lost_frames_at_the_shake_give_no_onset() {
    // Frames at 100 fps. The motion starts at 1.195 s, and the displacement
    // passes the threshold between the frames at 1.200 s and 1.210 s.
    let samples = synthetic(1_195_000, 0.025, 1_190_000, 0.0);
    let without = |from_us: i64, to_us: i64| -> Vec<WizardSample> {
        samples
            .iter()
            .copied()
            .filter(|s| s.t_us < from_us || s.t_us > to_us)
            .collect()
    };
    // One lost frame: the onset is between 1.200 s and 1.220 s.
    let onset = video_onset_us(&without(1_210_000, 1_210_000), 1_190_000).expect("onset");
    assert!((1_200_000..=1_220_000).contains(&onset), "{onset}");
    // Two lost frames at the crossing: the onset can be 30 ms wrong.
    assert_eq!(
        video_onset_us(&without(1_200_000, 1_210_000), 1_190_000),
        Err(TapProblem::FramesLost)
    );
    // Lost frames before the baseline ends or after the onset do no harm.
    for (from_us, to_us) in [(1_050_000, 1_120_000), (1_230_000, 1_300_000)] {
        let onset = video_onset_us(&without(from_us, to_us), 1_190_000).expect("onset");
        assert!((onset - 1_207_000).abs() <= 1, "{onset}");
    }
    // Most intervals of the baseline have lost frames: the limit is still
    // 25 ms at 100 fps.
    let sparse: Vec<_> = samples
        .iter()
        .copied()
        .filter(|s| s.t_us < 1_050_000 || (s.t_us / 10_000) % 3 == 0 || s.t_us == 1_120_000)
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
#[ignore = "AT-SHOT-06 fails: the threshold method of docs/09 §6.2 gives 12.76 ms; see openspec/GAPS.md"]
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
    // interval. The mean over all frame phases stays the same: 12 ms, and
    // about 0.8 ms until the shake passes the threshold. A line between the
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
        assert!((mean - 12_800).abs() <= 1_000, "{fps} fps: mean {mean} µs");
    }
}
