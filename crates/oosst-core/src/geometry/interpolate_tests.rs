//! The limits of the shot position: the value at the limit and the next one.

use super::*;

const LIMITS: InterpolationLimits = InterpolationLimits {
    gap_break_us: 40_000,
    interp_max_us: 25_000,
};

/// A sample at `t_us` whose x has the same number of ms.
fn at(seq: u64, t_us: i64) -> TimedSample {
    TimedSample {
        seq,
        t_us,
        x: t_us as f64 / 1000.0,
        y: 1.0,
    }
}

fn position(times: &[i64], t_shot_us: i64) -> ShotPosition {
    let samples: Vec<_> = (1..).zip(times).map(|(seq, t_us)| at(seq, *t_us)).collect();
    shot_position(&samples, t_shot_us, LIMITS, None).expect("position")
}

fn approx(seq: u64, x: f64) -> ShotPosition {
    ShotPosition::Approx { x, y: 1.0, seq }
}

#[test]
fn fr_shot_008_each_coordinate_must_be_finite() {
    let good = AimPosition {
        x_mm: 1.0,
        y_mm: 2.0,
    };
    for bad in [
        AimPosition {
            x_mm: f64::NAN,
            ..good
        },
        AimPosition {
            y_mm: f64::INFINITY,
            ..good
        },
    ] {
        let wrong = Err(TransformError::InvalidCoordinate);
        assert_eq!(interpolate_aim(&bad, &good, 1, 2), wrong);
        assert_eq!(interpolate_aim(&good, &bad, 1, 2), wrong);
    }
    for (x, y) in [(f64::NAN, 0.0), (0.0, f64::NAN)] {
        let samples = [TimedSample { x, y, ..at(1, 0) }];
        let found = shot_position(&samples, 0, LIMITS, None);
        assert_eq!(found, Err(InterpolationError::InvalidCoordinate));
    }
}

#[test]
fn fr_shot_008_two_samples_can_have_the_same_time() {
    let found = position(&[0, 10_000, 10_000, 20_000], 15_000);
    let expected = ShotPosition::Interpolated {
        x: 15.0,
        y: 1.0,
        before_seq: 3,
        after_seq: 4,
        weight: 0.5,
    };
    assert_eq!(found, expected);
    let found = shot_position(&[at(1, 10_000), at(2, 9_999)], 0, LIMITS, None);
    let error = found.expect_err("not sorted");
    assert_eq!(error.to_string(), "samples must be sorted by time");
}

#[test]
fn fr_shot_008_the_limits_belong_to_the_position() {
    // The gap break.
    let joined = position(&[0, 40_000], 10_000);
    assert!(matches!(joined, ShotPosition::Interpolated { weight, .. } if weight == 0.25));
    assert_eq!(position(&[0, 40_001], 10_000), approx(1, 0.0));
    // The nearest sample; the earlier one when both have the same distance.
    assert_eq!(position(&[0, 50_000], 25_000), approx(1, 0.0));
    assert_eq!(position(&[0, 50_000], 25_001), approx(2, 50.0));
    // The longest distance, before and after the samples.
    assert_eq!(position(&[0], 25_000), approx(1, 0.0));
    assert_eq!(position(&[0], 25_001), ShotPosition::Unscored);
    assert_eq!(position(&[30_000], 5_000), approx(1, 30.0));
    assert_eq!(position(&[30_000], 4_999), ShotPosition::Unscored);
}

#[test]
fn fr_shot_017_the_limits_of_a_position_without_frames() {
    let samples = [at(1, 100_000)];
    let last = Some(approx(1, 100.0));
    let limit = 100_000 + MISSING_FRAMES_MAX_US;
    assert_eq!(position_without_frames(&samples, &[], limit), last);
    assert_eq!(position_without_frames(&samples, &[], limit + 1), None);
    assert_eq!(position_without_frames(&samples, &[], 99_999), None);
    // The frame of the sample and a frame after the shot do not count.
    let shot = 200_000;
    let found = |frame_us| position_without_frames(&samples, &[frame_us], shot);
    assert_eq!((found(100_000), found(shot + 1)), (last, last));
    assert_eq!((found(100_001), found(shot)), (None, None));
}
