//! D3 acquisition tests (FR-DET-003; docs/08 §4.3, §10; docs/19 §2.3).

use super::*;
use crate::vision::synth::{self, RingLine, SynthParams};
use crate::vision::testutil::{self, Image};

fn d3() -> D3 {
    D3::from_settings(&Settings::default())
}

/// The former radius bounds 10 px to 300 px, in % of a frame `width` px
/// wide (FR-DET-001).
fn former_bounds(width: u32) -> (f64, f64) {
    let width = f64::from(width);
    (10.0 * 100.0 / width, 300.0 * 100.0 / width)
}

#[test]
fn fr_det_003_finds_the_disk_on_a_full_frame_without_hints_within_1px() {
    let detector = d3();
    let mut errors = Vec::new();
    for seed in 0..20u64 {
        let mut rng = synth::rng(300 + seed);
        let r = synth::uniform(&mut rng, 30.0, 90.0);
        let params = SynthParams {
            u: synth::uniform(&mut rng, r + 5.0, 640.0 - r - 5.0),
            v: synth::uniform(&mut rng, r + 5.0, 480.0 - r - 5.0),
            r,
            seed,
            ..SynthParams::default()
        };
        let image = Image::render(&params);
        let frame = image.frame();
        let found = detector.detect(&frame, &frame.full_roi(), &Hints::default());
        let best = found
            .first()
            .unwrap_or_else(|| panic!("seed {seed}: nothing"));
        assert_eq!(best.method, Method::D3);
        let e = (best.u - params.u, best.v - params.v);
        assert!(
            libm::hypot(e.0, e.1) <= 1.0,
            "seed {seed}: {best:?} vs {params:?}"
        );
        assert!(
            (best.r - r).abs() <= 1.0,
            "seed {seed}: r {} vs {r}",
            best.r
        );
        assert!(
            best.confidence > 0.8 && !best.quality.border_touch,
            "{best:?}"
        );
        errors.push(e);
    }
    let s = testutil::stats(&errors);
    eprintln!("D3 full frame: {s:?}");
}

#[test]
fn fr_det_003_reports_nothing_on_blank_or_noise_only_frames() {
    for noise in [0.0, 4.0, 10.0] {
        let image = Image::render(&SynthParams {
            r: 0.0,
            noise_sigma: noise,
            gradient: 40.0,
            ..SynthParams::default()
        });
        let frame = image.frame();
        assert!(d3()
            .detect(&frame, &frame.full_roi(), &Hints::default())
            .is_empty());
    }
}

