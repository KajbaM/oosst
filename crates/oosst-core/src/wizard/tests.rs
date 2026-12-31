//! Tests of the calibration wizard (FR-CAL-007, FR-CAL-002, FR-CAL-004,
//! FR-CAL-005).

use super::{
    move_min_px, DeviceInput, OrientationPhase, OrientationStep, RollPhase, StepStatus,
    TaughtShots, Wizard, WizardError, WizardSample, WizardStep, REPEAT_ADVICE, STEP_ORDER,
};
use crate::devices::rate::check_rate;
use crate::geometry::CalibrationParams;
use crate::settings::{OrientationSettings, ScaleMode};
use crate::simulator::render::FrameRenderer;
use crate::simulator::scenario::Scenario;
use crate::simulator::trajectory::Trajectory;
use crate::vision::flicker::FlickerReport;
use crate::Target;
use serde_json::{json, Value};

const AP: &str = include_str!("../../../../data/targets/issf_10m_air_pistol.json");
const RIGHT_UP: &str = include_str!("../../../../testdata/scenarios/cal_right_up.json");
const HORIZONTAL: &str = include_str!("../../../../testdata/scenarios/cal_sweep_horizontal.json");
const VERTICAL: &str = include_str!("../../../../testdata/scenarios/cal_sweep_vertical.json");

/// The raw detections of the "right, then up" scenario at the camera
/// rate, for a camera mounted with `orientation`.
fn right_up_samples(orientation: Value) -> (Vec<WizardSample>, [u32; 2]) {
    let mut value: Value = serde_json::from_str(RIGHT_UP).expect("json");
    value["orientation"] = orientation;
    let scenario = Scenario::from_json(&value.to_string()).expect("scenario");
    let target = Target::load(AP).expect("target");
    let trajectory = Trajectory::new(&scenario, target.black.diameter_mm);
    let renderer = FrameRenderer::new(&scenario, &target);
    let period_us = libm::round(scenario.frame_period_us()) as i64;
    let samples = (0..=scenario.duration_us() / period_us)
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
    (samples, scenario.resolution)
}

const HOLD: &str = include_str!("../../../../testdata/scenarios/basic_ap10.json");
const FULL_HD: (u32, u32) = (1920, 1080);

/// The black diameter of the 10 m air pistol target, mm.
const BLACK_MM: f64 = 59.5;

fn params(orientation: OrientationSettings) -> CalibrationParams {
    CalibrationParams {
        orientation,
        ..CalibrationParams::default()
    }
}

fn run_orientation(wizard: &mut Wizard, samples: &[WizardSample]) {
    for sample in samples {
        wizard.feed(*sample);
    }
}

/// The raw centres of a shooter who lifts the gun, holds it (σ = 4 mm), and
/// moves it by `move_mm` right after 5 s and up after 8 s. The camera sees
/// `px_per_mm`, and gives a sample only for a disc in the image.
fn hold_samples(seed: u64, px_per_mm: f64, move_mm: f64) -> Vec<WizardSample> {
    let mut value: Value = serde_json::from_str(HOLD).expect("json");
    value["seed"] = json!(seed);
    value["events"] = json!([]);
    value["shooter"]["hold_sigma_mm"] = json!(4.0);
    value["shooter"]["aim_time_s"] = json!([20.0, 20.0]);
    value["shooter"]["off_target_s"] = json!([1.0, 1.0]);
    value["shooter"]["approach_s"] = json!([1.0, 1.0]);
    let scenario = Scenario::from_json(&value.to_string()).expect("scenario");
    let trajectory = Trajectory::new(&scenario, BLACK_MM);
    let r_px = BLACK_MM / 2.0 * px_per_mm;
    let (width, height) = (f64::from(FULL_HD.0), f64::from(FULL_HD.1));
    let ramp = |t_us: i64, from_us: i64| ((t_us - from_us) as f64 / 400_000.0).clamp(0.0, 1.0);
    (1_000_000..17_000_000)
        .step_by(10_000)
        .filter_map(|t_us| {
            let aim = trajectory.aim_at(t_us);
            let x_mm = aim.x_mm + move_mm * ramp(t_us, 7_000_000);
            let y_mm = aim.y_mm + move_mm * ramp(t_us, 10_000_000);
            let sample = WizardSample {
                t_us,
                raw_u_px: width / 2.0 - x_mm * px_per_mm,
                raw_v_px: height / 2.0 + y_mm * px_per_mm,
                r_px,
            };
            let inside = (r_px..width - r_px).contains(&sample.raw_u_px)
                && (r_px..height - r_px).contains(&sample.raw_v_px);
            inside.then_some(sample)
        })
        .collect()
}

