//! D1 — threshold blob with darkness-weighted sub-pixel moments
//! (FR-DET-001, docs/08 §4.1). Fast default primary detector.
//!
//! Pipeline inside the ROI: threshold (fixed / Otsu with hysteresis /
//! adaptive) → close → open → 8-connected components → size, circularity
//! and eccentricity filters → hole filling → weighted moments with
//! locally fitted paper and black levels → confidence. Candidates are
//! ranked with the shared docs/08 §5 selection score.
//!
//! Coordinates are raw image coordinates (docs/10 §2): the centre of
//! pixel (x, y) is (x, y), so moments use the pixel index directly.

mod plane;
pub mod threshold;

#[cfg(test)]
mod tests;

use super::binary::{self, BitMask, Component, FillScratch, LabelScratch, MorphScratch, Run};
use super::debug::{DebugRequest, DetectorDebug, MaskThumbnail};
use super::select::{rank_candidates, size_score};
use super::types::{Candidate, Detector, Hints, LumaFrame, Method, Quality, Roi, ThresholdState};
use crate::settings::AutoOr;
use crate::settings::{D1Settings, ThresholdMode};
use core::f64::consts::PI;
use plane::{robust_plane, Plane};

/// `k_close` when the scale (hence the ring-line width) is unknown
/// (docs/08 §4.1 step 3).
const K_CLOSE_FALLBACK: u32 = 5;
/// Smallest automatic `k_close` (docs/08 §4.1 step 3).
const K_CLOSE_MIN: u32 = 3;
/// Largest `k_close` the settings schema allows.
const K_CLOSE_MAX: u32 = 31;
/// `k_close = ceil(2.5 × ring_line_width_px)` (docs/08 §4.1 step 3).
const K_CLOSE_PER_LINE_WIDTH: f64 = 2.5;
/// Radius band around `r_expected` once the scale is locked (appendix A).
const LOCKED_RADIUS_BAND: f64 = 0.25;
/// Background annulus [1.2r, 1.5r] and foreground disk [0, 0.6r]
/// (docs/08 §4.1 step 7).
const BG_INNER: f64 = 1.2;
const BG_OUTER: f64 = 1.5;
const FG_OUTER: f64 = 0.6;
/// Weighted pixels extend this far outside the filled blob (docs/08
/// §4.1 step 7, refined: Q-DET-1).
const WEIGHT_MARGIN_PX: u32 = 3;
/// Pixels at least this far inside the filled blob get w = 1 (Q-DET-1).
const INTERIOR_BAND_PX: u32 = 3;
/// contrast_score = clamp(contrast / 60, 0, 1) (docs/08 §4.1 step 9).
const CONTRAST_FULL_SCALE: f64 = 60.0;
/// Below this paper − black difference the weights are meaningless and
/// the binary centroid is used.
const MIN_CONTRAST: f64 = 1.0;
/// Confidence factor for blobs touching the ROI or frame border
/// (docs/08 §4.1 step 8; value: Q-DET-2).
const BORDER_CONFIDENCE_FACTOR: f64 = 0.5;

/// Ring-line width as a fraction of the detection-reference radius, the
/// target-specific input of `k_close = auto` (docs/08 §4.1 step 3):
/// `ring_line_width_px = ratio × r_expected`. `None` for invalid input.
pub fn ring_line_ratio(ring_line_width_mm: f64, reference_diameter_mm: f64) -> Option<f64> {
    (ring_line_width_mm > 0.0 && reference_diameter_mm > 0.0)
        .then_some(2.0 * ring_line_width_mm / reference_diameter_mm)
        .filter(|r| r.is_finite())
}

/// The D1 detector: settings plus the target's ring-line ratio.
/// Implements FR-DET-001 (docs/08 §4.1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct D1 {
    pub settings: D1Settings,
    /// See [`ring_line_ratio`]; `None` uses the 5 px `k_close` fallback.
    pub ring_line_ratio: Option<f64>,
}

/// Diagnostics of one D1 run (A10: rejected blobs are counted).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct D1Report {
    /// Threshold state to carry into the next frame's [`Hints`].
    pub threshold: ThresholdState,
    /// Global threshold that produced the candidates (`None` in adaptive
    /// mode or when no threshold could be found).
    pub level: Option<u8>,
    /// Connected components after morphology (summed over the Otsu
    /// retry, as are the rejection counters).
    pub components: u32,
    pub rejected_size: u32,
    pub rejected_circularity: u32,
    pub rejected_eccentricity: u32,
}

