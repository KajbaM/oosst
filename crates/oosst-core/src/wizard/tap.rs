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

/// The search for the shake starts this time before the audio onset, µs.
/// So the step also finds a negative A/V offset: the sound of a slow audio
/// input is late.
pub const TAP_LEAD_US: i64 = 50_000;
/// Time before the search that gives the normal motion of the aim, µs.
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
/// Smallest motion of a shake in one frame interval, raw px.
pub const TAP_MIN_THRESHOLD_PX: f64 = 0.3;
/// A shake is faster than this multiple of σ of the aim speed.
const TAP_SIGMA_FACTOR: f64 = 6.0;
/// The interval before the shake is a part of it when it is faster than
/// this part of the threshold, in the same direction.
const TAP_START_FACTOR: f64 = 0.5;
/// The smallest cosine between two motions in the same direction.
const TAP_SAME_DIRECTION: f64 = 0.7;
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
    /// Fewer than 5 detections in the 200 ms of the still aim before the
    /// sound.
    NoStillAim,
    /// Frames are missing at the time of the image shake.
    FramesLost,
    /// The aim did not move.
    NoShake,
}

/// The motion of the aim between two frames.
#[derive(Clone, Copy)]
struct Motion {
    from: WizardSample,
    to: WizardSample,
}

impl Motion {
    fn us(&self) -> f64 {
        (self.to.t_us - self.from.t_us) as f64
    }

    /// Speed, px/µs.
    fn speed(&self) -> [f64; 2] {
        [
            (self.to.raw_u_px - self.from.raw_u_px) / self.us(),
            (self.to.raw_v_px - self.from.raw_v_px) / self.us(),
        ]
    }
}

/// The video onset of a tap (docs/09 §6.2): the start of the first motion
/// that is much faster than the aim of the shooter. The still aim is the
/// 200 ms that end 50 ms before the audio onset. It gives the mean speed
/// and σ of the speed. A shake differs from the mean by more than
/// max(6σ, 0.3 px per frame interval) and moves 0.3 px or more. The sway of a shooter is slow, so it
/// does not hide the shake, although it moves the aim further than the
/// shake. `samples` must be in time order.
///
/// A gap in the frames gives no onset: the shake can start at each time in
/// the gap, so an interpolated time can be wrong by the length of the gap.
pub fn video_onset_us(samples: &[WizardSample], audio_onset_us: i64) -> Result<i64, TapProblem> {
    let search_us = audio_onset_us - TAP_LEAD_US;
    let start = samples.partition_point(|s| s.t_us < search_us - TAP_BASELINE_US);
    let search_end_us = audio_onset_us + TAP_SEARCH_US;
    // The last motion ends at the first frame after the search.
    let end = samples
        .len()
        .min(samples.partition_point(|s| s.t_us <= search_end_us) + 1);
    let motions: Vec<Motion> = samples[start..end]
        .windows(2)
        .map(|pair| Motion {
            from: pair[0],
            to: pair[1],
        })
        .collect();
    let first = motions.partition_point(|m| m.to.t_us < search_us);
    let baseline = &motions[..first];
    // N detections have N − 1 motions.
    if baseline.len() + 1 < MIN_BASELINE_SAMPLES {
        return Err(TapProblem::NoStillAim);
    }
    let n = baseline.len() as f64;
    let mean = [0, 1].map(|axis| baseline.iter().map(|m| m.speed()[axis]).sum::<f64>() / n);
    let relative = |m: &Motion| {
        let [u, v] = m.speed();
        [u - mean[0], v - mean[1]]
    };
    let size = |[u, v]: [f64; 2]| libm::hypot(u, v);
    let variance = baseline
        .iter()
        .map(|m| size(relative(m)) * size(relative(m)))
        .sum::<f64>()
        / n;
    let interval_us = short_interval_us(baseline);
    let threshold =
        (TAP_SIGMA_FACTOR * libm::sqrt(variance)).max(TAP_MIN_THRESHOLD_PX / interval_us);
    let max_gap_us = (TAP_GAP_FRAMES * interval_us).max(TAP_MAX_GAP_US as f64);
    let is_gap = |m: &Motion| m.us() > max_gap_us;

    // Two frames with a short interval have a high speed from noise only, so
    // the way also counts.
    let is_shake = |m: &Motion| {
        let speed = size(relative(m));
        speed > threshold && speed * m.us() > TAP_MIN_THRESHOLD_PX
    };
    let found = (first..motions.len()).find(|&k| is_shake(&motions[k]));
    // A shake can start in each gap up to the motion that the search found.
    let ends_early = samples[end - 1].t_us as f64 + max_gap_us < search_end_us as f64;
    let last = found.map_or(motions.len(), |index| index + 1);
    if motions[first..last].iter().any(is_gap) || (found.is_none() && ends_early) {
        return Err(TapProblem::FramesLost);
    }
    let Some(mut index) = found else {
        return Err(TapProblem::NoShake);
    };
    // The shake can start near the end of the interval before.
    if index > 0 && !is_gap(&motions[index - 1]) {
        let (a, b) = (relative(&motions[index - 1]), relative(&motions[index]));
        let same = a[0] * b[0] + a[1] * b[1] > TAP_SAME_DIRECTION * size(a) * size(b);
        if same && size(a) > TAP_START_FACTOR * threshold {
            index -= 1;
        }
    }
    let shake = motions[index];
    // The way from the last still frame, without the mean motion of the aim.
    let way = |s: &WizardSample| {
        let us = (s.t_us - shake.from.t_us) as f64;
        libm::hypot(
            s.raw_u_px - shake.from.raw_u_px - mean[0] * us,
            s.raw_v_px - shake.from.raw_v_px - mean[1] * us,
        )
    };
    let next = motions
        .get(index + 1)
        .filter(|m| !is_gap(m))
        .map(|m| (m.to.t_us, way(&m.to)));
    Ok(start_us(
        shake.from.t_us,
        (shake.to.t_us, way(&shake.to)),
        next,
    ))
}

/// The time when the shake starts, µs (docs/09 §6.2). `t0` is the last
/// frame before the shake. The points are (time, way from `t0`) of the next
/// two frames.
///
/// - The motion continues in the second interval: the larger one of the two
///   speeds gives the time when the way was zero.
/// - The motion does not continue: the shake is shorter than the frame
///   interval, and its start can be at each time in the interval. The
///   middle has no systematic error.
fn start_us(t0: i64, (t1, d1): (i64, f64), next: Option<(i64, f64)>) -> i64 {
    let time = match next {
        Some((t2, d2)) if d2 - d1 >= CONTINUES * d1 => {
            let speed = (d1 / (t1 - t0) as f64).max((d2 - d1) / (t2 - t1) as f64);
            t1 - libm::round(d1 / speed) as i64
        }
        _ => t0 + (t1 - t0) / 2,
    };
    time.clamp(t0, t1)
}

/// The 10 % quantile of the frame intervals, µs. It follows the frame rate
/// of the camera, also when most intervals have lost frames.
fn short_interval_us(motions: &[Motion]) -> f64 {
    let mut intervals: Vec<i64> = motions.iter().map(|m| m.to.t_us - m.from.t_us).collect();
    intervals.sort_unstable();
    intervals
        .get(intervals.len() / 10)
        .map_or(1.0, |us| (*us).max(1) as f64)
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
        let oldest_pending = self
            .pending
            .iter()
            .min()
            .map(|t| t - TAP_LEAD_US - TAP_BASELINE_US);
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