/// The lift of the gun and the wobble of the hold were a "move right" at a
/// high image resolution.
#[test]
fn fr_cal_002_a_lift_and_a_hold_are_not_a_move() {
    let run = |samples: &[WizardSample]| {
        let mut step = OrientationStep::default();
        for sample in samples {
            step.feed(*sample, &OrientationSettings::default(), 0.0, FULL_HD);
        }
        step
    };
    for seed in 0..20 {
        for (px_per_mm, move_mm) in [(2.0, 60.0), (7.2, 35.0)] {
            let step = run(&hold_samples(seed, px_per_mm, 0.0));
            assert_eq!(step.phase(), OrientationPhase::Right, "seed {seed}");
            let step = run(&hold_samples(seed, px_per_mm, move_mm));
            let result = step.result().expect("two moves");
            assert!(result.right_ok && result.up_ok, "seed {seed}: {result:?}");
        }
    }
}

/// One radius of the disc, but at most half of the room to the image edge.
#[test]
fn fr_cal_002_the_smallest_move_fits_the_image() {
    assert_eq!(move_min_px(50.0, (640, 480)), 50.0);
    assert_eq!(move_min_px(100.0, (640, 480)), 70.0);
    assert_eq!(move_min_px(100.0, (480, 640)), 70.0);
    // A disc that almost fills the image.
    assert_eq!(move_min_px(200.0, (640, 480)), 60.0);
}

#[test]
fn fr_cal_007_wizard_chains_the_steps() {
    assert_eq!(
        STEP_ORDER,
        [
            WizardStep::DeviceCheck,
            WizardStep::Orientation,
            WizardStep::ImageQuality,
            WizardStep::ScaleLock,
            WizardStep::Roll,
            WizardStep::TapTest,
            WizardStep::Zeroing,
            WizardStep::TeachShots,
        ]
    );
    let (samples, [width, height]) = right_up_samples(json!({}));
    let base = CalibrationParams::default();
    let mut wizard = Wizard::chain(base.clone(), width, height, BLACK_MM);
    assert_eq!(wizard.current_step(), Some(WizardStep::DeviceCheck));
    assert_eq!(wizard.accept(), Err(WizardError::NoResult));
    wizard.set_device(device(100.0, 0.1));
    wizard.accept().expect("the camera passes");
    assert_eq!(wizard.current_step(), Some(WizardStep::Orientation));
    assert_eq!(wizard.accept(), Err(WizardError::NoResult));
    run_orientation(&mut wizard, &samples);
    wizard.accept().expect("orientation passes");
    let mut visited = vec![WizardStep::DeviceCheck, WizardStep::Orientation];
    while let Some(step) = wizard.current_step() {
        visited.push(step);
        if step == WizardStep::ImageQuality {
            // The image-quality step only advises: accept passes it (FR-CAL-003).
            wizard.accept().expect("image quality passes");
            continue;
        }
        assert_eq!(wizard.accept(), Err(WizardError::NoResult), "{step:?}");
        wizard.skip().expect("skip");
    }
    assert_eq!(visited, STEP_ORDER);
    assert!(wizard.is_finished());
    let view = wizard.view();
    let statuses: Vec<StepStatus> = view.steps.iter().map(|step| step.status).collect();
    assert_eq!(statuses[0], StepStatus::Passed);
    assert_eq!(statuses[1], StepStatus::Passed);
    assert_eq!(statuses[2], StepStatus::Passed);
    assert!(statuses[3..]
        .iter()
        .all(|status| *status == StepStatus::Skipped));
    assert_eq!(wizard.params(), &base, "an upright camera needs no change");
    assert!(!wizard.changed());
    assert_eq!(view.base, view.params);
    assert_eq!(wizard.skip(), Err(WizardError::Finished));

    // Each step also runs alone.
    for step in STEP_ORDER {
        let mut single = Wizard::single(step, base.clone(), width, height, BLACK_MM);
        assert_eq!(single.current_step(), Some(step));
        assert_eq!(single.view().steps.len(), 1);
        single.skip().expect("skip");
        assert!(single.is_finished());
    }
}

