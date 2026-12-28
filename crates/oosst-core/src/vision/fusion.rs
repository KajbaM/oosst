//! Detector fusion: `single`, `cascade` and `consensus` (FR-DET-005,
//! docs/08 §5), with candidate selection when several blobs qualify
//! (FR-DET-006).
//!
//! [`FusedDetector`] holds any set of [`Detector`]s keyed by their
//! [`Method`] and is itself a [`Detector`], so the tracker treats it as one.
//! [`FusedDetector::run`] also returns the method bitmask and every
//! method's raw candidates for the debug view (docs/08 §8).
//!
//! The detector also keeps [`FusionStats`]: how often each method ran,
//! found a candidate and contributed to the result, and — with an injected
//! microsecond clock ([`FusedDetector::with_clock`]; the core reads no
//! clock itself, AGENTS.md A1) — how long it took. The stats are plain
//! counters owned by the caller's thread (no locks, AGENTS.md A4); the
//! station publishes copies for the performance endpoint so the cost of a
//! fusion choice is visible (FR-SET-004).

use super::debug::{DebugFrame, DebugRequest, DetectionDebug, DetectorDebug, MethodDebug};
use super::denoise::Denoise;
use super::select;
use super::types::{Candidate, Detector, Hints, LumaFrame, Method, Roi};
use crate::settings::{DetectorId, DetectorSettings, Fusion};
use serde::Serialize;
use std::cell::{Cell, RefCell};

/// Confidence factor applied to the cascade's initial estimate when D2 does
/// not give a valid refinement (docs/08 §5 "reduced confidence"; docs/21
/// A-DET-4).
pub const CASCADE_FALLBACK_CONFIDENCE: f64 = 0.5;
/// The cascade keeps D1's centre when D2 moves it by more than
/// max(DISAGREE_MIN_PX, DISAGREE_RADIUS_FRAC · r) and is less confident.
const DISAGREE_MIN_PX: f64 = 1.0;
const DISAGREE_RADIUS_FRAC: f64 = 0.01;
/// Consensus agreement radius τ = max(TAU_MIN_PX, TAU_RADIUS_FRAC · r).
const TAU_MIN_PX: f64 = 1.5;
const TAU_RADIUS_FRAC: f64 = 0.03;
/// Consensus output confidence factor when fewer than two methods agree.
const LONE_CONFIDENCE: f64 = 0.5;
/// Per-method centre variances in px² (docs/08 §5).
const D1_VARIANCE_FLOOR: f64 = 0.01;
const D3_VARIANCE: f64 = 1.0;
/// Lower bound for any variance so a perfect D2 fit cannot take an
/// infinite weight.
const MIN_VARIANCE: f64 = 1e-4;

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
    /// Bitmask of the methods behind `fused` (D1=1, D2=2, D3=4).
    pub methods: u8,
    /// Every method that ran, in run order, with all its candidates.
    pub per_method: Vec<MethodResult>,
}

/// Work counters of one detection method under fusion (FR-SET-004).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct MethodStats {
    /// Times the method ran.
    pub runs: u64,
    /// Runs that returned at least one candidate.
    pub found: u64,
    /// Fused results this method contributed to (its bit in `methods`).
    pub used: u64,
    /// Total time spent in the method, µs (0 without a clock).
    pub busy_us: u64,
    /// Times the settings asked for the method but no detector for it was
    /// configured (for example D2 without a D2 detector); counted, never
    /// silent (AGENTS.md A10).
    pub unavailable: u64,
}

impl MethodStats {
    /// Mean time per run, µs.
    pub fn mean_us(&self) -> f64 {
        if self.runs == 0 {
            0.0
        } else {
            self.busy_us as f64 / self.runs as f64
        }
    }
}

/// The newest run of one method (FR-DET-014).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LastRun {
    /// Detector calls since this run; 0 if the method ran in the last call.
    pub calls_ago: u64,
    /// The candidate that fusion selected; `None` if the method found no
    /// disc.
    pub best: Option<Candidate>,
}

/// The call number of a run and the candidate that fusion selected.
type NumberedRun = (u64, Option<Candidate>);

/// Counters of a [`FusedDetector`] since it was built or last reset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct FusionStats {
    /// Fusion runs (detector calls; the tracker may call twice on one frame
    /// when it re-acquires after a lost track).
    pub calls: u64,
    /// Calls that produced a fused candidate.
    pub fused: u64,
    /// Total time of all calls including fusion overhead, µs.
    pub busy_us: u64,
    pub d1: MethodStats,
    pub d2: MethodStats,
    pub d3: MethodStats,
}

impl FusionStats {
    pub fn method(&self, method: Method) -> &MethodStats {
        match method {
            Method::D1 => &self.d1,
            Method::D2 => &self.d2,
            Method::D3 => &self.d3,
        }
    }

