//! D3 — gradient Hough circle for acquisition and validation (FR-DET-003,
//! docs/08 §4.3).
//!
//! Runs on the ROI box-downscaled by `downscale` (docs/08 §3
//! `tracking.acquire_downscale`). Edge pixels (Sobel magnitude ≥
//! `d3.min_gradient`, in grey levels per pixel of the downscaled image,
//! docs/21 A-DET-3) vote along their gradient towards the darker side for
//! every radius in range. The 3×3-smoothed accumulator gives up to
//! `d3.max_peaks` centre peaks; for each, a radius histogram of the edge
//! pixels that face away from the centre picks r, a dark-interior check
//! validates it and a magnitude-weighted circle fit of the supporting edge
//! pixels refines it. Coordinates are raw image coordinates (docs/10 §2):
//! the centre of pixel (x, y) is (x, y). A downscaled pixel i covers full
//! pixels x0 + i·f … x0 + i·f + f − 1, so its centre maps to
//! x0 + i·f + (f − 1)/2.

use super::circle::{self, compare_distance, Circle};
use super::types::{Candidate, Detector, Hints, LumaFrame, Method, Quality, Roi};
use crate::settings::{pct_of_width, D3Settings, RadiusLimits, Settings};

/// Radius range around `r_expected` when the scale is known (the same
/// ±25 % as D1's automatic range, docs/08 §4.1 step 6).
const EXPECTED_RADIUS_TOLERANCE: f64 = 0.25;
/// Angular bins of the radius-support histogram (5°).
const ANGLE_BINS: usize = 72;
/// An edge pixel supports a circle if its gradient is within this angle
/// (cosine) of the outward radial direction.
const RADIAL_COS: f64 = 0.866;
/// Minimum angular support (fraction of 360°) of a radius (docs/21 A-DET-3).
const MIN_SUPPORT: f64 = 0.3;
/// A larger concentric radius whose score is within this ratio of the best
/// one wins: the outer boundary of the dark disk, not an inner ring line.
const OUTER_PREFERENCE: f64 = 0.9;
/// Radius candidates evaluated per centre peak.
const RADII_PER_PEAK: usize = 3;
/// Interior disk and paper annulus of the dark-interior check (§4.3).
const INTERIOR_FRAC: f64 = 0.9;
const ANNULUS_FRAC: (f64, f64) = (1.1, 1.4);
/// Minimum pixels in either region of the contrast check.
const MIN_REGION_PIXELS: usize = 8;
/// Contrast that earns the full confidence factor (as D1, §4.1 step 9).
const CONTRAST_FULL_SCALE: f64 = 60.0;
/// Supporting edge pixels within this distance (downscaled px) of r refine
/// the circle.
const REFINE_BAND: f64 = 1.5;
/// The refinement may move the histogram circle by at most this
/// (downscaled px); otherwise it is ignored.
const REFINE_MAX_SHIFT: f64 = 2.0;
/// Refinement rounds (each re-selects the band around the last circle).
const REFINE_ROUNDS: usize = 3;
/// The distance, downscaled px, past the largest radius at which an edge
/// pixel can have an effect on one centre peak: the half bin of the radius,
/// the moves of the centre and of the radius in the refinement, and its
/// band (rounded up).
const NEAR_MARGIN: f64 =
    1.0 + REFINE_MAX_SHIFT * (1 + REFINE_ROUNDS) as f64 + 2.0 * REFINE_BAND + 1.0;
/// Candidates whose centres are closer than this fraction of r merge.
const DUPLICATE_FRAC: f64 = 0.5;
/// Smallest radius D3 searches, in downscaled pixels.
const MIN_RADIUS_DS: f64 = 3.0;

/// D3 gradient Hough detector (FR-DET-003, docs/08 §4.3). Needs no hints;
/// uses `r_expected` to narrow the radius range when known.
#[derive(Clone, Debug, PartialEq)]
pub struct D3 {
    settings: D3Settings,
    r_min_pct: f64,
    r_max_pct: f64,
    downscale: u32,
    /// The user set the radius limits (FR-DET-017), so a known scale does
    /// not change them.
    manual_limits: bool,
}

