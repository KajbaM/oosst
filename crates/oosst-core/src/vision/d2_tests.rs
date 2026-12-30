//! D2 accuracy and behaviour tests (FR-DET-002; docs/08 §10, docs/19 §2.3).
//! Each accuracy case runs ≥ 20 seeded random sub-pixel centres.

use super::area::SAMPLE_BLOCK;
use super::rays::outward_derivative;
use super::robust::score;
use super::*;
use crate::vision::circle::Circle;
use crate::vision::synth::{self, Hole, RingLine, SynthParams};
use crate::vision::testutil::{self, ErrorStats, Image};

const TRIALS: u64 = 24;
const R: f64 = 50.0;

/// D2 with the former inlier tolerance of 1.0 px for a frame `width` px
/// wide (FR-DET-002: `d2.inlier_tol_pct` is in % of the frame width).
fn d2_for(width: u32) -> D2 {
    D2::new(D2Settings {
        inlier_tol_pct: 100.0 / f64::from(width),
        ..D2Settings::default()
    })
}

/// D2 for the 160 px frames of [`base`].
fn d2() -> D2 {
    d2_for(160)
}

/// A 160×160 frame with the docs/08 §10 base disk (r = 50, blur σ = 1,
/// noise σ = 4) at a random sub-pixel centre near the middle.
fn base(seed: u64) -> SynthParams {
    let mut rng = synth::rng(1000 + seed);
    SynthParams {
        width: 160,
        height: 160,
        u: 80.0 + synth::uniform(&mut rng, -0.5, 0.5),
        v: 80.0 + synth::uniform(&mut rng, -0.5, 0.5),
        r: R,
        seed: 7 + seed,
        ..SynthParams::default()
    }
}

/// Runs D2 from an initial estimate off by up to `initial_error` px (and a
/// radius off by up to 2 px) and collects the centre errors.
fn run_case(
    trials: u64,
    initial_error: f64,
    locked: bool,
    make: impl Fn(u64) -> SynthParams,
    post: impl Fn(Image) -> Image,
) -> ErrorStats {
    let mut errors = Vec::new();
    for seed in 0..trials {
        let params = make(seed);
        let detector = d2_for(params.width);
        let image = post(Image::render(&params));
        let frame = image.frame();
        let mut rng = synth::rng(5000 + seed);
        let (du, dv) = testutil::offset(&mut rng, initial_error);
        let dr = synth::uniform(&mut rng, -2.0, 2.0);
        let mut hints = testutil::initial(params.u + du, params.v + dv, params.r + dr, Method::D1);
        if locked {
            hints.r_expected = Some(params.r);
            hints.radius_locked = true;
        }
        let found = detector.detect(&frame, &frame.full_roi(), &hints);
        assert_eq!(found.len(), 1, "seed {seed}: no valid D2 result");
        let c = found[0];
        assert_eq!(c.method, Method::D2);
        errors.push((c.u - params.u, c.v - params.v));
    }
    let s = testutil::stats(&errors);
    eprintln!("{s:?}");
    assert_eq!(s.n as u64, trials);
    s
}

#[test]
fn fr_det_002_full_disk_refines_a_3px_initial_estimate_to_0_03px_rms() {
    let s = run_case(TRIALS, 3.0, false, base, |i| i);
    assert!(s.rms <= 0.03, "{s:?}");
}

#[test]
fn fr_det_002_full_disk_with_locked_radius_meets_the_same_target() {
    let s = run_case(TRIALS, 3.0, true, base, |i| i);
    assert!(s.rms <= 0.03, "{s:?}");
}

#[test]
fn fr_det_002_white_ring_lines_inside_the_disk_bias_at_most_0_05px() {
    // Ring lines at the 10 m air-pistol radii (8, 9, 10 rings: 0.19R,
    // 0.46R, 0.73R) plus one at 0.85R inside the search band, 2 px wide.
    let lines = [0.19, 0.46, 0.73, 0.85].map(|f| RingLine {
        radius_px: f * R,
        width_px: 2.0,
    });
    let s = run_case(
        TRIALS,
        3.0,
        false,
        |seed| SynthParams {
            ring_lines: lines.to_vec(),
            ..base(seed)
        },
        |i| i,
    );
    assert!(s.bias <= 0.05 && s.rms <= 0.05, "{s:?}");
}

