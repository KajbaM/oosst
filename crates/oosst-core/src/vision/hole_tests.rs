//! Tests of the live-fire hole detection on synthetic frames (FR-CAL-013,
//! docs/10 §6.6a).

use super::hole::{find_hole, FoundHole, NoHole, TargetPatch, TargetToImage, HIGH_CONFIDENCE};
use super::synth::{render, Hole, RingLine, SynthParams};
use super::LumaFrame;
use crate::geometry::{AimTransform, Orientation};
use crate::AimPosition;

/// Pixels per nominal mm, black radius and pellet diameter (10 m air
/// pistol, 640 × 480).
const SCALE: f64 = 1.7;
const BLACK_MM: f64 = 59.5 / 2.0;
const PELLET_MM: f64 = 4.5;

fn transform(orientation: Orientation, roll_deg: f64) -> AimTransform {
    AimTransform {
        orientation,
        raw_width_px: 640,
        raw_height_px: 480,
        reference_px: None,
        px_per_mm: SCALE,
        roll_deg,
        zero: AimPosition {
            x_mm: 7.0,
            y_mm: -3.0,
        },
    }
}

fn map() -> TargetToImage {
    TargetToImage::new(&transform(Orientation::default(), 0.0)).expect("map")
}

/// The scene of one average: the holes on the target in nominal mm, the
/// light and the registration error.
#[derive(Clone)]
struct Scene {
    holes: Vec<(f64, f64)>,
    paper: f64,
    black: f64,
    /// Error of the detected disc centre, px.
    centre_error: (f64, f64),
    /// Cant of the gun, degrees.
    cant_deg: f64,
    shadow: Option<(f64, f64, f64)>,
    seed: u64,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            holes: Vec::new(),
            paper: 200.0,
            black: 25.0,
            centre_error: (0.0, 0.0),
            cant_deg: 0.0,
            shadow: None,
            seed: 1,
        }
    }
}

impl Scene {
    fn patch(&self) -> TargetPatch {
        let mut patch = TargetPatch::new(75.0, PELLET_MM);
        for k in 0..8_u64 {
            // The aim moves between the frames.
            let (u, v) = (
                318.0 + 5.3 * libm::sin(k as f64),
                243.0 + 4.1 * libm::cos(1.7 * k as f64),
            );
            let cant = self.cant_deg.to_radians();
            let pixels: Vec<(f64, f64)> = self
                .holes
                .iter()
                .map(|(x, y)| {
                    let (du, dv) = (x * SCALE, -y * SCALE);
                    (
                        du * libm::cos(cant) - dv * libm::sin(cant),
                        du * libm::sin(cant) + dv * libm::cos(cant),
                    )
                })
                .collect();
            let radius_px = PELLET_MM / 2.0 * SCALE;
            // A hole is light in the black and dark on the paper.
            let mut extra_disks: Vec<_> = pixels
                .iter()
                .map(|(du, dv)| (u + du, v + dv, radius_px))
                .collect();
            if let Some((x, y, r)) = self.shadow {
                extra_disks.push((u + x * SCALE, v - y * SCALE, r * SCALE));
            }
            let data = render(&SynthParams {
                u,
                v,
                r: BLACK_MM * SCALE,
                paper: self.paper,
                black: self.black,
                ring_lines: vec![
                    RingLine {
                        radius_px: 5.75 * SCALE,
                        width_px: 0.5,
                    },
                    RingLine {
                        radius_px: 13.75 * SCALE,
                        width_px: 0.5,
                    },
                ],
                holes: pixels
                    .iter()
                    .map(|(du_px, dv_px)| Hole {
                        du_px: *du_px,
                        dv_px: *dv_px,
                        radius_px,
                    })
                    .collect(),
                extra_disks,
                gradient: 20.0,
                noise_sigma: 4.0,
                seed: self.seed * 100 + k,
                ..SynthParams::default()
            });
            let frame = LumaFrame::packed(640, 480, &data).expect("frame");
            patch.add(
                &frame,
                u + self.centre_error.0,
                v + self.centre_error.1,
                &map(),
            );
        }
        patch
    }
}

fn found(before: &Scene, after: &Scene) -> Result<FoundHole, NoHole> {
    find_hole(&before.patch(), &after.patch(), PELLET_MM)
}

fn is_high(result: &Result<FoundHole, NoHole>) -> bool {
    result
        .as_ref()
        .is_ok_and(|hole| hole.confidence >= HIGH_CONFIDENCE)
}

/// The camera after the shot: other light, a disc centre with a small
/// error, and a small cant.
fn after_shot(holes: Vec<(f64, f64)>) -> Scene {
    Scene {
        holes,
        paper: 185.0,
        black: 30.0,
        centre_error: (0.25, -0.2),
        cant_deg: 0.7,
        shadow: None,
        seed: 2,
    }
}

