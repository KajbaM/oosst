//! Deterministic synthetic target images (docs/19 §2.3, docs/08 §10).
//!
//! Renders the black aiming disk with 16×16 supersampled anti-aliasing,
//! optional white ring lines and pellet holes, a horizontal illumination
//! gradient, Gaussian blur and seeded Gaussian noise. Used by detector
//! accuracy tests and, later, by the simulator camera (FR-SIM).
//! The same parameters always give the same bytes (A15).

use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};

/// Supersampling factor per axis (docs/19 §2.3).
pub(crate) const SUPERSAMPLE: u32 = 16;

/// Pixels farther than this from every edge need no supersampling, px.
pub(crate) const EDGE_MARGIN_PX: f64 = 1.0;

/// A white annulus drawn inside the black disk, centred on the disk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingLine {
    pub radius_px: f64,
    pub width_px: f64,
}

/// A white disk (pellet hole), offset from the disk centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub du_px: f64,
    pub dv_px: f64,
    pub radius_px: f64,
}

/// Everything that defines one synthetic frame; part of each test case.
#[derive(Clone, Debug, PartialEq)]
pub struct SynthParams {
    pub width: u32,
    pub height: u32,
    /// Disk centre in raw image coordinates (docs/10 §2): the centre of
    /// pixel (x, y) is (x, y), so the pixel covers [x−½, x+½) × [y−½, y+½).
    pub u: f64,
    pub v: f64,
    pub r: f64,
    pub paper: f64,
    pub black: f64,
    pub ring_lines: Vec<RingLine>,
    pub holes: Vec<Hole>,
    /// Extra disks (impostors, numbers, shadows) as (u, v, r) at `black`.
    pub extra_disks: Vec<(f64, f64, f64)>,
    /// Grey levels added from the left edge (−g/2) to the right edge (+g/2).
    pub gradient: f64,
    pub blur_sigma: f64,
    pub noise_sigma: f64,
    pub seed: u64,
}

impl Default for SynthParams {
    /// The docs/08 §10 base case: r = 50 px disk centred in 640×480,
    /// paper 200, black 25, blur σ = 1 px, noise σ = 4 levels.
    fn default() -> Self {
        Self {
            width: 640,
            height: 480,
            u: 320.0,
            v: 240.0,
            r: 50.0,
            paper: 200.0,
            black: 25.0,
            ring_lines: Vec::new(),
            holes: Vec::new(),
            extra_disks: Vec::new(),
            gradient: 0.0,
            blur_sigma: 1.0,
            noise_sigma: 4.0,
            seed: 1,
        }
    }
}

impl SynthParams {
    /// True if the point is dark (inside the disk and not inside a white
    /// feature), in continuous pixel coordinates.
    fn is_black(&self, x: f64, y: f64) -> bool {
        let (dx, dy) = (x - self.u, y - self.v);
        let d2 = dx * dx + dy * dy;
        if d2 <= self.r * self.r {
            let d = libm::sqrt(d2);
            let on_line = self
                .ring_lines
                .iter()
                .any(|line| (d - line.radius_px).abs() <= line.width_px * 0.5);
            let in_hole = self.holes.iter().any(|hole| {
                let (hx, hy) = (dx - hole.du_px, dy - hole.dv_px);
                hx * hx + hy * hy <= hole.radius_px * hole.radius_px
            });
            return !on_line && !in_hole;
        }
        self.extra_disks.iter().any(|&(u, v, r)| {
            let (ex, ey) = (x - u, y - v);
            ex * ex + ey * ey <= r * r
        })
    }

    /// Distance from (x, y) to the nearest boundary of any shape; pixels
    /// farther than one pixel from every boundary need no supersampling.
    fn near_edge(&self, x: f64, y: f64) -> bool {
        const MARGIN: f64 = EDGE_MARGIN_PX;
        let dist = |cx: f64, cy: f64| libm::sqrt((x - cx) * (x - cx) + (y - cy) * (y - cy));
        let d = dist(self.u, self.v);
        (d - self.r).abs() <= MARGIN
            || self
                .ring_lines
                .iter()
                .any(|l| (d - l.radius_px).abs() <= l.width_px * 0.5 + MARGIN)
            || self
                .holes
                .iter()
                .any(|h| (dist(self.u + h.du_px, self.v + h.dv_px) - h.radius_px).abs() <= MARGIN)
            || self
                .extra_disks
                .iter()
                .any(|&(u, v, r)| (dist(u, v) - r).abs() <= MARGIN)
    }

