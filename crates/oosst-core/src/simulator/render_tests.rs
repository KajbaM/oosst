//! Tests of the simulator frame renderer: orientation and ring numbers
//! (FR-SIM-001, docs/19 §4.3, docs/10 §3).

use super::render::{ring_numbers, FrameRenderer, RenderScratch};
use super::scenario::Scenario;
use super::trajectory::Trajectory;
use crate::geometry::{AimPosition, AimTransform, Orientation, Rotation};
use crate::Target;
use serde_json::{json, Value};

const ACCURACY: &str = include_str!("../../../../testdata/scenarios/accuracy_ap10.json");
const AP: &str = include_str!("../../../../data/targets/issf_10m_air_pistol.json");

/// The accuracy scenario with clean frames: no noise, no gradient, a short
/// exposure, a hold centre away from the frame centre, and the changes in
/// `patch`.
fn clean_scenario(patch: Value) -> Scenario {
    let mut value: Value = serde_json::from_str(ACCURACY).expect("json");
    value["lighting"] = json!({"paper": 200, "black": 25, "gradient": 0, "noise_sigma": 0});
    value["exposure_us"] = 100.into();
    value["shooter"]["mpi_mm"] = json!([20.0, 10.0]);
    for (key, field) in patch.as_object().expect("patch") {
        value[key] = field.clone();
    }
    Scenario::from_json(&value.to_string()).expect("scenario")
}

fn target(labels: bool) -> Target {
    let mut value: Value = serde_json::from_str(AP).expect("json");
    if labels {
        value["labels"] = json!({"numbers": true});
    }
    Target::load(&value.to_string()).expect("target")
}

/// Centroid of the dark weight (paper − luma) of a frame, px.
fn dark_centroid(luma: &[u8], width: u32) -> (f64, f64) {
    let (mut sum, mut su, mut sv) = (0.0, 0.0, 0.0);
    for (index, &value) in luma.iter().enumerate() {
        let weight = (200.0 - f64::from(value)).max(0.0);
        sum += weight;
        su += weight * (index as u32 % width) as f64;
        sv += weight * (index as u32 / width) as f64;
    }
    (su / sum, sv / sum)
}

#[test]
fn fr_sim_001_rotation_is_rendered() {
    let mut value: Value = serde_json::from_str(ACCURACY).expect("json");
    value["orientation"] = json!({"rotate": 45});
    let error = Scenario::from_json(&value.to_string()).expect_err("45 degrees");
    assert!(error.contains("orientation.rotate"), "{error}");

    let upright = clean_scenario(json!({}));
    let ap = target(false);
    let path = Trajectory::new(&upright, ap.black.diameter_mm);
    let t_us = path.cycles()[0].shot_us;
    let aim = path.aim_at(t_us);
    let [width, height] = upright.resolution;
    let plain = dark_centroid(
        &FrameRenderer::new(&upright, &ap).render(&path, t_us, 1),
        width,
    );
    for (rotate, mirror_h, mirror_v) in [
        (90, false, false),
        (180, false, false),
        (270, false, false),
        (0, true, false),
        (90, false, true),
    ] {
        let scenario = clean_scenario(json!({
            "orientation": {"rotate": rotate, "mirror_h": mirror_h, "mirror_v": mirror_v}
        }));
        let renderer = FrameRenderer::new(&scenario, &ap);
        let luma = renderer.render(&path, t_us, 1);
        assert_eq!(luma.len(), (width * height) as usize, "raw frame size");
        let transform = AimTransform {
            orientation: Orientation {
                rotate: Rotation::from_degrees(rotate).expect("rotation"),
                mirror_h,
                mirror_v,
            },
            raw_width_px: width,
            raw_height_px: height,
            reference_px: None,
            px_per_mm: scenario.px_per_mm,
            roll_deg: 0.0,
            zero: AimPosition {
                x_mm: 0.0,
                y_mm: 0.0,
            },
        };
        let expected = transform.aim_to_raw(aim).expect("raw");
        let found = dark_centroid(&luma, width);
        assert!(
            libm::hypot(found.0 - expected.0, found.1 - expected.1) < 0.2,
            "rotate {rotate} mirror {mirror_h}/{mirror_v}: centre {found:?}, expected {expected:?}"
        );
        assert!(
            libm::hypot(found.0 - plain.0, found.1 - plain.1) > 5.0,
            "rotate {rotate}: the frame must change"
        );
    }
}