    fn method_mut(&mut self, method: Method) -> &mut MethodStats {
        match method {
            Method::D1 => &mut self.d1,
            Method::D2 => &mut self.d2,
            Method::D3 => &mut self.d3,
        }
    }
}

/// A monotonic microsecond clock injected by the caller (the core reads no
/// clock itself, AGENTS.md A1).
pub type Clock = Box<dyn Fn() -> u64 + Send>;

/// Runs a set of detectors under the `detector.*` fusion settings
/// (FR-DET-005, docs/08 §5). Detectors are looked up by [`Method`]; a
/// method that is configured but missing is skipped and counted in
/// [`MethodStats::unavailable`].
pub struct FusedDetector {
    settings: DetectorSettings,
    detectors: Vec<Box<dyn Detector + Send>>,
    clock: Option<Clock>,
    stats: RefCell<FusionStats>,
    /// The call number and the selected candidate of the newest run of D1,
    /// D2 and D3 (FR-DET-014).
    last: Cell<[Option<NumberedRun>; 3]>,
    /// Armed by [`Self::request_debug`]; the per-frame path reads only
    /// this flag (FR-DET-012).
    debug_armed: Cell<bool>,
    debug: RefCell<DebugFrame>,
    /// Debug data of the methods of the current call, in run order.
    debug_details: RefCell<Vec<DetectorDebug>>,
    /// The buffers of the noise filter (FR-DET-016).
    denoise: RefCell<Denoise>,
}

impl FusedDetector {
    pub fn new(settings: DetectorSettings, detectors: Vec<Box<dyn Detector + Send>>) -> Self {
        Self {
            settings,
            detectors,
            clock: None,
            stats: RefCell::new(FusionStats::default()),
            last: Cell::new([None; 3]),
            debug_armed: Cell::new(false),
            debug: RefCell::new(DebugFrame::default()),
            debug_details: RefCell::new(Vec::new()),
            denoise: RefCell::default(),
        }
    }

