//! Tap-test step of the calibration wizard (FR-CAL-006, docs/09 §6.2).
//!
//! The user taps the gun or the camera body, 6 to 10 times, at least 1 s
//! apart. Each tap gives a sound and, at the same instant, a small image
//! shake. The station gives the audio onset of each tap and the valid
//! detections. The step finds the video onset of each tap, calculates
//! `Δ_i = t_video_i − t_audio_i` and proposes `av_offset_us = median(Δ)`.
//! The result is accepted only with N ≥ 5 taps and MAD ≤ 3 ms.

use super::WizardSample;
use crate::geometry::{tap_test, TAP_TEST_MAX_MAD_US, TAP_TEST_MIN_TAPS};
use serde::Serialize;
use std::collections::VecDeque;

/// Time before the audio onset that gives the still aim, µs.
pub const TAP_BASELINE_US: i64 = 200_000;
/// Time after the audio onset in which the video onset must be, µs. It
/// is the largest A/V offset (docs/09 §6.3).
pub const TAP_SEARCH_US: i64 = 200_000;
/// Smallest time between two taps, µs.
pub const TAP_MIN_SPACING_US: i64 = 1_000_000;
/// Most taps with an image shake in one step.
pub const TAP_MAX_TAPS: usize = 10;
/// Most sounds without a usable image shake that the step lists.
const TAP_MAX_FAILED: usize = 10;
/// Largest time between the two frames around the video onset, µs. A larger
/// time is a gap when it is also more than [`TAP_GAP_FRAMES`] frame
/// intervals. The interpolation has no meaning in a gap.
pub const TAP_MAX_GAP_US: i64 = 12_000;
/// The motion continues when the displacement of the next frame interval is
/// at least this part of the displacement of the interval before it.
const CONTINUES: f64 = 0.5;
/// See [`TAP_MAX_GAP_US`]: one lost frame is not a gap at any frame rate.
const TAP_GAP_FRAMES: f64 = 2.5;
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

/// Why a sound has no video onset (FR-CAL-006, A10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TapProblem {
    /// Fewer than 5 detections in the 200 ms before the sound.
    NoStillAim,
    /// Frames are missing at the time of the image shake.
    FramesLost,
    /// The aim did not move.
    NoShake,
}

/// The video onset of a tap (docs/09 §6.2): the first time the displacement
/// from the mean aim of the 200 ms before the audio onset is more than
/// max(6σ, 0.3 px), interpolated between the bracketing frames
/// ([`start_us`]). σ is the RMS distance of the baseline from its mean. The
/// threshold in raw px is the docs/09 threshold in nominal mm times the
/// scale s. The search starts at the audio onset, so a video onset before
/// the audio onset is not found. `samples` must be in time order.
///
/// A gap in the frames gives no onset: the shake can start at each time in
/// the gap, so an interpolated time can be wrong by the length of the gap.
pub fn video_onset_us(samples: &[WizardSample], audio_onset_us: i64) -> Result<i64, TapProblem> {
    let start = samples.partition_point(|s| s.t_us < audio_onset_us - TAP_BASELINE_US);
    let end = samples.partition_point(|s| s.t_us < audio_onset_us);
    let baseline = samples.get(start..end).unwrap_or_default();
    if baseline.len() < MIN_BASELINE_SAMPLES {
        return Err(TapProblem::NoStillAim);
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
    let max_gap_us = max_gap_us(baseline);
    let mut lost = false;
    for (index, sample) in samples[end..].iter().enumerate() {
        if sample.t_us > audio_onset_us + TAP_SEARCH_US {
            break;
        }
        let d = distance(sample);
        let gap = (sample.t_us - previous.0) as f64 > max_gap_us;
        if d > threshold {
            if gap {
                return Err(TapProblem::FramesLost);
            }
            let next = samples[end..]
                .get(index + 1)
                .filter(|next| (next.t_us - sample.t_us) as f64 <= max_gap_us)
                .map(|next| (next.t_us, distance(next)));
            return Ok(start_us(previous, (sample.t_us, d), next).max(audio_onset_us));
        }
        lost |= gap;
        previous = (sample.t_us, d);
    }
    lost |= (audio_onset_us + TAP_SEARCH_US - previous.0) as f64 > max_gap_us;
    Err(if lost {
        TapProblem::FramesLost
    } else {
        TapProblem::NoShake
    })
}

/// The time when the motion starts, µs (docs/09 §6.2). Each point is (time, displacement): the last frame below the threshold,
/// the first frame above it and the frame after that.
///
/// - The motion continues after the first frame above the threshold: the
///   larger one of the two frame-to-frame speeds gives the time when the
///   displacement was zero. It can be before the last frame below the
///   threshold, but not by more than two frame intervals.
/// - The motion does not continue: the shake is shorter than the frame
///   interval, and its start can be at each time between the two frames.
///   The middle has no systematic error. A line from the frame before gives
///   a time near that frame, which is too early by half an interval.
fn start_us((t0, d0): (i64, f64), (t1, d1): (i64, f64), next: Option<(i64, f64)>) -> i64 {
    let first_speed = (d1 - d0) / (t1 - t0) as f64;
    let time = match next {
        Some((t2, d2)) if d2 - d1 >= CONTINUES * (d1 - d0) => {
            let speed = first_speed.max((d2 - d1) / (t2 - t1) as f64);
            t1 - libm::round(d1 / speed) as i64
        }
        _ => t0 + (t1 - t0) / 2,
    };
    time.clamp(t0 - 2 * (t1 - t0), t1)
}

/// The largest time between two frames that is not a gap, µs. It uses the
/// 10 % quantile of the frame intervals of the baseline. So it follows the
/// frame rate of the camera, also when most intervals have lost frames.
fn max_gap_us(baseline: &[WizardSample]) -> f64 {
    let mut intervals: Vec<i64> = baseline
        .windows(2)
        .map(|pair| pair[1].t_us - pair[0].t_us)
        .collect();
    intervals.sort_unstable();
    let interval = intervals.get(intervals.len() / 10).copied().unwrap_or(0);
    (TAP_GAP_FRAMES * interval as f64).max(TAP_MAX_GAP_US as f64)
}

/// One tap.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tap {
    pub audio_onset_us: i64,
    /// `None` when the step cannot use the sound; see `problem`.
    pub video_onset_us: Option<i64>,
    /// `t_video − t_audio`, µs.
    pub delta_us: Option<i64>,
    pub problem: Option<TapProblem>,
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
    /// The fewest taps of an accepted result.
    pub min_taps: usize,
    /// [`TAP_REPEAT_ADVICE`] when the result is not accepted.
    pub warning: Option<&'static str>,
}

