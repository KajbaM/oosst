//! D2 — radial edge sampling with a robust circle fit (FR-DET-002,
//! docs/08 §4.2). The precise refinement stage of the default cascade.
//!
//! Coordinates are raw image coordinates (docs/10 §2): the centre of pixel
//! (x, y) is (x, y); bilinear sampling interpolates between those centres.
//!
//! Per ray the dark→light edge is picked among the gradient peaks in the
//! search band. A peak only counts as an *outer* edge if the profile beyond
//! it stays light (docs/21 A-DET-1): white ring lines and pellet holes
//! inside the black disk turn dark again and are rejected as inner edges.
//! The circle is then fitted with seeded RANSAC (A15), a Taubin algebraic
//! fit and Gauss–Newton geometric least squares, free or with a fixed
//! radius.

use super::circle::{self, Circle};
use super::d1::clip_roi;
use super::debug::{DebugRequest, DetectorDebug};
use super::denoise::fine_noise_level;
use super::reduced::Reduced;
use super::types::{Candidate, Detector, Hints, LumaFrame, Method, Quality, Roi};
use crate::settings::{D2Settings, FixedRadius, Settings};
use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};

/// Samples of a ray that one step interpolates together.
const SAMPLE_BLOCK: usize = 4;

/// Samples of a profile that one step differentiates together.
const DERIVATIVE_BLOCK: usize = 8;

/// Profile sampling step along each ray (docs/08 §4.2 step 2).
const STEP_PX: f64 = 0.5;
/// Two peaks within this magnitude ratio … (docs/08 §4.2 step 3)
const AMBIGUOUS_RATIO: f64 = 0.7;
/// … and closer than this fraction of r0 make the ray ambiguous.
const AMBIGUOUS_SPACING: f64 = 0.15;
/// The largest minimum gradient for each grey level of the disc contrast.
/// The default of `d2.min_gradient` applies from a contrast of 40 levels.
const DIM_GRADIENT: f64 = 0.1;
/// This needs a contrast of at least this number of noise levels.
const DIM_CONTRAST: f64 = 3.5;
/// A result with this confidence needs no second fit (FR-DET-020, FR-DET-021).
const DIM_CONFIDENCE: f64 = 0.7;
/// The gradient of a sharp edge in levels/px, for each grey level of the disc
/// contrast. A blur of σ = 2.5 px has this gradient after the smoothing of
/// [`DERIVATIVE_SIGMA_PX`].
const SHARP_GRADIENT: f64 = 0.14;
/// The largest RMS residual of the fit on a smaller image, as a part of the
/// radius. An ellipse with the axis ratio 0.93 has this residual.
const SOFT_RESIDUAL_FRAC: f64 = 0.025;
/// Minimum inliers for a valid result (docs/08 §4.2 step 6).
const MIN_INLIERS: usize = 12;
/// Minimum angular coverage with a fixed / free radius (§4.2 step 6).
const MIN_COVERAGE_FIXED: f64 = 0.35;
const MIN_COVERAGE_FREE: f64 = 0.6;
/// Coverage is counted in 10° bins (§4.2 step 5).
const COVERAGE_BINS: usize = 36;
/// Coverage that earns the full confidence factor (§4.2 step 5).
const COVERAGE_FULL: f64 = 0.6;
/// RMS residual at which the confidence factor reaches zero (§4.2 step 5):
/// this length plus [`RESIDUAL_ZERO_CONFIDENCE_FRAC`] · r.
const RESIDUAL_ZERO_CONFIDENCE_PX: f64 = 1.5;
const RESIDUAL_ZERO_CONFIDENCE_FRAC: f64 = 0.06;
/// Shape allowance of the inlier tolerance, as a fraction of the radius
/// (§4.2 step 4). A camera that is not square to the target sees an
/// ellipse, and the difference from a circle grows with the disk size.
const INLIER_SHAPE_FRAC: f64 = 0.05;
/// `d2.fixed_radius = auto`: a free fit with at least this coverage
/// measures the radius; below it, the locked radius holds (§4.2 step 4).
const AUTO_FREE_COVERAGE: f64 = 0.75;
/// Gauss–Newton iterations of the geometric fit (§4.2 step 4).
const GAUSS_NEWTON_ITERS: u32 = 3;
/// Fixed RANSAC seed: the same frame always gives the same fit (A15).
const RANSAC_SEED: u64 = 0x0D2_5EED;
/// Inlier re-selection rounds after RANSAC (refit on the refined circle).
const REFIT_ROUNDS: usize = 2;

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
/// A second pass re-casts the rays from the first fit when it moved the
/// centre by more than max(RECAST_SHIFT_MIN_PX, RECAST_SHIFT_FRAC · r0):
/// oblique rays from a few px off barely bias the fit, so only a gross
/// initial error (e.g. the centroid of a partial blob) pays for it.
const RECAST_SHIFT_MIN_PX: f64 = 1.0;
const RECAST_SHIFT_FRAC: f64 = 0.1;