/// Reusable buffers; keeping one per vision worker avoids per-frame
/// allocation.
#[derive(Clone, Debug, Default)]
pub struct D1Scratch {
    mask: BitMask,
    integral: Vec<u32>,
    morph: MorphScratch,
    labels: LabelScratch,
    components: Vec<Component>,
    fill: FillScratch,
    filled: Vec<Run>,
    local: BitMask,
    interior: BitMask,
    region: BitMask,
    row_runs: Vec<Run>,
}

enum Reject {
    Size,
    Circularity,
    Eccentricity,
}

/// A blob's filled mask on a padded local grid (`scratch.local`) with
/// its frame origin, filled area, binary centroid and eccentricity.
struct Blob {
    ox: i64,
    oy: i64,
    area: f64,
    cx: f64,
    cy: f64,
    eccentricity: f64,
}

impl D1Scratch {
    /// The final threshold mask of the last run, after closing and
    /// opening. It covers the ROI of that run, clipped to the frame
    /// (FR-DET-012).
    pub fn mask(&self) -> &BitMask {
        &self.mask
    }
}

/// The ROI clipped to the frame, as D1 uses it.
pub(crate) fn clip_roi(frame: &LumaFrame<'_>, roi: &Roi) -> Roi {
    Roi {
        x0: roi.x0.min(frame.width),
        y0: roi.y0.min(frame.height),
        x1: roi.x1.min(frame.width),
        y1: roi.y1.min(frame.height),
    }
}

impl D1 {
    pub fn new(settings: D1Settings) -> Self {
        Self {
            settings,
            ring_line_ratio: None,
        }
    }

    pub fn with_ring_line_ratio(mut self, ratio: Option<f64>) -> Self {
        self.ring_line_ratio = ratio;
        self
    }

    /// Effective closing kernel (docs/08 §4.1 step 3): the configured
    /// value, or `max(3, ceil(2.5 × ring_line_width_px))` rounded up to
    /// odd, or 5 px when the scale is unknown.
    pub fn k_close(&self, r_expected: Option<f64>) -> u32 {
        match self.settings.k_close {
            AutoOr::Value(k) => k,
            AutoOr::Auto => match (self.ring_line_ratio, r_expected) {
                (Some(ratio), Some(r)) if ratio * r > 0.0 => {
                    let k = libm::ceil(K_CLOSE_PER_LINE_WIDTH * ratio * r);
                    let k = (k.min(f64::from(K_CLOSE_MAX)) as u32).max(K_CLOSE_MIN);
                    (k | 1).min(K_CLOSE_MAX)
                }
                _ => K_CLOSE_FALLBACK,
            },
        }
    }

    /// Accepted radius range: the limits of the user (FR-DET-017), else
    /// ±25 % around `r_expected` once the scale is
    /// locked, otherwise `d1.r_min_pct`..`d1.r_max_pct` of the frame
    /// `width` (appendix A, FR-DET-001).
    pub fn radius_limits(&self, r_expected: Option<f64>, width: u32) -> (f64, f64) {
        if let Some(limits) = self.settings.manual_radius_px(width) {
            return limits;
        }
        match r_expected.filter(|r| *r > 0.0 && r.is_finite()) {
            Some(r) => (
                r * (1.0 - LOCKED_RADIUS_BAND),
                r * (1.0 + LOCKED_RADIUS_BAND),
            ),
            None => (self.settings.r_min_px(width), self.settings.r_max_px(width)),
        }
    }

    /// The half side of the window of the local mean: r_expected, or the
    /// largest radius that the user set. `None` when no radius is known.
    pub fn window_radius(&self, r_expected: Option<f64>, width: u32) -> Option<f64> {
        r_expected.or_else(|| {
            self.settings
                .manual_radius_px(width)
                .map(|(_, r_max)| r_max)
        })
    }