    /// Fraction of the pixel (px, py) that is black, in [0, 1].
    pub(crate) fn coverage(&self, px: u32, py: u32) -> f64 {
        let (cx, cy) = (f64::from(px), f64::from(py));
        if !self.near_edge(cx, cy) {
            return if self.is_black(cx, cy) { 1.0 } else { 0.0 };
        }
        let step = 1.0 / f64::from(SUPERSAMPLE);
        let mut hits = 0u32;
        for sy in 0..SUPERSAMPLE {
            for sx in 0..SUPERSAMPLE {
                let x = f64::from(px) - 0.5 + (f64::from(sx) + 0.5) * step;
                let y = f64::from(py) - 0.5 + (f64::from(sy) + 0.5) * step;
                hits += u32::from(self.is_black(x, y));
            }
        }
        f64::from(hits) / f64::from(SUPERSAMPLE * SUPERSAMPLE)
    }
}

/// Renders the frame as a packed 8-bit luma plane.
pub fn render(params: &SynthParams) -> Vec<u8> {
    let (w, h) = (params.width as usize, params.height as usize);
    let mut plane = vec![0.0f64; w * h];
    for y in 0..h {
        for x in 0..w {
            let black = params.coverage(x as u32, y as u32);
            let tilt = if w > 1 {
                params.gradient * (x as f64 / (w - 1) as f64 - 0.5)
            } else {
                0.0
            };
            plane[y * w + x] = params.paper + (params.black - params.paper) * black + tilt;
        }
    }
    if params.blur_sigma > 0.0 {
        plane = gaussian_blur(&plane, w, h, params.blur_sigma);
    }
    let mut rng = ChaCha8Rng::seed_from_u64(params.seed);
    plane
        .into_iter()
        .map(|value| {
            let noisy = if params.noise_sigma > 0.0 {
                value + params.noise_sigma * standard_normal(&mut rng)
            } else {
                value
            };
            noisy.round().clamp(0.0, 255.0) as u8
        })
        .collect()
}

/// Separable Gaussian blur with edge clamping; kernel radius ⌈3σ⌉.
pub(crate) fn gaussian_blur(plane: &[f64], w: usize, h: usize, sigma: f64) -> Vec<f64> {
    let (mut tmp, mut out) = (Vec::new(), Vec::new());
    gaussian_blur_into(plane, w, h, sigma, &mut tmp, &mut out);
    out
}

/// [`gaussian_blur`] into `out`, with `tmp` for the horizontal pass. The
/// simulator camera reuses both buffers between frames (NFR-REL-002).
pub(crate) fn gaussian_blur_into(
    plane: &[f64],
    w: usize,
    h: usize,
    sigma: f64,
    tmp: &mut Vec<f64>,
    out: &mut Vec<f64>,
) {
    let radius = libm::ceil(3.0 * sigma) as isize;
    let kernel: Vec<f64> = (-radius..=radius)
        .map(|i| libm::exp(-((i * i) as f64) / (2.0 * sigma * sigma)))
        .collect();
    let norm: f64 = kernel.iter().sum();
    let kernel: Vec<f64> = kernel.into_iter().map(|k| k / norm).collect();
    out.clear();
    out.resize(w * h, 0.0);
    tmp.clear();
    if w == 0 || h == 0 {
        return;
    }
    // Each pass adds one kernel weight to a complete row, so the compiler can
    // use vector instructions. The order of the additions for one pixel is
    // the order of the kernel: the result does not depend on the layout.
    let add_row = |out: &mut [f64], weight: f64, row: &[f64]| {
        for (sum, value) in out.iter_mut().zip(row) {
            *sum += weight * value;
        }
    };
    // The horizontal pass, and after it one input row with repeated edges.
    let padding = kernel.len() / 2;
    tmp.resize(w * h + w + 2 * padding, 0.0);
    let (tmp, padded) = tmp.split_at_mut(w * h);
    for (row, out) in plane.chunks_exact(w).zip(tmp.chunks_exact_mut(w)) {
        padded[..padding].fill(row[0]);
        padded[padding..padding + w].copy_from_slice(row);
        padded[padding + w..].fill(row[w - 1]);
        for (k, weight) in kernel.iter().enumerate() {
            add_row(out, *weight, &padded[k..k + w]);
        }
    }
    for (y, out) in out.chunks_exact_mut(w).enumerate() {
        for (k, weight) in kernel.iter().enumerate() {
            let y = (y + k).saturating_sub(padding).min(h - 1);
            add_row(out, *weight, &tmp[y * w..(y + 1) * w]);
        }
    }
}

