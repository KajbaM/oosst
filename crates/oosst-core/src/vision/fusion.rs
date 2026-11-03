//! Detector fusion: `single`, `cascade` and `consensus` (FR-DET-005,
//! docs/08 §5), with candidate selection when several blobs qualify
//! (FR-DET-006).
//!
//! [`FusedDetector`] holds any set of [`Detector`]s keyed by their
//! [`Method`] and is itself a [`Detector`], so the tracker treats it as one.
//! [`FusedDetector::run`] also returns the method bitmask and every
//! method's raw candidates for the debug view (docs/08 §8).

use super::types::{Candidate, Detector, Hints, LumaFrame, Method, Roi};
use crate::settings::{DetectorId, DetectorSettings, Fusion};

/// Confidence factor applied to the cascade's initial estimate when D2 does
/// not give a valid refinement (docs/08 §5 "reduced confidence"; docs/21
/// A-DET-4).
pub const CASCADE_FALLBACK_CONFIDENCE: f64 = 0.5;
/// Consensus agreement radius τ = max(TAU_MIN_PX, TAU_RADIUS_FRAC · r).
const TAU_MIN_PX: f64 = 1.5;
const TAU_RADIUS_FRAC: f64 = 0.03;
/// Consensus output confidence factor when fewer than two methods agree.
const LONE_CONFIDENCE: f64 = 0.5;
/// Per-method centre variances in px² (docs/08 §5).
const D1_VARIANCE_FLOOR: f64 = 0.01;
const D3_VARIANCE: f64 = 1.0;
const D4_VARIANCE: f64 = 0.25;
/// Lower bound for any variance so a perfect D2 fit cannot take an
/// infinite weight.
const MIN_VARIANCE: f64 = 1e-4;
/// Candidate selection weights and size tolerance (docs/08 §5).
const SELECT_CONFIDENCE: f64 = 0.4;
const SELECT_SIZE: f64 = 0.3;
const SELECT_PROXIMITY: f64 = 0.3;
const SIZE_TOLERANCE: f64 = 0.25;
const NO_PREDICTION_PROXIMITY: f64 = 0.5;

/// The candidates one method produced on this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct MethodResult {
    pub method: Method,
    pub candidates: Vec<Candidate>,
}

/// One fused detection plus its provenance (FR-DET-005, docs/08 §5, §8.1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FusionOutput {
    /// The fused candidate; its `quality.methods` repeats `methods`.
    pub fused: Option<Candidate>,
    /// Bitmask of the methods behind `fused` (D1=1, D2=2, D3=4, D4=8).
    pub methods: u8,
    /// Every method that ran, in run order, with all its candidates.
    pub per_method: Vec<MethodResult>,
}

/// Runs a set of detectors under the `detector.*` fusion settings
/// (FR-DET-005, docs/08 §5). Detectors are looked up by [`Method`]; a
/// method that is configured but missing is skipped.
pub struct FusedDetector {
    settings: DetectorSettings,
    detectors: Vec<Box<dyn Detector + Send>>,
}

impl FusedDetector {
    pub fn new(settings: DetectorSettings, detectors: Vec<Box<dyn Detector + Send>>) -> Self {
        Self {
            settings,
            detectors,
        }
    }

    pub fn settings(&self) -> &DetectorSettings {
        &self.settings
    }

    fn get(&self, method: Method) -> Option<&(dyn Detector + Send)> {
        self.detectors
            .iter()
            .find(|d| d.method() == method)
            .map(|d| d.as_ref())
    }

    /// Runs one method, records its candidates and returns the selected one.
    fn run_one(
        &self,
        method: Method,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        hints: &Hints,
        out: &mut FusionOutput,
    ) -> Option<Candidate> {
        let detector = self.get(method)?;
        let candidates = detector.detect(frame, roi, hints);
        let best = select(&candidates, hints);
        out.per_method.push(MethodResult { method, candidates });
        best
    }

