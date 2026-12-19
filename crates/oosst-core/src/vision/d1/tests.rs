//! D1 behaviour and synthetic accuracy tests (FR-DET-001, FR-DET-006;
//! docs/08 §10, docs/19 §2.3). Every case renders ≥ 20 seeded random
//! sub-pixel centres.

use super::*;
use crate::vision::synth::{self, Hole, RingLine, SynthParams};

const SAMPLES: usize = 24;

#[derive(Debug)]
struct Stats {
    rms: f64,
    bias: f64,
    max: f64,
    radius_err: f64,
}

/// A 200×200 frame (ROI side 4r for r = 50, as in track mode).
fn base() -> SynthParams {
    SynthParams {
        width: 200,
        height: 200,
        u: 100.0,
        v: 100.0,
        ..SynthParams::default()
    }
}

fn locked() -> Hints {
    Hints {
        r_expected: Some(50.0),
        radius_locked: true,
        ..Hints::default()
    }
}

/// Runs D1 on `SAMPLES` random centres in [−3, 3) px around the frame
/// centre and returns the centre error statistics of the best candidate.
fn accuracy(d1: &D1, params: &SynthParams, hints: &Hints, seed: u64) -> Stats {
    let mut rng = synth::rng(seed);
    let (mut sum_sq, mut sum_u, mut sum_v, mut max, mut sum_r) = (0.0, 0.0, 0.0, 0.0f64, 0.0);
    let mut scratch = D1Scratch::default();
    let mut out = Vec::new();
    for i in 0..SAMPLES {
        let p = SynthParams {
            u: params.u + synth::uniform(&mut rng, -3.0, 3.0),
            v: params.v + synth::uniform(&mut rng, -3.0, 3.0),
            seed: seed * 1000 + i as u64,
            ..params.clone()
        };
        let image = synth::render(&p);
        let frame = LumaFrame::packed(p.width, p.height, &image).unwrap();
        d1.detect_with(&frame, &frame.full_roi(), hints, &mut scratch, &mut out);
        let best = out
            .first()
            .unwrap_or_else(|| panic!("no candidate for {p:?}"));
        let (du, dv) = (best.u - p.u, best.v - p.v);
        sum_sq += du * du + dv * dv;
        sum_u += du;
        sum_v += dv;
        max = max.max(libm::sqrt(du * du + dv * dv));
        sum_r += best.r - p.r;
    }
    let n = SAMPLES as f64;
    let (bu, bv) = (sum_u / n, sum_v / n);
    Stats {
        rms: libm::sqrt(sum_sq / n),
        bias: libm::sqrt(bu * bu + bv * bv),
        max,
        radius_err: sum_r / n,
    }
}

#[test]
fn fr_det_001_full_disk_blur_and_noise_rms_within_0_08_px() {
    let d1 = D1::default();
    let stats = accuracy(&d1, &base(), &locked(), 1);
    eprintln!("full disk (locked): {stats:?}");
    assert!(stats.rms <= 0.08 && stats.max <= 0.2, "{stats:?}");
    assert!(stats.radius_err.abs() < 0.3, "{stats:?}");
    // Without a locked scale the configured radius limits apply.
    let stats = accuracy(&d1, &base(), &Hints::default(), 2);
    eprintln!("full disk (no scale): {stats:?}");
    assert!(stats.rms <= 0.08, "{stats:?}");
}

#[test]
fn fr_det_001_white_ring_lines_are_closed_and_do_not_bias() {
    // Rings 10, 9, 8 of the air-pistol target scaled to R = 50 px, drawn
    // 2 px wide (far thicker than real lines).
    let params = SynthParams {
        ring_lines: [5.75, 13.75, 21.75]
            .iter()
            .map(|mm| RingLine {
                radius_px: mm / 29.75 * 50.0,
                width_px: 2.0,
            })
            .collect(),
        ..base()
    };
    let d1 = D1::default().with_ring_line_ratio(Some(2.0 / 50.0));
    assert_eq!(d1.k_close(Some(50.0)), 5);
    let stats = accuracy(&d1, &params, &locked(), 3);
    eprintln!("ring lines: {stats:?}");
    assert!(stats.bias <= 0.05 && stats.rms <= 0.08, "{stats:?}");
    assert!(stats.radius_err.abs() < 0.3, "{stats:?}");
    // The real-target ratio gives k_close = 3; hole filling still masks
    // the lines.
    let real = D1::default().with_ring_line_ratio(ring_line_ratio(0.15, 59.5));
    assert_eq!(real.k_close(Some(50.0)), 3);
    let stats = accuracy(&real, &params, &locked(), 4);
    eprintln!("ring lines, k_close 3: {stats:?}");
    assert!(stats.bias <= 0.05 && stats.rms <= 0.08, "{stats:?}");
}

