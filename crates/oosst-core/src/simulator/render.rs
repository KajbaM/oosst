//! Frame synthesis of the simulator camera (FR-SIM-001, docs/19 §4.3).
//!
//! The renderer draws the target's black area with white ring lines and
//! the ring numbers at the true aim position (the inverse of the
//! camera-to-aim transform, docs/10 §4.3). It draws the upright frame and
//! maps it to the raw frame with the inverse of the scenario orientation
//! (docs/10 §3), so a rotated or mirrored camera gives rotated or mirrored
//! raw frames. The camera roll rotates the image of the target. It uses the vision test renderer (`vision::synth`) for the
//! anti-aliased coverage and the optical blur. To render at the camera
//! rate, it renders only the bounding box of the disk. The background is a
//! precomputed lighting gradient, and the noise comes from a precomputed
//! seeded table. Motion blur is the mean coverage of several positions
//! over the exposure time.

use super::disk::{Disk, DiskScratch};
use super::scenario::{seconds_to_us, ImageSpike, Scenario};
use super::trajectory::Trajectory;
use crate::geometry::{rotate, Orientation};
use crate::vision::synth::{gaussian_blur_into, standard_normal, RingLine};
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
/// The highest score that has a printed number (ISSF cards print 1 to 8).
const MAX_NUMBERED_SCORE: u8 = 8;
/// Glyph height as a fraction of the ring band width.
const GLYPH_HEIGHT_BANDS: f64 = 0.5;
/// Supersampling per axis of the pixels near a glyph.
const GLYPH_SUPERSAMPLE: u32 = 4;
/// 3 × 5 digit glyphs, rows from the top, bit 2 = left column.
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// One printed ring number in target coordinates (docs/07 §3 `labels`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingNumber {
    pub score: u8,
    /// Glyph centre, nominal mm, y up.
    pub x_mm: f64,
    pub y_mm: f64,
    pub height_mm: f64,
}

impl RingNumber {
    /// True when the target point (x, y) mm is on a stroke of the glyph.
    fn covers(&self, x_mm: f64, y_mm: f64) -> bool {
        let cell = self.height_mm / 5.0;
        let column = libm::floor((x_mm - self.x_mm) / cell + 1.5);
        let row = libm::floor((self.y_mm - y_mm) / cell + 2.5);
        if !(0.0..3.0).contains(&column) || !(0.0..5.0).contains(&row) {
            return false;
        }
        let bits = DIGITS[usize::from(self.score % 10)][row as usize];
        bits >> (2 - column as u8) & 1 == 1
    }
}

/// The ring numbers of a target with `labels.numbers` (docs/07 §3,
/// docs/13 §10.1): scores 1 to 8, in the middle of each ring band, on the
/// four axes. The glyph height is half the band width.
pub fn ring_numbers(target: &Target) -> Vec<RingNumber> {
    if !target.labels.numbers {
        return Vec::new();
    }
    let mut numbers = Vec::new();
    for ring in target
        .rings
        .iter()
        .filter(|r| r.score <= MAX_NUMBERED_SCORE)
    {
        let Some(inner) = target.rings.iter().find(|r| r.score == ring.score + 1) else {
            continue;
        };
        let radius = (ring.diameter_mm + inner.diameter_mm) / 4.0;
        let height_mm = GLYPH_HEIGHT_BANDS * (ring.diameter_mm - inner.diameter_mm) / 2.0;
        for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            numbers.push(RingNumber {
                score: ring.score,
                x_mm: radius * x,
                y_mm: radius * y,
                height_mm,
            });
        }
    }
    numbers
}

/// The holes that the shots make in the target.
#[derive(Clone, Copy, Debug)]
struct HoleShape {
    radius_mm: f64,
    /// Hole − true aim at the shot, nominal mm.
    offset_mm: [f64; 2],
}

/// The buffers that [`FrameRenderer::render_into`] reuses from one frame
/// to the next. With them, a frame at 250 fps does not allocate a new
/// 640×480 plane (about 2.5 MB), so a long simulated run does not stress
/// the allocator (NFR-REL-002).
#[derive(Clone, Debug, Default)]
pub struct RenderScratch {
    disk: DiskScratch,
    patch: Vec<f64>,
    blur_tmp: Vec<f64>,
    blurred: Vec<f64>,
}