/// A camera with a requested rate of 100 fps: the delivered rate, and the
/// brightness change of the light in percent (limits 95 % and 2 %).
fn device(delivered_fps: f64, flicker_pct: f64) -> DeviceInput {
    DeviceInput {
        format: Some("GREY".to_owned()),
        rate: check_rate(100.0, delivered_fps, 95.0),
        flicker: Some(FlickerReport {
            light_hz: 100.0,
            alias_hz: 0.0,
            amplitude_pct: flicker_pct,
            warn: flicker_pct >= 2.0,
        }),
        exposure_manual: Some(true),
        exposure_priority_off: Some(true),
    }
}

/// docs/13 §7.5 step 1: the rate and the flicker decide the device check.
/// The exposure controls give only advice.
#[test]
fn fr_cal_007_device_check_needs_the_rate_and_steady_light() {
    let check = |input: DeviceInput| {
        let mut wizard = Wizard::single(
            WizardStep::DeviceCheck,
            CalibrationParams::default(),
            800,
            600,
            BLACK_MM,
        );
        assert!(wizard.set_device(input.clone()), "the first value");
        assert!(!wizard.set_device(input), "no change");
        let view = wizard.view().device_check.expect("device check");
        assert_eq!((view.width, view.height), (800, 600));
        let accepted = wizard.accept();
        assert_eq!(view.passed, accepted.is_ok());
        assert_eq!(wizard.is_finished(), accepted.is_ok());
        accepted
    };
    assert_eq!(check(device(95.0, 1.9)), Ok(()));
    assert_eq!(check(device(94.9, 0.1)), Err(WizardError::Rejected));
    assert_eq!(check(device(100.0, 2.0)), Err(WizardError::Rejected));
    // Automatic exposure and a missing control do not stop the step.
    let automatic = DeviceInput {
        exposure_manual: Some(false),
        exposure_priority_off: None,
        ..device(100.0, 0.1)
    };
    assert_eq!(check(automatic), Ok(()));
    // Without a measurement there is no result.
    let no_rate = DeviceInput {
        rate: None,
        ..device(100.0, 0.1)
    };
    let no_flicker = DeviceInput {
        flicker: None,
        ..device(100.0, 0.1)
    };
    assert_eq!(check(no_rate), Err(WizardError::NoResult));
    assert_eq!(check(no_flicker), Err(WizardError::NoResult));
}

#[test]
fn fr_cal_007_retry_of_the_device_check_measures_again() {
    let base = CalibrationParams::default();
    let mut wizard = Wizard::chain(base, 800, 600, BLACK_MM);
    wizard.set_device(device(50.0, 0.1));
    assert_eq!(wizard.accept(), Err(WizardError::Rejected));
    wizard.retry().expect("retry");
    assert_eq!(wizard.view().device_check, None);
    wizard.skip().expect("skip");
    // The other steps do not use the camera state.
    assert!(!wizard.set_device(device(100.0, 0.1)));
    assert_eq!(wizard.view().device_check, None);
}

/// docs/13 §7.5 step 8: one taught fingerprint passes the teach step.
#[test]
fn fr_cal_007_teach_step_needs_one_taught_shot() {
    let base = CalibrationParams::default();
    let mut wizard = Wizard::single(WizardStep::TeachShots, base, 800, 600, BLACK_MM);
    assert_eq!(wizard.view().taught, Some(TaughtShots::default()));
    assert_eq!(wizard.accept(), Err(WizardError::NoResult));
    let taught = TaughtShots {
        live: None,
        dry: Some(5),
    };
    assert!(wizard.set_taught(taught));
    assert!(!wizard.set_taught(taught), "no change");
    assert_eq!(wizard.view().taught, Some(taught));
    wizard.accept().expect("taught");
    assert!(wizard.is_finished());
    assert_eq!(wizard.view().taught, None);
    assert!(!wizard.changed(), "the teach step changes no parameter");
}