#[test]
fn fr_det_001_linear_gradient_keeps_detection_with_otsu_and_adaptive() {
    let params = SynthParams {
        gradient: 40.0,
        ..base()
    };
    for mode in [ThresholdMode::Otsu, ThresholdMode::Adaptive] {
        let d1 = D1::new(D1Settings {
            threshold_mode: mode,
            ..D1Settings::default()
        });
        let stats = accuracy(&d1, &params, &locked(), 5);
        eprintln!("gradient {mode:?}: {stats:?}");
        assert!(stats.bias <= 0.1 && stats.rms <= 0.1, "{mode:?} {stats:?}");
    }
}

#[test]
fn fr_det_001_pellet_hole_is_masked() {
    let params = SynthParams {
        holes: vec![Hole {
            du_px: 18.0,
            dv_px: -11.0,
            radius_px: 0.04 * 50.0,
        }],
        ..base()
    };
    let stats = accuracy(&D1::default(), &params, &locked(), 6);
    eprintln!("pellet hole: {stats:?}");
    assert!(stats.bias <= 0.05 && stats.rms <= 0.08, "{stats:?}");
}

/// The disk at (100, 100) and a slightly smaller impostor (a number or
/// shadow) at (250, 100), both inside the ROI.
fn with_impostor() -> SynthParams {
    SynthParams {
        width: 320,
        extra_disks: vec![(250.0, 100.0, 42.5)],
        ..base()
    }
}

fn best(d1: &D1, params: &SynthParams, hints: &Hints) -> (Candidate, usize) {
    let image = synth::render(params);
    let frame = LumaFrame::packed(params.width, params.height, &image).unwrap();
    let out = d1.detect(&frame, &frame.full_roi(), hints);
    (out[0], out.len())
}

#[test]
fn fr_det_006_selection_picks_the_disk_over_a_distractor() {
    let d1 = D1::default();
    let params = with_impostor();
    // Locked scale, no prediction: the size score decides.
    let (pick, n) = best(&d1, &params, &locked());
    assert_eq!(n, 2);
    assert!(
        (pick.u - 100.0).abs() < 0.2 && (pick.v - 100.0).abs() < 0.2,
        "{pick:?}"
    );
    // Prediction near the disk, no scale: proximity decides.
    let hints = Hints {
        predicted: Some((103.0, 98.0)),
        ..Hints::default()
    };
    let (pick, _) = best(&d1, &params, &hints);
    assert!((pick.u - 100.0).abs() < 0.2, "{pick:?}");
    // Both, with the impostor the same size as the disk: proximity wins.
    let twin = SynthParams {
        extra_disks: vec![(250.0, 100.0, 50.0)],
        ..params.clone()
    };
    let hints = Hints {
        predicted: Some((245.0, 104.0)),
        ..locked()
    };
    let (pick, _) = best(&d1, &twin, &hints);
    assert!((pick.u - 250.0).abs() < 0.2, "{pick:?}");
}