    /// Times every method and call with `clock` (µs) in [`Self::stats`].
    #[must_use]
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = Some(clock);
        self
    }

    pub fn settings(&self) -> &DetectorSettings {
        &self.settings
    }

    /// Whether a detector for `method` is configured.
    pub fn has(&self, method: Method) -> bool {
        self.get(method).is_some()
    }

    /// Counters since construction or the last [`Self::reset_stats`].
    pub fn stats(&self) -> FusionStats {
        *self.stats.borrow()
    }

    pub fn reset_stats(&self) {
        *self.stats.borrow_mut() = FusionStats::default();
        self.last.set([None; 3]);
    }

    /// The newest run of `method` since construction or the last
    /// [`Self::reset_stats`]; `None` if the method did not run.
    pub fn last_run(&self, method: Method) -> Option<LastRun> {
        let (call, best) = self.last.get()[slot(method)]?;
        let calls_ago = self.stats.borrow().calls.saturating_sub(call + 1);
        Some(LastRun { calls_ago, best })
    }

    /// Continues counting from earlier stats (for example after a rebuild
    /// that kept the detection settings).
    pub fn restore_stats(&self, stats: FusionStats) {
        *self.stats.borrow_mut() = stats;
    }

    /// Collects debug data on the next detector calls (FR-DET-012,
    /// docs/08 §8.2) until [`Self::take_debug`]. A new request clears the
    /// data that was not taken.
    pub fn request_debug(&self, request: DebugRequest) {
        *self.debug.borrow_mut() = DebugFrame {
            request,
            calls: Vec::new(),
        };
        self.debug_armed.set(true);
    }

    /// The debug data since [`Self::request_debug`], and stops the
    /// collection. `None` if no request is active.
    pub fn take_debug(&self) -> Option<DebugFrame> {
        if !self.debug_armed.replace(false) {
            return None;
        }
        self.debug_details.borrow_mut().clear();
        Some(core::mem::take(&mut *self.debug.borrow_mut()))
    }

    fn now(&self) -> u64 {
        self.clock.as_ref().map_or(0, |clock| clock())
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
        let Some(detector) = self.get(method) else {
            self.stats.borrow_mut().method_mut(method).unavailable += 1;
            return None;
        };
        let started = self.now();
        let candidates = detector.detect(frame, roi, hints);
        let elapsed = self.now().saturating_sub(started);
        {
            let mut stats = self.stats.borrow_mut();
            let entry = stats.method_mut(method);
            entry.runs += 1;
            entry.busy_us += elapsed;
            entry.found += u64::from(!candidates.is_empty());
        }
        let best = select(&candidates, hints);
        let mut last = self.last.get();
        last[slot(method)] = Some((self.stats.borrow().calls, best));
        self.last.set(last);
        if self.debug_armed.get() {
            let request = self.debug.borrow().request;
            let detail = detector.debug_detail(frame, roi, hints, &request);
            self.debug_details.borrow_mut().push(detail);
        }
        out.per_method.push(MethodResult { method, candidates });
        best
    }

    /// Detects and fuses (docs/08 §5). All methods get the image after the
    /// noise filter (FR-DET-016).
    pub fn run(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> FusionOutput {
        let started = self.now();
        let mut out = FusionOutput::default();
        let mut denoise = self.denoise.borrow_mut();
        let filtered = denoise.apply(frame, roi, self.settings.noise_filter);
        let frame = filtered.as_ref().unwrap_or(frame);
        match self.settings.fusion {
            Fusion::Single => self.single(frame, roi, hints, &mut out),
            Fusion::Cascade => self.cascade(frame, roi, hints, &mut out),
            Fusion::Consensus => self.consensus(frame, roi, hints, &mut out),
        }
        if let Some(fused) = out.fused.as_mut() {
            fused.quality.methods = out.methods;
        }
        let elapsed = self.now().saturating_sub(started);
        if self.debug_armed.get() {
            self.record_debug(roi, hints, &out);
        }
        let mut stats = self.stats.borrow_mut();
        stats.calls += 1;
        stats.busy_us += elapsed;
        if out.fused.is_some() {
            stats.fused += 1;
            for method in [Method::D1, Method::D2, Method::D3] {
                if out.methods & method.bit() != 0 {
                    stats.method_mut(method).used += 1;
                }
            }
        }
        drop(stats);
        out
    }

    fn record_debug(&self, roi: &Roi, hints: &Hints, out: &FusionOutput) {
        let details = core::mem::take(&mut *self.debug_details.borrow_mut());
        let per_method = out
            .per_method
            .iter()
            .zip(
                details
                    .into_iter()
                    .chain(core::iter::repeat_with(Default::default)),
            )
            .map(|(result, detail)| MethodDebug {
                method: result.method,
                candidates: result.candidates.clone(),
                detail,
            })
            .collect();
        self.debug.borrow_mut().calls.push(DetectionDebug {
            roi: *roi,
            predicted: hints.predicted,
            fused: out.fused,
            methods: out.methods,
            per_method,
        });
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
    /// estimate with reduced confidence. `detector.cascade_fallback` and
    /// `detector.cascade_refine` switch the D3 and D2 stages off; a
    /// switched-off D2 is treated like an absent one (no confidence cut,
    /// since nothing failed).
    fn cascade(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints, out: &mut FusionOutput) {
        let stages: &[Method] = if self.settings.cascade_fallback {
            &[Method::D1, Method::D3]
        } else {
            &[Method::D1]
        };
        let initial = stages
            .iter()
            .find_map(|&m| self.run_one(m, frame, roi, hints, out));
        let Some(initial) = initial else { return };
        let refine_hints = Hints {
            initial: Some(initial),
            ..*hints
        };
        if self.settings.cascade_refine && !self.has(Method::D2) {
            self.stats.borrow_mut().d2.unavailable += 1;
        }
        let refined = (self.settings.cascade_refine && self.has(Method::D2))
            .then(|| self.run_one(Method::D2, frame, roi, &refine_hints, out));
        match refined {
            Some(Some(d2)) if contradicts(&initial, &d2) => {
                out.methods = initial.method.bit();
                out.fused = Some(initial);
            }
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

/// The place of a method in [`FusedDetector::last`].
fn slot(method: Method) -> usize {
    match method {
        Method::D1 => 0,
        Method::D2 => 1,
        Method::D3 => 2,
    }
}

/// The [`Method`] of a settings detector id.
pub fn method_of(id: DetectorId) -> Method {
    match id {
        DetectorId::D1 => Method::D1,
        DetectorId::D2 => Method::D2,
        DetectorId::D3 => Method::D3,
    }
}

/// Whether D2 disagrees with a D1 blob that is more reliable: D1 sees the
/// full disk, is more confident, and D2 moves the centre by more than the
/// limit (docs/08 §5). On a strong ellipse or a very blurred edge, a circle
/// can fit one part of the edge; the blob centre stays correct.
fn contradicts(initial: &Candidate, d2: &Candidate) -> bool {
    initial.method == Method::D1
        && !initial.quality.border_touch
        && d2.confidence < initial.confidence
        && libm::hypot(d2.u - initial.u, d2.v - initial.v)
            > DISAGREE_MIN_PX.max(DISAGREE_RADIUS_FRAC * initial.r)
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
    };
    v.max(MIN_VARIANCE)
}

/// The highest-scoring candidate (FR-DET-006, docs/08 §5). The score is
/// the shared [`select::selection_score`]. On ties, the first candidate
/// in detector order wins.
fn select(candidates: &[Candidate], hints: &Hints) -> Option<Candidate> {
    select::select_best(candidates, hints).copied()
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

#[cfg(test)]
#[path = "fusion_config_tests.rs"]
mod config_tests;