impl D3 {
    /// `r_min_pct`/`r_max_pct` (% of the frame width) bound the search
    /// without a known scale; `downscale` is 1, 2 or 4 (docs/08 §3).
    pub fn new(settings: D3Settings, r_min_pct: f64, r_max_pct: f64, downscale: u32) -> Self {
        Self {
            settings,
            r_min_pct,
            r_max_pct,
            downscale: downscale.clamp(1, 4),
            manual_limits: false,
        }
    }

    /// D3 configured from `d3.*`, the `d1.r_min_pct`/`r_max_pct` radius
    /// limits and `tracking.acquire_downscale` (docs/08 §11, docs/21
    /// A-DET-3, FR-DET-001).
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            manual_limits: settings.d1.radius_limits == RadiusLimits::Manual,
            ..Self::new(
                settings.d3.clone(),
                settings.d1.r_min_pct,
                settings.d1.r_max_pct,
                settings.tracking.acquire_downscale,
            )
        }
    }

    fn radius_range(&self, hints: &Hints, f: f64, image: &Image, width: u32) -> Option<(f64, f64)> {
        let (lo, hi) = match hints.r_expected.filter(|r| *r > 0.0 && !self.manual_limits) {
            Some(r) => (
                r * (1.0 - EXPECTED_RADIUS_TOLERANCE),
                r * (1.0 + EXPECTED_RADIUS_TOLERANCE),
            ),
            None => (
                pct_of_width(self.r_min_pct, width),
                pct_of_width(self.r_max_pct, width),
            ),
        };
        let lo = (lo / f).max(MIN_RADIUS_DS);
        let hi = (hi / f).min(image.w.max(image.h) as f64);
        (lo <= hi).then_some((lo, hi))
    }
}

impl Detector for D3 {
    fn method(&self) -> Method {
        Method::D3
    }

    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate> {
        let f = self.downscale;
        let Some(image) = Image::downscale(frame, roi, f) else {
            return Vec::new();
        };
        let ff = f64::from(f);
        let Some((r_lo, r_hi)) = self.radius_range(hints, ff, &image, frame.width) else {
            return Vec::new();
        };
        let edges = image.edges(self.settings.min_gradient);
        if edges.is_empty() {
            return Vec::new();
        }
        let accumulator = vote(&image, &edges, r_lo, r_hi);
        let peaks = peaks(&accumulator, &image, self.settings.max_peaks as usize, r_lo);
        let mut found: Vec<Candidate> = Vec::new();
        for peak in peaks {
            let Some((circle, support, contrast)) = self.evaluate(&image, &edges, peak, r_lo, r_hi)
            else {
                continue;
            };
            let offset = (ff - 1.0) * 0.5;
            let full = Circle {
                u: f64::from(roi.x0) + circle.u * ff + offset,
                v: f64::from(roi.y0) + circle.v * ff + offset,
                r: circle.r * ff,
            };
            let duplicate = found.iter().any(|c| {
                libm::hypot(c.u - full.u, c.v - full.v) < DUPLICATE_FRAC * c.r.min(full.r)
            });
            if duplicate {
                continue;
            }
            found.push(Candidate {
                u: full.u,
                v: full.v,
                r: full.r,
                confidence: support * (contrast / CONTRAST_FULL_SCALE).clamp(0.0, 1.0),
                method: Method::D3,
                quality: Quality {
                    coverage: Some(support),
                    contrast: Some(contrast),
                    // The ROI covers [x0 − ½, x1 − ½) × [y0 − ½, y1 − ½).
                    border_touch: full.u - full.r < f64::from(roi.x0) - 0.5
                        || full.v - full.r < f64::from(roi.y0) - 0.5
                        || full.u + full.r > f64::from(roi.x1) - 0.5
                        || full.v + full.r > f64::from(roi.y1) - 0.5,
                    ..Quality::default()
                },
            });
        }
        found.sort_by(|a, b| b.confidence.total_cmp(&a.confidence));
        found
    }
}

