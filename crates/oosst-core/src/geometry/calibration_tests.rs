//! Edge values of the calibration formulas (docs/10 §5, §6).

use super::calibration::*;
use super::transform::{AimPosition, AimTransform};
use crate::settings::{CalibrationScope, CalibrationSettings, OrientationSettings};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn at(x_mm: f64, y_mm: f64) -> AimPosition {
    AimPosition { x_mm, y_mm }
}

/// A sweep of 21 samples along a line at `degrees` through (3, −4) mm.
fn sweep(degrees: f64) -> Vec<AimPosition> {
    let (sin, cos) = libm::sincos(degrees.to_radians());
    (-10..=10)
        .map(|k| at(3.0 + f64::from(k) * cos, -4.0 + f64::from(k) * sin))
        .collect()
}

#[test]
fn fr_cal_004_quartiles_lie_between_the_closest_values() {
    // Four values: the positions of the quartiles are 0.75, 1.5 and 2.25.
    let spread = radius_spread(&[40.0, 10.0, 30.0, 20.0]).expect("radii");
    assert!(close(spread.q1_r_px, 17.5), "{spread:?}");
    assert!(close(spread.median_r_px, 25.0), "{spread:?}");
    assert!(close(spread.q3_r_px, 32.5), "{spread:?}");
    assert!(close(spread.iqr_r_px, 15.0), "{spread:?}");
    assert!(close(spread.spread, 0.6), "{spread:?}");
    // One value is each of its quartiles.
    let one = radius_spread(&[12.0]).expect("radius");
    assert_eq!(
        (one.q1_r_px, one.median_r_px, one.q3_r_px),
        (12.0, 12.0, 12.0)
    );
    assert_eq!(one.spread, 0.0);
}

#[test]
fn fr_cal_004_a_radius_that_is_not_a_positive_number_has_no_spread() {
    assert_eq!(radius_spread(&[]), None);
    for wrong in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(radius_spread(&[20.0, wrong, 20.0]), None, "{wrong}");
    }
}

#[test]
fn fr_cal_004_scale_lock_has_100_samples_and_a_spread_of_two_percent() {
    // The disc has a diameter of 59.5 mm and a radius of 119 px: 4 px/mm.
    let steady = vec![119.0; SCALE_LOCK_MIN_SAMPLES];
    assert_eq!(
        scale_lock(&steady[1..], 59.5),
        Err(CalibrationError::NotEnoughSamples)
    );
    let report = scale_lock(&steady, 59.5).expect("lock");
    assert_eq!(report.samples, 100);
    assert!(close(report.r_ref_mm, 29.75), "{report:?}");
    assert!(close(report.s_locked, 4.0), "{report:?}");
    assert!(report.stable);
    // Quartiles at 100 ∓ 0.99 px are 1.98 %, at 100 ∓ 1.01 px 2.02 %.
    for (half, stable) in [(0.99, true), (1.01, false)] {
        let radii: Vec<f64> = (0..101)
            .map(|k| match k {
                0..=39 => 100.0 - half,
                40..=60 => 100.0,
                _ => 100.0 + half,
            })
            .collect();
        let report = scale_lock(&radii, 50.0).expect("lock");
        assert!(close(report.spread, half / 50.0), "{report:?}");
        assert_eq!(report.stable, stable, "{report:?}");
    }
    let mut broken = steady;
    broken[50] = f64::NAN;
    assert_eq!(
        scale_lock(&broken, 59.5),
        Err(CalibrationError::InvalidRadius)
    );
}

#[test]
fn fr_cal_004_the_scale_needs_a_positive_radius_and_diameter() {
    for wrong in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            scale_from_black_diameter(wrong, 59.5),
            Err(CalibrationError::InvalidRadius)
        );
        assert_eq!(
            scale_from_black_diameter(119.0, wrong),
            Err(CalibrationError::InvalidReferenceDiameter)
        );
    }
}

#[test]
fn fr_cal_010_a_position_needs_two_finite_coordinates() {
    for wrong in [at(f64::NAN, 1.0), at(1.0, f64::INFINITY)] {
        let error = Err(CalibrationError::InvalidCoordinate);
        assert_eq!(mean_point_of_impact(&[at(0.0, 0.0), wrong]), error);
        assert_eq!(mpi_zero_delta(&[at(0.0, 0.0)], wrong), error);
        assert_eq!(
            last_shot_correction(at(0.0, 0.0), at(0.0, 0.0), wrong),
            error
        );
    }
    assert_eq!(
        mean_point_of_impact(&[]),
        Err(CalibrationError::NotEnoughSamples)
    );
}

#[test]
fn fr_cal_012_nudge_down_and_left_subtract_the_step() {
    let zero = at(1.0, 2.0);
    assert_eq!(nudge_zero(zero, 0.5, NudgeDirection::Down), at(1.0, 1.5));
    assert_eq!(nudge_zero(zero, 0.5, NudgeDirection::Left), at(0.5, 2.0));
}

