//! Property-based tests of docs/19 §2.2: transforms, interpolation,
//! calibration and scoring.

use super::*;
use crate::settings::CalibrationScope;
use crate::{score_shot, Target};
use proptest::prelude::*;

const EPS: f64 = 1e-9;

const TARGETS: [&str; 5] = [
    include_str!("../../../../oosst-spec/data/targets/issf_10m_air_pistol.json"),
    include_str!("../../../../oosst-spec/data/targets/issf_10m_air_rifle.json"),
    include_str!("../../../../oosst-spec/data/targets/issf_25m_precision_pistol.json"),
    include_str!("../../../../oosst-spec/data/targets/issf_25m_rapid_fire_pistol.json"),
    include_str!("../../../../oosst-spec/data/targets/issf_50m_rifle.json"),
];

fn target(index: usize) -> Target {
    serde_json::from_str(TARGETS[index]).expect("valid bundled target")
}

fn orientation() -> impl Strategy<Value = Orientation> {
    (0..4u16, any::<bool>(), any::<bool>()).prop_map(|(quarter, mirror_h, mirror_v)| Orientation {
        rotate: Rotation::from_degrees(quarter * 90).expect("quarter turn"),
        mirror_h,
        mirror_v,
    })
}

fn transform() -> impl Strategy<Value = AimTransform> {
    (
        orientation(),
        16..2000u32,
        16..2000u32,
        0.2..20.0f64,
        -45.0..45.0f64,
        -50.0..50.0f64,
        -50.0..50.0f64,
    )
        .prop_map(|(orientation, w, h, s, roll, zx, zy)| AimTransform {
            orientation,
            raw_width_px: w,
            raw_height_px: h,
            reference_px: None,
            px_per_mm: s,
            lens: None,
            roll_deg: roll,
            zero: AimPosition { x_mm: zx, y_mm: zy },
        })
}

fn near(a: AimPosition, b: AimPosition, tolerance: f64) -> bool {
    (a.x_mm - b.x_mm).abs() <= tolerance && (a.y_mm - b.y_mm).abs() <= tolerance
}

