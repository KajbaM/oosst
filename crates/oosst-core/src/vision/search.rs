//! The full-frame search in two steps (FR-DET-015, docs/08 §3).
//!
//! A full-frame run of the detectors on a large frame can need more time
//! than one frame period, and more with noise. The frame queue then fills,
//! and the tracker does not find the disc again. So the search first finds
//! possible discs in a reduced image, where each pixel is the mean of a
//! block. The mean also decreases the noise. Then the configured detector
//! confirms the best ones in a small area of the full-resolution frame, as
//! in track mode. The accuracy of the result is thus that of track mode.

use super::d1::threshold::{otsu_threshold, roi_histogram};
use super::d1::{D1Scratch, D1};
use super::d3::add_row;
use super::denoise::{noise_level, Denoise};
use super::select::{disc_look, selection_score};
use super::types::{Candidate, Detector, Hints, LumaFrame, Method, Purpose, Roi, ThresholdState};
use crate::settings::{D1Settings, GateSettings, NoiseFilter, Settings, ThresholdMode};
use std::cell::{Cell, RefCell};

/// The smallest disc radius in the reduced image, px. A smaller disc has
/// too few pixels for D1.
const REDUCED_R_MIN: f64 = 3.5;
/// The smallest width of the reduced image, px. A frame of 640×480 is thus
/// reduced only when the disc is known to be large enough.
const REDUCED_WIDTH_MIN: u32 = 320;
/// The largest reduction.
const REDUCTION_MAX: u32 = 8;
/// In a frame with a smaller width, px, the detector searches the full frame
/// when the two steps find nothing.
const DIRECT_WIDTH: u32 = 960;
/// After a miss, a search of a camera stream runs the detector on each third
/// full frame only (FR-DET-015).
const DIRECT_EVERY: u32 = 3;
/// The number of possible discs that the detector confirms.
const CONFIRM_MAX: usize = 4;
/// Two finds nearer than this part of the radius are the same disc.
const SAME_DISC: f64 = 0.5;
/// But not when the smaller radius is below this part of the larger one. The
/// card and its disc have the same centre.
const SAME_RADIUS: f64 = 0.7;
/// The confirmation decides on the shape and the contrast, so the search
/// in the reduced image accepts more.
const FIND_MIN_CIRCULARITY: f64 = 0.6;
/// The smallest contrast of a possible disc, grey levels. The dark areas
/// that noise makes in blank paper have less, and a confirmation of each
/// of them costs time. The confidence at this contrast is at most 0.1.
const FIND_MIN_CONTRAST: f64 = 6.0;

/// A threshold that only divides Gaussian noise gives two classes with a
/// difference of 1.7 times the noise level. The search does not use it.
const NOISE_CONTRAST: f64 = 2.0;

/// The number of global thresholds. The first one can lie between the paper
/// and a brighter wall, and the disc is then a part of the dark paper. The
/// second one divides the darker class (FR-DET-018).
const GLOBAL_LEVELS: usize = 2;

/// Settings and buffers of the search. One instance for each pipeline.
#[derive(Debug)]
pub struct FrameSearch {
    roi_factor: f64,
    gate: GateSettings,
    noise_filter: NoiseFilter,
    local: D1,
    global: D1,
    /// The full frames since the detector last found a disc in one.
    misses: Cell<u32>,
    /// The stream frames since a confirmation last gave an accepted disc.
    refused: Cell<usize>,
    scratch: RefCell<Scratch>,
}

#[derive(Debug, Default)]
struct Scratch {
    sums: Vec<u16>,
    reduced: Vec<u8>,
    denoise: Denoise,
    d1: D1Scratch,
    found: Vec<Candidate>,
    all: Vec<Candidate>,
}

impl FrameSearch {
    pub fn from_settings(settings: &Settings) -> Self {
        let d1 = |mode| {
            D1::new(D1Settings {
                threshold_mode: mode,
                min_circularity: settings.d1.min_circularity.min(FIND_MIN_CIRCULARITY),
                ..settings.d1.clone()
            })
        };
        Self {
            roi_factor: settings.tracking.roi_factor,
            gate: settings.gate.clone(),
            noise_filter: settings.detector.noise_filter,
            local: d1(ThresholdMode::Adaptive),
            global: d1(ThresholdMode::Otsu),
            misses: Cell::new(0),
            refused: Cell::new(0),
            scratch: RefCell::default(),
        }
    }

    /// Runs the detector on the full frame. In a camera stream it skips two
    /// of three frames after a miss. A disc that only this run finds thus
    /// comes at most two frames later, and then each frame has its run.
    fn direct(
        &self,
        stream: bool,
        hints: &Hints,
        run: impl FnOnce() -> Vec<Candidate>,
    ) -> Vec<Candidate> {
        let misses = self.misses.get();
        if stream && hints.purpose != Purpose::Survey && !misses.is_multiple_of(DIRECT_EVERY) {
            self.misses.set(misses.wrapping_add(1));
            return Vec::new();
        }
        let found = run();
        let accepted = found.iter().any(|c| self.passes_gate(c, hints));
        self.misses.set(if accepted { 0 } else { 1 });
        found
    }

