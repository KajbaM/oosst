//! Tap-test step of the calibration wizard (FR-CAL-006, docs/09 §6.2).
//!
//! The user taps the gun or the camera body, 6 to 10 times, at least 1 s
//! apart. Each tap gives a sound and, at the same instant, a small image
//! shake. The station gives the audio onset of each tap and the valid
//! detections. The step finds the video onset of each tap, calculates
//! `Δ_i = t_video_i − t_audio_i` and proposes `av_offset_us = median(Δ)`.
//! The result is accepted only with N ≥ 5 taps and MAD ≤ 3 ms.

use super::WizardSample;
use crate::geometry::{tap_test, TAP_TEST_MAX_MAD_US};
use serde::Serialize;
use std::collections::VecDeque;

/// Time before the audio onset that gives the still aim, µs.
pub const TAP_BASELINE_US: i64 = 200_000;
/// Time after the audio onset in which the video onset must be, µs. It
/// is the largest A/V offset (docs/09 §6.3).
pub const TAP_SEARCH_US: i64 = 200_000;
/// Smallest time between two taps, µs.
pub const TAP_MIN_SPACING_US: i64 = 1_000_000;
/// Most taps in one step.
pub const TAP_MAX_TAPS: usize = 10;
/// Smallest displacement threshold, raw px (0.3 px ÷ s in nominal mm).
pub const TAP_MIN_THRESHOLD_PX: f64 = 0.3;
/// The threshold is at least this multiple of σ of the still aim.
const TAP_SIGMA_FACTOR: f64 = 6.0;
/// Fewest detections in the baseline of a tap.
const MIN_BASELINE_SAMPLES: usize = 5;
/// Detections that the step keeps, µs before the newest one.
const KEEP_US: i64 = 1_000_000;

/// The advice of a rejected tap test (FR-CAL-006).
pub const TAP_REPEAT_ADVICE: &str = "The tap test needs at least 5 taps with a MAD of 3 ms or \
less. Tap sharply, at least 1 s apart, then do the step again.";

/// The video onset of a tap (docs/09 §6.2): the first time the displacement
/// from the mean aim of the 200 ms before the audio onset is more than
/// max(6σ, 0.3 px), with linear interpolation between the bracketing
/// frames. σ is the RMS distance of the baseline from its mean. The
/// threshold in raw px is the docs/09 threshold in nominal mm times the
/// scale s. The search starts at the audio onset, so a video onset before
/// the audio onset is not found. `samples` must be in time order.
pub fn video_onset_us(samples: &[WizardSample], audio_onset_us: i64) -> Option<i64> {
    let start = samples.partition_point(|s| s.t_us < audio_onset_us - TAP_BASELINE_US);
    let end = samples.partition_point(|s| s.t_us < audio_onset_us);
    let baseline = samples.get(start..end)?;
    if baseline.len() < MIN_BASELINE_SAMPLES {
        return None;
    }
    let n = baseline.len() as f64;
    let mean_u = baseline.iter().map(|s| s.raw_u_px).sum::<f64>() / n;
    let mean_v = baseline.iter().map(|s| s.raw_v_px).sum::<f64>() / n;
    let distance = |s: &WizardSample| libm::hypot(s.raw_u_px - mean_u, s.raw_v_px - mean_v);
    let variance = baseline
        .iter()
        .map(|s| distance(s) * distance(s))
        .sum::<f64>()
        / n;
    let threshold = (TAP_SIGMA_FACTOR * libm::sqrt(variance)).max(TAP_MIN_THRESHOLD_PX);
    let mut previous = (
        baseline[baseline.len() - 1].t_us,
        distance(&baseline[baseline.len() - 1]),
    );
    for sample in &samples[end..] {
        if sample.t_us > audio_onset_us + TAP_SEARCH_US {
            break;
        }
        let d = distance(sample);
        if d > threshold {
            let (t0, d0) = previous;
            let fraction = ((threshold - d0) / (d - d0)).clamp(0.0, 1.0);
            return Some(t0 + libm::round(fraction * (sample.t_us - t0) as f64) as i64);
        }
        previous = (sample.t_us, d);
    }
    None
}

