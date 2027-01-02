//! Coordinate geometry, calibration math and shot interpolation
//! (FR-CAL-001..014, FR-SHOT-007/008; docs/10, docs/09 §6–§7).
//!
//! Pure functions only (A1); transcendental functions come from `libm` (A15).

pub mod calculators;
pub mod calibration;
pub mod hole_zero;
pub mod interpolate;
pub mod params;
pub(crate) mod recoil;
pub mod reduced;
pub mod transform;

pub use calculators::*;
pub use calibration::*;
pub use hole_zero::*;
pub use interpolate::*;
pub use params::*;
pub use reduced::*;
pub use transform::*;

#[cfg(test)]
mod calibration_tests;
#[cfg(test)]
mod properties;
#[cfg(test)]
mod reduced_tests;

/// Appendix B §B.3–§B.5 vectors and docs/10 §10 acceptance tests.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{
        AutoOr, CalibrationScope, CalibrationSettings, OrientationSettings, TraceSettings,
    };

    const EPS: f64 = 1e-9;

    fn aim(x_mm: f64, y_mm: f64) -> AimPosition {
        AimPosition { x_mm, y_mm }
    }

    fn assert_near(actual: AimPosition, expected: AimPosition, tolerance: f64) {
        assert!(
            (actual.x_mm - expected.x_mm).abs() <= tolerance
                && (actual.y_mm - expected.y_mm).abs() <= tolerance,
            "{actual:?} != {expected:?}"
        );
    }

    /// 640×480 raw frame, s = 2 px/mm, from the settings defaults.
    fn transform(orientation: OrientationSettings) -> AimTransform {
        AimTransform::from_settings(&orientation, &CalibrationSettings::default(), 640, 480, 2.0)
            .expect("valid transform")
    }

    #[test]
    fn fr_cal_001_t1_image_offset_maps_to_opposite_aim() {
        let t = transform(OrientationSettings::default());
        let (u0, v0) = t.oriented_centre();
        assert_near(t.raw_to_aim(u0 + 10.0, v0).unwrap(), aim(-5.0, 0.0), EPS);
    }

    #[test]
    fn fr_cal_001_t2_mirror_h_flips_horizontal_aim() {
        let t = transform(OrientationSettings {
            mirror_h: true,
            ..OrientationSettings::default()
        });
        let (u0, v0) = t.oriented_centre();
        assert_near(t.raw_to_aim(u0 + 10.0, v0).unwrap(), aim(5.0, 0.0), EPS);
    }

    #[test]
    fn fr_cal_001_t3_image_moving_down_means_aim_up() {
        let t = transform(OrientationSettings::default());
        let (u0, v0) = t.oriented_centre();
        assert_near(t.raw_to_aim(u0, v0 + 10.0).unwrap(), aim(0.0, 5.0), EPS);
    }

    #[test]
    fn fr_cal_001_t4_roll_correction_rotates_by_minus_phi() {
        assert_near(apply_roll(aim(10.0, 0.0), 10.0), aim(9.848, -1.736), 5e-4);
    }

    #[test]
    fn fr_cal_001_t5_zero_offset_is_added() {
        assert_near(
            apply_zero(aim(1.0, 1.0), aim(0.5, -0.25)),
            aim(1.5, 0.75),
            EPS,
        );
    }

    fn oriented(rotate: u16) -> (Orientation, (f64, f64), (u32, u32)) {
        let o = Orientation::from_settings(&OrientationSettings {
            rotate,
            ..OrientationSettings::default()
        })
        .expect("valid rotation");
        (o, o.apply(100.0, 50.0, 640, 480), o.oriented_size(640, 480))
    }

    #[test]
    fn fr_cal_002_t6_rotate_90_cw_maps_raw_point_and_swaps_frame() {
        assert_eq!(oriented(90).1, (429.0, 100.0));
        assert_eq!(oriented(90).2, (480, 640));
    }

    #[test]
    fn fr_cal_002_t7_rotate_180_maps_raw_point() {
        assert_eq!(oriented(180).1, (539.0, 429.0));
        assert_eq!(oriented(180).2, (640, 480));
    }

    #[test]
    fn fr_cal_002_t8_rotate_270_cw_maps_raw_point() {
        assert_eq!(oriented(270).1, (50.0, 539.0));
        assert_eq!(oriented(270).2, (480, 640));
    }

    #[test]
    fn fr_cal_002_rejects_rotation_outside_quarter_turns() {
        assert_eq!(
            Rotation::from_degrees(45),
            Err(TransformError::InvalidOrientation)
        );
    }

    #[test]
    fn fr_met_001_t9_direction_up_right_is_45_degrees() {
        let theta = direction_deg(1.0, 1.0);
        assert!((theta - 45.0).abs() < EPS);
        assert_eq!(Arrow8::from_direction_deg(theta), Arrow8::UpRight);
        assert_eq!(Arrow8::from_direction_deg(theta).symbol(), '↗');
        assert_eq!(clock_position(theta), 2);
    }

    #[test]
    fn fr_met_001_t10_direction_left_is_270_degrees() {
        let theta = direction_deg(-1.0, 0.0);
        assert!((theta - 270.0).abs() < EPS);
        assert_eq!(Arrow8::from_direction_deg(theta), Arrow8::Left);
        assert_eq!(Arrow8::from_direction_deg(theta).symbol(), '←');
        assert_eq!(clock_position(theta), 9);
        assert_eq!(clock_position(direction_deg(0.0, 1.0)), 12);
    }

    /// Each parameter is checked on its own.
    #[test]
    fn fr_cal_001_a_transform_has_finite_parameters_and_a_positive_scale() {
        let good = transform(OrientationSettings::default());
        assert_eq!(good.validate(), Ok(()));
        let check = |change: fn(&mut AimTransform)| {
            let mut changed = good.clone();
            change(&mut changed);
            let result = changed.validate();
            assert_eq!(changed.raw_to_aim(1.0, 1.0).map(|_| ()), result);
            result
        };
        let coordinate = Err(TransformError::InvalidCoordinate);
        assert_eq!(check(|t| t.reference_px = Some([1.0, 2.0])), Ok(()));
        assert_eq!(
            check(|t| t.reference_px = Some([f64::NAN, 2.0])),
            coordinate
        );
        assert_eq!(
            check(|t| t.reference_px = Some([1.0, f64::NAN])),
            coordinate
        );
        assert_eq!(check(|t| t.roll_deg = f64::INFINITY), coordinate);
        assert_eq!(check(|t| t.zero.x_mm = f64::NAN), coordinate);
        assert_eq!(check(|t| t.zero.y_mm = f64::NAN), coordinate);
        let scale = Err(TransformError::InvalidScale);
        assert_eq!(check(|t| t.px_per_mm = f64::INFINITY), scale);
        assert_eq!(check(|t| t.px_per_mm = 0.0), scale);
        assert_eq!(check(|t| t.raw_width_px = 0), scale);
        assert_eq!(check(|t| t.raw_height_px = 0), scale);
    }

    #[test]
    fn fr_cal_001_camera_to_aim_matches_complete_transform() {
        let full = AimTransform {
            zero: aim(0.5, -0.25),
            ..transform(OrientationSettings::default())
        };
        let legacy = camera_to_aim(309.5, 249.5, 640, 480, 2.0, 0.5, -0.25).unwrap();
        assert_eq!(full.raw_to_aim(309.5, 249.5).unwrap(), legacy);
        assert_eq!(
            camera_to_aim(1.0, 1.0, 640, 480, 0.0, 0.0, 0.0),
            Err(TransformError::InvalidScale)
        );
    }

    /// docs/08 §8.2: the calibrated centre is the raw pixel that gives the
    /// aim point (0, 0), that is p0 adjusted for Z.
    #[test]
    fn fr_cal_001_calibrated_centre_is_p0_adjusted_for_zero() {
        let t = AimTransform {
            zero: aim(2.0, 0.0),
            ..transform(OrientationSettings::default())
        };
        let (u, v) = t.aim_to_raw(aim(0.0, 0.0)).unwrap();
        assert!(
            (u - 323.5).abs() < EPS && (v - 239.5).abs() < EPS,
            "{u} {v}"
        );
        assert_eq!(
            t.aim_to_raw(aim(f64::NAN, 0.0)),
            Err(TransformError::InvalidCoordinate)
        );
    }

    #[test]
    fn fr_cal_011_c1_last_shot_correction() {
        let z = last_shot_correction(aim(0.5, 0.5), aim(3.0, -1.0), aim(0.0, 0.0)).unwrap();
        assert_near(z, aim(-2.5, 1.5), EPS);
    }

    #[test]
    fn fr_cal_010_c2_mpi_zero_moves_group_to_aim_point() {
        let shots = [aim(1.0, 1.0), aim(3.0, 1.0), aim(2.0, 4.0)];
        let delta = mpi_zero_delta(&shots, aim(0.0, 0.0)).unwrap();
        assert_near(delta, aim(-2.0, -2.0), EPS);
        assert_eq!(
            mpi_zero_delta(&[], aim(0.0, 0.0)),
            Err(CalibrationError::NotEnoughSamples)
        );
    }

    #[test]
    fn fr_cal_006_c3_tap_test_median_and_mad_ignore_outlier() {
        let deltas = [11_200, 12_000, 12_400, 11_800, 12_100, 30_000];
        let result = tap_test(&deltas).unwrap();
        assert_eq!(
            result,
            TapTestResult {
                av_offset_us: 12_050,
                mad_us: 300,
                taps: 6,
                accepted: true,
            }
        );
        assert!(!tap_test(&deltas[..4]).unwrap().accepted, "N < 5");
        assert!(!tap_test(&[0, 0, 5_000, 10_000, 10_000]).unwrap().accepted);
    }

    #[test]
    fn fr_cal_012_nudge_up_and_right_add_step() {
        let step = CalibrationSettings::default().nudge_step_mm;
        let z = nudge_zero(aim(0.0, 0.0), step, NudgeDirection::Up);
        let z = nudge_zero(z, step, NudgeDirection::Right);
        assert_eq!(z, aim(step, step));
        let z = nudge_zero(
            nudge_zero(z, step, NudgeDirection::Down),
            step,
            NudgeDirection::Left,
        );
        assert_eq!(z, aim(0.0, 0.0));
    }

    fn sweep(angle_deg: f64, n: usize) -> Vec<AimPosition> {
        (0..n)
            .map(|i| {
                let r = i as f64 - n as f64 / 2.0;
                let wobble = 0.05 * libm::sin(i as f64);
                rotate(aim(r, wobble), angle_deg)
            })
            .collect()
    }

    #[test]
    fn fr_cal_005_at_cal_08_roll_wizard_recovers_7_degrees() {
        let phi = roll_from_horizontal_sweep(&sweep(7.0, 200)).unwrap();
        assert!((phi - 7.0).abs() <= 0.5, "phi = {phi}");
        assert!(vertical_sweep_ok(&sweep(97.0, 200), phi).unwrap());
        assert!(!vertical_sweep_ok(&sweep(110.0, 200), phi).unwrap());
        let folded = roll_from_horizontal_sweep(&sweep(-170.0, 200)).unwrap();
        assert!((folded - 10.0).abs() <= 0.5, "folded = {folded}");
        assert_eq!(
            roll_from_horizontal_sweep(&[aim(1.0, 1.0); 5]),
            Err(CalibrationError::NoPrincipalAxis)
        );
    }

    #[test]
    fn fr_cal_014_at_cal_07_current_series_recomputes_only_that_series() {
        let old = transform(OrientationSettings::default());
        let new = AimTransform {
            zero: aim(2.0, -1.0),
            ..old.clone()
        };
        let shots: Vec<RawShot> = (0..4)
            .map(|i| RawShot {
                series: i / 2,
                raw_u_px: 300.0 + f64::from(i),
                raw_v_px: 200.0,
            })
            .collect();
        let before = recompute_in_scope(
            &shots,
            &[aim(0.0, 0.0); 4],
            &old,
            CalibrationScope::Session,
            0,
        )
        .unwrap();
        let after = recompute_in_scope(&shots, &before, &new, CalibrationScope::Series, 1).unwrap();
        assert_eq!(after[..2], before[..2], "earlier series unchanged");
        for i in 2..4 {
            assert_near(after[i], apply_zero(before[i], aim(2.0, -1.0)), EPS);
        }
        let now = recompute_in_scope(&shots, &before, &new, CalibrationScope::FromNow, 1).unwrap();
        assert_eq!(now, before);
        assert_eq!(
            recompute_in_scope(&shots, &before[..1], &new, CalibrationScope::Session, 1),
            Err(CalibrationError::LengthMismatch)
        );
    }

    #[test]
    fn fr_tool_002_003_004_reduced_distance_formulas_match_docs_10_example() {
        let k = print_scale(5_000.0, 10_000.0, 0.0).unwrap();
        assert_eq!(k, 0.5);
        let s = expected_px_per_mm(50.0, k, 5_000.0, 0.003).unwrap();
        assert!((s - 5.0 / 3.0).abs() < EPS);
        assert!((field_of_view_mm(640, 0.003, 5_000.0, 50.0, k).unwrap() - 384.0).abs() < EPS);
        assert_eq!((2.0 * 29.75 * s).round(), 99.0);
        // h = 1000 + (1400 − 1000)·0.5.
        assert!(
            (mounting_height_mm(1_000.0, 1_400.0, 5_000.0, 10_000.0, 0.0).unwrap() - 1_200.0).abs()
                < EPS
        );
        assert_eq!(
            print_scale(0.0, 10_000.0, 0.0).unwrap_err().field,
            "practice_distance_mm"
        );
    }

    fn samples(points: &[(f64, f64, f64)]) -> Vec<TimedSample> {
        points
            .iter()
            .enumerate()
            .map(|(seq, &(t_ms, x, y))| TimedSample {
                seq: seq as u64,
                t_us: (t_ms * 1_000.0) as i64,
                x,
                y,
            })
            .collect()
    }

    const I_LIMITS: InterpolationLimits = InterpolationLimits {
        gap_break_us: 40_000,
        interp_max_us: 25_000,
    };

    #[test]
    fn fr_shot_008_i1_interpolates_midway() {
        let s = samples(&[(100.0, 0.0, 0.0), (110.0, 1.0, 0.0)]);
        let ShotPosition::Interpolated { x, y, weight, .. } =
            shot_position(&s, 105_000, I_LIMITS, None).unwrap()
        else {
            panic!("expected interpolation");
        };
        assert_eq!((x, y, weight), (0.5, 0.0, 0.5));
    }

    #[test]
    fn fr_shot_008_i2_interpolates_at_fractional_time() {
        let s = samples(&[(100.0, 0.0, 0.0), (110.0, 1.0, 2.0)]);
        let result = shot_position(&s, 107_500, I_LIMITS, None).unwrap();
        assert_eq!(
            result,
            ShotPosition::Interpolated {
                x: 0.75,
                y: 1.5,
                before_seq: 0,
                after_seq: 1,
                weight: 0.75,
            }
        );
    }

    #[test]
    fn fr_shot_008_i3_gap_uses_nearest_sample_as_pos_approx() {
        let s = samples(&[(100.0, 0.0, 0.0), (200.0, 5.0, 5.0)]);
        assert_eq!(
            shot_position(&s, 120_000, I_LIMITS, None).unwrap(),
            ShotPosition::Approx {
                x: 0.0,
                y: 0.0,
                seq: 0
            }
        );
    }

    #[test]
    fn fr_shot_008_i4_no_sample_within_interp_max_is_unscored() {
        let s = samples(&[(100.0, 0.0, 0.0), (200.0, 5.0, 5.0)]);
        assert_eq!(
            shot_position(&s, 150_000, I_LIMITS, None).unwrap(),
            ShotPosition::Unscored
        );
        assert_eq!(
            shot_position(&[], 0, I_LIMITS, None).unwrap(),
            ShotPosition::Unscored
        );
        let unsorted = [s[1], s[0]];
        assert_eq!(
            shot_position(&unsorted, 0, I_LIMITS, None),
            Err(InterpolationError::UnsortedSamples)
        );
    }

    #[test]
    fn fr_shot_017_no_frame_at_the_shot_gives_the_last_sample_before_it() {
        // The camera gives no frame from 110 ms to 400 ms.
        let s = samples(&[(100.0, 1.0, 2.0), (110.0, 3.0, 4.0), (400.0, 60.0, 9.0)]);
        let frames: Vec<i64> = s.iter().map(|sample| sample.t_us).collect();
        let last = Some(ShotPosition::Approx {
            x: 3.0,
            y: 4.0,
            seq: 1,
        });
        // Also when the sample after the gap, in the recoil, is nearer.
        for t_shot in [150_000, 360_000] {
            assert_eq!(
                shot_position(&s, t_shot, I_LIMITS, None).unwrap(),
                ShotPosition::Unscored
            );
            assert_eq!(position_without_frames(&s, &frames, t_shot), last);
        }
        assert_eq!(position_without_frames(&s, &frames, 360_001), None);
        assert_eq!(position_without_frames(&s, &frames, 99_000), None);
        // A frame without the target before the shot: the gun left it.
        let lost = [100_000, 110_000, 120_000, 400_000];
        assert_eq!(position_without_frames(&s, &lost, 150_000), None);
        // The same frame after the shot shows nothing about the shot.
        assert_eq!(position_without_frames(&s, &lost, 115_000), last);
    }

    #[test]
    fn fr_shot_008_auto_limits_follow_appendix_a() {
        let auto = TraceSettings::default();
        // 100 fps: gap break max(40, 35) = 40 ms, interp max 25 ms (the I3 values).
        assert_eq!(
            InterpolationLimits::resolve(&auto, 10_000).unwrap(),
            I_LIMITS
        );
        // 30 fps: 3.5 × 33 333 µs exceeds 40 ms.
        let slow = InterpolationLimits::resolve(&auto, 33_333).unwrap();
        assert_eq!((slow.gap_break_us, slow.interp_max_us), (116_665, 83_332));
        let explicit = TraceSettings {
            gap_break_ms: AutoOr::Value(60),
            interp_max_ms: AutoOr::Value(10),
            ..TraceSettings::default()
        };
        let limits = InterpolationLimits::resolve(&explicit, 10_000).unwrap();
        assert_eq!(
            (limits.gap_break_us, limits.interp_max_us),
            (60_000, 10_000)
        );
        assert!(InterpolationLimits::resolve(&auto, 0).is_err());
    }

    #[test]
    fn fr_shot_007_shot_time_adds_av_offset_and_fire_mode_delay() {
        assert_eq!(shot_time_us(1_000_000, 12_050, -500), 1_011_550);
        assert_eq!(shot_time_us(i64::MAX, 1, 0), i64::MAX);
    }
}
