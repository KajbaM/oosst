//! Frame synthesis of the simulator camera (FR-SIM-001, docs/19 §4.3).
//!
//! The renderer draws the target's black area with white ring lines at the
//! true aim position (the inverse of the camera-to-aim transform, docs/10
//! §4.3). It uses the vision test renderer (`vision::synth`) for the
//! anti-aliased coverage and the optical blur. To render at the camera
//! rate, it renders only the bounding box of the disk. The background is a
//! precomputed lighting gradient, and the noise comes from a precomputed
//! seeded table. Motion blur is the mean coverage of several positions
//! over the exposure time.

use super::scenario::Scenario;
use super::trajectory::Trajectory;
use crate::vision::synth::{gaussian_blur, standard_normal, RingLine, SynthParams};
use crate::{AimPosition, Target};
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;

/// Noise table length (a power of two).
const NOISE_LEN: usize = 1 << 19;
/// ChaCha8 stream of the noise table (A15).
const NOISE_STREAM: u64 = 2;
/// Most positions averaged for motion blur in one exposure.
const MAX_BLUR_STEPS: usize = 16;
/// Largest disk displacement between two blur positions, px.
const BLUR_STEP_PX: f64 = 0.25;

/// Renders luma frames of one scenario.
#[derive(Clone, Debug)]
pub struct FrameRenderer {
    width: u32,
    height: u32,
    px_per_mm: f64,
    radius_px: f64,
    ring_lines: Vec<RingLine>,
    paper: f64,
    black: f64,
    blur_sigma: f64,
    exposure_us: i64,
    background: Vec<f64>,
    noise: Vec<f32>,
    seed: u64,
}

/// SplitMix64: a fixed integer hash for the per-frame noise offset.
fn mix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

impl FrameRenderer {
    pub fn new(scenario: &Scenario, target: &Target) -> Self {
        let [width, height] = scenario.resolution;
        let s = scenario.px_per_mm;
        let black_mm = target.black.diameter_mm;
        let ring_lines = if scenario.camera.ring_lines {
            let mut radii: Vec<f64> = target
                .rings
                .iter()
                .map(|ring| ring.diameter_mm)
                .filter(|diameter| *diameter > 0.0 && *diameter < black_mm - 1e-9)
                .map(|diameter| diameter / 2.0 * s)
                .collect();
            radii.sort_by(f64::total_cmp);
            radii.dedup();
            radii
                .into_iter()
                .map(|radius_px| RingLine {
                    radius_px,
                    width_px: scenario.camera.ring_line_mm * s,
                })
                .collect()
        } else {
            Vec::new()
        };
        let light = &scenario.lighting;
        let background = (0..width)
            .map(|x| {
                let tilt = if width > 1 {
                    light.gradient * (f64::from(x) / f64::from(width - 1) - 0.5)
                } else {
                    0.0
                };
                light.paper + tilt
            })
            .collect();
        let noise = if light.noise_sigma > 0.0 {
            let mut rng = ChaCha8Rng::seed_from_u64(scenario.seed);
            rng.set_stream(NOISE_STREAM);
            (0..NOISE_LEN)
                .map(|_| (light.noise_sigma * standard_normal(&mut rng)) as f32)
                .collect()
        } else {
            Vec::new()
        };
        Self {
            width,
            height,
            px_per_mm: s,
            radius_px: black_mm / 2.0 * s,
            ring_lines,
            paper: light.paper,
            black: light.black,
            blur_sigma: light.blur_sigma,
            exposure_us: i64::from(scenario.exposure_us),
            background,
            noise,
            seed: scenario.seed,
        }
    }

    /// Image position of the target centre for an aim point: the inverse
    /// of `camera_to_aim` with no zero (docs/10 §4.3).
    pub fn disk_centre_px(&self, aim: &AimPosition) -> (f64, f64) {
        let u0 = (f64::from(self.width) - 1.0) / 2.0;
        let v0 = (f64::from(self.height) - 1.0) / 2.0;
        (
            u0 - aim.x_mm * self.px_per_mm,
            v0 + aim.y_mm * self.px_per_mm,
        )
    }

    /// Radius of the black disk, px.
    pub fn radius_px(&self) -> f64 {
        self.radius_px
    }

