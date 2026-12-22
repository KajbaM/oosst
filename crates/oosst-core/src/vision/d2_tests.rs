//! D2 accuracy and behaviour tests (FR-DET-002; docs/08 §10, docs/19 §2.3).
//! Each accuracy case runs ≥ 20 seeded random sub-pixel centres.

use super::*;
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
