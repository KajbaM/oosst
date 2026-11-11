//! Tests of the calibration wizard (FR-CAL-007, FR-CAL-002).

use super::{StepStatus, Wizard, WizardError, WizardSample, WizardStep, STEP_ORDER};
use crate::geometry::CalibrationParams;
use crate::settings::OrientationSettings;
use crate::simulator::render::FrameRenderer;
use crate::simulator::scenario::Scenario;
use crate::simulator::trajectory::Trajectory;
use crate::Target;
use serde_json::{json, Value};

const AP: &str = include_str!("../../../../oosst-spec/data/targets/issf_10m_air_pistol.json");
const RIGHT_UP: &str = include_str!("../../../../testdata/scenarios/cal_right_up.json");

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
            }
        })
        .collect();
    (samples, scenario.resolution)
}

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

#[test]
fn fr_cal_007_wizard_chains_the_steps() {
    assert_eq!(
        STEP_ORDER,
        [
            WizardStep::Orientation,
            WizardStep::ImageQuality,
            WizardStep::ScaleLock,
            WizardStep::Roll,
            WizardStep::TapTest,
            WizardStep::Zeroing,
        ]
    );
    let (samples, [width, height]) = right_up_samples(json!({}));
    let base = CalibrationParams::default();
    let mut wizard = Wizard::chain(base.clone(), width, height);
    assert_eq!(wizard.current_step(), Some(WizardStep::Orientation));
    assert_eq!(wizard.accept(), Err(WizardError::NoResult));
    run_orientation(&mut wizard, &samples);
    wizard.accept().expect("orientation passes");
    let mut visited = vec![WizardStep::Orientation];
    while let Some(step) = wizard.current_step() {
        visited.push(step);
        assert_eq!(wizard.accept(), Err(WizardError::NoResult), "{step:?}");
        wizard.skip().expect("skip");
    }
    assert_eq!(visited, STEP_ORDER);
    assert!(wizard.is_finished());
    let view = wizard.view();
    let statuses: Vec<StepStatus> = view.steps.iter().map(|step| step.status).collect();
    assert_eq!(statuses[0], StepStatus::Passed);
    assert!(statuses[1..]
        .iter()
        .all(|status| *status == StepStatus::Skipped));
    assert_eq!(wizard.params(), &base, "an upright camera needs no change");
    assert!(!wizard.changed());
    assert_eq!(wizard.skip(), Err(WizardError::Finished));

    // Each step also runs alone.
    for step in STEP_ORDER {
        let mut single = Wizard::single(step, base.clone(), width, height);
        assert_eq!(single.current_step(), Some(step));
        assert_eq!(single.view().steps.len(), 1);
        single.skip().expect("skip");
        assert!(single.is_finished());
    }
}

#[test]
fn fr_cal_002_wizard_detects_a_mirrored_axis() {
    let (samples, [width, height]) = right_up_samples(json!({"mirror_h": true}));
    let mut wizard = Wizard::single(
        WizardStep::Orientation,
        CalibrationParams::default(),
        width,
        height,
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
    let mut check = Wizard::single(WizardStep::Orientation, params(rotated), width, height);
    run_orientation(&mut check, &samples);
    let result = check.orientation_result().expect("result");
    assert!(result.right_ok && result.up_ok);
    assert!(result.right_px.x_px > 30.0 && result.up_px.y_px > 30.0);

    // Retry clears the measurement.
    check.retry().expect("retry");
    assert!(check.orientation_result().is_none());
    assert_eq!(check.accept(), Err(WizardError::NoResult));
}