#[test]
fn fr_sim_001_ring_numbers_are_drawn() {
    let scenario = clean_scenario(json!({"lighting": {
        "paper": 200, "black": 25, "gradient": 0, "noise_sigma": 0, "blur_sigma": 0
    }}));
    assert!(
        ring_numbers(&target(false)).is_empty(),
        "no labels, no numbers"
    );
    let labelled = target(true);
    let numbers = ring_numbers(&labelled);
    let mut digits: Vec<u8> = numbers.iter().map(|number| number.score).collect();
    digits.sort_unstable();
    let expected: Vec<u8> = (1..=8).flat_map(|score| [score; 4]).collect();
    assert_eq!(digits, expected, "scores 1 to 8 on four axes");

    let path = Trajectory::new(&scenario, labelled.black.diameter_mm);
    let t_us = path.cycles()[0].shot_us;
    let with = FrameRenderer::new(&scenario, &labelled);
    let without = FrameRenderer::new(&scenario, &target(false));
    let (frame, plain) = (with.render(&path, t_us, 1), without.render(&path, t_us, 1));
    let (u0, v0) = with.disk_centre_px(&path.aim_at(t_us));
    let s = scenario.px_per_mm;
    let width = scenario.resolution[0] as i64;
    // The 3 × 5 glyphs of 8 and 3 have a lit centre cell.
    let window = |luma: &[u8], x_mm: f64, y_mm: f64| -> (u8, u8) {
        let (u, v) = (
            libm::round(u0 + x_mm * s) as i64,
            libm::round(v0 - y_mm * s) as i64,
        );
        let values: Vec<u8> = (-1..=1)
            .flat_map(|dv| (-1..=1).map(move |du| ((v + dv) * width + u + du) as usize))
            .map(|index| luma[index])
            .collect();
        (
            *values.iter().min().expect("min"),
            *values.iter().max().expect("max"),
        )
    };
    for number in numbers.iter().filter(|number| number.y_mm == 0.0) {
        let (min, max) = window(&frame, number.x_mm, number.y_mm);
        let (plain_min, plain_max) = window(&plain, number.x_mm, number.y_mm);
        match number.score {
            8 => assert!(
                max > 150 && plain_max < 60,
                "white 8 in the black: {max} / {plain_max}"
            ),
            3 => assert!(
                min < 80 && plain_min > 150,
                "black 3 on the paper: {min} / {plain_min}"
            ),
            _ => {}
        }
    }
    let changed = frame.iter().zip(&plain).filter(|(a, b)| a != b).count();
    assert!(changed > 200, "{changed} pixels show numbers");
    let off = clean_scenario(json!({"camera": {"ring_numbers": false}}));
    assert_eq!(
        FrameRenderer::new(&off, &labelled).render(&path, t_us, 1),
        FrameRenderer::new(&off, &target(false)).render(&path, t_us, 1),
        "camera.ring_numbers = false hides the numbers"
    );
}

#[test]
fn fr_sim_001_render_into_reuses_its_buffers_and_gives_the_same_bytes() {
    // NFR-REL-002: the simulated camera keeps one scratch per render
    // thread. Frames of different times, indices (noise) and motion blur,
    // with the ring numbers, must not depend on the frame before.
    let mut value: Value = serde_json::from_str(ACCURACY).expect("json");
    value["exposure_us"] = 8_000.into();
    let scenario = Scenario::from_json(&value.to_string()).expect("scenario");
    let ap = target(true);
    let path = Trajectory::new(&scenario, ap.black.diameter_mm);
    let renderer = FrameRenderer::new(&scenario, &ap);
    let shot_us = path.cycles()[0].shot_us;
    let mut scratch = RenderScratch::default();
    let mut out = vec![7; 3];
    for (k, offset_us) in [-2_000_000_i64, -400_000, 0, 5_000, 900_000, -1_000_000]
        .into_iter()
        .enumerate()
    {
        let t_us = shot_us + offset_us;
        let index = k as u64 * 17 + 3;
        renderer.render_into(&path, t_us, index, &mut scratch, &mut out);
        assert_eq!(out, renderer.render(&path, t_us, index), "frame {k}");
    }
}