impl D3 {
    /// Radius histogram, dark-interior validation and refinement for one
    /// centre peak. Returns the circle (downscaled coordinates), its
    /// angular support and its contrast.
    fn evaluate(
        &self,
        image: &Image,
        edges: &[Edge],
        centre: (f64, f64),
        r_lo: f64,
        r_hi: f64,
    ) -> Option<(Circle, f64, f64)> {
        let first = libm::floor(r_lo) as usize;
        let bins = libm::ceil(r_hi) as usize + 2 - first;
        // Per radius bin: a bitmask of supported 5° angular bins and the
        // summed gradient magnitude.
        let mut hits = vec![[0u64; 2]; bins];
        let mut mass = vec![0.0f64; bins];
        let edges = near(edges, centre, r_hi + NEAR_MARGIN);
        for e in &edges {
            let (dx, dy) = (e.x - centre.0, e.y - centre.1);
            if faces_inward(e, dx, dy) || compare_distance(dx, dy, r_hi + 1.5).is_gt() {
                continue;
            }
            let d = libm::hypot(dx, dy);
            if d < r_lo - 1.5 || d > r_hi + 1.5 || d <= 0.0 {
                continue;
            }
            if (dx * e.ux + dy * e.uy) / d < RADIAL_COS {
                continue;
            }
            let Some(bin) = (libm::round(d) as usize).checked_sub(first) else {
                continue;
            };
            if bin >= bins {
                continue;
            }
            let turn = (libm::atan2(dy, dx) / core::f64::consts::TAU).rem_euclid(1.0);
            let a = ((turn * ANGLE_BINS as f64) as usize).min(ANGLE_BINS - 1);
            hits[bin][a / 64] |= 1u64 << (a % 64);
            mass[bin] += e.magnitude;
        }
        let support = |b: usize| {
            let mut mask = [0u64; 2];
            for row in &hits[b.saturating_sub(1)..(b + 2).min(bins)] {
                mask[0] |= row[0];
                mask[1] |= row[1];
            }
            f64::from(mask[0].count_ones() + mask[1].count_ones()) / ANGLE_BINS as f64
        };
        // Radius candidates: local maxima of the 3-bin edge mass.
        let smoothed: Vec<f64> = (0..bins)
            .map(|b| mass[b.saturating_sub(1)..(b + 2).min(bins)].iter().sum())
            .collect();
        let mut radii: Vec<(usize, f64)> = (0..bins)
            .filter(|&b| {
                let m = smoothed[b];
                let r = (b + first) as f64;
                m > 0.0
                    && r >= r_lo - 0.5
                    && r <= r_hi + 0.5
                    && (b == 0 || m >= smoothed[b - 1])
                    && (b + 1 == bins || m > smoothed[b + 1])
            })
            .map(|b| (b, support(b)))
            .filter(|&(_, s)| s >= MIN_SUPPORT)
            .collect();
        radii.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then(smoothed[b.0].total_cmp(&smoothed[a.0]))
        });
        radii.truncate(RADII_PER_PEAK);
        let min_contrast = f64::from(self.settings.min_contrast);
        let mut scored: Vec<(Circle, f64, f64, f64)> = Vec::new();
        for (b, s) in radii {
            let rough = Circle {
                u: centre.0,
                v: centre.1,
                r: (b + first) as f64,
            };
            let mut refined = rough;
            for _ in 0..REFINE_ROUNDS {
                match refine(&edges, refined) {
                    Some(next)
                        if libm::hypot(next.u - rough.u, next.v - rough.v) <= REFINE_MAX_SHIFT =>
                    {
                        refined = next;
                    }
                    _ => break,
                }
            }
            let Some(contrast) = image.contrast(&refined) else {
                continue;
            };
            if contrast < min_contrast {
                continue;
            }
            let score = s * (contrast / CONTRAST_FULL_SCALE).clamp(0.0, 1.0);
            scored.push((refined, s, contrast, score));
        }
        let best = scored.iter().map(|c| c.3).fold(0.0, f64::max);
        scored
            .into_iter()
            .filter(|c| c.3 >= OUTER_PREFERENCE * best)
            .max_by(|a, b| a.0.r.total_cmp(&b.0.r))
            .map(|(c, s, contrast, _)| (c, s, contrast))
    }
}