/// One N(0, 1) draw (Box–Muller, using libm for determinism).
pub fn standard_normal(rng: &mut ChaCha8Rng) -> f64 {
    // 53 random bits → (0, 1]; never 0 so the log is finite.
    let uniform =
        |rng: &mut ChaCha8Rng| ((rng.next_u64() >> 11) as f64 + 1.0) / (1u64 << 53) as f64;
    let (u1, u2) = (uniform(rng), uniform(rng));
    libm::sqrt(-2.0 * libm::log(u1)) * libm::cos(2.0 * core::f64::consts::PI * u2)
}

/// A seeded generator for test cases that need random sub-pixel centres.
pub fn rng(seed: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(seed)
}

/// A uniform draw in [lo, hi).
pub fn uniform(rng: &mut ChaCha8Rng, lo: f64, hi: f64) -> f64 {
    lo + (hi - lo) * ((rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> SynthParams {
        SynthParams {
            width: 64,
            height: 48,
            u: 32.3,
            v: 24.7,
            r: 12.0,
            ..SynthParams::default()
        }
    }

    #[test]
    fn fr_det_001_rendering_is_deterministic() {
        assert_eq!(render(&small()), render(&small()));
        let other = SynthParams { seed: 2, ..small() };
        assert_ne!(render(&small()), render(&other));
    }

    #[test]
    fn fr_det_001_noise_free_disk_has_exact_area_and_centroid() {
        let params = SynthParams {
            blur_sigma: 0.0,
            noise_sigma: 0.0,
            paper: 255.0,
            black: 0.0,
            ..small()
        };
        let image = render(&params);
        // Darkness-weighted moments recover area and centre to sub-pixel
        // precision thanks to supersampling.
        let (mut m0, mut mx, mut my) = (0.0, 0.0, 0.0);
        for (i, &level) in image.iter().enumerate() {
            let weight = (255.0 - f64::from(level)) / 255.0;
            let (x, y) = ((i % 64) as f64, (i / 64) as f64);
            m0 += weight;
            mx += weight * x;
            my += weight * y;
        }
        let area = core::f64::consts::PI * 144.0;
        assert!((m0 - area).abs() / area < 0.005, "area {m0} vs {area}");
        assert!((mx / m0 - 32.3).abs() < 0.01 && (my / m0 - 24.7).abs() < 0.01);
    }

    #[test]
    fn fr_det_001_features_gradient_and_noise_statistics() {
        let flat = SynthParams {
            r: 0.0,
            blur_sigma: 0.0,
            noise_sigma: 4.0,
            width: 200,
            height: 200,
            ..SynthParams::default()
        };
        let image = render(&flat);
        let n = image.len() as f64;
        let mean = image.iter().map(|&p| f64::from(p)).sum::<f64>() / n;
        let var = image
            .iter()
            .map(|&p| (f64::from(p) - mean) * (f64::from(p) - mean))
            .sum::<f64>()
            / n;
        assert!((mean - 200.0).abs() < 0.1, "mean {mean}");
        assert!(
            (libm::sqrt(var) - 4.0).abs() < 0.1,
            "sd {}",
            libm::sqrt(var)
        );
        let tilted = render(&SynthParams {
            gradient: 40.0,
            noise_sigma: 0.0,
            ..flat.clone()
        });
        assert_eq!((tilted[0], tilted[199]), (180, 220));
        let featured = SynthParams {
            blur_sigma: 0.0,
            noise_sigma: 0.0,
            ring_lines: vec![RingLine {
                radius_px: 6.0,
                width_px: 2.0,
            }],
            holes: vec![Hole {
                du_px: 0.0,
                dv_px: 0.0,
                radius_px: 2.0,
            }],
            ..small()
        };
        let image = render(&featured);
        let at = |x: usize, y: usize| image[y * 64 + x];
        assert_eq!(at(32, 24), 200); // hole at the centre
        assert_eq!(at(32 + 3, 24), 25); // black between hole and line
        assert!(at(32 + 6, 24) > 150); // on the white ring line
        assert_eq!(at(2, 2), 200); // paper
    }
}