#[test]
fn fr_det_002_partial_disk_40pct_outside_with_locked_radius_within_0_2px() {
    // A chord at 0.158R from the centre cuts off 40 % of the disk area; the
    // frame edge is at x = −½ (docs/10 §2).
    let make = |seed: u64| {
        let mut p = base(seed);
        p.u = 0.158 * R - 0.5 + (p.u - 80.0);
        p
    };
    let s = run_case(TRIALS, 3.0, true, make, |i| i);
    assert!(s.max <= 0.2, "{s:?}");
    // A centroid-like initial estimate pulled 0.25R into the frame.
    let detector = d2();
    for seed in 0..4 {
        let p = make(seed);
        let image = Image::render(&p);
        let frame = image.frame();
        let mut hints = testutil::initial(p.u + 0.25 * R, p.v, 0.8 * R, Method::D1);
        hints.r_expected = Some(R);
        hints.radius_locked = true;
        let fit = detector.refine(&frame, &frame.full_roi(), &hints).unwrap();
        assert!(fit.valid && fit.fixed_radius && fit.candidate.quality.border_touch);
        let e = libm::hypot(fit.candidate.u - p.u, fit.candidate.v - p.v);
        assert!(e <= 0.2, "seed {seed}: error {e}");
        assert!(fit.rays.out_of_bounds > 0);
    }
}

#[test]
fn fr_det_002_partial_disk_with_free_radius_is_not_valid() {
    let mut p = base(0);
    p.u = 0.158 * R - 0.2;
    let image = Image::render(&p);
    let frame = image.frame();
    let hints = testutil::initial(p.u + 1.0, p.v, R, Method::D1);
    let fit = d2().refine(&frame, &frame.full_roi(), &hints).unwrap();
    assert!(!fit.valid && !fit.fixed_radius);
    assert!(d2().detect(&frame, &frame.full_roi(), &hints).is_empty());
}

#[test]
fn fr_det_002_mjpeg_quality_70_centre_rms_at_most_0_1px() {
    let s = run_case(TRIALS, 3.0, false, base, |i| i.jpeg_roundtrip(70));
    assert!(s.rms <= 0.1, "{s:?}");
}

#[test]
fn fr_det_002_illumination_gradient_40_levels_bias_at_most_0_1px() {
    // 40 levels across a 160 px frame: 4× steeper than across 640 px.
    let s = run_case(
        TRIALS,
        3.0,
        false,
        |seed| SynthParams {
            gradient: 40.0,
            ..base(seed)
        },
        |i| i,
    );
    assert!(s.bias <= 0.1, "{s:?}");
}

#[test]
fn fr_det_002_pellet_hole_inside_the_black_bias_at_most_0_05px() {
    // r = 0.04R holes in the band, all on one side so any bias adds up.
    let holes = [(0.8, 0.5), (0.7, 0.9), (0.88, 0.2)].map(|(d, a): (f64, f64)| Hole {
        du_px: d * R * libm::cos(a),
        dv_px: d * R * libm::sin(a),
        radius_px: 0.04 * R,
    });
    let s = run_case(
        TRIALS,
        3.0,
        false,
        |seed| SynthParams {
            holes: holes.to_vec(),
            ..base(seed)
        },
        |i| i,
    );
    assert!(s.bias <= 0.05 && s.rms <= 0.05, "{s:?}");
}

#[test]
fn fr_det_002_large_pellet_hole_near_the_edge_is_rejected_as_an_inner_edge() {
    // A 4.5 mm pellet on the 10 m air-rifle black (r = 0.15R) whose far
    // side is 0.08R inside the edge.
    let hole = Hole {
        du_px: 0.77 * R,
        dv_px: 0.0,
        radius_px: 0.15 * R,
    };
    let s = run_case(
        TRIALS,
        3.0,
        false,
        |seed| SynthParams {
            holes: vec![hole],
            ..base(seed)
        },
        |i| i,
    );
    assert!(s.bias <= 0.05, "{s:?}");
}