#[test]
fn fr_cal_002_wizard_detects_a_mirrored_axis() {
    let (samples, [width, height]) = right_up_samples(json!({"mirror_h": true}));
    let mut wizard = Wizard::single(
        WizardStep::Orientation,
        CalibrationParams::default(),
        width,
        height,
        BLACK_MM,
    );
    run_orientation(&mut wizard, &samples);
    let result = wizard.orientation_result().expect("result");
    assert!(result.right_px.x_px < 0.0, "the aim point moves in -x");
    assert!(!result.right_ok && result.up_ok);
    let mirrored = OrientationSettings {
        rotate: 0,
        mirror_h: true,
        mirror_v: false,
    };
    assert_eq!(result.proposal, Some(mirrored.clone()));
    wizard.accept().expect("accept");
    assert!(wizard.is_finished());
    assert!(wizard.changed());
    assert_eq!(wizard.params().orientation, mirrored);
}

#[test]
fn fr_cal_002_wizard_detects_a_rotation() {
    let (samples, [width, height]) = right_up_samples(json!({"rotate": 90}));
    let mut wizard = Wizard::single(
        WizardStep::Orientation,
        CalibrationParams::default(),
        width,
        height,
        BLACK_MM,
    );
    run_orientation(&mut wizard, &samples);
    let result = wizard.orientation_result().expect("result");
    assert!(!(result.right_ok && result.up_ok));
    let rotated = OrientationSettings {
        rotate: 90,
        mirror_h: false,
        mirror_v: false,
    };
    assert_eq!(result.proposal, Some(rotated.clone()));
    wizard.accept().expect("accept");
    assert_eq!(wizard.params().orientation, rotated);

    // The next check with the proposed setting passes: +x, then +y.
    let mut check = Wizard::single(
        WizardStep::Orientation,
        params(rotated),
        width,
        height,
        BLACK_MM,
    );
    run_orientation(&mut check, &samples);
    let result = check.orientation_result().expect("result");
    assert!(result.right_ok && result.up_ok);
    assert!(result.right_px.x_px > 30.0 && result.up_px.y_px > 30.0);

    // Retry clears the measurement.
    check.retry().expect("retry");
    assert!(check.orientation_result().is_none());
    assert_eq!(check.accept(), Err(WizardError::NoResult));
}

/// Valid detections every `period_us` with the radius `radius(k)`.
fn radius_samples(
    count: usize,
    period_us: i64,
    radius: impl Fn(usize) -> f64,
) -> Vec<WizardSample> {
    (0..count)
        .map(|k| WizardSample {
            t_us: 5_000_000 + k as i64 * period_us,
            raw_u_px: 320.0,
            raw_v_px: 240.0,
            r_px: radius(k),
        })
        .collect()
}

fn scale_lock() -> Wizard {
    Wizard::single(
        WizardStep::ScaleLock,
        CalibrationParams::default(),
        640,
        480,
        BLACK_MM,
    )
}