    /// The possible disc that this frame confirms beside the best one, or
    /// `None` for all of them. In a room without the target, each frame of
    /// a camera stream has the same wrong objects. After a frame without an
    /// accepted disc, the others thus take turns (FR-DET-015).
    fn turn(&self, possible: usize) -> Option<usize> {
        let frames = self.refused.get().checked_sub(1)?;
        Some(1 + frames % possible.saturating_sub(1).max(1))
    }

    /// The reduction for a frame `width` px wide: the largest power of two
    /// that keeps the smallest disc and the image large enough.
    fn reduction(&self, r_expected: Option<f64>, width: u32) -> u32 {
        let (r_min, _) = self.global.radius_limits(r_expected, width);
        let mut f = 1;
        while f < REDUCTION_MAX
            && width / (2 * f) >= REDUCED_WIDTH_MIN
            && r_min / f64::from(2 * f) >= REDUCED_R_MIN
        {
            f *= 2;
        }
        f
    }

    /// The search with `detector` for the confirmation.
    pub fn with<'a>(&'a self, detector: &'a dyn Detector) -> SearchDetector<'a> {
        SearchDetector {
            search: self,
            detector,
            stream: false,
        }
    }

    /// The search for the frames of one camera, in their order. While the
    /// camera sees no disc, this search needs less time (FR-DET-015).
    pub fn in_stream<'a>(&'a self, detector: &'a dyn Detector) -> SearchDetector<'a> {
        SearchDetector {
            stream: true,
            ..self.with(detector)
        }
    }

    /// Writes the possible discs in frame coordinates to `s.all`, best first.
    /// The local threshold needs the radius; Otsu does not (Q-DET-4).
    fn find(&self, frame: &LumaFrame<'_>, f: u32, hints: &Hints, s: &mut Scratch) {
        s.all.clear();
        let (w, h) = (frame.width / f, frame.height / f);
        let small = if f == 1 {
            *frame
        } else {
            reduce(frame, f, &mut s.sums, &mut s.reduced);
            match LumaFrame::packed(w, h, &s.reduced) {
                Some(small) => small,
                None => return,
            }
        };
        let roi = small.full_roi();
        let filtered = s.denoise.apply(&small, &roi, self.noise_filter);
        let small = filtered.unwrap_or(small);
        let ff = f64::from(f);
        let offset = (ff - 1.0) / 2.0;
        let small_hints = Hints {
            r_expected: hints.r_expected.map(|r| r / ff),
            radius_locked: false,
            predicted: hints
                .predicted
                .map(|(u, v)| ((u - offset) / ff, (v - offset) / ff)),
            initial: None,
            purpose: Purpose::Find,
            threshold: ThresholdState::default(),
        };
        if self
            .local
            .window_radius(hints.r_expected, frame.width)
            .is_some()
        {
            self.local
                .detect_with(&small, &roi, &small_hints, &mut s.d1, &mut s.found);
            s.all.append(&mut s.found);
        }
        let least = NOISE_CONTRAST * f64::from(noise_level(&small, &roi));
        let mut histogram = roi_histogram(&small, &roi);
        for _ in 0..GLOBAL_LEVELS {
            let Some(level) = otsu_threshold(&histogram) else {
                break;
            };
            // In blank paper the threshold only divides the noise.
            if class_contrast(&histogram, level) >= least.max(FIND_MIN_CONTRAST) {
                self.global
                    .detect_below(&small, level, &small_hints, &mut s.d1, &mut s.all);
            }
            histogram[usize::from(level)..].fill(0);
        }
        s.all
            .retain(|c| c.quality.contrast >= Some(FIND_MIN_CONTRAST));
        for c in &mut s.all {
            c.u = c.u * ff + offset;
            c.v = c.v * ff + offset;
            c.r *= ff;
        }
        s.all
            .sort_by(|a, b| look_score(b, b, hints).total_cmp(&look_score(a, a, hints)));
        let mut kept = 0usize;
        for i in 0..s.all.len() {
            let c = s.all[i];
            let same = s.all[..kept].iter().any(|k| {
                let (small, large) = (k.r.min(c.r), k.r.max(c.r));
                libm::hypot(k.u - c.u, k.v - c.v) < SAME_DISC * small && small > SAME_RADIUS * large
            });
            if !same {
                s.all[kept] = c;
                kept += 1;
                if kept == CONFIRM_MAX {
                    break;
                }
            }
        }
        s.all.truncate(kept);
    }

    /// True when the gates of the tracker accept `c` (docs/08 §6.1). A disc
    /// that they refuse must not hide one that they accept.
    fn passes_gate(&self, c: &Candidate, hints: &Hints) -> bool {
        let radius_ok = match hints.r_expected {
            Some(r) if hints.radius_locked => (c.r - r).abs() <= self.gate.radius_pct / 100.0 * r,
            _ => true,
        };
        radius_ok && c.confidence >= self.gate.min_confidence
    }
}