/// Renders luma frames of one scenario.
#[derive(Clone, Debug)]
pub struct FrameRenderer {
    width: u32,
    height: u32,
    orientation: Orientation,
    /// Upright (oriented) frame size (docs/10 §3).
    upright: (u32, u32),
    roll_deg: f64,
    numbers: Vec<RingNumber>,
    /// The holes of the shots (FR-CAL-013); `None` draws no holes.
    holes: Option<HoleShape>,
    /// Largest distance of a glyph corner from the target centre, px.
    numbers_extent_px: f64,
    px_per_mm: f64,
    radius_px: f64,
    disk: Disk,
    paper: f64,
    black: f64,
    blur_sigma: f64,
    /// Light modulation (FR-PAR-011): frequency, Hz, and amplitude.
    flicker: (f64, f64),
    exposure_us: i64,
    /// Start, end and aim error of each `camera.spikes` frame.
    spikes: Vec<(i64, i64, AimPosition)>,
    background: Vec<f64>,
    noise: Vec<f32>,
    seed: u64,
}

/// The one frame period about the time of each spike.
fn spikes(scenario: &Scenario) -> Vec<(i64, i64, AimPosition)> {
    let period_us = seconds_to_us(1.0 / scenario.fps);
    let spike = |spike: &ImageSpike| {
        let start = seconds_to_us(spike.t_s) - period_us / 2;
        let error = AimPosition {
            x_mm: spike.dx_mm,
            y_mm: spike.dy_mm,
        };
        (start, start + period_us, error)
    };
    scenario.camera.spikes.iter().map(spike).collect()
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
        // The scenario is validated, so the orientation is valid.
        let orientation = scenario.orientation.transform().unwrap_or_default();
        let numbers = if scenario.camera.ring_numbers {
            ring_numbers(target)
        } else {
            Vec::new()
        };
        let numbers_extent_px = numbers
            .iter()
            .map(|n| (libm::hypot(n.x_mm, n.y_mm) + n.height_mm) * s)
            .fold(0.0, f64::max);
        Self {
            width,
            height,
            orientation,
            upright: orientation.oriented_size(width, height),
            roll_deg: scenario.camera.roll_deg,
            numbers,
            holes: scenario.shots.holes.then_some(HoleShape {
                radius_mm: target.default_projectile_diameter_mm / 2.0,
                offset_mm: scenario.shots.hole_offset_mm,
            }),
            numbers_extent_px,
            px_per_mm: s,
            radius_px: black_mm / 2.0 * s,
            disk: Disk::new(black_mm / 2.0 * s, &ring_lines),
            paper: light.paper,
            black: light.black,
            blur_sigma: light.blur_sigma,
            flicker: (light.flicker_hz, light.flicker_amplitude),
            exposure_us: i64::from(scenario.exposure_us),
            spikes: spikes(scenario),
            background,
            noise,
            seed: scenario.seed,
        }
    }

    /// Raw image position of the target centre for an aim point: the
    /// inverse of the docs/10 §4.7 transform with no zero.
    pub fn disk_centre_px(&self, aim: &AimPosition) -> (f64, f64) {
        let (u, v) = self.upright_centre_px(aim);
        self.orientation.invert(u, v, self.width, self.height)
    }

    /// Target centre in the upright frame, with the camera roll.
    fn upright_centre_px(&self, aim: &AimPosition) -> (f64, f64) {
        let a_cam = rotate(*aim, self.roll_deg);
        let u0 = (f64::from(self.upright.0) - 1.0) / 2.0;
        let v0 = (f64::from(self.upright.1) - 1.0) / 2.0;
        (
            u0 - a_cam.x_mm * self.px_per_mm,
            v0 + a_cam.y_mm * self.px_per_mm,
        )
    }

    /// Fraction of the upright pixel at offset (du, dv) px from the target
    /// centre that a ring number covers.
    fn number_coverage(&self, du: f64, dv: f64) -> f64 {
        let s = self.px_per_mm;
        let to_target = |du: f64, dv: f64| {
            rotate(
                AimPosition {
                    x_mm: du / s,
                    y_mm: -dv / s,
                },
                -self.roll_deg,
            )
        };
        let centre = to_target(du, dv);
        let near: Vec<&RingNumber> = self
            .numbers
            .iter()
            .filter(|n| {
                let reach = n.height_mm / 2.0 + 1.5 / s;
                libm::fabs(centre.x_mm - n.x_mm) <= reach
                    && libm::fabs(centre.y_mm - n.y_mm) <= reach
            })
            .collect();
        if near.is_empty() {
            return 0.0;
        }
        let steps = GLYPH_SUPERSAMPLE;
        let mut hits = 0u32;
        for sy in 0..steps {
            for sx in 0..steps {
                let offset = |k: u32| (f64::from(k) + 0.5) / f64::from(steps) - 0.5;
                let point = to_target(du + offset(sx), dv + offset(sy));
                hits += u32::from(near.iter().any(|n| n.covers(point.x_mm, point.y_mm)));
            }
        }
        f64::from(hits) / f64::from(steps * steps)
    }

    /// The centres of the holes at `t_us` in target coordinates, nominal
    /// mm. A hole is in the target from its shot time.
    pub fn holes_at(&self, trajectory: &Trajectory, t_us: i64) -> Vec<AimPosition> {
        let Some(shape) = self.holes else {
            return Vec::new();
        };
        trajectory
            .cycles()
            .iter()
            .filter(|cycle| cycle.shot_us <= t_us)
            .map(|cycle| {
                let aim = trajectory.aim_at(cycle.shot_us);
                AimPosition {
                    x_mm: aim.x_mm + shape.offset_mm[0],
                    y_mm: aim.y_mm + shape.offset_mm[1],
                }
            })
            .collect()
    }

    /// Fraction of the upright pixel at offset (du, dv) px from the target
    /// centre that a hole covers.
    fn hole_coverage(holes: &[(f64, f64)], radius_px: f64, du: f64, dv: f64) -> f64 {
        let distance = |(x, y): &(f64, f64)| libm::hypot(du - x, dv - y);
        let nearest = holes.iter().map(distance).fold(f64::INFINITY, f64::min);
        // A linear edge of one pixel is sufficient under the optical blur.
        (radius_px - nearest + 0.5).clamp(0.0, 1.0)
    }

    /// Radius of the black disk, px.
    pub fn radius_px(&self) -> f64 {
        self.radius_px
    }

    /// Renders the frame whose exposure is centred on `t_mid_us`. Frame
    /// `index` selects the noise pattern, so the same index and time
    /// always give the same bytes.
    pub fn render(&self, trajectory: &Trajectory, t_mid_us: i64, index: u64) -> Vec<u8> {
        let mut out = Vec::new();
        self.render_into(
            trajectory,
            t_mid_us,
            index,
            &mut RenderScratch::default(),
            &mut out,
        );
        out
    }

    /// [`Self::render`] into `out` (cleared first), with buffers that the
    /// caller keeps between frames. The bytes are the same as the bytes of
    /// [`Self::render`].
    pub fn render_into(
        &self,
        trajectory: &Trajectory,
        t_mid_us: i64,
        index: u64,
        scratch: &mut RenderScratch,
        out: &mut Vec<u8>,
    ) {
        let half = self.exposure_us / 2;
        let spike = self
            .spikes
            .iter()
            .find(|(start, end, _)| (*start..*end).contains(&t_mid_us))
            .map_or((0.0, 0.0), |(_, _, error)| (error.x_mm, error.y_mm));
        let centre_at = |t_us: i64| {
            let aim = trajectory.aim_at(t_us);
            self.upright_centre_px(&AimPosition {
                x_mm: aim.x_mm + spike.0,
                y_mm: aim.y_mm + spike.1,
            })
        };
        let start = centre_at(t_mid_us - half);
        let end = centre_at(t_mid_us + half);
        let travel = libm::hypot(end.0 - start.0, end.1 - start.1);
        let steps = (libm::ceil(travel / BLUR_STEP_PX) as usize).clamp(1, MAX_BLUR_STEPS);
        let centres: Vec<(f64, f64)> = if steps == 1 {
            vec![centre_at(t_mid_us)]
        } else {
            (0..steps)
                .map(|k| {
                    let offset = (k as f64 + 0.5) / steps as f64 - 0.5;
                    let t = t_mid_us + libm::round(offset * self.exposure_us as f64) as i64;
                    centre_at(t)
                })
                .collect()
        };
        let holes = self.holes_at(trajectory, t_mid_us);
        let (flicker_hz, amplitude) = self.flicker;
        let gain = (flicker_hz > 0.0 && amplitude != 0.0).then(|| {
            // The light level at mid-exposure scales the whole image.
            let phase = 2.0 * core::f64::consts::PI * flicker_hz * t_mid_us as f64 / 1e6;
            1.0 + amplitude * libm::sin(phase)
        });
        let light = Light {
            gain,
            noise_offset: (mix64(self.seed ^ mix64(index)) as usize) & (NOISE_LEN - 1),
        };
        self.draw_background(&light, out);
        self.draw_disk(out, &light, &centres, &holes, scratch);
    }

    /// Draws the frame without the disk into `out` (cleared first).
    fn draw_background(&self, light: &Light, out: &mut Vec<u8>) {
        let (w, h) = (self.width as usize, self.height as usize);
        let row: Vec<f64> = self.background.iter().map(|v| light.scale(*v)).collect();
        out.clear();
        out.reserve(w * h);
        if self.noise.is_empty() {
            let row: Vec<u8> = row.iter().map(|value| quantise(*value)).collect();
            for _ in 0..h {
                out.extend_from_slice(&row);
            }
            return;
        }
        out.resize(w * h, 0);
        let mut start = light.noise_offset;
        for out in out.chunks_exact_mut(w) {
            // The noise table is a ring: a row can have two parts.
            let (mut out, mut row) = (out, row.as_slice());
            while !out.is_empty() {
                let noise = &self.noise[start..];
                let part = out.len().min(noise.len());
                let (first, rest) = out.split_at_mut(part);
                for ((pixel, value), noise) in first.iter_mut().zip(row).zip(noise) {
                    *pixel = quantise(*value + f64::from(*noise));
                }
                (out, row) = (rest, &row[part..]);
                start = (start + part) & (NOISE_LEN - 1);
            }
        }
    }

    /// Draws the motion-blurred, optically blurred disk coverage into the
    /// bounding box of the disk and the numbers. `centres` are upright
    /// positions; each upright pixel goes to its raw pixel.
    fn draw_disk(
        &self,
        out: &mut [u8],
        light: &Light,
        centres: &[(f64, f64)],
        holes: &[AimPosition],
        scratch: &mut RenderScratch,
    ) {
        let hole_px = self.holes.map_or(0.0, |shape| shape.radius_mm) * self.px_per_mm;
        // Hole centres as upright offsets from the target centre, px.
        let holes: Vec<(f64, f64)> = holes
            .iter()
            .map(|hole| {
                let turned = rotate(*hole, self.roll_deg);
                (turned.x_mm * self.px_per_mm, -turned.y_mm * self.px_per_mm)
            })
            .collect();
        let holes_extent_px = holes
            .iter()
            .map(|(x, y)| libm::hypot(*x, *y) + hole_px)
            .fold(0.0, f64::max);
        let (w, h) = (i64::from(self.upright.0), i64::from(self.upright.1));
        let margin = self
            .radius_px
            .max(self.numbers_extent_px)
            .max(holes_extent_px)
            + libm::ceil(3.0 * self.blur_sigma)
            + 2.0;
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
        let mut patch = core::mem::take(&mut scratch.patch);
        patch.clear();
        patch.resize(pw * ph, 0.0);
        for &(u, v) in centres {
            self.disk.add_coverage(
                (x0, y0),
                pw,
                (u, v),
                &mut scratch.disk,
                &mut patch,
                |y, row| self.draw_marks(row, x0, y, (u, v), &holes, hole_px),
            );
        }
        let share = 1.0 / centres.len() as f64;
        patch.iter_mut().for_each(|dark| *dark *= share);
        if self.blur_sigma > 0.0 {
            gaussian_blur_into(
                &patch,
                pw,
                ph,
                self.blur_sigma,
                &mut scratch.blur_tmp,
                &mut scratch.blurred,
            );
            core::mem::swap(&mut patch, &mut scratch.blurred);
        }
        let contrast = self.black - self.paper;
        let stride = self.width as usize;
        for (row, y) in patch.chunks_exact(pw).zip(y0..y1) {
            for (dark, x) in row.iter().zip(x0..x1) {
                // Quarter turns and mirrors map pixel centres to pixel centres.
                let (u, v) = self
                    .orientation
                    .invert(x as f64, y as f64, self.width, self.height);
                let (u, v) = (u as usize, v as usize);
                let index = v * stride + u;
                let value = light.scale(self.background[u] + contrast * dark);
                let noise = self
                    .noise
                    .get((light.noise_offset + index) & (NOISE_LEN - 1))
                    .map_or(0.0, |noise| f64::from(*noise));
                out[index] = quantise(value + noise);
            }
        }
        scratch.patch = patch;
    }

    /// Draws the ring numbers and the holes into one row of the coverage of
    /// the disk with the centre (u, v). `holes` are offsets from the centre.
    fn draw_marks(
        &self,
        row: &mut [f64],
        x0: i64,
        y: i64,
        (u, v): (f64, f64),
        holes: &[(f64, f64)],
        hole_px: f64,
    ) {
        let dv = y as f64 - v;
        // A number has the opposite colour of its background.
        if !self.numbers.is_empty() {
            for (dark, x) in row.iter_mut().zip(x0..) {
                let glyph = self.number_coverage(x as f64 - u, dv);
                *dark = *dark * (1.0 - glyph) + (1.0 - *dark) * glyph;
            }
        }
        // A hole is light in the black and dark on the paper. Only the
        // pixels near a hole change.
        let reach = hole_px + 1.0;
        if !holes.iter().any(|(_, hv)| libm::fabs(dv - hv) <= reach) {
            return;
        }
        for (dark, x) in row.iter_mut().zip(x0..) {
            let du = x as f64 - u;
            let is_near = |(hu, hv): &(f64, f64)| {
                libm::fabs(du - hu) <= reach && libm::fabs(dv - hv) <= reach
            };
            if holes.iter().any(is_near) {
                let hole = Self::hole_coverage(holes, hole_px, du, dv);
                let inside = libm::hypot(du, dv) <= self.radius_px;
                *dark = *dark * (1.0 - hole) + if inside { 0.0 } else { hole };
            }
        }
    }
}