/// One tap.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tap {
    pub audio_onset_us: i64,
    /// `None` when the step found no image shake.
    pub video_onset_us: Option<i64>,
    /// `t_video − t_audio`, µs.
    pub delta_us: Option<i64>,
}

/// The estimate of the found taps (docs/09 §6.2).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TapTestReport {
    /// `median(Δ_i)`, the proposed `av_offset_us`.
    pub av_offset_us: i64,
    pub mad_us: i64,
    /// Taps with a video onset.
    pub taps: usize,
    /// N ≥ 5 and MAD ≤ 3 ms.
    pub accepted: bool,
    pub max_mad_us: i64,
    /// [`TAP_REPEAT_ADVICE`] when the result is not accepted.
    pub warning: Option<&'static str>,
}

/// The state of the tap-test step for clients.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TapTestView {
    pub taps: Vec<Tap>,
    /// Sounds that are not taps: too close to an earlier tap, or after the
    /// last tap that the step uses.
    pub ignored: u64,
    pub result: Option<TapTestReport>,
}

/// The state of the tap-test step.
#[derive(Clone, Debug, Default)]
pub struct TapTestStep {
    samples: VecDeque<WizardSample>,
    /// Audio onsets that wait for the frames after them.
    pending: Vec<i64>,
    taps: Vec<Tap>,
    ignored: u64,
    result: Option<TapTestReport>,
}

impl TapTestStep {
    pub fn result(&self) -> Option<&TapTestReport> {
        self.result.as_ref()
    }

    pub fn view(&self) -> TapTestView {
        TapTestView {
            taps: self.taps.clone(),
            ignored: self.ignored,
            result: self.result.clone(),
        }
    }

    /// Adds the audio onset of a tap. Returns false for a sound that is not
    /// a tap.
    pub fn tap(&mut self, audio_onset_us: i64) -> bool {
        let last = self
            .pending
            .iter()
            .copied()
            .chain(self.taps.iter().map(|tap| tap.audio_onset_us))
            .max();
        let full = self.pending.len() + self.taps.len() >= TAP_MAX_TAPS;
        if full || last.is_some_and(|last| audio_onset_us - last < TAP_MIN_SPACING_US) {
            self.ignored += 1;
            return false;
        }
        self.pending.push(audio_onset_us);
        self.process();
        true
    }

    /// Adds one detection. Returns true when the step keeps it.
    pub fn feed(&mut self, sample: WizardSample) -> bool {
        if self
            .samples
            .back()
            .is_some_and(|last| sample.t_us <= last.t_us)
        {
            return false;
        }
        self.samples.push_back(sample);
        let oldest_pending = self.pending.iter().min().map(|t| t - TAP_BASELINE_US);
        let keep_from = (sample.t_us - KEEP_US).min(oldest_pending.unwrap_or(i64::MAX));
        while self.samples.front().is_some_and(|s| s.t_us < keep_from) {
            self.samples.pop_front();
        }
        self.process();
        true
    }

    /// Finds the video onset of each tap whose search time has passed.
    fn process(&mut self) {
        let Some(latest_us) = self.samples.back().map(|s| s.t_us) else {
            return;
        };
        let (due, waiting): (Vec<i64>, Vec<i64>) = self
            .pending
            .iter()
            .partition(|t| **t + TAP_SEARCH_US <= latest_us);
        if due.is_empty() {
            return;
        }
        self.pending = waiting;
        let samples = self.samples.make_contiguous();
        for audio_onset_us in due {
            let video_onset_us = video_onset_us(samples, audio_onset_us);
            self.taps.push(Tap {
                audio_onset_us,
                video_onset_us,
                delta_us: video_onset_us.map(|t| t - audio_onset_us),
            });
        }
        self.taps.sort_by_key(|tap| tap.audio_onset_us);
        let deltas: Vec<i64> = self.taps.iter().filter_map(|tap| tap.delta_us).collect();
        self.result = tap_test(&deltas).ok().map(|result| TapTestReport {
            av_offset_us: result.av_offset_us,
            mad_us: result.mad_us,
            taps: result.taps,
            accepted: result.accepted,
            max_mad_us: TAP_TEST_MAX_MAD_US,
            warning: (!result.accepted).then_some(TAP_REPEAT_ADVICE),
        });
    }
}