#[test]
fn fr_cal_004_scale_lock_collects_100_detections_over_1_s() {
    // 500 fps: 100 detections come after 0.2 s, but the window needs 1 s.
    let fast = radius_samples(501, 2_000, |_| 50.0);
    let mut wizard = scale_lock();
    for sample in &fast[..500] {
        wizard.feed(*sample);
    }
    assert!(wizard.view().scale_lock.is_none(), "less than 1 s");
    assert_eq!(wizard.accept(), Err(WizardError::NoResult));
    wizard.feed(fast[500]);
    let result = wizard.view().scale_lock.expect("result after 1 s");
    assert_eq!(result.report.samples, 501);
    assert_eq!(result.duration_us, 1_000_000);

    // 10 fps: 1 s passes first, but the window needs 100 detections.
    let slow = radius_samples(100, 100_000, |_| 50.0);
    let mut wizard = scale_lock();
    for sample in &slow[..99] {
        wizard.feed(*sample);
    }
    assert!(
        wizard.view().scale_lock.is_none(),
        "less than 100 detections"
    );
    // A detection without a radius is not valid for the scale lock.
    let mut no_radius = slow[99];
    no_radius.r_px = f64::NAN;
    assert!(!wizard.feed(no_radius));
    assert!(wizard.view().scale_lock.is_none());
    assert!(wizard.feed(slow[99]));
    let result = wizard.view().scale_lock.expect("result");
    assert_eq!(result.report.samples, 100);

    // s_locked = median(r) / R_ref with R_ref = 59.5 / 2 mm.
    let report = &result.report;
    assert_eq!(report.median_r_px, 50.0);
    assert_eq!(report.r_ref_mm, BLACK_MM / 2.0);
    assert!((report.s_locked - 50.0 / 29.75).abs() < 1e-12);
    assert_eq!(report.iqr_r_px, 0.0);
    assert!(report.stable && result.warning.is_none());
    // The step stops after the window: later detections are not used.
    assert!(!wizard.feed(slow[99]));

    wizard.accept().expect("accept");
    assert!(wizard.is_finished());
    let scale = &wizard.params().scale;
    assert_eq!(scale.mode, ScaleMode::Locked);
    assert_eq!(scale.s_locked, Some(report.s_locked));
    assert_eq!(scale.r_ref_mm, Some(29.75));
    // The scale is valid for this image size only.
    assert_eq!(scale.frame_px, Some([640, 480]));
}

#[test]
fn fr_cal_004_scale_lock_warns_about_unstable_detection() {
    // Radii spread evenly over ±spread around 50 px: IQR/median ≈ spread.
    let run = |spread: f64| {
        let samples = radius_samples(200, 10_000, |k| {
            50.0 * (1.0 + spread * (2.0 * (k % 11) as f64 / 10.0 - 1.0))
        });
        let mut wizard = scale_lock();
        for sample in &samples {
            wizard.feed(*sample);
        }
        let result = wizard.view().scale_lock.expect("result");
        (wizard, result)
    };
    let (_, steady) = run(0.015);
    assert!(steady.report.spread < 0.02, "{steady:?}");
    assert!(steady.report.stable && steady.warning.is_none());

    let (mut wizard, unstable) = run(0.03);
    let report = &unstable.report;
    assert!(report.spread > 0.02 && report.spread < 0.04, "{unstable:?}");
    assert!((report.iqr_r_px - (report.q3_r_px - report.q1_r_px)).abs() < 1e-12);
    assert!((report.spread - report.iqr_r_px / report.median_r_px).abs() < 1e-12);
    assert!(!report.stable);
    let warning = unstable.warning.expect("warning");
    assert!(
        warning.contains("lighting") && warning.contains("focus"),
        "{warning}"
    );
    // The warning does not block the result; retry clears it.
    wizard.retry().expect("retry");
    assert!(wizard.view().scale_lock.is_none());
}

/// The raw detections of a scenario at the camera rate, from 0 to `end_s`.
fn scenario_samples(value: &Value, end_s: f64) -> Vec<WizardSample> {
    let scenario = Scenario::from_json(&value.to_string()).expect("scenario");
    let target = Target::load(AP).expect("target");
    let trajectory = Trajectory::new(&scenario, target.black.diameter_mm);
    let renderer = FrameRenderer::new(&scenario, &target);
    let period_us = libm::round(scenario.frame_period_us()) as i64;
    let end_us = libm::round(end_s * 1e6) as i64;
    (0..=end_us / period_us)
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
        .collect()
}