    /// Detects and fuses (docs/08 §5).
    pub fn run(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> FusionOutput {
        let mut out = FusionOutput::default();
        match self.settings.fusion {
            Fusion::Single => self.single(frame, roi, hints, &mut out),
            Fusion::Cascade => self.cascade(frame, roi, hints, &mut out),
            Fusion::Consensus => self.consensus(frame, roi, hints, &mut out),
        }
        if let Some(fused) = out.fused.as_mut() {
            fused.quality.methods = out.methods;
        }
        out
    }

    /// `single`: only `detector.primary`. D2 refines `hints.initial` (the
    /// previous result) or the prediction.
    fn single(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints, out: &mut FusionOutput) {
        let method = method_of(self.settings.primary);
        if let Some(best) = self.run_one(method, frame, roi, hints, out) {
            out.methods = method.bit();
            out.fused = Some(best);
        }
    }

    /// `cascade`: D1, or D3 if D1 finds nothing, gives the initial
    /// estimate; D2 refines it. Output D2 if valid, else the initial
    /// estimate with reduced confidence.
    fn cascade(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints, out: &mut FusionOutput) {
        let initial = [Method::D1, Method::D3]
            .into_iter()
            .find_map(|m| self.run_one(m, frame, roi, hints, out));
        let Some(initial) = initial else { return };
        let refine_hints = Hints {
            initial: Some(initial),
            ..*hints
        };
        let refined = self
            .get(Method::D2)
            .map(|_| self.run_one(Method::D2, frame, roi, &refine_hints, out));
        match refined {
            Some(Some(d2)) => {
                out.methods = initial.method.bit() | Method::D2.bit();
                out.fused = Some(d2);
            }
            Some(None) => {
                out.methods = initial.method.bit();
                out.fused = Some(Candidate {
                    confidence: initial.confidence * CASCADE_FALLBACK_CONFIDENCE,
                    ..initial
                });
            }
            // No D2 configured: the initial estimate is the result.
            None => {
                out.methods = initial.method.bit();
                out.fused = Some(initial);
            }
        }
    }

    /// `consensus`: run `detector.consensus_set`, discard candidates
    /// farther than τ from the median centre, output the inverse-variance
    /// weighted mean; halve the confidence if fewer than two agree.
    fn consensus(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints, out: &mut FusionOutput) {
        let set: Vec<Method> = self
            .settings
            .consensus_set
            .iter()
            .map(|&id| method_of(id))
            .collect();
        let mut results: Vec<Candidate> = set
            .iter()
            .filter(|&&m| m != Method::D2)
            .filter_map(|&m| self.run_one(m, frame, roi, hints, out))
            .collect();
        if set.contains(&Method::D2) {
            // D2 refines the best other result, or the caller's estimate.
            let initial = select(&results, hints).or(hints.initial);
            let refine_hints = Hints { initial, ..*hints };
            if let Some(d2) = self.run_one(Method::D2, frame, roi, &refine_hints, out) {
                results.push(d2);
            }
        }
        if results.is_empty() {
            return;
        }
        let mut us: Vec<f64> = results.iter().map(|c| c.u).collect();
        let mut vs: Vec<f64> = results.iter().map(|c| c.v).collect();
        let mut rs: Vec<f64> = results.iter().map(|c| c.r).collect();
        let (mu, mv, mr) = (median(&mut us), median(&mut vs), median(&mut rs));
        let tau = TAU_MIN_PX.max(TAU_RADIUS_FRAC * mr);
        let mut agree: Vec<Candidate> = results
            .iter()
            .copied()
            .filter(|c| libm::hypot(c.u - mu, c.v - mv) <= tau)
            .collect();
        if agree.is_empty() {
            // Two far-apart candidates: keep the most precise one alone
            // (docs/21 A-DET-4).
            if let Some(best) = results
                .iter()
                .copied()
                .min_by(|a, b| variance(a).total_cmp(&variance(b)))
            {
                agree.push(best);
            }
        }
        let (mut sw, mut su, mut sv, mut sr, mut sc) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for c in &agree {
            let w = 1.0 / variance(c);
            sw += w;
            su += w * c.u;
            sv += w * c.v;
            sr += w * c.r;
            sc += w * c.confidence;
        }
        let Some(lead) = agree
            .iter()
            .copied()
            .min_by(|a, b| variance(a).total_cmp(&variance(b)))
        else {
            return;
        };
        let factor = if agree.len() < 2 {
            LONE_CONFIDENCE
        } else {
            1.0
        };
        out.methods = agree.iter().fold(0, |bits, c| bits | c.method.bit());
        out.fused = Some(Candidate {
            u: su / sw,
            v: sv / sw,
            r: sr / sw,
            confidence: (sc / sw * factor).clamp(0.0, 1.0),
            method: lead.method,
            quality: super::types::Quality {
                border_touch: agree.iter().any(|c| c.quality.border_touch),
                ..lead.quality
            },
        });
    }
}

impl Detector for FusedDetector {
    /// The configured primary method; the full method bitmask is in
    /// [`FusedDetector::run`].
    fn method(&self) -> Method {
        method_of(self.settings.primary)
    }

    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate> {
        self.run(frame, roi, hints).fused.into_iter().collect()
    }
}

/// The [`Method`] of a settings detector id.
pub fn method_of(id: DetectorId) -> Method {
    match id {
        DetectorId::D1 => Method::D1,
        DetectorId::D2 => Method::D2,
        DetectorId::D3 => Method::D3,
        DetectorId::D4 => Method::D4,
    }
}

/// Centre variance of a candidate in px² (docs/08 §5 consensus table).
pub fn variance(c: &Candidate) -> f64 {
    let v = match c.method {
        Method::D1 => {
            let r = c.r.max(1.0);
            0.25 / (2.0 * core::f64::consts::PI * r) + D1_VARIANCE_FLOOR
        }
        Method::D2 => match (c.quality.residual_px, c.quality.inliers) {
            (Some(res), Some(n)) if n > 0 => res * res / f64::from(n),
            _ => D3_VARIANCE,
        },
        Method::D3 => D3_VARIANCE,
        Method::D4 => D4_VARIANCE,
    };
    v.max(MIN_VARIANCE)
}

/// Candidate selection score (FR-DET-006, docs/08 §5):
/// 0.4·confidence + 0.3·size_score + 0.3·proximity_score.
// TODO: use vision::select once merged (shared with D1).
fn selection_score(c: &Candidate, hints: &Hints) -> f64 {
    let expected = hints.r_expected.filter(|r| *r > 0.0);
    let size = expected.map_or(1.0, |re| {
        1.0 - ((c.r - re).abs() / (SIZE_TOLERANCE * re)).min(1.0)
    });
    let proximity = hints.predicted.map_or(NO_PREDICTION_PROXIMITY, |(pu, pv)| {
        let scale = 2.0 * expected.unwrap_or(c.r).max(1.0);
        1.0 - (libm::hypot(c.u - pu, c.v - pv) / scale).min(1.0)
    });
    SELECT_CONFIDENCE * c.confidence + SELECT_SIZE * size + SELECT_PROXIMITY * proximity
}

/// The highest-scoring candidate; ties keep the detector's order.
fn select(candidates: &[Candidate], hints: &Hints) -> Option<Candidate> {
    let mut best: Option<(f64, Candidate)> = None;
    for c in candidates {
        let score = selection_score(c, hints);
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, *c));
        }
    }
    best.map(|(_, c)| c)
}

/// Median; the mean of the middle two for an even count.
fn median(values: &mut [f64]) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    let n = values.len();
    if n == 0 {
        return f64::NAN;
    }
    if n % 2 == 1 {
        values[n / 2]
    } else {
        0.5 * (values[n / 2 - 1] + values[n / 2])
    }
}

#[cfg(test)]
#[path = "fusion_tests.rs"]
mod tests;
