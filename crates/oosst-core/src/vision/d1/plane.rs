//! Robust intensity planes for the D1 paper and black levels
//! (docs/08 §4.1 step 7, refined in Q-DET-1). The spec's medians are the
//! constant term; the fitted slope removes the bias a linear illumination
//! gradient would otherwise cause (docs/08 §10).

use crate::vision::types::{LumaFrame, Roi};

/// Fewer pixels than this fit a constant (the median) instead of a plane.
const MIN_PLANE_PIXELS: f64 = 12.0;
/// First pass keeps pixels within max(4·σ_MAD, 10) of the median.
const MAD_TO_SIGMA: f64 = 1.4826;
const FIRST_PASS_SIGMAS: f64 = 4.0;
const FIRST_PASS_MIN: f64 = 10.0;
/// Larger regions are sampled on a lattice of step ⌊√(area / this)⌉ px
/// per axis, which bounds the cost (docs/08 §9) while keeping thousands
/// of samples.
const TARGET_SAMPLES: f64 = 1500.0;
/// Second pass keeps pixels within max(3·rms, 3) of the first plane.
const SECOND_PASS_SIGMAS: f64 = 3.0;
const SECOND_PASS_MIN: f64 = 3.0;

/// I(x, y) ≈ c + gx·(x − x0) + gy·(y − y0), in frame coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    x0: f64,
    y0: f64,
    c: f64,
    gx: f64,
    gy: f64,
}

impl Plane {
    pub fn at(&self, x: f64, y: f64) -> f64 {
        self.c + self.gx * (x - self.x0) + self.gy * (y - self.y0)
    }
}

/// Least-squares sums in coordinates centred on the region centre.
#[derive(Default)]
struct Sums {
    n: f64,
    x: f64,
    y: f64,
    xx: f64,
    xy: f64,
    yy: f64,
    i: f64,
    xi: f64,
    yi: f64,
    ii: f64,
}

impl Sums {
    fn add(&mut self, dx: f64, dy: f64, value: f64) {
        self.n += 1.0;
        self.x += dx;
        self.y += dy;
        self.xx += dx * dx;
        self.xy += dx * dy;
        self.yy += dy * dy;
        self.i += value;
        self.xi += dx * value;
        self.yi += dy * value;
        self.ii += value * value;
    }

    /// (plane, residual rms); a constant when the system is degenerate.
    fn solve(&self, x0: f64, y0: f64) -> Option<(Plane, f64)> {
        if self.n < 1.0 {
            return None;
        }
        let constant = |c: f64| Plane {
            x0,
            y0,
            c,
            gx: 0.0,
            gy: 0.0,
        };
        let rms = |sse: f64| libm::sqrt((sse / self.n).max(0.0));
        let mean = self.i / self.n;
        if self.n >= MIN_PLANE_PIXELS {
            // Cramer's rule on the 3×3 normal equations.
            let m = [
                [self.n, self.x, self.y],
                [self.x, self.xx, self.xy],
                [self.y, self.xy, self.yy],
            ];
            let rhs = [self.i, self.xi, self.yi];
            let det3 = |a: [[f64; 3]; 3]| {
                a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
                    - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
                    + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
            };
            let det = det3(m);
            let scale = self.n * self.xx.max(1.0) * self.yy.max(1.0);
            if det.abs() > 1e-9 * scale {
                let column = |k: usize| {
                    let mut a = m;
                    for (row, value) in a.iter_mut().zip(rhs) {
                        row[k] = value;
                    }
                    det3(a) / det
                };
                let (c, gx, gy) = (column(0), column(1), column(2));
                let sse = self.ii - (c * rhs[0] + gx * rhs[1] + gy * rhs[2]);
                return Some((Plane { x0, y0, c, gx, gy }, rms(sse)));
            }
        }
        Some((constant(mean), rms(self.ii - mean * self.i)))
    }
}