#[test]
fn fr_det_002_needs_an_initial_estimate_or_prediction() {
    let image = Image::render(&base(0));
    let frame = image.frame();
    let roi = frame.full_roi();
    assert!(d2().detect(&frame, &roi, &Hints::default()).is_empty());
    let predicted_only = Hints {
        predicted: Some((81.0, 79.0)),
        ..Hints::default()
    };
    // Without a radius the prediction alone is not enough.
    assert!(d2().detect(&frame, &roi, &predicted_only).is_empty());
    let with_radius = Hints {
        r_expected: Some(R),
        ..predicted_only
    };
    assert_eq!(d2().detect(&frame, &roi, &with_radius).len(), 1);
}

#[test]
fn fr_det_002_blank_frame_and_wrong_estimate_give_no_result() {
    let blank = Image::render(&SynthParams {
        width: 160,
        height: 160,
        r: 0.0,
        ..SynthParams::default()
    });
    let frame = blank.frame();
    let hints = testutil::initial(80.0, 80.0, R, Method::D1);
    assert!(d2().detect(&frame, &frame.full_roi(), &hints).is_empty());
    let fit = d2().refine(&frame, &frame.full_roi(), &hints);
    assert!(fit.as_ref().is_none_or(|f| !f.valid));
    let rays = D2Settings::default().rays;
    if let Some(f) = fit {
        assert_eq!(f.rays.cast, rays);
        assert_eq!(f.rays.weak + f.rays.out_of_bounds + f.rays.ambiguous, rays);
    }
}

#[test]
fn fr_det_002_quality_and_confidence_follow_the_spec() {
    let p = base(3);
    let image = Image::render(&p);
    let frame = image.frame();
    let hints = testutil::initial(p.u + 1.0, p.v - 1.0, 52.0, Method::D3);
    let fit = d2().refine(&frame, &frame.full_roi(), &hints).unwrap();
    let q = fit.candidate.quality;
    assert!(fit.valid && !q.border_touch);
    assert_eq!(fit.rays.cast, D2Settings::default().rays);
    assert!(q.inliers.unwrap() as usize >= 85, "{q:?}");
    assert!(q.coverage.unwrap() > 0.99);
    assert!(q.residual_px.unwrap() < 0.2);
    let contrast = q.contrast.unwrap();
    assert!((contrast - 175.0).abs() < 15.0, "contrast {contrast}");
    let residual_zero = 1.5 + 0.06 * fit.candidate.r;
    let expected = q.inliers.unwrap() as f64 / fit.edges.len() as f64
        * (1.0 - q.residual_px.unwrap() / residual_zero);
    assert!((fit.candidate.confidence - expected).abs() < 1e-12);
    assert!((fit.candidate.r - R).abs() < 0.1, "r {}", fit.candidate.r);
}

/// docs/08 §4.2 step 6: the coverage limit is 0.35 with a held radius and
/// 0.6 with a free radius. With fewer than 36 rays, each ray is in its own
/// 10° bin, so `rays` / 36 is the coverage. A valid coverage of 0.35 needs
/// 13 bins, so it always has the 12 inliers of the other limit.
#[test]
fn fr_det_002_coverage_limit_with_a_held_and_a_free_radius() {
    let p = SynthParams {
        noise_sigma: 0.0,
        ..base(1)
    };
    let image = Image::render(&p);
    let frame = image.frame();
    let mut hints = testutil::initial(p.u, p.v, p.r, Method::D1);
    hints.r_expected = Some(p.r);
    for (fixed_radius, rays, valid) in [
        (FixedRadius::On, 12, false),
        (FixedRadius::On, 13, true),
        (FixedRadius::Off, 21, false),
        (FixedRadius::Off, 22, true),
    ] {
        let detector = D2::new(D2Settings {
            rays,
            fixed_radius,
            ..d2().settings
        });
        let case = format!("{fixed_radius:?} {rays}");
        let fit = detector
            .refine(&frame, &frame.full_roi(), &hints)
            .expect("fit");
        assert_eq!(fit.candidate.quality.inliers, Some(rays), "{case}");
        let coverage = fit.candidate.quality.coverage.expect("coverage");
        assert!((coverage - f64::from(rays) / 36.0).abs() < 1e-12, "{case}");
        assert_eq!(fit.valid, valid, "{case}");
        let found = detector.detect(&frame, &frame.full_roi(), &hints);
        assert_eq!(found.len(), usize::from(valid), "{case}");
    }
}