#[test]
fn fr_det_003_rejects_a_light_interior_ring() {
    // A thin dark ring (white from the centre to 0.9r) has a dark→light
    // outer edge but a light interior: it fails the contrast check.
    let image = Image::render(&SynthParams {
        width: 200,
        height: 200,
        u: 100.0,
        v: 100.0,
        r: 50.0,
        ring_lines: vec![RingLine {
            radius_px: 20.0,
            width_px: 50.0,
        }],
        ..SynthParams::default()
    });
    let frame = image.frame();
    let found = d3().detect(&frame, &frame.full_roi(), &Hints::default());
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn fr_det_003_picks_the_outer_edge_not_inner_ring_lines() {
    let lines = [0.19, 0.46, 0.73, 0.85].map(|f| RingLine {
        radius_px: f * 60.0,
        width_px: 2.0,
    });
    let params = SynthParams {
        width: 320,
        height: 240,
        u: 151.3,
        v: 118.8,
        r: 60.0,
        ring_lines: lines.to_vec(),
        ..SynthParams::default()
    };
    let image = Image::render(&params);
    let frame = image.frame();
    let best = d3().detect(&frame, &frame.full_roi(), &Hints::default())[0];
    assert!((best.r - 60.0).abs() <= 1.0, "{best:?}");
    assert!(
        libm::hypot(best.u - params.u, best.v - params.v) <= 1.0,
        "{best:?}"
    );
}

#[test]
fn fr_det_003_uses_r_expected_and_finds_partial_disks() {
    let params = SynthParams {
        width: 320,
        height: 240,
        u: 25.0,
        v: 120.4,
        r: 50.0,
        ..SynthParams::default()
    };
    let image = Image::render(&params);
    let frame = image.frame();
    let hints = Hints {
        r_expected: Some(50.0),
        ..Hints::default()
    };
    let best = d3().detect(&frame, &frame.full_roi(), &hints)[0];
    assert!(best.quality.border_touch);
    assert!(
        libm::hypot(best.u - params.u, best.v - params.v) <= 1.5,
        "{best:?}"
    );
    // A radius range that excludes the disk finds nothing.
    let wrong = Hints {
        r_expected: Some(150.0),
        ..Hints::default()
    };
    assert!(d3()
        .detect(&frame, &frame.full_roi(), &wrong)
        .iter()
        .all(|c| (c.r - 50.0).abs() > 5.0));
}

#[test]
fn fr_det_003_reports_several_disks_up_to_max_peaks() {
    let params = SynthParams {
        width: 320,
        height: 240,
        u: 100.0,
        v: 120.0,
        r: 40.0,
        extra_disks: vec![(240.0, 80.0, 25.0), (240.0, 180.0, 20.0)],
        ..SynthParams::default()
    };
    let image = Image::render(&params);
    let frame = image.frame();
    let found = d3().detect(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found
        .iter()
        .any(|c| libm::hypot(c.u - 100.0, c.v - 120.0) < 1.0 && (c.r - 40.0).abs() < 1.0));
    let (r_min_pct, r_max_pct) = former_bounds(frame.width);
    let one_peak = D3::new(
        D3Settings {
            max_peaks: 1,
            ..D3Settings::default()
        },
        r_min_pct,
        r_max_pct,
        2,
    );
    assert_eq!(
        one_peak
            .detect(&frame, &frame.full_roi(), &Hints::default())
            .len(),
        1
    );
}

#[test]
fn fr_det_003_works_without_downscaling_and_inside_an_roi() {
    let params = SynthParams {
        width: 320,
        height: 240,
        u: 200.7,
        v: 110.2,
        r: 35.0,
        ..SynthParams::default()
    };
    let image = Image::render(&params);
    let frame = image.frame();
    let roi = Roi::around(195.0, 115.0, 70.0, frame.width, frame.height);
    for downscale in [1, 2, 4] {
        let (r_min_pct, r_max_pct) = former_bounds(frame.width);
        let detector = D3::new(D3Settings::default(), r_min_pct, r_max_pct, downscale);
        let best = detector.detect(&frame, &roi, &Hints::default())[0];
        let e = libm::hypot(best.u - params.u, best.v - params.v);
        assert!(e <= 1.0, "downscale {downscale}: {best:?}");
    }
}

#[test]
fn fr_det_003_reports_raw_image_coordinates_pixel_centre_is_integer() {
    // docs/10 §2: the centre of pixel (x, y) is (x, y). A noise-free disk
    // centred on pixel (60, 50) must come back at (60, 50) from every
    // downscale factor and from D2.
    let params = SynthParams {
        width: 120,
        height: 100,
        u: 60.0,
        v: 50.0,
        r: 30.0,
        noise_sigma: 0.0,
        ..SynthParams::default()
    };
    let image = Image::render(&params);
    let frame = image.frame();
    for downscale in [1, 2, 4] {
        let (r_min_pct, r_max_pct) = former_bounds(frame.width);
        let detector = D3::new(D3Settings::default(), r_min_pct, r_max_pct, downscale);
        let c = detector.detect(&frame, &frame.full_roi(), &Hints::default())[0];
        assert!(
            libm::hypot(c.u - 60.0, c.v - 50.0) < 0.1,
            "downscale {downscale}: {c:?}"
        );
    }
    let d2 = crate::vision::d2::D2::from_settings(&Settings::default());
    let hints = testutil::initial(61.0, 49.0, 31.0, Method::D3);
    let c = d2.detect(&frame, &frame.full_roi(), &hints)[0];
    assert!(libm::hypot(c.u - 60.0, c.v - 50.0) < 0.01, "{c:?}");
}

/// The votes, edges and peaks by their definition, one pixel at a time. The
/// detector works on blocks of a row.
mod per_pixel {
    use super::super::{Edge, Image};

    pub fn sums(data: &[u8], stride: usize, w: usize, h: usize, f: usize) -> Vec<u16> {
        let mut sums = vec![0u16; w * h];
        for y in 0..h * f {
            for x in 0..w * f {
                sums[y / f * w + x / f] += u16::from(data[y * stride + x]);
            }
        }
        sums
    }

    /// (x, y, gx, gy) of the edge pixels.
    pub fn edges(image: &Image, min_gradient: f64) -> Vec<(usize, usize, i64, i64)> {
        let (w, h) = (image.w, image.h);
        let s = |x: usize, y: usize| i64::from(image.sums[y * w + x]);
        let threshold = min_gradient * 8.0 * f64::from(image.f * image.f);
        let mut edges = Vec::new();
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let gx = (s(x + 1, y - 1) + 2 * s(x + 1, y) + s(x + 1, y + 1))
                    - (s(x - 1, y - 1) + 2 * s(x - 1, y) + s(x - 1, y + 1));
                let gy = (s(x - 1, y + 1) + 2 * s(x, y + 1) + s(x + 1, y + 1))
                    - (s(x - 1, y - 1) + 2 * s(x, y - 1) + s(x + 1, y - 1));
                let m2 = gx * gx + gy * gy;
                if m2 >= (threshold * threshold) as i64 && m2 != 0 {
                    edges.push((x, y, gx, gy));
                }
            }
        }
        edges
    }

    pub fn smooth_votes(image: &Image, edges: &[Edge], r_lo: f64, r_hi: f64) -> Vec<u32> {
        let (w, h) = (image.w, image.h);
        let mut acc = vec![0u32; w * h];
        for e in edges {
            for r in libm::ceil(r_lo) as u32..=libm::floor(r_hi) as u32 {
                let cx = e.x - f64::from(r) * e.ux + 0.5;
                let cy = e.y - f64::from(r) * e.uy + 0.5;
                if cx < 0.0 || cy < 0.0 || cx >= w as f64 || cy >= h as f64 {
                    break;
                }
                acc[cy as usize * w + cx as usize] += 1;
            }
        }
        let mut smooth = vec![0u32; w * h];
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                for yy in y - 1..=y + 1 {
                    for xx in x - 1..=x + 1 {
                        smooth[y * w + x] += acc[yy * w + xx];
                    }
                }
            }
        }
        smooth
    }
}