/// One accepted edge point (for the `edges+fit` debug view, docs/08 §8.2).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct EdgePoint {
    pub u: f64,
    pub v: f64,
    /// Gradient peak magnitude (levels/px).
    pub gradient: f64,
    pub inlier: bool,
}

/// Per-ray accounting (A10: every rejection is counted).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RayStats {
    pub cast: u32,
    /// The ray left the frame or ROI before an edge could be evaluated.
    pub out_of_bounds: u32,
    /// No dark→light edge reached `d2.min_gradient`.
    pub weak: u32,
    /// Two similar edge-like peaks close together (§4.2 step 3).
    pub ambiguous: u32,
}

/// The full D2 result including diagnostics (FR-DET-002, FR-DET-012).
#[derive(Clone, Debug, PartialEq)]
pub struct D2Fit {
    pub candidate: Candidate,
    /// Meets the §4.2 step 6 minimum requirements.
    pub valid: bool,
    pub fixed_radius: bool,
    pub edges: Vec<EdgePoint>,
    pub rays: RayStats,
}

/// D2 radial edge detector (FR-DET-002, docs/08 §4.2). Needs
/// [`Hints::initial`] or [`Hints::predicted`] (with `r_expected`); without
/// an initial estimate it reports nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct D2 {
    settings: D2Settings,
    /// The unit direction (cos θ, sin θ) of each ray, computed once.
    directions: Vec<(f64, f64)>,
}

impl D2 {
    pub fn new(settings: D2Settings) -> Self {
        let n_rays = settings.rays.max(1);
        let directions = (0..n_rays)
            .map(|k| {
                let theta = core::f64::consts::TAU * f64::from(k) / f64::from(n_rays);
                (libm::cos(theta), libm::sin(theta))
            })
            .collect();
        Self {
            settings,
            directions,
        }
    }

    /// D2 configured from the `d2.*` settings (docs/08 §11).
    pub fn from_settings(settings: &Settings) -> Self {
        Self::new(settings.d2.clone())
    }