#[test]
fn fr_det_002_roi_limits_sampling_and_is_reported_as_border_touch() {
    let p = base(1);
    let image = Image::render(&p);
    let frame = image.frame();
    // A track ROI of 4 radii, offset so one side cuts through the disk.
    let roi = Roi::around(p.u + 65.0, p.v, 2.0 * R, frame.width, frame.height);
    assert!(f64::from(roi.x0) > p.u - R + 10.0);
    let mut hints = testutil::initial(p.u + 2.0, p.v, R, Method::D1);
    hints.r_expected = Some(R);
    hints.radius_locked = true;
    let fit = d2().refine(&frame, &roi, &hints).unwrap();
    assert!(fit.valid && fit.candidate.quality.border_touch);
    assert!(fit.rays.out_of_bounds > 0);
    assert!(libm::hypot(fit.candidate.u - p.u, fit.candidate.v - p.v) < 0.2);
}

#[test]
fn fr_det_002_is_deterministic() {
    let p = base(2);
    let image = Image::render(&p);
    let frame = image.frame();
    let hints = testutil::initial(p.u + 2.0, p.v + 1.0, 49.0, Method::D1);
    let a = d2().refine(&frame, &frame.full_roi(), &hints);
    let b = d2().refine(&frame, &frame.full_roi(), &hints);
    assert_eq!(a, b);
}

#[test]
fn fr_det_002_ransac_rejects_an_impostor_edge_cluster() {
    // An extra dark disk overlapping the band on one side adds outliers.
    let make = |seed: u64| {
        let mut p = base(seed);
        p.extra_disks = vec![(p.u + 58.0, p.v + 10.0, 9.0)];
        p
    };
    let s = run_case(8, 3.0, false, make, |i| i);
    assert!(s.rms <= 0.05, "{s:?}");
}

/// Beyond docs/08 §10: a dim, slightly defocused camera on a small disk.
fn harder(seed: u64) -> SynthParams {
    let mut rng = synth::rng(7000 + seed);
    SynthParams {
        width: 100,
        height: 100,
        u: 50.0 + synth::uniform(&mut rng, -0.5, 0.5),
        v: 50.0 + synth::uniform(&mut rng, -0.5, 0.5),
        r: 22.0,
        paper: 170.0,
        black: 60.0,
        blur_sigma: 2.0,
        noise_sigma: 6.0,
        gradient: 20.0,
        seed: 70 + seed,
        ..SynthParams::default()
    }
}

#[test]
fn fr_det_002_harder_optics_small_soft_low_contrast_disk() {
    let s = run_case(TRIALS, 3.0, false, harder, |i| i);
    assert!(s.rms <= 0.1 && s.bias <= 0.05, "{s:?}");
    let s = run_case(TRIALS, 3.0, false, harder, |i| i.jpeg_roundtrip(70));
    assert!(s.rms <= 0.15, "{s:?}");
}

/// `d2.inlier_tol_pct` is in % of the frame width (FR-DET-002): the same
/// picture in a frame twice as wide gives the same fit with half the
/// percentage, and more inliers with the same percentage.
#[test]
fn fr_det_002_inlier_tolerance_scales_with_frame_width() {
    let p = base(4);
    let image = Image::render(&p);
    let narrow = image.frame();
    // The same pixels in a 320 px wide frame; the rays stay in the left
    // 160 px, so D2 samples the same values.
    let mut wide_data = vec![200u8; 320 * 160];
    for (row, out) in narrow
        .data
        .chunks(narrow.stride as usize)
        .zip(wide_data.chunks_mut(320))
    {
        out[..160].copy_from_slice(&row[..160]);
    }
    let wide = LumaFrame::packed(320, 160, &wide_data).unwrap();
    let hints = testutil::initial(p.u + 2.0, p.v + 1.0, 49.0, Method::D1);
    let with_pct = |pct: f64, frame: &LumaFrame<'_>| {
        D2::new(D2Settings {
            inlier_tol_pct: pct,
            ..D2Settings::default()
        })
        .refine(frame, &frame.full_roi(), &hints)
        .unwrap()
    };
    let inliers = |fit: &D2Fit| fit.edges.iter().filter(|e| e.inlier).count();
    // 0.05 px at 160 px and at 320 px.
    let a = with_pct(0.05 * 100.0 / 160.0, &narrow);
    let b = with_pct(0.05 * 100.0 / 320.0, &wide);
    assert_eq!(a.edges, b.edges);
    assert_eq!(a.candidate, b.candidate);
    // The tolerance is the percentage of the width plus 5 % of the radius,
    // so all edge points of a round disk are inliers.
    assert_eq!(inliers(&a), a.edges.len());
    let default = D2::new(D2Settings::default());
    assert!((default.inlier_tol(1280, 100.0) - (1.024 + 5.0)).abs() < 1e-12);
    assert!((default.inlier_tol(640, 100.0) - (0.512 + 5.0)).abs() < 1e-12);
}

