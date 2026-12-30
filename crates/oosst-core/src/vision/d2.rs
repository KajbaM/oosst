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

use super::d1::clip_roi;
use super::debug::{DebugRequest, DetectorDebug};
use super::denoise::fine_noise_level;
use super::reduced::Reduced;
use super::types::{Candidate, Detector, Hints, LumaFrame, Method, Quality, Roi};
use crate::settings::{D2Settings, FixedRadius, Settings};
use area::Bounds;
use rays::RayGeometry;

mod area;
mod rays;
mod robust;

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

#[cfg(test)]
#[path = "d2_tests.rs"]
mod tests;