/// A15: the block-wise loops give the same bits as the definition for each
/// pixel, for each downscale factor and for widths around the block size.
#[test]
fn fr_det_003_block_loops_equal_the_definition_per_pixel() {
    for (f, width, height, seed) in [
        (1, 77, 41, 1),
        (2, 322, 90, 2),
        (3, 200, 100, 3),
        (4, 330, 200, 4),
    ] {
        let params = SynthParams {
            width,
            height,
            u: f64::from(width) * 0.45,
            v: f64::from(height) * 0.5,
            r: f64::from(height) * 0.3,
            noise_sigma: 6.0,
            seed,
            ..SynthParams::default()
        };
        let data = synth::render(&params);
        let frame = LumaFrame::packed(width, height, &data).expect("frame");
        let image = super::Image::downscale(&frame, &frame.full_roi(), f).expect("image");
        let fu = f as usize;
        assert_eq!(
            image.sums,
            per_pixel::sums(&data, width as usize, image.w, image.h, fu),
            "factor {f}"
        );
        for min_gradient in [0.0, 1.5, 8.0, 1e9] {
            let edges = image.edges(min_gradient);
            let expected = per_pixel::edges(&image, min_gradient);
            assert_eq!(edges.len(), expected.len(), "factor {f}, {min_gradient}");
            let norm = 8.0 * f64::from(f * f);
            for (edge, &(x, y, gx, gy)) in edges.iter().zip(&expected) {
                let m = libm::sqrt((gx * gx + gy * gy) as f64);
                let values = [edge.x, edge.y, edge.ux, edge.uy, edge.magnitude];
                let wanted = [x as f64, y as f64, gx as f64 / m, gy as f64 / m, m / norm];
                assert_eq!(values.map(f64::to_bits), wanted.map(f64::to_bits));
            }
            let votes = super::vote(&image, &edges, 4.0, 30.0);
            assert_eq!(votes, per_pixel::smooth_votes(&image, &edges, 4.0, 30.0));
        }
    }
}

/// The fast comparison agrees with `libm::hypot`, also at the limit.
#[test]
fn fr_det_003_compare_distance_equals_the_exact_distance() {
    let mut value = 1u64;
    let mut next = || {
        value = value
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (value >> 40) as f64 / 65_536.0 - 128.0
    };
    for _ in 0..20_000 {
        let (dx, dy) = (next(), next());
        let d = libm::hypot(dx, dy);
        let near = [
            d,
            d.next_up(),
            d.next_down().max(0.0),
            d * (1.0 + 1e-10),
            next().abs(),
        ];
        for limit in near {
            assert_eq!(
                compare_distance(dx, dy, limit),
                d.total_cmp(&limit),
                "{dx} {dy} {limit}"
            );
        }
    }
}