/// The scenario `first`, then the path of `second`: a 1 s hold at the end
/// of `first`, a 0.5 s move to the start of `second`, a 1.5 s hold, and
/// `second`. Returns the scenario and its end, s.
fn sweeps(first: &str, second: &str) -> (Value, f64) {
    let mut value: Value = serde_json::from_str(first).expect("json");
    let second: Value = serde_json::from_str(second).expect("json");
    let end_s = value["duration_s"].as_f64().expect("duration");
    let path = value["script"]["path"].as_array_mut().expect("path");
    let last = path.last().expect("waypoint").clone();
    let next = &second["script"]["path"];
    path.push(json!({"t_s": end_s + 1.0, "x_mm": last["x_mm"], "y_mm": last["y_mm"]}));
    path.push(json!({"t_s": end_s + 1.5, "x_mm": next[0]["x_mm"], "y_mm": next[0]["y_mm"]}));
    for point in next.as_array().expect("path") {
        let t_s = point["t_s"].as_f64().expect("t_s") + end_s + 3.0;
        path.push(json!({"t_s": t_s, "x_mm": point["x_mm"], "y_mm": point["y_mm"]}));
    }
    let total_s = end_s + 3.0 + second["duration_s"].as_f64().expect("duration") + 1.0;
    value["duration_s"] = json!(total_s);
    (value, total_s)
}

fn roll_wizard() -> Wizard {
    Wizard::single(
        WizardStep::Roll,
        CalibrationParams::default(),
        640,
        480,
        BLACK_MM,
    )
}

#[test]
fn fr_cal_005_at_cal_08_wizard_roll_step_recovers_7_degrees() {
    let (value, end_s) = sweeps(HORIZONTAL, VERTICAL);
    let samples = scenario_samples(&value, end_s);
    let mut wizard = roll_wizard();
    assert_eq!(wizard.view().roll_phase, Some(RollPhase::Horizontal));
    // The horizontal sweep ends with the hold after 4 s.
    for sample in samples.iter().filter(|s| s.t_us <= 4_700_000) {
        wizard.feed(*sample);
    }
    let view = wizard.view();
    assert_eq!(view.roll_phase, Some(RollPhase::Vertical), "{view:?}");
    let roll = view.roll.expect("roll after the horizontal sweep");
    assert!((roll.roll_deg - 7.0).abs() <= 0.5, "AT-CAL-08: {roll:?}");
    assert_eq!(roll.vertical_ok, None);
    assert_eq!(
        wizard.accept(),
        Err(WizardError::NoResult),
        "no verification"
    );

    for sample in samples.iter().filter(|s| s.t_us > 4_700_000) {
        wizard.feed(*sample);
    }
    let view = wizard.view();
    assert_eq!(view.roll_phase, Some(RollPhase::Done), "{view:?}");
    let roll = view.roll.expect("result");
    let axis = roll.vertical_axis_deg.expect("vertical axis");
    assert!(90.0 - axis.abs() <= 5.0, "{roll:?}");
    assert_eq!(roll.vertical_ok, Some(true));
    assert!(roll.warning.is_none());
    // The vertical sweep does not have the move between the sweeps: the
    // step ignores the 3 s after the horizontal sweep. The sweep has the
    // last 4 s at 100 fps.
    assert!(90.0 - axis.abs() < 0.5, "{roll:?}");
    assert!((400..=650).contains(&roll.vertical_samples), "{roll:?}");

    wizard.accept().expect("accept");
    assert!(wizard.is_finished());
    assert!((wizard.params().roll_deg - 7.0).abs() <= 0.5);
    assert_eq!(wizard.params().roll_deg, roll.roll_deg);
}

#[test]
fn fr_cal_005_wizard_rejects_a_failed_vertical_verification() {
    // The second sweep is horizontal again: its axis is near 0°, not 90°.
    let (value, end_s) = sweeps(HORIZONTAL, HORIZONTAL);
    let samples = scenario_samples(&value, end_s);
    let mut wizard = roll_wizard();
    for sample in &samples {
        wizard.feed(*sample);
    }
    let roll = wizard.view().roll.expect("result");
    assert_eq!(wizard.view().roll_phase, Some(RollPhase::Done));
    assert_eq!(roll.vertical_ok, Some(false), "{roll:?}");
    assert!(roll.vertical_axis_deg.is_some_and(|axis| axis.abs() < 10.0));
    assert_eq!(roll.warning, Some(REPEAT_ADVICE));
    assert_eq!(wizard.accept(), Err(WizardError::Rejected));
    assert_eq!(
        wizard.params().roll_deg,
        CalibrationParams::default().roll_deg
    );

    // Retry asks for the horizontal sweep again.
    wizard.retry().expect("retry");
    assert_eq!(wizard.view().roll_phase, Some(RollPhase::Horizontal));
    assert!(wizard.view().roll.is_none());
}