    /// Runs D1 in `roi` (clipped to the frame), appending candidates best
    /// first to `out` (cleared first). Returns the threshold state for
    /// the next frame and rejection counters. Implements FR-DET-001.
    pub fn detect_with(
        &self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        hints: &Hints,
        scratch: &mut D1Scratch,
        out: &mut Vec<Candidate>,
    ) -> D1Report {
        out.clear();
        let mut report = D1Report {
            threshold: hints.threshold,
            ..D1Report::default()
        };
        let roi = clip_roi(frame, roi);
        if roi.is_empty() {
            return report;
        }
        let r_expected = hints.r_expected.filter(|r| *r > 0.0 && r.is_finite());

        // Steps 1–2: threshold and mask.
        let adaptive_half = match self.settings.threshold_mode {
            ThresholdMode::Adaptive => self
                .window_radius(r_expected, frame.width)
                .map(|r| libm::round(r) as usize),
            _ => None,
        };
        if let Some(half) = adaptive_half {
            threshold::adaptive_mask(
                frame,
                &roi,
                half.max(1),
                self.settings.adaptive_c,
                &mut scratch.integral,
                &mut scratch.mask,
            );
            self.segment(frame, &roi, hints, scratch, out, &mut report);
        } else if self.settings.threshold_mode == ThresholdMode::Fixed {
            let level = self.settings.threshold;
            report.threshold = ThresholdState { level: Some(level) };
            report.level = Some(level);
            threshold::global_mask(frame, &roi, level, &mut scratch.mask);
            self.segment(frame, &roi, hints, scratch, out, &mut report);
        } else {
            // Otsu, also the adaptive fallback without a scale (Q-DET-4).
            let mut hist = threshold::roi_histogram(frame, &roi);
            if let Some(otsu) = threshold::otsu_threshold(&hist) {
                report.threshold = threshold::otsu_hysteresis(hints.threshold, otsu);
            }
            let Some(level) = report.threshold.level else {
                return report;
            };
            report.level = Some(level);
            threshold::global_mask(frame, &roi, level, &mut scratch.mask);
            self.segment(frame, &roi, hints, scratch, out, &mut report);
            // When the dark disk is a tiny fraction of the ROI (acquire
            // mode) and the light is uneven, Otsu can split the paper
            // instead. Retry once with Otsu of the darker class (Q-DET-6).
            if out.iter().all(|c| c.confidence <= 0.0) {
                hist[level as usize..].fill(0);
                if let Some(lower) = threshold::otsu_threshold(&hist).filter(|t| *t < level) {
                    out.clear();
                    report.level = Some(lower);
                    threshold::global_mask(frame, &roi, lower, &mut scratch.mask);
                    self.segment(frame, &roi, hints, scratch, out, &mut report);
                }
            }
        }
        rank_candidates(out, hints);
        report
    }

    /// [`Self::detect_with`] with the fixed threshold `level` in place of
    /// the threshold of the settings. Adds the candidates to `out`.
    pub(crate) fn detect_below(
        &self,
        frame: &LumaFrame<'_>,
        level: u8,
        hints: &Hints,
        scratch: &mut D1Scratch,
        out: &mut Vec<Candidate>,
    ) {
        let roi = frame.full_roi();
        threshold::global_mask(frame, &roi, level, &mut scratch.mask);
        self.segment(frame, &roi, hints, scratch, out, &mut D1Report::default());
    }

    /// Steps 3–9 on the mask in `scratch.mask`, appending to `out`.
    fn segment(
        &self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        hints: &Hints,
        scratch: &mut D1Scratch,
        out: &mut Vec<Candidate>,
        report: &mut D1Report,
    ) {
        let r_expected = hints.r_expected.filter(|r| *r > 0.0 && r.is_finite());
        // Steps 3–5: morphology and components.
        let k_close = self.k_close(r_expected);
        binary::close(&mut scratch.mask, k_close, &mut scratch.morph);
        binary::open(&mut scratch.mask, self.settings.k_open, &mut scratch.morph);
        binary::label(&scratch.mask, &mut scratch.labels, &mut scratch.components);
        report.components += scratch.components.len() as u32;

        // Steps 6–9 per component.
        let (r_min, r_max) = self.radius_limits(r_expected, frame.width);
        let (a_min, a_max) = (PI * r_min * r_min, PI * r_max * r_max);
        let components = core::mem::take(&mut scratch.components);
        for comp in &components {
            let bbox_area = f64::from(comp.x1 - comp.x0 + 1) * f64::from(comp.y1 - comp.y0 + 1);
            // Filling holes only adds pixels, and never beyond the bbox.
            if f64::from(comp.area) > a_max || bbox_area < a_min {
                report.rejected_size += 1;
                continue;
            }
            match self.measure(frame, roi, comp, (a_min, a_max), hints, scratch) {
                Ok(candidate) => out.push(candidate),
                Err(Reject::Size) => report.rejected_size += 1,
                Err(Reject::Circularity) => report.rejected_circularity += 1,
                Err(Reject::Eccentricity) => report.rejected_eccentricity += 1,
            }
        }
        scratch.components = components;
    }