#[test]
fn fr_det_001_size_and_shape_filters_count_rejections() {
    // A small "number" blob is outside the locked ±25 % radius band.
    let params = SynthParams {
        width: 320,
        extra_disks: vec![(250.0, 100.0, 15.0)],
        ..base()
    };
    let image = synth::render(&params);
    let frame = LumaFrame::packed(320, 200, &image).unwrap();
    let mut out = Vec::new();
    let report = D1::default().detect_with(
        &frame,
        &frame.full_roi(),
        &locked(),
        &mut D1Scratch::default(),
        &mut out,
    );
    assert_eq!(out.len(), 1);
    assert_eq!((report.components, report.rejected_size), (2, 1));
    // A dark bar (eccentric, not circular) is rejected by shape.
    let mut bar = vec![200u8; 200 * 200];
    for y in 80..120 {
        for x in 20..180 {
            bar[y * 200 + x] = 25;
        }
    }
    let frame = LumaFrame::packed(200, 200, &bar).unwrap();
    let report = D1::default().detect_with(
        &frame,
        &frame.full_roi(),
        &Hints::default(),
        &mut D1Scratch::default(),
        &mut out,
    );
    assert!(out.is_empty());
    assert_eq!(
        report.rejected_circularity + report.rejected_eccentricity,
        1
    );
    // A blank frame has no threshold and no candidate.
    let blank = vec![200u8; 100 * 100];
    let frame = LumaFrame::packed(100, 100, &blank).unwrap();
    assert!(D1::default()
        .detect(&frame, &frame.full_roi(), &Hints::default())
        .is_empty());
}

#[test]
fn fr_det_001_border_blob_is_flagged_with_lower_confidence() {
    // 30 % of the disk outside the left frame edge.
    let params = SynthParams { u: 30.0, ..base() };
    let (pick, _) = best(&D1::default(), &params, &locked());
    assert!(pick.quality.border_touch, "{pick:?}");
    assert!(pick.confidence <= 0.5, "{pick:?}");
    let full = best(&D1::default(), &base(), &locked()).0;
    assert!(
        !full.quality.border_touch && full.confidence > 0.8,
        "{full:?}"
    );
    assert!(pick.quality.coverage.unwrap() < 0.9);
}

#[test]
fn fr_det_001_threshold_state_is_carried_between_frames() {
    let image = synth::render(&base());
    let frame = LumaFrame::packed(200, 200, &image).unwrap();
    let mut out = Vec::new();
    let mut scratch = D1Scratch::default();
    let d1 = D1::default();
    let first = d1.detect_with(&frame, &frame.full_roi(), &locked(), &mut scratch, &mut out);
    let level = first.threshold.level.unwrap();
    assert!((80..150).contains(&level), "{first:?}");
    // A held level within the hysteresis band is kept.
    let hints = Hints {
        threshold: ThresholdState {
            level: Some(level + 2),
        },
        ..locked()
    };
    let second = d1.detect_with(&frame, &frame.full_roi(), &hints, &mut scratch, &mut out);
    assert_eq!(second.level, Some(level + 2));
    // Fixed mode uses and reports the configured level.
    let fixed = D1::new(D1Settings {
        threshold_mode: ThresholdMode::Fixed,
        ..D1Settings::default()
    });
    let report = fixed.detect_with(&frame, &frame.full_roi(), &locked(), &mut scratch, &mut out);
    assert_eq!(report.level, Some(D1Settings::default().threshold));
    assert_eq!(out.len(), 1);
}

#[test]
fn fr_det_001_works_inside_a_strided_roi() {
    // The disk in a 640×480 frame with padded rows; D1 sees only the ROI.
    let params = SynthParams {
        u: 321.3,
        v: 239.6,
        ..SynthParams::default()
    };
    let packed = synth::render(&params);
    let stride = 643usize;
    let mut data = vec![0u8; stride * 480];
    for y in 0..480 {
        data[y * stride..y * stride + 640].copy_from_slice(&packed[y * 640..(y + 1) * 640]);
    }
    let frame = LumaFrame::new(640, 480, stride as u32, &data).unwrap();
    let roi = Roi::around(320.0, 240.0, 100.0, 640, 480);
    let out = D1::default().detect(&frame, &roi, &locked());
    assert_eq!(out.len(), 1);
    assert!((out[0].u - 321.3).abs() < 0.08 && (out[0].v - 239.6).abs() < 0.08);
}