/// The sway of a free hand, px: sines of different periods. In each 0.5 s
/// the centre moves by more than 9 px, as in the free-hand sessions of a
/// real station.
fn sway_px(t_us: i64) -> (f64, f64) {
    let t_s = t_us as f64 / 1e6;
    let wave = |amplitude: f64, period_s: f64, phase: f64| {
        amplitude * libm::sin(2.0 * std::f64::consts::PI * t_s / period_s + phase)
    };
    (
        wave(6.0, 0.9, 0.3) + wave(4.0, 0.37, 1.0),
        wave(6.0, 1.1, 2.0) + wave(4.0, 0.31, 0.2),
    )
}

fn with_sway(samples: &[WizardSample]) -> Vec<WizardSample> {
    let swayed = samples.iter().map(|sample| {
        let (du, dv) = sway_px(sample.t_us);
        WizardSample {
            raw_u_px: sample.raw_u_px + du,
            raw_v_px: sample.raw_v_px + dv,
            ..*sample
        }
    });
    swayed.collect()
}

/// FR-CAL-005: the step does not need a still gun. The sway is larger than
/// the 4.5 px that the step needed before 2026-12-27.
#[test]
fn fr_cal_005_wizard_roll_step_works_with_the_sway_of_a_free_hand() {
    let (value, end_s) = sweeps(HORIZONTAL, VERTICAL);
    let samples = with_sway(&scenario_samples(&value, end_s));
    let stillest = samples
        .windows(51)
        .map(|half_second| {
            let last = half_second[50];
            let far = |s: &WizardSample| {
                libm::hypot(s.raw_u_px - last.raw_u_px, s.raw_v_px - last.raw_v_px)
            };
            half_second.iter().map(far).fold(0.0, f64::max)
        })
        .fold(f64::MAX, f64::min);
    assert!(stillest > 4.5, "never still: {stillest} px");
    let mut wizard = roll_wizard();
    for sample in &samples {
        wizard.feed(*sample);
    }
    let roll = wizard.view().roll.expect("result");
    assert_eq!(roll.vertical_ok, Some(true), "{roll:?}");
    assert!((roll.roll_deg - 7.0).abs() <= 3.0, "{roll:?}");
    wizard.accept().expect("accept");
}

/// FR-CAL-005: a gun that only sways, and a gun that comes up one time, are
/// not a sweep.
#[test]
fn fr_cal_005_wizard_roll_step_ignores_a_hold_and_one_move() {
    let hold = |t_us: i64, v_px: f64| WizardSample {
        t_us,
        raw_u_px: 320.0,
        raw_v_px: v_px,
        r_px: 50.0,
    };
    let samples: Vec<_> = (0..2_000)
        .map(|frame| {
            let t_us = frame * 10_000;
            // The gun comes up in the first 3 s, then the user aims.
            hold(t_us, 440.0 - 200.0 * (t_us as f64 / 3e6).min(1.0))
        })
        .collect();
    let mut wizard = roll_wizard();
    for sample in with_sway(&samples) {
        wizard.feed(sample);
    }
    assert_eq!(wizard.view().roll_phase, Some(RollPhase::Horizontal));
    assert!(wizard.view().roll.is_none());
}