/// The selection score of `c` with the look of its blob in the reduced
/// image in place of the confidence (FR-DET-018). The confidence of D2 is
/// near 1 for each clean edge, also for a weak shadow, so it cannot select.
fn look_score(c: &Candidate, blob: &Candidate, hints: &Hints) -> f64 {
    let seen = Candidate {
        confidence: disc_look(blob),
        ..*c
    };
    selection_score(&seen, hints)
}

/// The difference of the mean grey levels at and above `level` and below it.
fn class_contrast(histogram: &[u32; 256], level: u8) -> f64 {
    let mean = |levels: core::ops::Range<usize>| {
        let (sum, count) = levels.fold((0.0, 0.0), |(sum, count), value| {
            let pixels = f64::from(histogram[value]);
            (sum + pixels * value as f64, count + pixels)
        });
        sum / f64::max(count, 1.0)
    };
    mean(usize::from(level)..256) - mean(0..usize::from(level))
}

/// Writes the block means of `frame` into `out`.
fn reduce(frame: &LumaFrame<'_>, f: u32, sums: &mut Vec<u16>, out: &mut Vec<u8>) {
    let (w, h) = ((frame.width / f) as usize, (frame.height / f) as usize);
    let block = f as usize;
    out.clear();
    out.reserve(w * h);
    let shift = 2 * f.trailing_zeros();
    for y in 0..h {
        sums.clear();
        sums.resize(w, 0);
        for row in 0..block {
            let start = (y * block + row) * frame.stride as usize;
            let line = &frame.data[start..start + w * block];
            match f {
                2 => add_row::<2>(line, sums),
                4 => add_row::<4>(line, sums),
                _ => add_row::<8>(line, sums),
            }
        }
        out.extend(sums.iter().map(|&sum| (sum >> shift) as u8));
    }
}

/// [`FrameSearch`] with the detector that confirms a disc.
pub struct SearchDetector<'a> {
    search: &'a FrameSearch,
    detector: &'a dyn Detector,
    /// The frames come from one camera, in their order.
    stream: bool,
}

impl Detector for SearchDetector<'_> {
    fn method(&self) -> Method {
        self.detector.method()
    }

    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate> {
        let f = self.search.reduction(hints.r_expected, frame.width);
        let purpose = match hints.purpose {
            Purpose::Survey => Purpose::Survey,
            Purpose::Follow | Purpose::Find => Purpose::Find,
        };
        let mut scratch = self.search.scratch.borrow_mut();
        self.search.find(frame, f, hints, &mut scratch);
        let quiet = self.stream && purpose == Purpose::Find;
        let turn = quiet.then(|| self.search.turn(scratch.all.len())).flatten();
        let mut confirmed: Vec<(bool, f64, Candidate)> = Vec::with_capacity(CONFIRM_MAX);
        for (place, c) in scratch.all.iter().enumerate() {
            if place > 0 && turn.is_some_and(|turn| turn != place) {
                continue;
            }
            let half = self.search.roi_factor * hints.r_expected.unwrap_or(c.r).max(c.r);
            let area = Roi::around(c.u, c.v, half, frame.width, frame.height);
            let near = Hints {
                predicted: hints.predicted.or(Some((c.u, c.v))),
                purpose,
                threshold: ThresholdState {
                    level: c.quality.middle,
                },
                ..*hints
            };
            if let Some(disc) = self.detector.detect(frame, &area, &near).first() {
                let mut disc = *disc;
                disc.quality.look = Some(disc_look(c));
                disc.quality.middle = c.quality.middle;
                let accepted = self.search.passes_gate(&disc, hints);
                let score = look_score(&disc, c, hints);
                confirmed.push((accepted, score, disc));
                // The possible discs are in the order of the look score.
                if accepted && purpose == Purpose::Find {
                    break;
                }
            }
        }
        if quiet {
            let accepted = confirmed.iter().any(|(accepted, ..)| *accepted);
            let frames = self.search.refused.get().saturating_add(1);
            self.search.refused.set(if accepted { 0 } else { frames });
        }
        // D1 found nothing. In a small frame there is time for the other
        // methods of the detector, for example D3.
        if confirmed.is_empty() && frame.width < DIRECT_WIDTH {
            let hints = Hints {
                purpose,
                threshold: ThresholdState::default(),
                ..*hints
            };
            return self.search.direct(self.stream, &hints, || {
                self.detector.detect(frame, roi, &hints)
            });
        }
        confirmed.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
        confirmed.into_iter().map(|(_, _, disc)| disc).collect()
    }
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "search_clutter_tests.rs"]
mod clutter_tests;

#[cfg(test)]
#[path = "search_threshold_tests.rs"]
mod threshold_tests;