/// `camera.spikes`: one frame has the target at another place, and the
/// frames before and after it do not change.
#[test]
fn fr_sim_001_a_spike_changes_one_frame() {
    let plain = clean_scenario(json!({}));
    let ap = target(false);
    let path = Trajectory::new(&plain, ap.black.diameter_mm);
    let period_us = (1e6 / plain.fps) as i64;
    let frame = path.cycles()[0].shot_us / period_us;
    let t_s = (frame * period_us) as f64 / 1e6;
    let spike = json!({"t_s": t_s, "dx_mm": -12.0, "dy_mm": 5.0});
    let spiked = clean_scenario(json!({"camera": {"spikes": [spike]}}));
    let [width, _] = plain.resolution;
    let centre = |scenario: &Scenario, k: i64| {
        let luma = FrameRenderer::new(scenario, &ap).render(&path, k * period_us, k as u64);
        dark_centroid(&luma, width)
    };
    for k in frame - 2..=frame + 2 {
        let (before, after) = (centre(&plain, k), centre(&spiked, k));
        let s = plain.px_per_mm;
        // The target moves in the image against the aim.
        let expected = if k == frame {
            (12.0 * s, 5.0 * s)
        } else {
            (0.0, 0.0)
        };
        assert!(
            (after.0 - before.0 - expected.0).abs() < 0.1
                && (after.1 - before.1 - expected.1).abs() < 0.1,
            "frame {k}: {before:?} {after:?}"
        );
    }
    let mut value = serde_json::to_value(&spiked).expect("json");
    value["camera"]["spikes"][0]["t_s"] = json!(-1.0);
    let error = Scenario::from_json(&value.to_string()).expect_err("before the start");
    assert!(error.contains("camera.spikes.t_s"), "{error}");
}

/// The bytes of the simulated frames do not change: the golden datasets and
/// the limits of the accuracy tests depend on them. The values come from
/// the renderer of version 0.10.0, before the faster renderer. A change of
/// this test is a change of `testdata/golden`.
#[test]
fn fr_sim_001_the_frames_are_the_frames_of_version_0_10_0() {
    let flicker = json!({"flicker_hz": 120, "flicker_amplitude": 0.1, "blur_sigma": 2.3});
    let mut changed = Vec::new();
    for (name, patch, labels, expected) in [
        ("base", json!({}), false, 0x324f_da28_454b_dec8),
        (
            "labels",
            json!({"camera": {"roll_deg": 7.0}}),
            true,
            0x135e_4863_a448_64f2,
        ),
        (
            "holes",
            json!({"shots": {"count": 4, "fire_mode": "air", "holes": true},
                   "orientation": {"rotate": 90, "mirror_v": true}}),
            false,
            0xc53e_8e1a_5d3e_d9bb,
        ),
        (
            "flicker",
            json!({"lighting": flicker}),
            false,
            0xf567_bf7e_db82_b902,
        ),
        (
            "no blur, no noise",
            json!({"lighting": {"blur_sigma": 0, "noise_sigma": 0}}),
            false,
            0x51c8_83a2_a0f0_67b3,
        ),
        (
            "motion",
            json!({"exposure_us": 9000}),
            false,
            0xcb2d_19d4_d32c_ad8c,
        ),
        (
            "edge of a small image",
            json!({"px_per_mm": 4.0, "resolution": [320, 240]}),
            false,
            0xc55c_cbfc_bc55_f6fa,
        ),
    ] {
        let mut value: Value = serde_json::from_str(ACCURACY).expect("json");
        for (key, field) in patch.as_object().expect("patch") {
            value[key] = field.clone();
        }
        let scenario = Scenario::from_json(&value.to_string()).expect("scenario");
        let ap = target(labels);
        let path = Trajectory::new(&scenario, ap.black.diameter_mm);
        let renderer = FrameRenderer::new(&scenario, &ap);
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for cycle in &path.cycles()[..2] {
            // The approach, the hold, and the time after the shot.
            for offset_us in [-2_000_000, -1_700_000, -300_000, 400_000] {
                let t_us = cycle.shot_us + offset_us;
                for byte in renderer.render(&path, t_us, t_us as u64 / 10_000) {
                    hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
                }
            }
        }
        if hash != expected {
            changed.push(format!("{name}: {hash:#018x}"));
        }
    }
    assert!(changed.is_empty(), "changed frames: {changed:#?}");
}