/// The edge pixels at most `reach` from a centre, in their order.
fn near(edges: &[Edge], centre: (f64, f64), reach: f64) -> Vec<Edge> {
    let limit = reach * reach;
    edges
        .iter()
        .filter(|e| {
            let (dx, dy) = (e.x - centre.0, e.y - centre.1);
            dx * dx + dy * dy <= limit
        })
        .copied()
        .collect()
}

/// True when the gradient of the edge pixel at (dx, dy) from a centre points
/// towards the centre. Such a pixel is not an outer edge ([`RADIAL_COS`]).
/// This test is much faster than the distance.
#[inline]
fn faces_inward(e: &Edge, dx: f64, dy: f64) -> bool {
    dx * e.ux + dy * e.uy < 0.0
}

/// Magnitude-weighted circle fit of the edge pixels near `rough` that face
/// away from its centre.
fn refine(edges: &[Edge], rough: Circle) -> Option<Circle> {
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for e in edges {
        let (dx, dy) = (e.x - rough.u, e.y - rough.v);
        if faces_inward(e, dx, dy) || compare_distance(dx, dy, rough.r + 2.0 * REFINE_BAND).is_gt()
        {
            continue;
        }
        let d = libm::hypot(dx, dy);
        if d > 0.0
            && (d - rough.r).abs() <= REFINE_BAND
            && (dx * e.ux + dy * e.uy) / d >= RADIAL_COS
        {
            points.push((e.x, e.y));
            weights.push(e.magnitude);
        }
    }
    let fit = circle::taubin(&points, Some(&weights))?;
    ((fit.r - rough.r).abs() <= REFINE_MAX_SHIFT).then_some(fit)
}

/// An edge pixel: centre position (downscaled px), unit gradient towards
/// the brighter side and magnitude.
#[derive(Clone, Copy)]
struct Edge {
    x: f64,
    y: f64,
    ux: f64,
    uy: f64,
    magnitude: f64,
}

/// Cells of a row that a scan skips together when all are below the limit.
const BLOCK: usize = 16;

/// Adds one frame row to a row of block sums, `F` pixels for each block.
pub(super) fn add_row<const F: usize>(line: &[u8], out: &mut [u16]) {
    for (slot, block) in out.iter_mut().zip(line.as_chunks::<F>().0) {
        *slot += block.iter().map(|&p| u16::from(p)).sum::<u16>();
    }
}

/// The ROI box-downscaled by `f`, as block sums.
struct Image {
    w: usize,
    h: usize,
    f: u32,
    sums: Vec<u16>,
}

impl Image {
    fn downscale(frame: &LumaFrame<'_>, roi: &Roi, f: u32) -> Option<Self> {
        let x0 = roi.x0.min(frame.width);
        let y0 = roi.y0.min(frame.height);
        let x1 = roi.x1.min(frame.width);
        let y1 = roi.y1.min(frame.height);
        let w = (x1.saturating_sub(x0) / f) as usize;
        let h = (y1.saturating_sub(y0) / f) as usize;
        if w < 8 || h < 8 {
            return None;
        }
        let mut sums = vec![0u16; w * h];
        let stride = frame.stride as usize;
        let fu = f as usize;
        // A fixed block width, so the compiler makes vector code.
        let add_row = match f {
            1 => add_row::<1>,
            2 => add_row::<2>,
            3 => add_row::<3>,
            _ => add_row::<4>,
        };
        for y in 0..h * fu {
            let row = (y0 as usize + y) * stride + x0 as usize;
            let line = &frame.data[row..row + w * fu];
            add_row(line, &mut sums[(y / fu) * w..(y / fu + 1) * w]);
        }
        Some(Self { w, h, f, sums })
    }

    /// The mean grey level of the downscaled pixel (x, y).
    #[inline]
    fn level(&self, x: usize, y: usize) -> u8 {
        let n = (self.f * self.f) as u16;
        ((self.sums[y * self.w + x] + n / 2) / n).min(255) as u8
    }