    /// Steps 6–9 for one component.
    fn measure(
        &self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        comp: &Component,
        (a_min, a_max): (f64, f64),
        hints: &Hints,
        scratch: &mut D1Scratch,
    ) -> Result<Candidate, Reject> {
        let blob = fill_blob(roi, comp, scratch);
        if blob.area < a_min || blob.area > a_max {
            return Err(Reject::Size);
        }
        let (rw, rh) = (roi.width(), roi.height());
        let border = comp.x0 == 0 || comp.y0 == 0 || comp.x1 + 1 == rw || comp.y1 + 1 == rh;

        // Step 6: shape filters; border blobs are exempt (step 8, Q-DET-2).
        let perimeter = binary::outer_perimeter(&scratch.local);
        let circularity = if perimeter > 0.0 {
            (4.0 * PI * blob.area / (perimeter * perimeter)).min(1.0)
        } else {
            0.0
        };
        let eccentricity = blob.eccentricity;
        if !border {
            if circularity < self.settings.min_circularity {
                return Err(Reject::Circularity);
            }
            if eccentricity > self.settings.max_eccentricity {
                return Err(Reject::Eccentricity);
            }
        }

        // Step 7: weighted moments with local paper and black planes.
        let r0 = libm::sqrt(blob.area / PI);
        let bg = robust_plane(frame, roi, (blob.cx, blob.cy), BG_INNER * r0, BG_OUTER * r0);
        let fg = robust_plane(frame, roi, (blob.cx, blob.cy), 0.0, FG_OUTER * r0);
        let contrast = match (bg, fg) {
            (Some(bg), Some(fg)) => bg.at(blob.cx, blob.cy) - fg.at(blob.cx, blob.cy),
            _ => 0.0,
        };
        let (u, v, mass) = match (bg, fg) {
            (Some(bg), Some(fg)) if contrast >= MIN_CONTRAST => {
                weighted_moments(frame, roi, &blob, &bg, &fg, scratch)
            }
            _ => (blob.cx, blob.cy, blob.area),
        };
        let r = libm::sqrt(mass / PI);

        // Step 9: confidence.
        let circularity_score = if border { 1.0 } else { circularity };
        let contrast_score = (contrast / CONTRAST_FULL_SCALE).clamp(0.0, 1.0);
        let border_factor = if border {
            BORDER_CONFIDENCE_FACTOR
        } else {
            1.0
        };
        let confidence =
            circularity_score * contrast_score * size_score(r, hints.r_expected) * border_factor;
        let coverage = hints
            .r_expected
            .filter(|re| *re > 0.0)
            .map(|re| (mass / (PI * re * re)).min(1.0));
        Ok(Candidate {
            u,
            v,
            r,
            confidence: confidence.clamp(0.0, 1.0),
            method: Method::D1,
            quality: Quality {
                circularity: Some(circularity),
                axis_ratio: (!border)
                    .then(|| libm::sqrt((1.0 - eccentricity * eccentricity).max(0.0))),
                residual_px: None,
                coverage,
                contrast: Some(contrast),
                border_touch: border,
                inliers: None,
                look: None,
                middle: bg.zip(fg).map(|(bg, fg)| {
                    let level = (bg.at(blob.cx, blob.cy) + fg.at(blob.cx, blob.cy)) / 2.0;
                    libm::round(level).clamp(1.0, 255.0) as u8
                }),
                methods: 0,
            },
        })
    }
}

impl Detector for D1 {
    fn method(&self) -> Method {
        Method::D1
    }

    /// Allocating convenience wrapper over [`D1::detect_with`]; the
    /// updated threshold state is discarded.
    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate> {
        let mut out = Vec::new();
        self.detect_with(frame, roi, hints, &mut D1Scratch::default(), &mut out);
        out
    }

    /// The threshold mask thumbnail (FR-DET-012). Runs D1 again on fresh
    /// buffers; D1 is pure, so the mask is the same.
    fn debug_detail(
        &self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        hints: &Hints,
        request: &DebugRequest,
    ) -> DetectorDebug {
        if !request.mask {
            return DetectorDebug::default();
        }
        let mut scratch = D1Scratch::default();
        self.detect_with(frame, roi, hints, &mut scratch, &mut Vec::new());
        DetectorDebug {
            edges: Vec::new(),
            mask: Some(MaskThumbnail::from_mask(
                scratch.mask(),
                clip_roi(frame, roi),
                request.mask_max_side,
            )),
        }
    }
}

/// Σ_{x=0}^{m} x² for m ≥ −1.
fn sum_squares(m: f64) -> f64 {
    m * (m + 1.0) * (2.0 * m + 1.0) / 6.0
}

