//! The rays of D2: the grey levels along each ray and the outer edge in
//! them (FR-DET-002, docs/08 §4.2 steps 2 and 3).

use super::area::{Bounds, SAMPLE_BLOCK};
use super::{quantile, EdgePoint, RayStats, D2};
use crate::vision::types::LumaFrame;

/// Samples of a profile that one step differentiates together.
const DERIVATIVE_BLOCK: usize = 8;

/// Profile sampling step along each ray (docs/08 §4.2 step 2).
const STEP_PX: f64 = 0.5;
/// Two peaks within this magnitude ratio … (docs/08 §4.2 step 3)
const AMBIGUOUS_RATIO: f64 = 0.7;
/// … and closer than this fraction of r0 make the ray ambiguous.
const AMBIGUOUS_SPACING: f64 = 0.15;

// Inner-edge rejection (docs/21 A-DET-1). Distances in px unless noted.
/// Half-width of the blurred edge kept out of the level windows.
const EDGE_GUARD_PX: f64 = 1.5;
/// Dark-side window: max(INNER_WINDOW_MIN_PX, INNER_WINDOW_FRAC · r0).
const INNER_WINDOW_FRAC: f64 = 0.08;
const INNER_WINDOW_MIN_PX: f64 = 2.0;
/// Light-side window: max(OUTER_WINDOW_MIN_PX, OUTER_WINDOW_FRAC · r0).
const OUTER_WINDOW_FRAC: f64 = 0.25;
const OUTER_WINDOW_MIN_PX: f64 = 4.0;
/// A light-side window clipped by the frame must still be this long.
const OUTER_WINDOW_REQUIRED_PX: f64 = 2.0;
/// Quantile of the light side used as its level: a thin black line on the
/// paper does not darken it, a hole or white ring line turning back to
/// black does.
const OUTER_QUANTILE: f64 = 0.25;
/// Peaks whose step reaches this fraction of the ray's best step are
/// edge-like; the strongest of them is the edge.
const EDGE_LIKE_RATIO: f64 = 0.6;
/// Gradient peaks separated by a valley above this fraction of the smaller
/// one are one (noise-split) peak.
const PEAK_MERGE_VALLEY: f64 = 0.5;
/// The edge derivative is smoothed with a derivative-of-Gaussian of this
/// σ (px), roughly matched to the optical blur, truncated at ±3σ.
const DERIVATIVE_SIGMA_PX: f64 = 1.5;
const DERIVATIVE_HALF_WIDTH_SIGMAS: f64 = 3.0;

impl D2 {
    /// Casts the rays and returns the edge points, their debug records, the
    /// per-ray step heights (contrast) and the ray accounting.
    #[allow(clippy::type_complexity)]
    pub(super) fn cast_rays(
        &self,
        frame: &LumaFrame<'_>,
        bounds: &Bounds,
        c0: (f64, f64),
        geometry: &RayGeometry,
        min_gradient: f64,
    ) -> (Vec<(f64, f64)>, Vec<EdgePoint>, Vec<f64>, RayStats) {
        let n_rays = self.settings.rays.max(1);
        let mut stats = RayStats {
            cast: n_rays,
            ..RayStats::default()
        };
        let mut points = Vec::with_capacity(n_rays as usize);
        let mut edges = Vec::with_capacity(n_rays as usize);
        let mut steps = Vec::with_capacity(n_rays as usize);
        let mut profile = Vec::with_capacity(geometry.samples);
        let mut derivative = Vec::with_capacity(geometry.samples);
        let mut scratch = RayScratch::default();
        for &dir in &self.directions {
            profile.clear();
            let mut first = None;
            let at = |i: usize| {
                let s = geometry.s(i);
                (c0.0 + s * dir.0, c0.1 + s * dir.1)
            };
            let mut i = 0;
            while i < geometry.samples {
                // Most samples are inside: take a block of them together.
                if i + SAMPLE_BLOCK <= geometry.samples {
                    let block = core::array::from_fn(|k| at(i + k));
                    if let Some(levels) = bounds.sample_block(frame, &block) {
                        first.get_or_insert(i);
                        profile.extend_from_slice(&levels);
                        i += SAMPLE_BLOCK;
                        continue;
                    }
                }
                let (x, y) = at(i);
                let value = bounds.sample(frame, x, y);
                match (value, first) {
                    (Some(level), _) => {
                        first.get_or_insert(i);
                        profile.push(level);
                    }
                    (None, None) => profile.push(f64::NAN),
                    (None, Some(_)) => break,
                }
                i += 1;
            }
            let start = first.unwrap_or(profile.len());
            match self.edge_on_ray(
                &profile,
                start,
                geometry,
                min_gradient,
                &mut derivative,
                &mut scratch,
            ) {
                RayOutcome::Edge { s, gradient, step } => {
                    let p = (c0.0 + s * dir.0, c0.1 + s * dir.1);
                    points.push(p);
                    steps.push(step);
                    edges.push(EdgePoint {
                        u: p.0,
                        v: p.1,
                        gradient,
                        inlier: false,
                    });
                }
                RayOutcome::Weak => {
                    let truncated = start > 0 || profile.len() < geometry.samples;
                    if truncated {
                        stats.out_of_bounds += 1;
                    } else {
                        stats.weak += 1;
                    }
                }
                RayOutcome::Ambiguous => stats.ambiguous += 1,
            }
        }
        (points, edges, steps, stats)
    }