    /// Renders the frame whose exposure is centred on `t_mid_us`. Frame
    /// `index` selects the noise pattern, so the same index and time
    /// always give the same bytes.
    pub fn render(&self, trajectory: &Trajectory, t_mid_us: i64, index: u64) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let half = self.exposure_us / 2;
        let start = self.disk_centre_px(&trajectory.aim_at(t_mid_us - half));
        let end = self.disk_centre_px(&trajectory.aim_at(t_mid_us + half));
        let travel = libm::hypot(end.0 - start.0, end.1 - start.1);
        let steps = (libm::ceil(travel / BLUR_STEP_PX) as usize).clamp(1, MAX_BLUR_STEPS);
        let centres: Vec<(f64, f64)> = if steps == 1 {
            vec![self.disk_centre_px(&trajectory.aim_at(t_mid_us))]
        } else {
            (0..steps)
                .map(|k| {
                    let offset = (k as f64 + 0.5) / steps as f64 - 0.5;
                    let t = t_mid_us + libm::round(offset * self.exposure_us as f64) as i64;
                    self.disk_centre_px(&trajectory.aim_at(t))
                })
                .collect()
        };
        let mut plane: Vec<f64> = Vec::with_capacity(w * h);
        for _ in 0..h {
            plane.extend_from_slice(&self.background);
        }
        self.draw_disk(&mut plane, &centres);
        self.quantise(&plane, index)
    }

    /// Composites the motion-blurred, optically blurred disk coverage into
    /// the bounding box of the disk.
    fn draw_disk(&self, plane: &mut [f64], centres: &[(f64, f64)]) {
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        let margin = self.radius_px + libm::ceil(3.0 * self.blur_sigma) + 2.0;
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for &(u, v) in centres {
            x0 = x0.min(u - margin);
            y0 = y0.min(v - margin);
            x1 = x1.max(u + margin);
            y1 = y1.max(v + margin);
        }
        let x0 = (libm::floor(x0) as i64).clamp(0, w);
        let y0 = (libm::floor(y0) as i64).clamp(0, h);
        let x1 = (libm::ceil(x1) as i64 + 1).clamp(0, w);
        let y1 = (libm::ceil(y1) as i64 + 1).clamp(0, h);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (pw, ph) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let shapes: Vec<SynthParams> = centres
            .iter()
            .map(|&(u, v)| SynthParams {
                width: self.width,
                height: self.height,
                u,
                v,
                r: self.radius_px,
                ring_lines: self.ring_lines.clone(),
                ..SynthParams::default()
            })
            .collect();
        let share = 1.0 / shapes.len() as f64;
        let mut patch = vec![0.0; pw * ph];
        for (row, y) in (y0..y1).enumerate() {
            for (column, x) in (x0..x1).enumerate() {
                patch[row * pw + column] = shapes
                    .iter()
                    .map(|shape| shape.coverage(x as u32, y as u32))
                    .sum::<f64>()
                    * share;
            }
        }
        if self.blur_sigma > 0.0 {
            patch = gaussian_blur(&patch, pw, ph, self.blur_sigma);
        }
        let contrast = self.black - self.paper;
        let stride = self.width as usize;
        for (row, y) in (y0..y1).enumerate() {
            let line = y as usize * stride;
            for (column, x) in (x0..x1).enumerate() {
                plane[line + x as usize] += contrast * patch[row * pw + column];
            }
        }
    }

    fn quantise(&self, plane: &[f64], index: u64) -> Vec<u8> {
        if self.noise.is_empty() {
            return plane
                .iter()
                .map(|value| libm::round(*value).clamp(0.0, 255.0) as u8)
                .collect();
        }
        let offset = (mix64(self.seed ^ mix64(index)) as usize) & (NOISE_LEN - 1);
        plane
            .iter()
            .enumerate()
            .map(|(i, value)| {
                let noise = f64::from(self.noise[(offset + i) & (NOISE_LEN - 1)]);
                libm::round(*value + noise).clamp(0.0, 255.0) as u8
            })
            .collect()
    }
}

/// Seed offset of the per-frame draws (A15).
const FRAME_SEED: u64 = 0x51CA_3E7A;

/// Seeded per-frame draws of the simulated camera (A15): a uniform value
/// in [0, 1) for the frame-drop decision and a standard normal value for
/// the timestamp jitter. One ChaCha8 stream per frame index.
pub fn frame_draws(seed: u64, index: u64) -> (f64, f64) {
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ FRAME_SEED);
    rng.set_stream(index);
    let uniform = crate::vision::synth::uniform(&mut rng, 0.0, 1.0);
    (uniform, standard_normal(&mut rng))
}