/// The state of the tap-test step for clients.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TapTestView {
    pub taps: Vec<Tap>,
    /// Sounds that are not taps: before the start of the step, too close to
    /// an earlier tap, after the last tap that the step uses, or an old
    /// sound without an image shake that left the list.
    pub ignored: u64,
    pub result: Option<TapTestReport>,
}

/// The state of the tap-test step.
#[derive(Clone, Debug, Default)]
pub struct TapTestStep {
    samples: VecDeque<WizardSample>,
    /// Time of the first detection of the step, µs.
    first_us: Option<i64>,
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
    /// a tap. A sound without an image shake, for example a shot of a
    /// neighbour, does not block the next tap and does not count as one of
    /// the [`TAP_MAX_TAPS`] taps.
    pub fn tap(&mut self, audio_onset_us: i64) -> bool {
        let last = self
            .pending
            .iter()
            .copied()
            .chain(self.found().map(|tap| tap.audio_onset_us))
            .max();
        let full = self.pending.len() + self.found().count() >= TAP_MAX_TAPS;
        let early = self.first_us.is_some_and(|first| audio_onset_us < first);
        if early || full || last.is_some_and(|last| audio_onset_us - last < TAP_MIN_SPACING_US) {
            self.ignored += 1;
            return false;
        }
        self.pending.push(audio_onset_us);
        self.process();
        true
    }

    /// The taps with an image shake.
    fn found(&self) -> impl Iterator<Item = &Tap> {
        self.taps.iter().filter(|tap| tap.delta_us.is_some())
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
        self.first_us.get_or_insert(sample.t_us);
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
            // A sound from before the first detection of the step.
            if self.first_us.is_some_and(|first| audio_onset_us < first) {
                self.ignored += 1;
                continue;
            }
            let onset = video_onset_us(samples, audio_onset_us);
            self.taps.push(Tap {
                audio_onset_us,
                video_onset_us: onset.ok(),
                delta_us: onset.ok().map(|t| t - audio_onset_us),
                problem: onset.err(),
            });
        }
        self.taps.sort_by_key(|tap| tap.audio_onset_us);
        while self.taps.len() - self.found().count() > TAP_MAX_FAILED {
            if let Some(oldest) = self.taps.iter().position(|tap| tap.delta_us.is_none()) {
                self.taps.remove(oldest);
                self.ignored += 1;
            }
        }
        let deltas: Vec<i64> = self.taps.iter().filter_map(|tap| tap.delta_us).collect();
        self.result = tap_test(&deltas).ok().map(|result| TapTestReport {
            av_offset_us: result.av_offset_us,
            mad_us: result.mad_us,
            taps: result.taps,
            accepted: result.accepted,
            max_mad_us: TAP_TEST_MAX_MAD_US,
            min_taps: TAP_TEST_MIN_TAPS,
            warning: (!result.accepted).then_some(TAP_REPEAT_ADVICE),
        });
    }
}