    /// Finds the outer dark→light edge on one profile (§4.2 step 3).
    /// `profile[start..]` holds the in-bounds samples.
    fn edge_on_ray(
        &self,
        profile: &[f64],
        start: usize,
        geometry: &RayGeometry,
        min_gradient: f64,
        derivative: &mut Vec<f64>,
        buffers: &mut RayScratch,
    ) -> RayOutcome {
        let RayScratch {
            values: scratch,
            peaks,
            edge_like,
        } = buffers;
        let n = profile.len();
        let m = geometry.kernel_half;
        if n < start + 2 * m + 5 {
            return RayOutcome::Weak;
        }
        // Outward derivative, smoothed with a derivative-of-Gaussian kernel
        // (docs/21 A-DET-1); NaN where the kernel leaves the samples.
        let lo = geometry.band_lo.max(start + m + 1);
        let hi = geometry.band_hi.min(n - m - 2);
        if lo > hi {
            return RayOutcome::Weak;
        }
        derivative.clear();
        derivative.resize(n, f64::NAN);
        outward_derivative(
            profile,
            &geometry.kernel,
            lo - 1,
            &mut derivative[lo - 1..hi + 2],
        );
        let derivative: &[f64] = derivative;
        // Local maxima of the outward derivative inside the band.
        peaks.clear();
        let mut k = lo;
        while k <= hi {
            let d = derivative[k];
            if d >= min_gradient && d >= derivative[k - 1] && d > derivative[k + 1] {
                match peaks.last_mut() {
                    Some(last)
                        if valley(derivative, last.0, k) >= PEAK_MERGE_VALLEY * d.min(last.1) =>
                    {
                        if d > last.1 {
                            *last = (k, d);
                        }
                    }
                    _ => peaks.push((k, d)),
                }
            }
            k += 1;
        }
        if peaks.is_empty() {
            return RayOutcome::Weak;
        }
        // Step height: light-side low quantile minus dark-side median.
        edge_like.clear();
        for &(k, d) in peaks.iter() {
            let Some(inner_from) = k.checked_sub(geometry.guard + geometry.inner) else {
                continue;
            };
            if inner_from < start {
                continue;
            }
            let outer_from = k + geometry.guard;
            let outer_to = (k + geometry.guard + geometry.outer).min(n - 1);
            if outer_to < outer_from + geometry.outer_required {
                continue;
            }
            scratch.clear();
            scratch.extend_from_slice(&profile[inner_from..=k - geometry.guard]);
            let dark = quantile(scratch, 0.5);
            scratch.clear();
            scratch.extend_from_slice(&profile[outer_from..=outer_to]);
            let light = quantile(scratch, OUTER_QUANTILE);
            edge_like.push((k, d, light - dark));
        }
        let best_step = edge_like
            .iter()
            .map(|e| e.2)
            .fold(f64::NEG_INFINITY, f64::max);
        let floor = min_gradient.max(EDGE_LIKE_RATIO * best_step);
        edge_like.retain(|e| e.2 >= floor);
        let Some(&(k, d, step)) = edge_like.iter().reduce(|a, b| {
            let closer = |e: &(usize, f64, f64)| e.0.abs_diff(geometry.nominal);
            if b.1 > a.1 || (b.1 == a.1 && closer(b) < closer(a)) {
                b
            } else {
                a
            }
        }) else {
            return RayOutcome::Weak;
        };
        let ambiguous = edge_like.iter().any(|other| {
            other.0 != k
                && other.1 >= AMBIGUOUS_RATIO * d
                && (other.0.abs_diff(k) as f64) * STEP_PX < geometry.ambiguous_px
        });
        if ambiguous {
            return RayOutcome::Ambiguous;
        }
        // Parabolic interpolation of the gradient peak (§4.2 step 3).
        let (dm, dp) = (derivative[k - 1], derivative[k + 1]);
        let denom = dm - 2.0 * d + dp;
        let offset = if denom < 0.0 {
            (0.5 * (dm - dp) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        RayOutcome::Edge {
            s: geometry.s(k) + offset * STEP_PX,
            gradient: d,
            step,
        }
    }
}

enum RayOutcome {
    Edge { s: f64, gradient: f64, step: f64 },
    Weak,
    Ambiguous,
}

/// Sample positions along a ray, in units of [`STEP_PX`].
pub(super) struct RayGeometry {
    /// Distance of sample 0 from the ray origin.
    s0: f64,
    pub(super) samples: usize,
    /// Sample index range of the search band [r0(1−δ), r0(1+δ)].
    band_lo: usize,
    band_hi: usize,
    /// Sample index of r0.
    nominal: usize,
    guard: usize,
    inner: usize,
    outer: usize,
    outer_required: usize,
    ambiguous_px: f64,
    /// Derivative-of-Gaussian taps w_j for offsets j = 1..=kernel_half
    /// (the tap at −j is −w_j).
    kernel: Vec<f64>,
    kernel_half: usize,
}

impl RayGeometry {
    /// `None` when each sample is more than `reach` from the ray origin. Such
    /// rays give no edge point, but their time grows with the radius
    /// (NFR-PERF-016, A4).
    pub(super) fn new(r0: f64, band: f64, reach: f64) -> Option<Self> {
        let to_samples = |px: f64| libm::ceil(px / STEP_PX) as usize;
        let guard = to_samples(EDGE_GUARD_PX);
        let inner = to_samples(INNER_WINDOW_MIN_PX.max(INNER_WINDOW_FRAC * r0));
        let outer = to_samples(OUTER_WINDOW_MIN_PX.max(OUTER_WINDOW_FRAC * r0));
        let band_lo_px = r0 * (1.0 - band);
        let band_hi_px = r0 * (1.0 + band);
        let kernel_half = to_samples(DERIVATIVE_HALF_WIDTH_SIGMAS * DERIVATIVE_SIGMA_PX);
        let lead = guard.saturating_add(inner).max(kernel_half);
        let s0 = (band_lo_px - lead.saturating_add(1) as f64 * STEP_PX).max(0.0);
        // One pixel more than the reach: the positions of the samples are
        // rounded.
        if s0 > reach + 1.0 {
            return None;
        }
        let index = |s: f64| libm::round((s - s0) / STEP_PX).max(0.0) as usize;
        let band_hi = index(band_hi_px);
        let mut kernel: Vec<f64> = (1..=kernel_half)
            .map(|j| {
                let x = j as f64 * STEP_PX;
                x * libm::exp(-x * x / (2.0 * DERIVATIVE_SIGMA_PX * DERIVATIVE_SIGMA_PX))
            })
            .collect();
        // Unit response to a ramp of slope 1 level/px: Σ w_j · 2·j·h = 1.
        let gain: f64 = kernel
            .iter()
            .enumerate()
            .map(|(i, w)| w * 2.0 * (i + 1) as f64 * STEP_PX)
            .sum();
        kernel.iter_mut().for_each(|w| *w /= gain);
        Some(Self {
            s0,
            // The light-side window may be clipped by the end of the band (only
            // peaks near the band end are affected); the kernel never is.
            samples: band_hi + (guard + to_samples(OUTER_WINDOW_REQUIRED_PX)).max(kernel_half) + 2,
            band_lo: index(band_lo_px).max(1),
            band_hi,
            nominal: index(r0),
            guard,
            inner,
            outer,
            outer_required: to_samples(OUTER_WINDOW_REQUIRED_PX),
            ambiguous_px: AMBIGUOUS_SPACING * r0,
            kernel,
            kernel_half,
        })
    }

    #[inline]
    pub(super) fn s(&self, i: usize) -> f64 {
        self.s0 + i as f64 * STEP_PX
    }
}

/// Buffers of [`D2::edge_on_ray`], reused for every ray of a pass, so a
/// pass allocates them once.
#[derive(Default)]
struct RayScratch {
    values: Vec<f64>,
    peaks: Vec<(usize, f64)>,
    edge_like: Vec<(usize, f64, f64)>,
}

/// The derivative D[k] = Σ_j w_j (P[k+j] − P[k−j]) of a profile for the
/// samples `first`, `first + 1`, … It takes a block of samples together, so
/// the compiler makes vector code; the sum of each k has the order of j.
pub(super) fn outward_derivative(profile: &[f64], kernel: &[f64], first: usize, out: &mut [f64]) {
    fn sums<const N: usize>(profile: &[f64], kernel: &[f64], k: usize) -> [f64; N] {
        let mut sums = [0.0; N];
        for (j, w) in (1..).zip(kernel) {
            let right = &profile[k + j..][..N];
            let left = &profile[k - j..][..N];
            for i in 0..N {
                sums[i] += w * (right[i] - left[i]);
            }
        }
        sums
    }
    let mut k = first;
    let (blocks, rest) = out.as_chunks_mut::<DERIVATIVE_BLOCK>();
    for block in blocks {
        *block = sums(profile, kernel, k);
        k += DERIVATIVE_BLOCK;
    }
    for slot in rest {
        [*slot] = sums::<1>(profile, kernel, k);
        k += 1;
    }
}

/// Minimum of the derivative strictly between two sample indices.
fn valley(derivative: &[f64], a: usize, b: usize) -> f64 {
    derivative[a + 1..b]
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min)
}