proptest! {
    #[test]
    fn fr_cal_002_orient_then_inverse_is_identity(
        o in orientation(), w in 1..4000u32, h in 1..4000u32, fu in 0.0..1.0f64, fv in 0.0..1.0f64,
    ) {
        let (u, v) = (fu * f64::from(w - 1), fv * f64::from(h - 1));
        let (ou, ov) = o.apply(u, v, w, h);
        let (wo, ho) = o.oriented_size(w, h);
        prop_assert!(ou >= 0.0 && ou <= f64::from(wo - 1) && ov >= 0.0 && ov <= f64::from(ho - 1));
        let (ru, rv) = o.invert(ou, ov, w, h);
        prop_assert!((ru - u).abs() <= EPS && (rv - v).abs() <= EPS);
    }

    #[test]
    fn fr_cal_001_roll_then_inverse_roll_is_identity(
        x in -500.0..500.0f64, y in -500.0..500.0f64, phi in -45.0..45.0f64,
    ) {
        let a = AimPosition { x_mm: x, y_mm: y };
        prop_assert!(near(apply_roll(apply_roll(a, phi), -phi), a, EPS));
    }

    #[test]
    fn fr_cal_001_aim_to_raw_inverts_raw_to_aim(
        t in transform(), x in -40.0..40.0f64, y in -40.0..40.0f64,
    ) {
        let a = AimPosition { x_mm: x, y_mm: y };
        let (u, v) = t.aim_to_raw(a).unwrap();
        prop_assert!(near(t.raw_to_aim(u, v).unwrap(), a, 1e-6));
    }

    #[test]
    fn fr_cal_001_zero_offset_is_additive(
        t in transform(), fu in 0.0..1.0f64, fv in 0.0..1.0f64,
        dx in -20.0..20.0f64, dy in -20.0..20.0f64,
    ) {
        let (u, v) = (fu * f64::from(t.raw_width_px - 1), fv * f64::from(t.raw_height_px - 1));
        let shifted = AimTransform {
            zero: apply_zero(t.zero, AimPosition { x_mm: dx, y_mm: dy }),
            ..t.clone()
        };
        let expected = apply_zero(t.raw_to_aim(u, v).unwrap(), AimPosition { x_mm: dx, y_mm: dy });
        prop_assert!(near(shifted.raw_to_aim(u, v).unwrap(), expected, EPS));
    }

    #[test]
    fn fr_shot_008_position_at_a_sample_time_equals_that_sample(
        steps in prop::collection::vec((1..50_000i64, -100.0..100.0f64, -100.0..100.0f64), 1..40),
        pick in any::<prop::sample::Index>(),
        gap in 0..100_000i64, max in 0..100_000i64,
    ) {
        let mut t = 0;
        let samples: Vec<TimedSample> = steps.iter().enumerate().map(|(seq, &(dt, x, y))| {
            t += dt;
            TimedSample { seq: seq as u64, t_us: t, x, y }
        }).collect();
        let s = samples[pick.index(samples.len())];
        let limits = InterpolationLimits { gap_break_us: gap, interp_max_us: max };
        let result = shot_position(&samples, s.t_us, limits).unwrap();
        prop_assert_eq!(result, ShotPosition::Interpolated {
            x: s.x, y: s.y, before_seq: s.seq, after_seq: s.seq, weight: 0.0,
        });
    }

    #[test]
    fn fr_shot_008_interpolated_point_lies_inside_the_segment(
        ax in -100.0..100.0f64, ay in -100.0..100.0f64,
        bx in -100.0..100.0f64, by in -100.0..100.0f64,
        span in 1..100_000i64, frac in 0.0..1.0f64,
    ) {
        let a = TimedSample { seq: 0, t_us: 0, x: ax, y: ay };
        let b = TimedSample { seq: 1, t_us: span, x: bx, y: by };
        let t = (frac * span as f64) as i64;
        let limits = InterpolationLimits { gap_break_us: span, interp_max_us: 0 };
        let ShotPosition::Interpolated { x, y, weight, .. } = shot_position(&[a, b], t, limits).unwrap() else {
            return Err(TestCaseError::fail("expected interpolation"));
        };
        prop_assert!((0.0..=1.0).contains(&weight));
        prop_assert!(x >= ax.min(bx) - EPS && x <= ax.max(bx) + EPS);
        prop_assert!(y >= ay.min(by) - EPS && y <= ay.max(by) + EPS);
        // Collinear: the cross product of (p − a) and (b − a) vanishes.
        let cross = (x - ax) * (by - ay) - (y - ay) * (bx - ax);
        prop_assert!(cross.abs() <= 1e-6);
    }

    #[test]
    fn fr_cal_014_recalibration_then_inverse_restores_positions_and_scores(
        old in transform(), new_zero in (-30.0..30.0f64, -30.0..30.0f64), new_roll in -45.0..45.0f64,
        raw in prop::collection::vec((0..4u32, 0.0..1.0f64, 0.0..1.0f64), 1..30),
        scope in prop::sample::select(vec![
            CalibrationScope::FromNow, CalibrationScope::Series, CalibrationScope::Session,
        ]),
        current in 0..4u32, target_index in 0..5usize,
    ) {
        let target = target(target_index);
        let shots: Vec<RawShot> = raw.iter().map(|&(series, fu, fv)| RawShot {
            series,
            raw_u_px: fu * f64::from(old.raw_width_px - 1),
            raw_v_px: fv * f64::from(old.raw_height_px - 1),
        }).collect();
        let new = AimTransform {
            zero: AimPosition { x_mm: new_zero.0, y_mm: new_zero.1 },
            roll_deg: new_roll,
            ..old.clone()
        };
        let none = vec![AimPosition { x_mm: 0.0, y_mm: 0.0 }; shots.len()];
        let original = recompute_in_scope(&shots, &none, &old, CalibrationScope::Session, 0).unwrap();
        let changed = recompute_in_scope(&shots, &original, &new, scope, current).unwrap();
        for (shot, (before, after)) in shots.iter().zip(original.iter().zip(&changed)) {
            if !in_retroactive_scope(scope, shot.series, current) {
                prop_assert_eq!(before, after);
            }
        }
        let restored = recompute_in_scope(&shots, &changed, &old, scope, current).unwrap();
        prop_assert_eq!(&restored, &original);
        let d = target.default_projectile_diameter_mm;
        for (a, b) in original.iter().zip(&restored) {
            prop_assert_eq!(score_shot(&target, a.x_mm, a.y_mm, d), score_shot(&target, b.x_mm, b.y_mm, d));
        }
    }

    #[test]
    fn fr_sco_003_score_is_non_increasing_with_distance(
        target_index in 0..5usize, f1 in 0.0..1.0f64, f2 in 0.0..1.0f64, angle in 0.0..360.0f64,
    ) {
        let target = target(target_index);
        let outer = target.rings.iter().map(|r| r.diameter_mm / 2.0).fold(0.0, f64::max) + 10.0;
        let (near_d, far_d) = (f1.min(f2) * outer, f1.max(f2) * outer);
        let dir = rotate(AimPosition { x_mm: 0.0, y_mm: 1.0 }, angle);
        let d = target.default_projectile_diameter_mm;
        let score = |r: f64| score_shot(&target, dir.x_mm * r, dir.y_mm * r, d).unwrap();
        let (a, b) = (score(near_d), score(far_d));
        prop_assert!(a.score_int >= b.score_int, "{a:?} vs {b:?}");
        prop_assert!(a.score_tenths >= b.score_tenths, "{a:?} vs {b:?}");
    }

    #[test]
    fn fr_sco_004_decimal_floor_matches_integer_and_inner_ten_implies_ten(
        target_index in 0..5usize, f in 0.0..1.0f64,
    ) {
        let target = target(target_index);
        let outer = target.rings.iter().map(|r| r.diameter_mm / 2.0).fold(0.0, f64::max) + 10.0;
        let s = score_shot(&target, f * outer, 0.0, target.default_projectile_diameter_mm).unwrap();
        if s.score_int >= 1 && s.score_tenths >= 10 {
            prop_assert_eq!(s.score_tenths / 10, u16::from(s.score_int), "{:?} at {} mm", s, f * outer);
        }
        prop_assert_eq!(s.score_int == 0, s.score_tenths == 0);
        if s.inner_ten {
            prop_assert_eq!(s.score_int, 10);
        }
    }
}