/// Fills the holes of `comp`, rasterises the filled blob onto a local
/// grid padded by the weight margin (`scratch.local`), and returns its
/// area, binary centroid and second-moment eccentricity √(1 − λ₂/λ₁)
/// (docs/08 §4.1 step 6).
fn fill_blob(roi: &Roi, comp: &Component, scratch: &mut D1Scratch) -> Blob {
    binary::fill_holes(
        scratch.labels.runs_of(comp),
        &mut scratch.fill,
        &mut scratch.filled,
    );
    let pad = WEIGHT_MARGIN_PX as usize + 1;
    let (cw, ch) = (
        (comp.x1 - comp.x0 + 1) as usize,
        (comp.y1 - comp.y0 + 1) as usize,
    );
    scratch.local.reset(cw + 2 * pad, ch + 2 * pad);
    // Moments in bbox-relative pixel indices (small numbers).
    let (mut n, mut sx, mut sy, mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for run in &scratch.filled {
        let (a, b) = (run.x0 - comp.x0, run.x1 - comp.x0);
        let y = run.y - comp.y0;
        scratch
            .local
            .set_span(y as usize + pad, a as usize + pad, b as usize + pad);
        let (a, b, y) = (f64::from(a), f64::from(b), f64::from(y));
        let count = b - a;
        let row_sx = count * (a + b - 1.0) / 2.0;
        n += count;
        sx += row_sx;
        sy += count * y;
        sxx += sum_squares(b - 1.0) - sum_squares(a - 1.0);
        syy += count * y * y;
        sxy += row_sx * y;
    }
    let area = n.max(1.0);
    let (mx, my) = (sx / area, sy / area);
    let (cxx, cyy, cxy) = (
        sxx / area - mx * mx,
        syy / area - my * my,
        sxy / area - mx * my,
    );
    let (mean, diff) = ((cxx + cyy) / 2.0, (cxx - cyy) / 2.0);
    let root = libm::sqrt(diff * diff + cxy * cxy);
    let (l1, l2) = (mean + root, mean - root);
    let eccentricity = if l1 > 0.0 {
        libm::sqrt((1.0 - l2 / l1).clamp(0.0, 1.0))
    } else {
        0.0
    };
    let ox = i64::from(roi.x0) + i64::from(comp.x0) - pad as i64;
    let oy = i64::from(roi.y0) + i64::from(comp.y0) - pad as i64;
    Blob {
        ox,
        oy,
        area: n,
        cx: f64::from(roi.x0 + comp.x0) + mx,
        cy: f64::from(roi.y0 + comp.y0) + my,
        eccentricity,
    }
}

/// Darkness-weighted centre and mass (docs/08 §4.1 step 7): pixels deep
/// inside the filled blob weigh 1, pixels near its edge weigh their
/// fractional coverage `clamp((bg − I)/(bg − fg), 0, 1)` against the
/// locally fitted paper and black planes.
fn weighted_moments(
    frame: &LumaFrame<'_>,
    roi: &Roi,
    blob: &Blob,
    bg: &Plane,
    fg: &Plane,
    scratch: &mut D1Scratch,
) -> (f64, f64, f64) {
    binary::erode(
        &scratch.local,
        &mut scratch.interior,
        2 * INTERIOR_BAND_PX + 1,
        &mut scratch.morph,
    );
    binary::dilate(
        &scratch.local,
        &mut scratch.region,
        2 * WEIGHT_MARGIN_PX + 1,
        &mut scratch.morph,
    );
    let (mut m0, mut mx, mut my) = (0.0, 0.0, 0.0);
    for ly in 0..scratch.region.height() {
        let y = blob.oy + ly as i64;
        if y < i64::from(roi.y0) || y >= i64::from(roi.y1) {
            continue;
        }
        let row = y as usize * frame.stride as usize;
        let yc = y as f64;
        scratch.row_runs.clear();
        binary::row_runs(&scratch.region, ly, &mut scratch.row_runs);
        for run in &scratch.row_runs {
            // Clip the run to the ROI.
            let lo = (i64::from(roi.x0) - blob.ox).max(i64::from(run.x0));
            let hi = (i64::from(roi.x1) - blob.ox).min(i64::from(run.x1));
            for lx in lo..hi {
                let x = (blob.ox + lx) as usize;
                let xc = x as f64;
                let weight = if scratch.interior.get(lx as usize, ly) {
                    1.0
                } else {
                    let paper = bg.at(xc, yc);
                    let span = paper - fg.at(xc, yc);
                    if span < MIN_CONTRAST {
                        f64::from(u8::from(scratch.local.get(lx as usize, ly)))
                    } else {
                        ((paper - f64::from(frame.data[row + x])) / span).clamp(0.0, 1.0)
                    }
                };
                m0 += weight;
                mx += weight * xc;
                my += weight * yc;
            }
        }
    }
    if m0 <= 0.0 {
        return (blob.cx, blob.cy, blob.area);
    }
    (mx / m0, my / m0, m0)
}