#[test]
fn fr_det_001_small_disk_found_in_full_frame_under_uneven_light() {
    // Acquire-mode conditions: r = 22 px in 640×480, no scale, a strong
    // gradient, heavier blur (slight defocus / motion) and a darker
    // shadow disk (target number) elsewhere.
    for mode in [ThresholdMode::Otsu, ThresholdMode::Adaptive] {
        let d1 = D1::new(D1Settings {
            threshold_mode: mode,
            ..D1Settings::default()
        });
        let params = SynthParams {
            u: 401.7,
            v: 152.2,
            r: 22.0,
            gradient: 60.0,
            blur_sigma: 1.8,
            noise_sigma: 5.0,
            extra_disks: vec![(120.0, 380.0, 8.0)],
            ..SynthParams::default()
        };
        let image = synth::render(&params);
        let frame = LumaFrame::packed(640, 480, &image).unwrap();
        let hints = Hints {
            r_expected: (mode == ThresholdMode::Adaptive).then_some(22.0),
            ..Hints::default()
        };
        let out = d1.detect(&frame, &frame.full_roi(), &hints);
        let best = out
            .first()
            .unwrap_or_else(|| panic!("{mode:?}: no candidate"));
        let err = libm::hypot(best.u - params.u, best.v - params.v);
        assert!(err < 0.1, "{mode:?} {best:?}");
        assert!(
            (best.r - 22.0).abs() < 0.5 && best.confidence > 0.8,
            "{best:?}"
        );
    }
}

#[test]
fn fr_det_001_k_close_and_radius_limits_follow_the_settings() {
    let d1 = D1::default();
    assert_eq!(d1.k_close(Some(50.0)), 5); // no ring-line ratio: fallback
    let d1 = d1.with_ring_line_ratio(Some(0.03));
    assert_eq!(d1.k_close(None), 5);
    assert_eq!(d1.k_close(Some(50.0)), 5); // ceil(3.75) = 4 → odd 5
    assert_eq!(d1.k_close(Some(1000.0)), 31);
    let fixed = D1::new(D1Settings {
        k_close: AutoOr::Value(7),
        ..D1Settings::default()
    });
    assert_eq!(fixed.k_close(Some(50.0)), 7);
    assert_eq!(d1.radius_limits(Some(40.0), 640), (30.0, 50.0));
    let defaults = D1Settings::default();
    assert_eq!(
        d1.radius_limits(None, 640),
        (defaults.r_min_px(640), defaults.r_max_px(640))
    );
    assert_eq!(ring_line_ratio(0.0, 59.5), None);
}

/// The D1 radius bounds are in % of the frame width (FR-DET-001): the
/// defaults give 10.24 px to 320 px at 1280 px and half of them at 640 px.
/// A locked scale does not depend on the width.
#[test]
fn fr_det_001_radius_bounds_scale_with_frame_width() {
    let d1 = D1::default();
    assert_eq!(d1.radius_limits(None, 1280), (10.24, 320.0));
    assert_eq!(d1.radius_limits(None, 640), (5.12, 160.0));
    assert_eq!(d1.radius_limits(Some(40.0), 1280), (30.0, 50.0));
    let custom = D1::new(D1Settings {
        r_min_pct: 2.0,
        r_max_pct: 10.0,
        ..D1Settings::default()
    });
    assert_eq!(custom.radius_limits(None, 1280), (25.6, 128.0));
    assert_eq!(custom.radius_limits(None, 640), (12.8, 64.0));
}

/// Release-mode timing: `cargo test -p oosst-core --release -- --ignored
/// d1_timing --nocapture`.
#[test]
#[ignore = "timing; run in release"]
fn nfr_perf_002_d1_timing() {
    let params = SynthParams {
        ring_lines: vec![RingLine {
            radius_px: 25.0,
            width_px: 2.0,
        }],
        ..SynthParams::default()
    };
    let image = synth::render(&params);
    let frame = LumaFrame::packed(640, 480, &image).unwrap();
    let roi = Roi::around(320.0, 240.0, 100.0, 640, 480);
    let d1 = D1::default();
    let mut scratch = D1Scratch::default();
    let mut out = Vec::new();
    for (name, roi, hints) in [
        ("track 200x200 ROI", roi, locked()),
        (
            "acquire 640x480 full frame",
            frame.full_roi(),
            Hints::default(),
        ),
    ] {
        let mut times = Vec::new();
        for _ in 0..300 {
            let start = std::time::Instant::now();
            d1.detect_with(&frame, &roi, &hints, &mut scratch, &mut out);
            times.push(start.elapsed().as_secs_f64() * 1e3);
        }
        times.sort_by(f64::total_cmp);
        eprintln!(
            "D1 {name}: p50 {:.3} ms, p95 {:.3} ms",
            times[times.len() / 2],
            times[times.len() * 95 / 100]
        );
        assert_eq!(out.len(), 1);
    }
}