#[test]
fn fr_cal_005_the_axis_of_a_sweep_is_between_minus_90_and_90_degrees() {
    for degrees in [-60.0, -44.0, 0.0, 30.0, 44.0, 89.0] {
        let axis = principal_axis_deg(&sweep(degrees)).expect("axis");
        assert!((axis - degrees).abs() < 1e-6, "{degrees}: {axis}");
    }
    // A vertical line has the angle 90°, not −90°.
    for y in [[0.0, 5.0], [5.0, 0.0]] {
        let axis = principal_axis_deg(&[at(2.0, y[0]), at(2.0, y[1])]).expect("axis");
        assert!((axis - 90.0).abs() < 1e-6, "{axis}");
    }
    // The roll of a sweep is the smaller angle to an axis of the camera.
    for (degrees, roll) in [(44.0, 44.0), (-44.0, -44.0), (60.0, -30.0), (-60.0, 30.0)] {
        let found = roll_from_horizontal_sweep(&sweep(degrees)).expect("roll");
        assert!((found - roll).abs() < 1e-6, "{degrees}: {found}");
    }
}

#[test]
fn fr_cal_005_a_sweep_without_a_direction_is_refused() {
    assert_eq!(
        principal_axis_deg(&[at(1.0, 1.0)]),
        Err(CalibrationError::NotEnoughSamples)
    );
    let square = [at(1.0, 1.0), at(-1.0, 1.0), at(-1.0, -1.0), at(1.0, -1.0)];
    for samples in [square, [at(2.0, 2.0); 4]] {
        assert_eq!(
            principal_axis_deg(&samples),
            Err(CalibrationError::NoPrincipalAxis)
        );
    }
}

#[test]
fn fr_cal_005_the_vertical_sweep_has_a_tolerance_of_five_degrees() {
    let ok = |degrees: f64, roll: f64| vertical_sweep_ok(&sweep(degrees), roll).expect("sweep");
    for degrees in [90.0, 85.1, 94.9, -85.1] {
        assert!(ok(degrees, 0.0), "{degrees}");
    }
    for degrees in [84.9, 95.1, 0.0, 45.0] {
        assert!(!ok(degrees, 0.0), "{degrees}");
    }
    // The roll of the camera moves both sweeps by the same angle.
    assert!(ok(102.0, 12.0));
    assert!(!ok(102.0, 0.0));
}

#[test]
fn fr_cal_006_a_tap_test_has_five_taps_and_a_deviation_of_3_ms() {
    assert_eq!(tap_test(&[]), Err(CalibrationError::NotEnoughSamples));
    let accepted = |deltas: &[i64]| tap_test(deltas).expect("taps").accepted;
    assert!(accepted(&[20_000; TAP_TEST_MIN_TAPS]));
    assert!(!accepted(&[20_000; TAP_TEST_MIN_TAPS - 1]));
    assert!(accepted(&[17_000, 17_000, 20_000, 23_000, 23_000]));
    assert!(!accepted(&[16_999, 16_999, 20_000, 23_001, 23_001]));
}

#[test]
fn fr_cal_006_the_middle_of_two_values_is_rounded_down() {
    assert_eq!(median_us(&[]), None);
    assert_eq!(median_us(&[9, 1, 5]), Some(5));
    assert_eq!(median_us(&[10, 1, 4, 2]), Some(3));
    assert_eq!(median_us(&[1, 4]), Some(2));
    assert_eq!(median_us(&[-4, -1]), Some(-3));
}

#[test]
fn fr_cal_014_shots_and_positions_agree_in_number() {
    let shot = RawShot {
        series: 1,
        raw_u_px: 0.0,
        raw_v_px: 0.0,
    };
    let transform = AimTransform::from_settings(
        &OrientationSettings::default(),
        &CalibrationSettings::default(),
        640,
        480,
        2.0,
    )
    .expect("transform");
    let result = recompute_in_scope(&[shot], &[], &transform, CalibrationScope::Session, 1);
    assert_eq!(result, Err(CalibrationError::LengthMismatch));
}

#[test]
fn fr_tool_004_scale_and_field_of_view_need_positive_optics() {
    // 8 mm lens, full size, 2 m, pixels of 4 µm: 1 px/mm.
    assert!(close(
        expected_px_per_mm(8.0, 1.0, 2_000.0, 0.004).expect("scale"),
        1.0
    ));
    // Half of the size: a pixel covers 2 nominal mm.
    assert!(close(
        expected_px_per_mm(8.0, 0.5, 2_000.0, 0.004).expect("scale"),
        0.5
    ));
    assert!(close(
        field_of_view_mm(640, 0.004, 2_000.0, 8.0, 0.5).expect("field"),
        1_280.0
    ));
    for wrong in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        for index in 0..4 {
            let mut v = [8.0, 1.0, 2_000.0, 0.004];
            v[index] = wrong;
            let error = Err(CalibrationError::InvalidOptics);
            assert_eq!(expected_px_per_mm(v[0], v[1], v[2], v[3]), error);
            assert_eq!(field_of_view_mm(640, v[3], v[2], v[0], v[1]), error);
        }
    }
}