/// A15: the derivative for all samples together gives the same bits as the
/// sum over the taps for each sample.
#[test]
fn fr_det_002_derivative_equals_the_sum_for_each_sample() {
    let mut value = 7u64;
    let profile: Vec<f64> = (0..60)
        .map(|_| {
            value = value
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (value >> 20) as f64 / 7.0e10
        })
        .collect();
    for taps in 1..9 {
        let kernel: Vec<f64> = (1..=taps).map(|j| 0.3 / f64::from(j) + 0.01).collect();
        let half = kernel.len();
        let mut out = vec![f64::NAN; profile.len() - 2 * half];
        outward_derivative(&profile, &kernel, half, &mut out);
        for (k, sum) in (half..).zip(&out) {
            let expected = (1..=half).fold(0.0, |acc, j| {
                acc + kernel[j - 1] * (profile[k + j] - profile[k - j])
            });
            assert_eq!(sum.to_bits(), expected.to_bits(), "{taps} taps, sample {k}");
        }
    }
}

/// A value of a small generator for the exact-equality tests.
fn next(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    (*state >> 40) as f64 / f64::from(1 << 24)
}

/// A15: a block of samples gives the same bits as one sample at a time, also
/// at the border of the area, and no block when one sample is outside.
#[test]
fn fr_det_002_a_block_of_samples_equals_the_single_samples() {
    let mut state = 11;
    let (w, h) = (40_u32, 30_u32);
    let data: Vec<u8> = (0..w * h)
        .map(|_| (next(&mut state) * 256.0) as u8)
        .collect();
    let frame = LumaFrame::packed(w, h, &data).expect("frame");
    let roi = Roi {
        x0: 3,
        y0: 2,
        x1: 38,
        y1: h,
    };
    let bounds = Bounds::new(&frame, &roi).expect("bounds");
    let mut inside = 0;
    for trial in 0..4_000 {
        let at: [(f64, f64); SAMPLE_BLOCK] = core::array::from_fn(|_| {
            let (x, y) = (next(&mut state) * 38.0 + 1.0, next(&mut state) * 30.0 + 0.5);
            match trial % 4 {
                0 => (libm::round(x), libm::round(y)),
                1 => (37.0, 29.0),
                _ => (x.clamp(3.0, 37.0), y),
            }
        });
        let single = at.map(|(x, y)| bounds.sample(&frame, x, y).map(f64::to_bits));
        let block = bounds.sample_block(&frame, &at);
        inside += usize::from(block.is_some());
        match block {
            Some(levels) => assert_eq!(levels.map(|level| Some(level.to_bits())), single),
            None => assert!(single.contains(&None), "{at:?}"),
        }
    }
    assert!((1_000..4_000).contains(&inside), "{inside}");
}