/// FR-CAL-005: after a wrong vertical sweep, the user continues with a
/// correct one, without a retry.
#[test]
fn fr_cal_005_a_correct_vertical_sweep_replaces_a_wrong_one() {
    let mut wizard = roll_wizard();
    let (wrong, end_s) = sweeps(HORIZONTAL, HORIZONTAL);
    for sample in scenario_samples(&wrong, end_s) {
        wizard.feed(sample);
    }
    assert_eq!(wizard.accept(), Err(WizardError::Rejected));
    let (value, total_s) = sweeps(HORIZONTAL, VERTICAL);
    let offset_us = libm::round(end_s * 1e6) as i64;
    for sample in scenario_samples(&value, total_s) {
        if sample.t_us >= 7_000_000 {
            wizard.feed(WizardSample {
                t_us: sample.t_us - 7_000_000 + offset_us,
                ..sample
            });
        }
    }
    let roll = wizard.view().roll.expect("result");
    assert_eq!(roll.vertical_ok, Some(true), "{roll:?}");
    assert!(roll.warning.is_none());
    wizard.accept().expect("accept");
}

/// FR-CAL-007: a value that changed after the wizard start stays.
#[test]
fn fr_cal_007_an_accepted_step_copies_only_its_own_value() {
    let accepted = CalibrationParams {
        roll_deg: 3.0,
        zero_mm: [1.0, 2.0],
        av_offset_us: 4_000,
        ..CalibrationParams::default()
    };
    let current = CalibrationParams {
        roll_deg: -1.0,
        zero_mm: [0.5, 0.0],
        av_offset_us: 9_000,
        ..CalibrationParams::default()
    };
    let after = |step: WizardStep| {
        let mut params = current.clone();
        step.copy_result(&accepted, &mut params);
        (params.roll_deg, params.zero_mm, params.av_offset_us)
    };
    assert_eq!(after(WizardStep::Roll), (3.0, [0.5, 0.0], 9_000));
    assert_eq!(after(WizardStep::Zeroing), (-1.0, [1.0, 2.0], 9_000));
    assert_eq!(after(WizardStep::TapTest), (-1.0, [0.5, 0.0], 4_000));
    assert_eq!(after(WizardStep::DeviceCheck), (-1.0, [0.5, 0.0], 9_000));
}

/// FR-CAL-007, FR-CAL-010: the zero of the wizard start is in use until the
/// zeroing step ends.
#[test]
fn fr_cal_007_the_zeroing_step_is_open_until_it_ends() {
    let params = CalibrationParams::default();
    let mut wizard = Wizard::chain(params.clone(), 640, 480, 59.5);
    while wizard.current_step() != Some(WizardStep::TeachShots) {
        assert!(wizard.zeroing_open());
        wizard.skip().expect("skip");
    }
    assert!(!wizard.zeroing_open());
    let alone = Wizard::single(WizardStep::Orientation, params, 640, 480, 59.5);
    assert!(!alone.zeroing_open());
}

/// FR-CAL-007 "New station": without a scale of the camera, the wizard runs
/// up to the scale lock, refuses to skip it, and then continues.
#[test]
fn fr_cal_007_a_wizard_without_a_scale_needs_the_scale_lock() {
    let mut wizard = Wizard::chain(CalibrationParams::default(), 0, 0, 59.5).without_scale();
    assert!(wizard.view().scale_missing);
    for step in [
        WizardStep::DeviceCheck,
        WizardStep::Orientation,
        WizardStep::ImageQuality,
    ] {
        assert_eq!(wizard.current_step(), Some(step));
        assert!(step.runs_without_scale());
        wizard.skip().expect("skip");
    }
    assert_eq!(wizard.skip(), Err(WizardError::ScaleNeeded));
    assert_eq!(wizard.current_step(), Some(WizardStep::ScaleLock));
    wizard.set_frame(640, 480);
    for index in 0..150_i64 {
        wizard.feed(WizardSample {
            t_us: index * 10_000,
            raw_u_px: 320.0,
            raw_v_px: 240.0,
            r_px: 59.5,
        });
    }
    wizard.accept().expect("scale lock");
    assert!(!wizard.view().scale_missing);
    assert_eq!(wizard.params().scale.s_locked, Some(2.0));
    // The later steps need the scale, but the user can skip each of them.
    for step in [
        WizardStep::Roll,
        WizardStep::TapTest,
        WizardStep::Zeroing,
        WizardStep::TeachShots,
    ] {
        assert!(!step.runs_without_scale());
        assert_eq!(wizard.current_step(), Some(step));
        wizard.skip().expect("skip");
    }
    assert!(wizard.is_finished());
}