    /// Refines the initial estimate and returns the fit with diagnostics,
    /// valid or not. `None` when there is no initial estimate or too few
    /// edge points to fit any circle.
    ///
    /// With `d2.fixed_radius = auto` and a locked scale, a disk with
    /// enough visible edge gets a free fit: the locked radius is wrong as
    /// soon as the distance to the target changes. Only a partial disk
    /// uses the locked radius (§4.2 step 4).
    pub fn refine(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Option<D2Fit> {
        let normal = self.refine_with(frame, roi, hints, self.settings.min_gradient);
        let rank = |fit: &Option<D2Fit>| {
            fit.as_ref()
                .map_or((false, 0.0), |fit| (fit.valid, fit.candidate.confidence))
        };
        let (valid, confidence) = rank(&normal);
        if valid && confidence >= DIM_CONFIDENCE {
            return normal;
        }
        let dim = self.dim_gradient(frame, roi, hints);
        let mut best = normal;
        // An edge that is not sharp (FR-DET-021).
        if !(valid && has_sharp_edge(best.as_ref(), hints)) {
            let min_gradient = dim.unwrap_or(self.settings.min_gradient);
            let soft = self.soft_fit(frame, roi, hints, min_gradient);
            if rank(&soft) > rank(&best) {
                best = soft;
            }
        }
        let (valid, confidence) = rank(&best);
        if valid && confidence >= DIM_CONFIDENCE {
            return best;
        }
        // Very dim light (FR-DET-020).
        if let Some(min_gradient) = dim {
            let dim = self.refine_with(frame, roi, hints, min_gradient);
            if rank(&dim) > (valid, confidence) {
                best = dim;
            }
        }
        best
    }

    /// The fit on a smaller image, for a large disc with a soft edge
    /// (FR-DET-021). `None` when the edge is not round: a room has more
    /// objects with a soft edge than with a sharp edge.
    fn soft_fit(
        &self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        hints: &Hints,
        min_gradient: f64,
    ) -> Option<D2Fit> {
        let (_, r) = initial_estimate(hints, None)?;
        let small = Reduced::new(frame, roi, r)?;
        let fit = self.refine_with(
            &small.frame()?,
            &small.roi,
            &small.hints(hints),
            min_gradient,
        )?;
        let factor = |fit: &D2Fit| {
            let px = fit.candidate.quality.residual_px.unwrap_or(f64::INFINITY);
            residual_factor(px, fit.candidate.r)
        };
        let small_factor = factor(&fit);
        let mut fit = small.restore(fit);
        let px = fit.candidate.quality.residual_px?;
        if small_factor <= 0.0 || px > SOFT_RESIDUAL_FRAC * fit.candidate.r {
            return None;
        }
        // The confidence as for a fit on the camera image, so that the
        // comparison with that fit is fair.
        fit.candidate.confidence *= factor(&fit) / small_factor;
        Some(fit)
    }

    fn refine_with(
        &self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        hints: &Hints,
        min_gradient: f64,
    ) -> Option<D2Fit> {
        let fixed = self.fixed_radius(hints);
        if fixed.is_none() || self.settings.fixed_radius == FixedRadius::On {
            return self.fit(frame, roi, hints, fixed, min_gradient);
        }
        let free = self.fit(frame, roi, hints, None, min_gradient);
        let covered = |fit: &D2Fit| {
            fit.valid
                && fit
                    .candidate
                    .quality
                    .coverage
                    .is_some_and(|c| c >= AUTO_FREE_COVERAGE)
        };
        if free.as_ref().is_some_and(covered) {
            return free;
        }
        match self.fit(frame, roi, hints, fixed, min_gradient) {
            Some(held) if held.valid => Some(held),
            held => free.filter(|fit| fit.valid).or(held),
        }
    }

    /// One fit with a free radius (`fixed` is `None`) or a held radius.
    fn fit(
        &self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        hints: &Hints,
        fixed: Option<f64>,
        min_gradient: f64,
    ) -> Option<D2Fit> {
        let (c0, r0) = initial_estimate(hints, fixed)?;
        let bounds = Bounds::new(frame, roi)?;
        let mut fit = self.pass(frame, &bounds, c0, r0, fixed, min_gradient)?;
        let shift = libm::hypot(fit.candidate.u - c0.0, fit.candidate.v - c0.1);
        if shift > RECAST_SHIFT_MIN_PX.max(RECAST_SHIFT_FRAC * r0) {
            let c1 = (fit.candidate.u, fit.candidate.v);
            let r1 = fixed.unwrap_or(fit.candidate.r);
            // Points on a straight edge fit a circle of any size, and the time
            // of a pass grows with the radius. So much of a circle that is
            // larger than the area is outside that no pass on it is valid
            // (NFR-PERF-016, A4).
            if fixed.is_none() && r1 > bounds.half_perimeter() {
                return Some(fit);
            }
            if let Some(second) = self.pass(frame, &bounds, c1, r1, fixed, min_gradient) {
                fit = second;
            }
        }
        Some(fit)
    }

    /// The inlier tolerance in px for a frame `width` px wide and a disk of
    /// radius `r0` (§4.2 step 4).
    pub(crate) fn inlier_tol(&self, width: u32, r0: f64) -> f64 {
        self.settings.inlier_tol_px(width) + INLIER_SHAPE_FRAC * r0
    }

    /// The smallest edge gradient in dim light (FR-DET-020). The contrast of
    /// the disc is small there, so its edge is flat: the limit is a part of
    /// the contrast that D1 measured. `None` when `d2.min_gradient` is not
    /// larger, or when the contrast is not clearly larger than the noise,
    /// because noise also makes dark areas.
    fn dim_gradient(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Option<f64> {
        let contrast = hints.initial?.quality.contrast?;
        let gradient = DIM_GRADIENT * contrast;
        let noise = || fine_noise_level(frame, &clip_roi(frame, roi)).max(1.0);
        (gradient < self.settings.min_gradient && contrast >= DIM_CONTRAST * noise())
            .then_some(gradient)
    }

    /// `Some(r)` when the radius is held at `r_expected` (§4.2 step 4).
    fn fixed_radius(&self, hints: &Hints) -> Option<f64> {
        let on = match self.settings.fixed_radius {
            FixedRadius::Auto => hints.radius_locked,
            FixedRadius::On => true,
            FixedRadius::Off => false,
        };
        hints.r_expected.filter(|r| on && *r > 0.0)
    }

    fn pass(
        &self,
        frame: &LumaFrame<'_>,
        bounds: &Bounds,
        c0: (f64, f64),
        r0: f64,
        fixed: Option<f64>,
        min_gradient: f64,
    ) -> Option<D2Fit> {
        let geometry = RayGeometry::new(r0, self.settings.search_band, bounds.farthest(c0))?;
        let (points, edges, steps, rays) =
            self.cast_rays(frame, bounds, c0, &geometry, min_gradient);
        let min_points = if fixed.is_some() { 2 } else { 3 };
        if points.len() < min_points {
            return None;
        }
        // `d2.inlier_tol_pct` of the frame width plus the shape allowance
        // (FR-DET-002).
        let tol = self.inlier_tol(frame.width, r0);
        let circle = self.robust_fit(&points, c0, r0, fixed, tol)?;
        let mut edges = edges;
        let mut inlier_points = Vec::with_capacity(points.len());
        let mut inlier_steps = Vec::with_capacity(points.len());
        let mut bins = [false; COVERAGE_BINS];
        let mut sq_sum = 0.0;
        for ((edge, p), step) in edges.iter_mut().zip(&points).zip(&steps) {
            let residual = circle.residual(*p);
            edge.inlier = residual.abs() <= tol;
            if edge.inlier {
                inlier_points.push(*p);
                inlier_steps.push(*step);
                sq_sum += residual * residual;
                let angle = libm::atan2(p.1 - circle.v, p.0 - circle.u);
                let turn = (angle / core::f64::consts::TAU).rem_euclid(1.0);
                let bin = ((turn * COVERAGE_BINS as f64) as usize).min(COVERAGE_BINS - 1);
                bins[bin] = true;
            }
        }
        let inliers = inlier_points.len();
        let residual_px = if inliers > 0 {
            libm::sqrt(sq_sum / inliers as f64)
        } else {
            f64::INFINITY
        };
        let coverage = bins.iter().filter(|b| **b).count() as f64 / COVERAGE_BINS as f64;
        let inlier_fraction = inliers as f64 / points.len() as f64;
        let confidence = inlier_fraction
            * (coverage / COVERAGE_FULL).clamp(0.0, 1.0)
            * residual_factor(residual_px, circle.r);
        let min_coverage = if fixed.is_some() {
            MIN_COVERAGE_FIXED
        } else {
            MIN_COVERAGE_FREE
        };
        let valid = inliers >= MIN_INLIERS && coverage >= min_coverage;
        let candidate = Candidate {
            u: circle.u,
            v: circle.v,
            r: circle.r,
            confidence: if confidence.is_finite() {
                confidence
            } else {
                0.0
            },
            method: Method::D2,
            quality: Quality {
                circularity: None,
                residual_px: residual_px.is_finite().then_some(residual_px),
                coverage: Some(coverage),
                contrast: median(&mut inlier_steps),
                border_touch: bounds.cuts(&circle),
                inliers: Some(inliers as u32),
                ..Quality::default()
            },
        };
        Some(D2Fit {
            candidate,
            valid,
            fixed_radius: fixed.is_some(),
            edges,
            rays,
        })
    }

    /// Casts the rays and returns the edge points, their debug records, the
    /// per-ray step heights (contrast) and the ray accounting.
    #[allow(clippy::type_complexity)]
    fn cast_rays(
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

    /// RANSAC hypothesis search then Taubin + Gauss–Newton refinement on
    /// the inliers (§4.2 step 4). `tol` is the inlier tolerance in px.
    fn robust_fit(
        &self,
        points: &[(f64, f64)],
        c0: (f64, f64),
        r0: f64,
        fixed: Option<f64>,
        tol: f64,
    ) -> Option<Circle> {
        let band = self.settings.search_band;
        let (r_lo, r_hi) = (r0 * (1.0 - band), r0 * (1.0 + band));
        let n = points.len();
        let mut rng = ChaCha8Rng::seed_from_u64(RANSAC_SEED);
        let mut best: Option<(Circle, usize, f64)> = None;
        for _ in 0..self.settings.ransac_iters {
            let [a, b, c] = distinct3(&mut rng, n);
            let hypothesis = match fixed {
                Some(r) => circle::through_2_fixed(points[a], points[b], r, c0),
                None => circle::through_3(points[a], points[b], points[c])
                    .filter(|h| h.r >= r_lo && h.r <= r_hi),
            };
            let Some(h) = hypothesis else { continue };
            let former = best.as_ref().map(|&(_, count, sum)| (count, sum));
            if let Some((count, sum)) = score(points, &h, tol, former) {
                best = Some((h, count, sum));
            }
        }
        let mut current = match best {
            Some((h, _, _)) => h,
            None => match fixed {
                Some(r) => Circle {
                    u: c0.0,
                    v: c0.1,
                    r,
                },
                None => circle::taubin(points, None)?,
            },
        };
        let mut inliers = Vec::with_capacity(n);
        for _ in 0..REFIT_ROUNDS {
            inliers.clear();
            inliers.extend(
                points
                    .iter()
                    .copied()
                    .filter(|p| current.residual(*p).abs() <= tol),
            );
            if inliers.len() < 3 {
                break;
            }
            current = match fixed {
                Some(r) => circle::gauss_newton(&inliers, current, Some(r), GAUSS_NEWTON_ITERS),
                None => {
                    let start = circle::taubin(&inliers, None).unwrap_or(current);
                    circle::gauss_newton(&inliers, start, None, GAUSS_NEWTON_ITERS)
                }
            };
        }
        (current.u.is_finite() && current.v.is_finite() && current.r > 0.0).then_some(current)
    }
}

/// The number of inliers of a circle and the sum of their residuals. `None`
/// when `best` has more inliers, or as many with a sum that is not larger.
/// The function stops as soon as this is sure: the sum only grows.
fn score(
    points: &[(f64, f64)],
    circle: &Circle,
    tol: f64,
    best: Option<(usize, f64)>,
) -> Option<(usize, f64)> {
    let mut count = 0;
    let mut sum = 0.0;
    for (rest, p) in (0..points.len()).rev().zip(points) {
        let e = circle.residual(*p).abs();
        if e <= tol {
            count += 1;
            sum += e;
        }
        if best.is_some_and(|(most, least)| {
            count + rest < most || (count + rest == most && sum >= least)
        }) {
            return None;
        }
    }
    Some((count, sum))
}

/// The derivative D[k] = Σ_j w_j (P[k+j] − P[k−j]) of a profile for the
/// samples `first`, `first + 1`, … It takes a block of samples together, so
/// the compiler makes vector code; the sum of each k has the order of j.
fn outward_derivative(profile: &[f64], kernel: &[f64], first: usize, out: &mut [f64]) {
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

impl Detector for D2 {
    fn method(&self) -> Method {
        Method::D2
    }

    /// The refined circle if it meets the §4.2 step 6 minimum requirements,
    /// otherwise nothing.
    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate> {
        self.refine(frame, roi, hints)
            .filter(|fit| fit.valid)
            .map(|fit| fit.candidate)
            .into_iter()
            .collect()
    }

    /// The edge points of the fit (FR-DET-012), valid or not. D2 is pure,
    /// so a second fit with the same arguments gives the same points.
    fn debug_detail(
        &self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        hints: &Hints,
        request: &DebugRequest,
    ) -> DetectorDebug {
        DetectorDebug {
            edges: if request.edges {
                self.refine(frame, roi, hints)
                    .map(|fit| fit.edges)
                    .unwrap_or_default()
            } else {
                Vec::new()
            },
            mask: None,
        }
    }
}

/// True when the median gradient of the edge points is at least
/// [`SHARP_GRADIENT`] of the contrast that D1 measured (FR-DET-021).
fn has_sharp_edge(fit: Option<&D2Fit>, hints: &Hints) -> bool {
    let contrast = hints.initial.and_then(|c| c.quality.contrast);
    let gradient = fit.and_then(|fit| {
        let mut gradients: Vec<f64> = fit.edges.iter().map(|edge| edge.gradient).collect();
        median(&mut gradients)
    });
    gradient
        .zip(contrast)
        .is_some_and(|(gradient, contrast)| gradient >= SHARP_GRADIENT * contrast)
}

/// The part of the confidence that comes from the RMS residual (§4.2
/// step 5): 1 without a residual, 0 from the limit for a disc of radius `r`.
fn residual_factor(residual_px: f64, r: f64) -> f64 {
    let zero = RESIDUAL_ZERO_CONFIDENCE_PX + RESIDUAL_ZERO_CONFIDENCE_FRAC * r;
    (1.0 - residual_px / zero).clamp(0.0, 1.0)
}

/// The initial centre and radius (§4.2 step 1): `Hints::initial`, else the
/// prediction with `r_expected`. A fixed radius overrides the radius.
fn initial_estimate(hints: &Hints, fixed: Option<f64>) -> Option<((f64, f64), f64)> {
    let (centre, r) = match (hints.initial, hints.predicted) {
        (Some(c), _) => ((c.u, c.v), fixed.unwrap_or(c.r)),
        (None, Some(p)) => (p, fixed.or(hints.r_expected)?),
        (None, None) => return None,
    };
    (centre.0.is_finite() && centre.1.is_finite() && r.is_finite() && r > 1.0)
        .then_some((centre, r))
}

enum RayOutcome {
    Edge { s: f64, gradient: f64, step: f64 },
    Weak,
    Ambiguous,
}

/// Sample positions along a ray, in units of [`STEP_PX`].
struct RayGeometry {
    /// Distance of sample 0 from the ray origin.
    s0: f64,
    samples: usize,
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
    fn new(r0: f64, band: f64, reach: f64) -> Option<Self> {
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
    fn s(&self, i: usize) -> f64 {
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

/// The sampling area: ROI ∩ frame, as the continuous range where bilinear
/// interpolation only touches pixels inside it.
struct Bounds {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    /// Largest x and y that bilinear sampling may use.
    fx_max: f64,
    fy_max: f64,
}

impl Bounds {
    fn new(frame: &LumaFrame<'_>, roi: &Roi) -> Option<Self> {
        let (x0, y0) = (roi.x0.min(frame.width), roi.y0.min(frame.height));
        let (x1, y1) = (roi.x1.min(frame.width), roi.y1.min(frame.height));
        (x1 >= x0 + 2 && y1 >= y0 + 2).then_some(Self {
            x0,
            y0,
            x1,
            y1,
            fx_max: f64::from(x1 - 1),
            fy_max: f64::from(y1 - 1),
        })
    }

    /// Width plus height: more than the distance of any two samples.
    fn half_perimeter(&self) -> f64 {
        f64::from(self.x1 - self.x0) + f64::from(self.y1 - self.y0)
    }

    /// The distance from `c` to the farthest position of the area.
    fn farthest(&self, c: (f64, f64)) -> f64 {
        let along = |c: f64, from: u32, to: f64| (c - f64::from(from)).abs().max((c - to).abs());
        libm::hypot(
            along(c.0, self.x0, self.fx_max),
            along(c.1, self.y0, self.fy_max),
        )
    }

    /// Bilinear sample at continuous (x, y); `None` outside the bounds.
    #[inline]
    fn sample(&self, frame: &LumaFrame<'_>, x: f64, y: f64) -> Option<f64> {
        // Pixel (x, y) is centred on (x, y) (docs/10 §2).
        let (fx, fy) = (x, y);
        if !(fx >= f64::from(self.x0)
            && fy >= f64::from(self.y0)
            && fx <= self.fx_max
            && fy <= self.fy_max)
        {
            return None;
        }
        // fx, fy ≥ 0 here, so truncation is the floor; the last column and
        // row interpolate with weight 1 towards the previous pixel pair.
        let ix = (fx as usize).min(self.x1 as usize - 2);
        let iy = (fy as usize).min(self.y1 as usize - 2);
        let tx = fx - ix as f64;
        let ty = fy - iy as f64;
        let stride = frame.stride as usize;
        let i = iy * stride + ix;
        let d = &frame.data[i..i + stride + 2];
        let (a, b) = (f64::from(d[0]), f64::from(d[1]));
        let (c, e) = (f64::from(d[stride]), f64::from(d[stride + 1]));
        let top = a + (b - a) * tx;
        let bottom = c + (e - c) * tx;
        Some(top + (bottom - top) * ty)
    }

    /// The samples at the positions of a block, equal to [`Self::sample`] of
    /// each position; `None` when a position is outside the bounds.
    #[inline]
    fn sample_block(
        &self,
        frame: &LumaFrame<'_>,
        at: &[(f64, f64); SAMPLE_BLOCK],
    ) -> Option<[f64; SAMPLE_BLOCK]> {
        let (x_min, y_min) = (f64::from(self.x0), f64::from(self.y0));
        let inside = at.iter().fold(true, |all, &(x, y)| {
            all & (x >= x_min) & (y >= y_min) & (x <= self.fx_max) & (y <= self.fy_max)
        });
        if !inside {
            return None;
        }
        let (ix_max, iy_max) = (self.x1 - 2, self.y1 - 2);
        let stride = frame.stride as usize;
        // The four pixels around each position, then the interpolation of all
        // positions as vector code.
        let mut pixels = [[0.0; SAMPLE_BLOCK]; 4];
        let mut fractions = [[0.0; SAMPLE_BLOCK]; 2];
        for (k, &(x, y)) in at.iter().enumerate() {
            let (ix, iy) = ((x as u32).min(ix_max), (y as u32).min(iy_max));
            fractions[0][k] = x - f64::from(ix);
            fractions[1][k] = y - f64::from(iy);
            let i = iy as usize * stride + ix as usize;
            let d = &frame.data[i..i + stride + 2];
            pixels[0][k] = f64::from(d[0]);
            pixels[1][k] = f64::from(d[1]);
            pixels[2][k] = f64::from(d[stride]);
            pixels[3][k] = f64::from(d[stride + 1]);
        }
        let ([a, b, c, e], [tx, ty]) = (&pixels, &fractions);
        Some(core::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * tx[k];
            let bottom = c[k] + (e[k] - c[k]) * tx[k];
            top + (bottom - top) * ty[k]
        }))
    }

    /// True if the circle extends beyond the sampling area.
    /// The area covers [x0 − ½, x1 − ½) × [y0 − ½, y1 − ½).
    fn cuts(&self, c: &Circle) -> bool {
        c.u - c.r < f64::from(self.x0) - 0.5
            || c.v - c.r < f64::from(self.y0) - 0.5
            || c.u + c.r > f64::from(self.x1) - 0.5
            || c.v + c.r > f64::from(self.y1) - 0.5
    }
}

/// Minimum of the derivative strictly between two sample indices.
fn valley(derivative: &[f64], a: usize, b: usize) -> f64 {
    derivative[a + 1..b]
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min)
}

/// The q-quantile (nearest rank) of `values`; reorders the slice.
fn quantile(values: &mut [f64], q: f64) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    let rank = (libm::round(q * (values.len() - 1) as f64) as usize).min(values.len() - 1);
    *values.select_nth_unstable_by(rank, f64::total_cmp).1
}

fn median(values: &mut [f64]) -> Option<f64> {
    (!values.is_empty()).then(|| quantile(values, 0.5))
}

/// Three distinct indices in 0..n (n ≥ 2; the third may repeat for n = 2,
/// which only the fixed-radius path uses and ignores).
fn distinct3(rng: &mut ChaCha8Rng, n: usize) -> [usize; 3] {
    let n64 = n as u64;
    let a = (rng.next_u64() % n64) as usize;
    let b = (a + 1 + (rng.next_u64() % (n64 - 1).max(1)) as usize) % n;
    let mut c = (rng.next_u64() % n64) as usize;
    for _ in 0..8 {
        if n < 3 || (c != a && c != b) {
            break;
        }
        c = (rng.next_u64() % n64) as usize;
    }
    [a, b, c]
}

#[cfg(test)]
#[path = "d2_tests.rs"]
mod tests;