#[test]
fn fr_cal_013_finds_a_new_hole_in_the_black_on_the_paper_and_on_the_edge() {
    let old = vec![(3.0, 9.0), (-20.0, -4.0), (40.0, 31.0)];
    let before = Scene {
        holes: old.clone(),
        ..Scene::default()
    };
    for (x, y) in [
        (0.0, 0.0),
        (8.0, -12.0),
        (-24.0, 6.0),
        (45.0, -20.0),
        (-52.0, 30.0),
        (21.0, 21.0),
    ] {
        let mut holes = old.clone();
        holes.push((x, y));
        let hole =
            found(&before, &after_shot(holes)).unwrap_or_else(|e| panic!("({x},{y}): {e:?}"));
        let error = libm::hypot(hole.position.x_mm - x, hole.position.y_mm - y);
        // The grid follows the cant of the gun after the shot.
        assert!(error <= 0.35, "({x},{y}): error {error} mm, {hole:?}");
        assert!(hole.confidence >= 0.7, "({x},{y}): {hole:?}");
    }
}

#[test]
fn fr_cal_013_no_new_hole_gives_no_change() {
    let before = Scene {
        holes: vec![(3.0, 9.0), (-20.0, -4.0), (40.0, 31.0)],
        ..Scene::default()
    };
    for (error, cant) in [((0.0, 0.0), 0.0), ((0.4, 0.3), 1.0), ((-0.3, 0.4), -1.5)] {
        let after = Scene {
            centre_error: error,
            cant_deg: cant,
            ..after_shot(before.holes.clone())
        };
        let result = found(&before, &after);
        assert_eq!(result, Err(NoHole::NoChange), "{error:?} {cant}");
    }
}

#[test]
fn fr_cal_013_two_holes_or_a_shadow_do_not_have_a_high_confidence() {
    let before = Scene::default();
    let two = found(&before, &after_shot(vec![(8.0, -12.0), (-10.0, 5.0)]));
    assert!(!is_high(&two), "{two:?}");
    let shadow = Scene {
        shadow: Some((45.0, 10.0, 9.0)),
        ..after_shot(Vec::new())
    };
    let shadow = found(&before, &shadow);
    assert!(!is_high(&shadow), "{shadow:?}");
}

/// A new hole that touches an old hole changes only a part of the disc.
/// The result has a low confidence, or the outer arc of the crescent still
/// gives the correct position.
#[test]
fn fr_cal_013_a_hole_on_an_old_hole_gives_no_wrong_position() {
    let before = Scene {
        holes: vec![(8.0, -12.0)],
        ..Scene::default()
    };
    for distance in [0.0, 1.5, 3.0, 4.5, 6.0] {
        let new = (8.0 + distance, -12.0);
        let result = found(&before, &after_shot(vec![(8.0, -12.0), new]));
        if let Some(hole) = result.ok().filter(|h| h.confidence >= HIGH_CONFIDENCE) {
            let error = libm::hypot(hole.position.x_mm - new.0, hole.position.y_mm - new.1);
            assert!(error <= 0.5, "{distance} mm: {error} mm, {hole:?}");
        }
    }
}

#[test]
fn fr_cal_013_needs_five_frames_before_and_after_the_shot() {
    let empty = TargetPatch::new(75.0, PELLET_MM);
    let full = Scene::default().patch();
    assert_eq!(find_hole(&empty, &full, PELLET_MM), Err(NoHole::FewFrames));
    assert_eq!(find_hole(&full, &empty, PELLET_MM), Err(NoHole::FewFrames));
    let mut cleared = full.clone();
    cleared.clear();
    assert_eq!(cleared.frames(), 0);
    cleared.merge(&full);
    assert_eq!(cleared.frames(), 8);
}

/// The map from the target to the image is the inverse of the aim: when
/// the disc is at the pixel p, the point of the target at the reference
/// pixel is the aim without the zero.
#[test]
fn fr_cal_013_target_to_image_is_the_inverse_of_the_aim() {
    for (rotate, mirror_h, roll) in [(0, false, 0.0), (90, false, 2.0), (270, true, -3.0)] {
        let settings = crate::settings::OrientationSettings {
            rotate,
            mirror_h,
            ..Default::default()
        };
        let orientation = Orientation::from_settings(&settings).expect("orientation");
        let transform = transform(orientation, roll);
        let map = TargetToImage::new(&transform).expect("map");
        let reference = transform.aim_to_raw(transform.zero).expect("reference");
        let disc = (301.0, 262.0);
        let aim = transform.raw_to_aim(disc.0, disc.1).expect("aim");
        let (du, dv) = map.pixels(
            aim.x_mm - transform.zero.x_mm,
            aim.y_mm - transform.zero.y_mm,
        );
        assert!((disc.0 + du - reference.0).abs() < 1e-9, "{rotate}");
        assert!((disc.1 + dv - reference.1).abs() < 1e-9, "{rotate}");
    }
}