    /// Edge pixels with normalised Sobel magnitude ≥ `min_gradient`.
    fn edges(&self, min_gradient: f64) -> Vec<Edge> {
        let (w, h) = (self.w, self.h);
        // Sobel on block sums: divide by 8 (kernel) and f² (sum → mean).
        let norm = 8.0 * f64::from(self.f * self.f);
        let threshold = min_gradient * norm;
        // A block sum is at most 16 · 255, so |g| ≤ 16 320 and g² + g² fits
        // an `i32`. No pixel reaches a limit above `i32::MAX`.
        let limit = ((threshold * threshold) as i64).clamp(1, i64::from(i32::MAX)) as i32;
        let n = w - 2;
        let mut squared = vec![0i32; n];
        let mut edges = Vec::new();
        for y in 1..h - 1 {
            let row = |y: usize| {
                let row = &self.sums[y * w..(y + 1) * w];
                (&row[..n], &row[1..=n], &row[2..n + 2])
            };
            let (above, here, below) = (row(y - 1), row(y), row(y + 1));
            let gradient = |i: usize| {
                let at = |row: &[u16]| i32::from(row[i]);
                let gx = (at(above.2) + 2 * at(here.2) + at(below.2))
                    - (at(above.0) + 2 * at(here.0) + at(below.0));
                let gy = (at(below.0) + 2 * at(below.1) + at(below.2))
                    - (at(above.0) + 2 * at(above.1) + at(above.2));
                (gx, gy)
            };
            // First the squared magnitudes of the row as vector code, then
            // the few edge pixels.
            for (i, slot) in squared.iter_mut().enumerate() {
                let (gx, gy) = gradient(i);
                *slot = gx * gx + gy * gy;
            }
            for (block, values) in squared.chunks(BLOCK).enumerate() {
                if values.iter().fold(0, |max, &v| max.max(v)) < limit {
                    continue;
                }
                for (i, &m2) in (block * BLOCK..).zip(values) {
                    if m2 < limit {
                        continue;
                    }
                    let (gx, gy) = gradient(i);
                    let m = libm::sqrt(f64::from(m2));
                    edges.push(Edge {
                        x: (i + 1) as f64,
                        y: y as f64,
                        ux: f64::from(gx) / m,
                        uy: f64::from(gy) / m,
                        magnitude: m / norm,
                    });
                }
            }
        }
        edges
    }

    /// Median(annulus) − median(interior) in grey levels (§4.3), or `None`
    /// if either region has too few pixels inside the image.
    fn contrast(&self, c: &Circle) -> Option<f64> {
        let mut inner = [0u32; 256];
        let mut outer = [0u32; 256];
        let reach = c.r * ANNULUS_FRAC.1;
        let step = ((c.r / 12.0) as usize).max(1);
        let x_lo = libm::floor(c.u - reach).max(0.0) as usize;
        let y_lo = libm::floor(c.v - reach).max(0.0) as usize;
        let x_hi = (libm::ceil(c.u + reach).max(0.0) as usize).min(self.w);
        let y_hi = (libm::ceil(c.v + reach).max(0.0) as usize).min(self.h);
        let (r_in, a_lo, a_hi) = (
            c.r * INTERIOR_FRAC,
            c.r * ANNULUS_FRAC.0,
            c.r * ANNULUS_FRAC.1,
        );
        for y in (y_lo..y_hi).step_by(step) {
            for x in (x_lo..x_hi).step_by(step) {
                let (dx, dy) = (x as f64 - c.u, y as f64 - c.v);
                if compare_distance(dx, dy, r_in).is_le() {
                    inner[usize::from(self.level(x, y))] += 1;
                } else if compare_distance(dx, dy, a_hi).is_le()
                    && compare_distance(dx, dy, a_lo).is_ge()
                {
                    outer[usize::from(self.level(x, y))] += 1;
                }
            }
        }
        Some(f64::from(median_level(&outer)?) - f64::from(median_level(&inner)?))
    }
}

fn median_level(histogram: &[u32; 256]) -> Option<u8> {
    let total: u32 = histogram.iter().sum();
    if (total as usize) < MIN_REGION_PIXELS {
        return None;
    }
    let mut seen = 0;
    for (level, count) in histogram.iter().enumerate() {
        seen += count;
        if 2 * seen >= total {
            return Some(level as u8);
        }
    }
    None
}