/// A15: the early end of the score selects the same circle as the complete
/// score of each circle.
#[test]
fn fr_det_002_the_early_end_of_the_score_keeps_the_best_circle() {
    let mut state = 5;
    for _ in 0..300 {
        let points: Vec<(f64, f64)> = (0..30)
            .map(|i| {
                let angle = f64::from(i) * 0.21;
                let r = 20.0 + libm::round(next(&mut state) * 4.0) * 0.5;
                (r * libm::cos(angle), r * libm::sin(angle))
            })
            .collect();
        let (mut best, mut complete) = (None, None::<(usize, f64)>);
        for _ in 0..20 {
            let circle = Circle {
                u: libm::round(next(&mut state) * 2.0),
                v: 0.0,
                r: 20.0 + libm::round(next(&mut state) * 4.0) * 0.5,
            };
            let (count, sum) = score(&points, &circle, 0.6, None).expect("no limit");
            let better = complete.is_none_or(|(c, s)| count > c || (count == c && sum < s));
            let early = score(&points, &circle, 0.6, best);
            assert_eq!(early.is_some(), better);
            if better {
                complete = Some((count, sum));
                best = early;
            }
            assert_eq!(
                best.map(|b| (b.0, b.1.to_bits())),
                complete.map(|b| (b.0, b.1.to_bits()))
            );
        }
    }
}

/// NFR-PERF-016 "Straight edge in the search area" (A4): points on a line fit
/// a circle with a radius of millions of pixels. D2 does not cast rays of
/// this length, so the vision thread does not stop.
#[test]
fn nfr_perf_016_a_straight_edge_does_not_stop_the_detection() {
    let (w, h) = (320_u32, 240_u32);
    // A light surface with a soft shadow ends at x = 255.5.
    let data: Vec<u8> = (0..w * h).map(|i| (i % w) as u8).collect();
    let frame = LumaFrame::packed(w, h, &data).expect("frame");
    let hints = Hints {
        predicted: Some((287.5, 119.5)),
        r_expected: Some(69.923_099_557_893_07),
        ..Hints::default()
    };
    let started = std::time::Instant::now();
    let fit = D2::new(D2Settings::default()).refine(&frame, &frame.full_roi(), &hints);
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    let fit = fit.expect("the points of the line");
    assert!(!fit.valid && fit.candidate.r > 1e6, "{:?}", fit.candidate);
}

/// NFR-PERF-016 "Expected radius that does not fit the area" (A4): a wrong
/// scale can give an expected radius of any size, and D2 has no result at once.
#[test]
fn nfr_perf_016_a_very_large_expected_radius_does_not_stop_the_detection() {
    let image = Image::render(&base(0));
    let frame = image.frame();
    let started = std::time::Instant::now();
    for r in [1e4, 1e8, 1e19, 1e300] {
        for radius_locked in [false, true] {
            let hints = Hints {
                predicted: Some((80.0, 80.0)),
                r_expected: Some(r),
                radius_locked,
                ..Hints::default()
            };
            assert_eq!(d2().refine(&frame, &frame.full_roi(), &hints), None);
        }
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
}

/// A15, NFR-PERF-016: D2 leaves out only rays that have no sample in the area.
#[test]
fn fr_det_002_rays_that_are_left_out_have_no_sample_in_the_area() {
    let mut state = 3;
    let data = vec![200_u8; 64 * 48];
    let frame = LumaFrame::packed(64, 48, &data).expect("frame");
    let roi = Roi {
        x0: 5,
        y0: 4,
        x1: 60,
        y1: 40,
    };
    let bounds = Bounds::new(&frame, &roi).expect("bounds");
    let mut left_out = 0;
    for _ in 0..4_000 {
        let c0 = (next(&mut state) * 80.0 - 8.0, next(&mut state) * 60.0 - 6.0);
        let (r0, band) = (1.5 + next(&mut state) * 200.0, 0.1 + next(&mut state) * 0.5);
        if RayGeometry::new(r0, band, bounds.farthest(c0)).is_some() {
            continue;
        }
        left_out += 1;
        let geometry = RayGeometry::new(r0, band, f64::INFINITY).expect("no limit");
        for dir in &d2().directions {
            for i in 0..geometry.samples {
                let s = geometry.s(i);
                let at = (c0.0 + s * dir.0, c0.1 + s * dir.1);
                assert_eq!(
                    bounds.sample(&frame, at.0, at.1),
                    None,
                    "{c0:?} {r0} {band}"
                );
            }
        }
    }
    assert!((500..3_500).contains(&left_out), "{left_out}");
}