/// Visits ROI pixels whose centre lies at distance [r_in, r_out] from
/// `centre`, as (dx, dy, value) relative to the centre, on a lattice of
/// `step` px. Each row only scans the annulus chords (plus one pixel of
/// slack), not the square.
fn for_each_in_annulus(
    frame: &LumaFrame<'_>,
    roi: &Roi,
    (cx, cy): (f64, f64),
    (r_in, r_out): (f64, f64),
    step: usize,
    mut visit: impl FnMut(f64, f64, u8),
) {
    let clip = |v: f64, lo: u32, hi: u32| v.clamp(f64::from(lo), f64::from(hi)) as u32;
    let (y0, y1) = (
        clip(libm::floor(cy - r_out), roi.y0, roi.y1),
        clip(libm::ceil(cy + r_out), roi.y0, roi.y1),
    );
    let (in2, out2) = (r_in * r_in, r_out * r_out);
    for y in (y0..y1).step_by(step) {
        let dy = f64::from(y) - cy;
        let outer = out2 - dy * dy;
        if outer < 0.0 {
            continue;
        }
        let half = libm::sqrt(outer);
        // Pixel x has centre offset x − cx (docs/10 §2).
        let x0 = clip(libm::floor(cx - half - 1.0), roi.x0, roi.x1);
        let x1 = clip(libm::ceil(cx + half + 1.0), roi.x0, roi.x1);
        let inner = in2 - dy * dy;
        let (skip0, skip1) = if inner > 1.0 {
            // Pixels strictly inside the inner chord, one pixel of slack.
            let half_in = libm::sqrt(inner);
            (
                clip(libm::ceil(cx - half_in + 1.0), x0, x1),
                clip(libm::floor(cx + half_in - 1.0), x0, x1),
            )
        } else {
            (x1, x1)
        };
        let row = y as usize * frame.stride as usize;
        let chords = if skip1 > skip0 {
            // Keep the right chord on the same lattice as the left one.
            let first = skip1 + (step as u32 - (skip1 - x0) % step as u32) % step as u32;
            [(x0, skip0), (first, x1)]
        } else {
            [(x0, x1), (x1, x1)]
        };
        // One loop for both chords, so the compiler keeps the sums of
        // `visit` in registers.
        for (mut x, end) in chords {
            while x < end {
                let dx = f64::from(x) - cx;
                let d2 = dx * dx + dy * dy;
                if d2 >= in2 && d2 <= out2 {
                    visit(dx, dy, frame.data[row + x as usize]);
                }
                x += step as u32;
            }
        }
    }
}

/// Median of a histogram with `n` entries.
fn hist_median(hist: &[u32; 256], n: u32) -> u8 {
    let mut cumulative = 0;
    for (level, &count) in hist.iter().enumerate() {
        cumulative += count;
        if 2 * cumulative >= n {
            return level as u8;
        }
    }
    255
}

/// Robust plane over the annulus [r_in, r_out] around `centre`: median
/// and MAD, then a trimmed least-squares plane, then a refit on the
/// pixels within 3 rms of it. `None` when the region has no pixels.
pub fn robust_plane(
    frame: &LumaFrame<'_>,
    roi: &Roi,
    centre: (f64, f64),
    r_in: f64,
    r_out: f64,
) -> Option<Plane> {
    let area = core::f64::consts::PI * (r_out * r_out - r_in * r_in);
    let step = (libm::round(libm::sqrt(area / TARGET_SAMPLES)) as usize).max(1);
    let radii = (r_in, r_out);
    let mut hist = [0u32; 256];
    for_each_in_annulus(frame, roi, centre, radii, step, |_, _, p| {
        hist[p as usize] += 1;
    });
    let n: u32 = hist.iter().sum();
    if n == 0 {
        return None;
    }
    let median = hist_median(&hist, n);
    let mut deviations = [0u32; 256];
    for (level, &count) in hist.iter().enumerate() {
        deviations[(level as i32 - i32::from(median)).unsigned_abs() as usize] += count;
    }
    let sigma = MAD_TO_SIGMA * f64::from(hist_median(&deviations, n));
    let gate = (FIRST_PASS_SIGMAS * sigma).max(FIRST_PASS_MIN);

    let mut first = Sums::default();
    for_each_in_annulus(frame, roi, centre, radii, step, |dx, dy, p| {
        if (f64::from(p) - f64::from(median)).abs() <= gate {
            first.add(dx, dy, f64::from(p));
        }
    });
    let (plane, rms) = first.solve(centre.0, centre.1)?;
    let gate = (SECOND_PASS_SIGMAS * rms).max(SECOND_PASS_MIN);
    let mut second = Sums::default();
    for_each_in_annulus(frame, roi, centre, radii, step, |dx, dy, p| {
        let predicted = plane.at(centre.0 + dx, centre.1 + dy);
        if (f64::from(p) - predicted).abs() <= gate {
            second.add(dx, dy, f64::from(p));
        }
    });
    Some(
        second
            .solve(centre.0, centre.1)
            .map_or(plane, |(refit, _)| refit),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_det_001_plane_fit_recovers_a_gradient_despite_outliers() {
        let (w, h) = (60u32, 60u32);
        let mut data = vec![0u8; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let level = 100.0 + 0.5 * f64::from(x) - 0.25 * f64::from(y);
                // A dark line through the region (a printed ring line).
                let line = x == 35;
                data[(y * w + x) as usize] = if line { 10 } else { libm::round(level) as u8 };
            }
        }
        let frame = LumaFrame::packed(w, h, &data).unwrap();
        let plane = robust_plane(&frame, &frame.full_roi(), (30.0, 30.0), 10.0, 25.0).unwrap();
        let expected = 100.0 + 0.5 * 30.0 - 0.25 * 30.0;
        assert!((plane.at(30.0, 30.0) - expected).abs() < 0.3, "{plane:?}");
        assert!((plane.gx - 0.5).abs() < 0.02 && (plane.gy + 0.25).abs() < 0.02);
        assert!(robust_plane(&frame, &frame.full_roi(), (-100.0, -100.0), 0.0, 5.0).is_none());
    }
}