/// The light and the noise of one frame.
struct Light {
    /// The light level of a flickering lamp (FR-PAR-011).
    gain: Option<f64>,
    /// The place of the first pixel in the noise table.
    noise_offset: usize,
}

impl Light {
    fn scale(&self, value: f64) -> f64 {
        self.gain.map_or(value, |gain| value * gain)
    }
}

/// The nearest grey level, as `libm::round(value).clamp(0.0, 255.0)`. This
/// form has no branch and no overflow check, so the compiler can use vector
/// instructions, also in the dev profile.
#[inline(always)]
fn quantise(value: f64) -> u8 {
    let value = value.clamp(0.0, 255.0);
    let whole = value as i32;
    whole.wrapping_add(i32::from(value - f64::from(whole) >= 0.5)) as u8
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_sim_001_the_fast_rounding_gives_the_level_of_libm_round() {
        let expected = |value: f64| libm::round(value).clamp(0.0, 255.0) as u8;
        for level in -3..=258 {
            let half = f64::from(level) + 0.5;
            for value in [f64::from(level), half, half.next_down(), half.next_up()] {
                assert_eq!(quantise(value), expected(value), "{value:e}");
            }
        }
        for value in [-0.0, 1e300, -1e300, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(quantise(value), expected(value), "{value:e}");
        }
    }
}