/// Bits of the fraction of a position in the vote loop. An `i64` then holds
/// each position exactly enough: the sum of 1000 rounded steps differs by
/// less than 1e-6 px.
const FIXED_BITS: u32 = 32;
const FIXED_ONE: f64 = (1u64 << FIXED_BITS) as f64;

/// Centre accumulator, 3×3 box-smoothed (§4.3). It goes along the gradient
/// in integer steps, which are faster than a calculation for each radius.
fn vote(image: &Image, edges: &[Edge], r_lo: f64, r_hi: f64) -> Vec<u32> {
    let (w, h) = (image.w, image.h);
    let mut acc = vec![0u32; w * h];
    let first = libm::ceil(r_lo);
    let votes = (libm::floor(r_hi) - first + 1.0).max(0.0) as usize;
    let fixed = |value: f64| libm::round(value * FIXED_ONE) as i64;
    for e in edges {
        // Nearest accumulator cell (cell i is centred on i).
        let mut x = fixed(e.x - first * e.ux + 0.5);
        let mut y = fixed(e.y - first * e.uy + 0.5);
        let (step_x, step_y) = (fixed(e.ux), fixed(e.uy));
        for _ in 0..votes {
            // A negative cell becomes a large unsigned number.
            let (cx, cy) = ((x >> FIXED_BITS) as usize, (y >> FIXED_BITS) as usize);
            if cx >= w || cy >= h {
                break;
            }
            acc[cy * w + cx] += 1;
            x -= step_x;
            y -= step_y;
        }
    }
    let mut smooth = vec![0u32; w * h];
    let mut columns = vec![0u32; w];
    for y in 1..h - 1 {
        let rows = &acc[(y - 1) * w..(y + 2) * w];
        let (above, rest) = rows.split_at(w);
        let (here, below) = rest.split_at(w);
        for (((sum, a), b), c) in columns.iter_mut().zip(above).zip(here).zip(below) {
            *sum = a + b + c;
        }
        let out = &mut smooth[y * w + 1..(y + 1) * w - 1];
        for (slot, triple) in out.iter_mut().zip(columns.windows(3)) {
            *slot = triple[0] + triple[1] + triple[2];
        }
    }
    smooth
}

/// Up to `max_peaks` local maxima of the smoothed accumulator, strongest
/// first, at least `separation` apart, with a sub-pixel centroid.
fn peaks(acc: &[u32], image: &Image, max_peaks: usize, separation: f64) -> Vec<(f64, f64)> {
    let (w, h) = (image.w, image.h);
    let mut maxima: Vec<(u32, usize)> = Vec::new();
    for y in 1..h - 1 {
        let start = y * w + 1;
        for (block, values) in acc[start..start + w - 2].chunks(BLOCK).enumerate() {
            // Most cells have no vote.
            if values.iter().fold(0, |all, &v| all | v) == 0 {
                continue;
            }
            for (i, &value) in (start + block * BLOCK..).zip(values) {
                if value == 0 {
                    continue;
                }
                // Ties go to the first pixel in raster order.
                let is_max = [i - w - 1, i - w, i - w + 1, i - 1]
                    .iter()
                    .all(|&j| acc[j] < value)
                    && [i + 1, i + w - 1, i + w, i + w + 1]
                        .iter()
                        .all(|&j| acc[j] <= value);
                if is_max {
                    maxima.push((value, i));
                }
            }
        }
    }
    maxima.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (_, i) in maxima {
        if out.len() >= max_peaks {
            break;
        }
        let (x, y) = (i % w, i / w);
        let (mut sx, mut sy, mut sw) = (0.0, 0.0, 0.0);
        for yy in y - 1..=y + 1 {
            for xx in x - 1..=x + 1 {
                let v = f64::from(acc[yy * w + xx]);
                sx += v * xx as f64;
                sy += v * yy as f64;
                sw += v;
            }
        }
        let c = (sx / sw, sy / sw);
        if out
            .iter()
            .all(|p| libm::hypot(p.0 - c.0, p.1 - c.1) >= separation)
        {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
#[path = "d3_tests.rs"]
mod tests;
