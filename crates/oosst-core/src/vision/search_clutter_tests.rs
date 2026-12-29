//! The full-frame search in a room with round dark objects (FR-DET-018).

use super::super::accuracy_tests::cascade;
use super::super::synth;
use super::*;

const SIZE: (usize, usize) = (1920, 1080);
/// The radius of the disc, px.
const R: f64 = 85.0;
/// Reductions of the scene: a camera with 1920×1080 and one with 640×360.
const SCALES: [usize; 2] = [1, 3];
/// Half of the card side for an air pistol target, in disc radii.
const CARD: f64 = 170.0 / 59.5;

/// Grey levels of a room.
#[derive(Clone, Copy, Debug)]
struct Light {
    paper: f64,
    black: f64,
    wall: f64,
    /// The darkest and the brightest object.
    objects: (f64, f64),
}

/// An elliptical object. `axis_ratio` ≤ 1.
#[derive(Clone, Copy, Debug)]
struct Object {
    u: f64,
    v: f64,
    r: f64,
    axis_ratio: f64,
    angle: f64,
    level: f64,
}

/// Eight objects that do not touch each other or the card. Their axis
/// ratio is 0.75 to 0.92, and their radius is 0.4 to 1.6 of the disc.
fn objects(seed: u64, disc: (f64, f64), levels: (f64, f64)) -> Vec<Object> {
    let mut rng = synth::rng(50_000 + seed);
    let mut draw = |(lo, hi): (f64, f64)| synth::uniform(&mut rng, lo, hi);
    let mut out: Vec<Object> = Vec::new();
    while out.len() < 8 {
        let r = R * draw((0.4, 1.6));
        let object = Object {
            u: draw((r + 5.0, SIZE.0 as f64 - r - 5.0)),
            v: draw((r + 5.0, SIZE.1 as f64 - r - 5.0)),
            r,
            axis_ratio: draw((0.75, 0.92)),
            angle: draw((0.0, core::f64::consts::PI)),
            level: draw(levels),
        };
        let distance = |u: f64, v: f64| libm::hypot(object.u - u, object.v - v);
        if distance(disc.0, disc.1) > 1.42 * CARD * R + r
            && out.iter().all(|o| distance(o.u, o.v) > 1.2 * (o.r + r))
        {
            out.push(object);
        }
    }
    out
}

/// The room with the disc at `disc`. The camera looks at the target with a
/// tilt of 5°. The image is `scale` times smaller than [`SIZE`].
fn render(seed: u64, disc: (f64, f64), light: &Light, objects: &[Object], scale: usize) -> Vec<u8> {
    let (width, height) = (SIZE.0 / scale, SIZE.1 / scale);
    let pixel = scale as f64;
    let mut rng = synth::rng(seed);
    let squeeze = libm::cos(5.0_f64.to_radians());
    let mut out = Vec::with_capacity(width * height);
    for i in 0..width * height {
        let (x, y) = ((i % width) as f64 * pixel, (i / width) as f64 * pixel);
        let mut level = light.wall;
        for o in objects {
            let (du, dv) = (x - o.u, y - o.v);
            if du.abs().max(dv.abs()) > o.r + pixel {
                continue;
            }
            let (cos, sin) = (libm::cos(o.angle), libm::sin(o.angle));
            let long = du * cos + dv * sin;
            let short = (dv * cos - du * sin) / o.axis_ratio;
            let inside = ((o.r - libm::hypot(long, short)) / pixel + 0.5).clamp(0.0, 1.0);
            level += (o.level - level) * inside;
        }
        let (du, dv) = (x - disc.0, y - disc.1);
        if du.abs().max(dv.abs()) < CARD * R {
            let inside = ((R - libm::hypot(du / squeeze, dv)) / pixel + 0.5).clamp(0.0, 1.0);
            level = light.paper + (light.black - light.paper) * inside;
        }
        // A uniform value in ±√3 has the standard deviation 1.
        level += 6.0 * synth::uniform(&mut rng, -1.732, 1.732);
        out.push(level.round().clamp(0.0, 255.0) as u8);
    }
    out
}

fn locked(scale: usize) -> Hints {
    Hints {
        r_expected: Some(R / scale as f64),
        radius_locked: true,
        ..Hints::default()
    }
}

/// The results in the coordinates of [`SIZE`].
fn search(data: &[u8], hints: &Hints, scale: usize) -> Vec<Candidate> {
    let settings = Settings::default();
    let (width, height) = ((SIZE.0 / scale) as u32, (SIZE.1 / scale) as u32);
    let frame = LumaFrame::packed(width, height, data).expect("frame");
    let mut found = FrameSearch::from_settings(&settings)
        .with(&cascade(&settings))
        .detect(&frame, &frame.full_roi(), hints);
    for c in &mut found {
        c.u *= scale as f64;
        c.v *= scale as f64;
        c.r *= scale as f64;
    }
    found
}

/// Fails when the first result in one of 8 rooms is not the disc.
fn check(name: &str, light: Light) {
    for seed in 0..8 {
        let mut rng = synth::rng(900 + seed);
        let disc = (
            synth::uniform(&mut rng, 260.0, 1660.0),
            synth::uniform(&mut rng, 260.0, 820.0),
        );
        let objects = objects(seed, disc, light.objects);
        for scale in SCALES {
            let data = render(seed, disc, &light, &objects, scale);
            for hints in [Hints::default(), locked(scale)] {
                let found = search(&data, &hints, scale);
                let best = found.first().expect("a disc");
                assert!(
                    libm::hypot(best.u - disc.0, best.v - disc.1) < 1.0 && best.confidence >= 0.7,
                    "{name}, room {seed}, scale {scale}, locked {}: disc at {disc:?}, found {found:?}",
                    hints.radius_locked
                );
            }
        }
    }
}

#[test]
fn fr_det_018_the_disc_and_not_a_weaker_round_object() {
    check(
        "wall as bright as the paper",
        Light {
            paper: 110.0,
            black: 30.0,
            wall: 100.0,
            objects: (25.0, 85.0),
        },
    );
}

/// The card and its disc are then one dark object below the first threshold.
#[test]
fn fr_det_018_the_disc_and_not_its_card_on_a_brighter_wall() {
    check(
        "wall brighter than the paper",
        Light {
            paper: 110.0,
            black: 30.0,
            wall: 160.0,
            objects: (60.0, 140.0),
        },
    );
}

/// The scale is locked. The object is a circle with the highest contrast,
/// but its radius is 21.5 % too large, so the tracker refuses it.
#[test]
fn fr_det_018_an_object_that_the_gate_refuses_does_not_hide_the_disc() {
    let light = Light {
        paper: 80.0,
        black: 40.0,
        wall: 245.0,
        objects: (0.0, 0.0),
    };
    let object = Object {
        u: 400.0,
        v: 400.0,
        r: 1.215 * R,
        axis_ratio: 1.0,
        angle: 0.0,
        level: 0.0,
    };
    let disc = (1300.0, 600.0);
    for scale in SCALES {
        let data = render(1, disc, &light, &[object], scale);
        let found = search(&data, &locked(scale), scale);
        assert!(found.len() >= 2, "both are possible discs: {found:?}");
        let error = libm::hypot(found[0].u - disc.0, found[0].v - disc.1);
        assert!(error < 1.0, "{found:?}");
    }
}
