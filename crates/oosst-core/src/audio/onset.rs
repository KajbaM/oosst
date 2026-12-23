//! Streaming onset detector (FR-SHOT-001/002/003, docs/09 §3–4, §8).
//!
//! Per sample: high-pass → envelope → noise floor → trigger when
//! `20·log10(e) ≥ max(abs_threshold_db, nf_db + snr_margin_db)`. After a
//! trigger the detector finds the peak within 10 ms, refines the onset to the
//! first sample in [n_trig − 5 ms, n_peak] with |y| ≥ `onset_fraction`·P,
//! waits for the feature window to fill (n0 + 60 ms) and emits a
//! [`Candidate`]. It re-arms once the envelope falls 6 dB below the trigger
//! level of the candidate or below the trigger level of now, so a noise that
//! starts and stays does not keep it off. Memory is allocated once; processing a sample does not allocate.
//!
//! Sample indices are those of the capture stream. A gap (dropped samples)
//! of up to 1 s is filled with silence so the filters stay continuous; a
//! longer gap restarts the detector. Both are counted (A10).

use super::dsp::{amplitude_db, db_to_amplitude, ms_to_samples, Envelope, HighPass, NoiseFloor};
use super::features::{FeatureExtractor, Features};
use crate::settings::AudioSettings;
use serde::{Deserialize, Serialize};

/// Peak search window after the trigger (docs/09 §3 step 5).
pub const PEAK_WINDOW_MS: f64 = 10.0;
/// The onset search starts this long before the trigger.
pub const ONSET_LOOKBACK_MS: f64 = 5.0;
/// Re-arm level below the trigger level (hysteresis).
pub const REARM_DB: f64 = 6.0;
/// A wait for the re-arm level that is longer than this counts in
/// [`DetectorStats::late_rearms`].
pub const LATE_REARM_MS: f64 = 500.0;
/// Snippet before the onset (docs/09 §8).
pub const SNIPPET_PRE_MS: f64 = 200.0;
/// Snippet after the onset (docs/09 §8).
pub const SNIPPET_POST_MS: f64 = 400.0;
/// Stored snippets of rejected candidates per session (docs/09 §8).
pub const SNIPPET_REJECTED_CAP: u32 = 300;

/// What the storage does with a candidate's snippet (docs/09 §8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnippetStore {
    /// Store it as an attachment.
    Store,
    /// `audio.save_snippets` excludes it.
    Policy,
    /// The session already holds [`SNIPPET_REJECTED_CAP`] rejected snippets.
    Capped,
}

/// Applies `audio.save_snippets` and the rejected-snippet cap
/// (FR-SHOT-009). `rejected_stored` counts the session's stored snippets
/// of rejected candidates.
#[must_use]
pub fn snippet_store(
    policy: crate::settings::SaveSnippets,
    accepted: bool,
    rejected_stored: u32,
) -> SnippetStore {
    use crate::settings::SaveSnippets;
    match (policy, accepted) {
        (SaveSnippets::Off, _) | (SaveSnippets::Accepted, false) => SnippetStore::Policy,
        (_, true) => SnippetStore::Store,
        (SaveSnippets::AcceptedAndRejected, false) if rejected_stored >= SNIPPET_REJECTED_CAP => {
            SnippetStore::Capped
        }
        (SaveSnippets::AcceptedAndRejected, false) => SnippetStore::Store,
    }
}
/// Raw-sample ring (docs/09 §1).
pub const RAW_RING_MS: f64 = 5000.0;
/// Longest gap filled with silence.
const MAX_GAP_FILL_MS: f64 = 1000.0;
/// High-passed history kept for onset refinement and features.
const DSP_RING_MS: f64 = 250.0;

/// Onset-detection parameters (docs/09 §3, appendix A `audio.*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnsetConfig {
    pub hp_hz: f64,
    pub abs_threshold_db: f64,
    pub snr_margin_db: f64,
    pub onset_fraction: f64,
}

impl OnsetConfig {
    pub fn from_settings(audio: &AudioSettings) -> Self {
        Self {
            hp_hz: audio.hp_hz,
            abs_threshold_db: audio.abs_threshold_db,
            snr_margin_db: audio.snr_margin_db,
            onset_fraction: audio.onset_fraction,
        }
    }

    /// Ranges from the core settings schema (A3).
    pub fn validate(&self) -> Result<(), String> {
        let check = |key: &str, value: f64| {
            if !value.is_finite() {
                return Err(format!("{key}: must be a finite number"));
            }
            crate::settings::Settings::validate_leaf(key, &serde_json::json!(value))
                .map_err(|error| error.to_string())
        };
        check("audio.hp_hz", self.hp_hz)?;
        check("audio.abs_threshold_db", self.abs_threshold_db)?;
        check("audio.snr_margin_db", self.snr_margin_db)?;
        check("audio.onset_fraction", self.onset_fraction)
    }
}

impl Default for OnsetConfig {
    fn default() -> Self {
        Self::from_settings(&AudioSettings::default())
    }
}

/// One sound candidate (docs/09 §3–4). Indices are capture sample indices.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub trigger_index: u64,
    /// Refined onset n0 (sample accurate).
    pub onset_index: u64,
    pub peak_index: u64,
    /// Noise floor at the trigger, dBFS (`None` before the first frame).
    pub noise_floor_db: Option<f64>,
    /// Effective trigger level at the trigger, dBFS.
    pub threshold_db: f64,
    pub features: Features,
}

/// Detector counters (A10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct DetectorStats {
    pub samples: u64,
    pub triggers: u64,
    pub candidates: u64,
    /// Gaps filled with silence, and their samples.
    pub gaps: u64,
    pub gap_samples: u64,
    /// Gaps longer than 1 s that restarted the detector.
    pub restarts: u64,
    /// Candidates abandoned by a restart.
    pub aborted: u64,
    /// Times that the detector could not trigger for more than 500 ms after
    /// a candidate, because the sound did not end.
    pub late_rearms: u64,
    /// Samples with an index already processed.
    pub stale: u64,
    /// NaN or infinite samples, processed as 0.
    pub non_finite: u64,
}

/// A snippet request's state (docs/09 §8).
#[derive(Clone, Debug, PartialEq)]
pub enum SnippetStatus {
    /// The window end has not been captured yet.
    Pending,
    /// 16-bit PCM of [onset − 200 ms, onset + 400 ms).
    Ready(Vec<i16>),
    /// Part of the window was overwritten or lost in a restart.
    Lost,
}

#[derive(Clone, Copy, Debug)]
enum State {
    Armed,
    Collecting {
        trigger: u64,
        peak: f64,
        peak_index: u64,
        onset: Option<u64>,
        noise_floor_db: Option<f64>,
        threshold_db: f64,
    },
    /// Waiting since `since` for the envelope to fall below `level`
    /// ([`OnsetDetector::rearm_level`]).
    Rearm {
        trigger_db: f64,
        since: u64,
        level: f64,
    },
}

/// Fixed-capacity history indexed by absolute sample index.
#[derive(Clone, Debug)]
struct Ring<T: Copy> {
    data: Vec<T>,
    /// One past the newest index.
    end: u64,
    /// Oldest index ever written since the last restart.
    start: u64,
}

impl<T: Copy> Ring<T> {
    fn new(capacity: usize, fill: T) -> Self {
        Self {
            data: vec![fill; capacity.max(1)],
            end: 0,
            start: 0,
        }
    }

    fn restart(&mut self, index: u64) {
        self.start = index;
        self.end = index;
    }

    fn push(&mut self, value: T) {
        let len = self.data.len() as u64;
        self.data[(self.end % len) as usize] = value;
        self.end += 1;
    }

    fn oldest(&self) -> u64 {
        self.start
            .max(self.end.saturating_sub(self.data.len() as u64))
    }

    fn get(&self, index: u64) -> Option<T> {
        (index >= self.oldest() && index < self.end)
            .then(|| self.data[(index % self.data.len() as u64) as usize])
    }
}

/// The streaming onset detector (FR-SHOT-001/002).
#[derive(Clone, Debug)]
pub struct OnsetDetector {
    rate: u32,
    config: OnsetConfig,
    hp: HighPass,
    envelope: Envelope,
    noise: NoiseFloor,
    threshold_db: f64,
    threshold: f64,
    hp_ring: Ring<f64>,
    env_ring: Ring<f64>,
    raw_ring: Ring<f32>,
    /// First index of the stream (snippets before it are zero-padded).
    stream_start: Option<u64>,
    state: State,
    extractor: FeatureExtractor,
    y_window: Vec<f64>,
    e_window: Vec<f64>,
    peak_window: u64,
    late_rearm: u64,
    lookback: u64,
    post: u64,
    max_gap_fill: u64,
    stats: DetectorStats,
}

impl OnsetDetector {
    pub fn new(config: OnsetConfig, rate: u32) -> Result<Self, String> {
        config.validate()?;
        let extractor = FeatureExtractor::new(rate)?;
        let window = extractor.window_len();
        let mut detector = Self {
            rate,
            config,
            hp: HighPass::new(config.hp_hz, rate)?,
            envelope: Envelope::new(rate),
            noise: NoiseFloor::new(rate),
            threshold_db: config.abs_threshold_db,
            threshold: db_to_amplitude(config.abs_threshold_db),
            hp_ring: Ring::new(ms_to_samples(DSP_RING_MS, rate) as usize, 0.0),
            env_ring: Ring::new(ms_to_samples(DSP_RING_MS, rate) as usize, 0.0),
            raw_ring: Ring::new(ms_to_samples(RAW_RING_MS, rate) as usize, 0.0),
            stream_start: None,
            state: State::Armed,
            y_window: vec![0.0; window],
            e_window: vec![0.0; window],
            peak_window: ms_to_samples(PEAK_WINDOW_MS, rate),
            late_rearm: ms_to_samples(LATE_REARM_MS, rate),
            lookback: ms_to_samples(ONSET_LOOKBACK_MS, rate),
            post: (window - extractor.pre_samples()) as u64,
            max_gap_fill: ms_to_samples(MAX_GAP_FILL_MS, rate),
            extractor,
            stats: DetectorStats::default(),
        };
        detector.update_threshold();
        Ok(detector)
    }

    pub fn sample_rate(&self) -> u32 {
        self.rate
    }

    pub fn config(&self) -> OnsetConfig {
        self.config
    }

    /// Starts the filters and the noise floor again. A candidate that is
    /// not complete is aborted.
    fn disarm(&mut self) {
        if matches!(self.state, State::Collecting { .. }) {
            self.stats.aborted += 1;
        }
        self.state = State::Armed;
        self.hp.reset();
        self.envelope.reset();
        self.noise.reset();
    }

    /// The level below which the detector arms again (docs/09 §3 step 4):
    /// 6 dB below the trigger level of the candidate, or below the trigger
    /// level of now when the noise floor or the settings raised it. With a
    /// small SNR margin, the distance is half of the margin, because the
    /// envelope of a constant noise does not go below its floor.
    fn rearm_level(&self, trigger_db: f64) -> f64 {
        let now = self.threshold_db - REARM_DB.min(self.config.snr_margin_db / 2.0);
        db_to_amplitude((trigger_db - REARM_DB).max(now))
    }

    /// Applies new parameters live. A changed high-pass corner restarts
    /// the filter state; thresholds apply from the next sample.
    pub fn set_config(&mut self, config: OnsetConfig) -> Result<(), String> {
        config.validate()?;
        if config.hp_hz != self.config.hp_hz {
            self.hp = HighPass::new(config.hp_hz, self.rate)?;
            // The step of the new filter is not a sound: warm up as after
            // a start.
            self.disarm();
        }
        self.config = config;
        self.update_threshold();
        Ok(())
    }

    /// Current noise floor, dBFS (`None` before the first 10 ms frame).
    pub fn noise_floor_db(&self) -> Option<f64> {
        self.noise.floor_db()
    }

    /// Current effective trigger level, dBFS.
    pub fn threshold_db(&self) -> f64 {
        self.threshold_db
    }

    /// Current envelope, dBFS.
    pub fn envelope_db(&self) -> f64 {
        amplitude_db(self.envelope.value())
    }

    /// Current envelope after the high-pass, linear full scale
    /// (`audio.env.v1`, docs/16 §5.3).
    pub fn envelope(&self) -> f64 {
        self.envelope.value()
    }

    pub fn stats(&self) -> DetectorStats {
        self.stats
    }

    /// Processes the sample `index`. Completed candidates are passed to
    /// `emit` (at most one per real sample; a gap fill may complete one).
    pub fn process(&mut self, x: f32, index: u64, emit: &mut impl FnMut(Candidate)) {
        if self.stream_start.is_none() {
            self.stream_start = Some(index);
            self.restart_rings(index);
        }
        let expected = self.raw_ring.end;
        if index < expected {
            self.stats.stale += 1;
            return;
        }
        if index > expected {
            let gap = index - expected;
            if gap <= self.max_gap_fill {
                self.stats.gaps += 1;
                self.stats.gap_samples += gap;
                for fill in expected..index {
                    self.step(0.0, fill, emit);
                }
            } else {
                self.stats.restarts += 1;
                self.disarm();
                self.update_threshold();
                self.restart_rings(index);
            }
        }
        let value = if x.is_finite() {
            x
        } else {
            self.stats.non_finite += 1;
            0.0
        };
        self.stats.samples += 1;
        self.step(value, index, emit);
    }

    /// Snippet of [onset − 200 ms, onset + 400 ms) as 16-bit PCM (docs/09
    /// §8). Indices before the stream start are zero-padded.
    pub fn snippet(&self, onset_index: u64) -> SnippetStatus {
        let pre = ms_to_samples(SNIPPET_PRE_MS, self.rate);
        let post = ms_to_samples(SNIPPET_POST_MS, self.rate);
        let first = onset_index.saturating_sub(pre);
        let end = onset_index.saturating_add(post);
        if end > self.raw_ring.end {
            return SnippetStatus::Pending;
        }
        let padded_before = self.stream_start.unwrap_or(0);
        let mut pcm = Vec::with_capacity((pre + post) as usize);
        // A window that would start before sample 0 is padded in front.
        pcm.resize(pre.saturating_sub(onset_index) as usize, 0);
        for index in first..end {
            match self.raw_ring.get(index) {
                Some(value) => pcm.push(to_pcm16(value)),
                None if index < padded_before => pcm.push(0),
                None => return SnippetStatus::Lost,
            }
        }
        SnippetStatus::Ready(pcm)
    }

    fn restart_rings(&mut self, index: u64) {
        self.hp_ring.restart(index);
        self.env_ring.restart(index);
        self.raw_ring.restart(index);
    }

    fn update_threshold(&mut self) {
        let relative = self
            .noise
            .floor_db()
            .map_or(f64::NEG_INFINITY, |nf| nf + self.config.snr_margin_db);
        self.threshold_db = self.config.abs_threshold_db.max(relative);
        self.threshold = db_to_amplitude(self.threshold_db);
    }

    fn step(&mut self, x: f32, index: u64, emit: &mut impl FnMut(Candidate)) {
        let y = self.hp.process(f64::from(x));
        let e = self.envelope.process(y);
        self.raw_ring.push(x);
        self.hp_ring.push(y);
        self.env_ring.push(e);
        if self.noise.process(e, index) {
            self.update_threshold();
            if let State::Rearm {
                trigger_db, since, ..
            } = self.state
            {
                self.state = State::Rearm {
                    trigger_db,
                    since,
                    level: self.rearm_level(trigger_db),
                };
            }
        }
        let (threshold, peak_window) = (self.threshold, self.peak_window);
        // No trigger until the first noise-floor frame (10 ms warm-up).
        let warm = self.noise.floor_db().is_some();
        let state = &mut self.state;
        let mut triggered = false;
        match state {
            State::Armed => triggered = warm && e >= threshold,
            State::Collecting {
                trigger,
                peak,
                peak_index,
                ..
            } => {
                if index <= *trigger + peak_window && y.abs() > *peak {
                    *peak = y.abs();
                    *peak_index = index;
                }
            }
            State::Rearm { since, level, .. } => {
                if index == *since + self.late_rearm {
                    self.stats.late_rearms += 1;
                }
                if e < *level {
                    *state = State::Armed;
                }
            }
        }
        if triggered {
            self.stats.triggers += 1;
            self.noise.exclude_after(index);
            self.state = State::Collecting {
                trigger: index,
                peak: y.abs(),
                peak_index: index,
                onset: None,
                noise_floor_db: self.noise.floor_db(),
                threshold_db: self.threshold_db,
            };
        }
        self.collect(index, emit);
    }

    /// Advances a collecting candidate at sample `index`.
    fn collect(&mut self, index: u64, emit: &mut impl FnMut(Candidate)) {
        let State::Collecting {
            trigger,
            peak,
            peak_index,
            onset,
            noise_floor_db,
            threshold_db,
        } = self.state
        else {
            return;
        };
        let onset = match onset {
            Some(onset) => onset,
            None if index >= trigger + self.peak_window => {
                let level = self.config.onset_fraction * peak;
                let from = trigger
                    .saturating_sub(self.lookback)
                    .max(self.hp_ring.oldest());
                let onset = (from..=peak_index)
                    .find(|&n| self.hp_ring.get(n).is_some_and(|y| y.abs() >= level))
                    .unwrap_or(peak_index);
                if let State::Collecting { onset: slot, .. } = &mut self.state {
                    *slot = Some(onset);
                }
                onset
            }
            None => return,
        };
        if index + 1 < onset + self.post {
            return;
        }
        let first = onset.saturating_sub(self.extractor.pre_samples() as u64);
        for (offset, (y, e)) in self
            .y_window
            .iter_mut()
            .zip(self.e_window.iter_mut())
            .enumerate()
        {
            let n = first + offset as u64;
            *y = self.hp_ring.get(n).unwrap_or(0.0);
            *e = self.env_ring.get(n).unwrap_or(0.0);
        }
        let features = self
            .extractor
            .compute(&self.y_window, &self.e_window, noise_floor_db);
        self.stats.candidates += 1;
        self.state = State::Rearm {
            trigger_db: threshold_db,
            since: index,
            level: self.rearm_level(threshold_db),
        };
        emit(Candidate {
            trigger_index: trigger,
            onset_index: onset,
            peak_index,
            noise_floor_db,
            threshold_db,
            features,
        });
    }
}

/// Converts a sample to 16-bit PCM (clamped, rounded to nearest).
pub fn to_pcm16(value: f32) -> i16 {
    if !value.is_finite() {
        return 0;
    }
    libm::roundf(value.clamp(-1.0, 1.0) * 32767.0) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(detector: &mut OnsetDetector, signal: &[f32], first: u64) -> Vec<Candidate> {
        let mut out = Vec::new();
        for (offset, &x) in signal.iter().enumerate() {
            detector.process(x, first + offset as u64, &mut |c| out.push(c));
        }
        out
    }

    fn click(len: usize, at: usize, amplitude: f32) -> Vec<f32> {
        let mut signal = vec![0.0_f32; len];
        for k in 0..480 {
            let decay = libm::expf(-(k as f32) / 96.0);
            let carrier = libm::sinf(2.0 * core::f32::consts::PI * 3000.0 * k as f32 / 48_000.0);
            if at + k < len {
                signal[at + k] = amplitude * decay * carrier;
            }
        }
        signal
    }

    #[test]
    fn fr_shot_002_candidate_refines_onset_and_rearms() {
        let mut detector = OnsetDetector::new(OnsetConfig::default(), 48_000).expect("detector");
        let mut signal = click(48_000, 10_000, 0.3);
        let second = click(48_000, 30_000, 0.3);
        for (a, b) in signal.iter_mut().zip(second) {
            *a += b;
        }
        let candidates = run(&mut detector, &signal, 0);
        assert_eq!(candidates.len(), 2, "{candidates:?}");
        for (candidate, at) in candidates.iter().zip([10_000_u64, 30_000]) {
            assert!(candidate.onset_index >= at && candidate.onset_index <= at + 4);
            assert!(candidate.trigger_index >= candidate.onset_index);
            assert!(candidate.peak_index >= candidate.onset_index);
            assert_eq!(candidate.threshold_db, -30.0);
            assert!(candidate.features.peak_db > -12.0);
        }
        // Silence: the floor is far below; the absolute threshold rules.
        assert!(candidates[0].noise_floor_db.expect("floor") < -100.0);
        let stats = detector.stats();
        assert_eq!(stats.triggers, 2);
        assert_eq!(stats.candidates, 2);
        assert_eq!(stats.samples, 48_000);
        assert_eq!(detector.sample_rate(), 48_000);
    }

    #[test]
    fn fr_shot_001_trigger_follows_noise_floor_plus_snr_margin() {
        let config = OnsetConfig {
            abs_threshold_db: -60.0,
            ..OnsetConfig::default()
        };
        let mut detector = OnsetDetector::new(config, 48_000).expect("detector");
        // A 4 kHz bed at −40 dBFS: nf ≈ −40, threshold ≈ −20 dBFS.
        let bed: Vec<f32> = (0..96_000)
            .map(|n| 0.01 * libm::sinf(2.0 * core::f32::consts::PI * 4000.0 * n as f32 / 48_000.0))
            .collect();
        assert!(run(&mut detector, &bed, 0).is_empty());
        let nf = detector.noise_floor_db().expect("floor");
        assert!((nf + 40.0).abs() < 1.0, "nf {nf}");
        assert!((detector.threshold_db() - (nf + 20.0)).abs() < 1e-9);
        assert!(detector.envelope_db() < -39.0);
        // A click 15 dB above the bed does not trigger; 30 dB above does.
        let mut quiet = bed[..48_000].to_vec();
        for (a, b) in quiet.iter_mut().zip(click(48_000, 1_000, 0.056)) {
            *a += b;
        }
        assert!(run(&mut detector, &quiet, 96_000).is_empty());
        let mut loud = bed[..48_000].to_vec();
        for (a, b) in loud.iter_mut().zip(click(48_000, 1_000, 0.3)) {
            *a += b;
        }
        let found = run(&mut detector, &loud, 144_000);
        assert_eq!(found.len(), 1);
        assert!(found[0].features.snr_db > 25.0);
        // Live config change: an absolute threshold above the click.
        detector
            .set_config(OnsetConfig {
                abs_threshold_db: -5.0,
                hp_hz: 500.0,
                ..config
            })
            .expect("config");
        assert_eq!(detector.config().hp_hz, 500.0);
        assert!(run(&mut detector, &loud, 192_000).is_empty());
        assert!(detector
            .set_config(OnsetConfig {
                onset_fraction: 2.0,
                ..config
            })
            .is_err());
    }

    /// White noise with a peak near `amplitude`, from a fixed seed.
    fn noise(len: usize, amplitude: f32) -> Vec<f32> {
        let mut state = 0x2545_F491_u32;
        (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                amplitude * (state as f32 / u32::MAX as f32 * 2.0 - 1.0)
            })
            .collect()
    }

    /// FR-SHOT-002 "Noise that starts and stays": a fan starts and its sound
    /// triggers a candidate. The detector arms again when the noise floor
    /// has the new level, so the shots in the noise are candidates.
    #[test]
    fn fr_shot_002_a_noise_that_stays_does_not_stop_the_detector() {
        for (abs_threshold_db, snr_margin_db) in [(-30.0, 20.0), (-50.0, 12.0), (-60.0, 3.0)] {
            let config = OnsetConfig {
                abs_threshold_db,
                snr_margin_db,
                ..OnsetConfig::default()
            };
            let mut detector = OnsetDetector::new(config, 48_000).expect("detector");
            let quiet = noise(96_000, 0.000_5);
            assert!(run(&mut detector, &quiet, 0).is_empty());
            // About −28 dBFS on the envelope, 3 s.
            let fan = noise(144_000, 0.05);
            assert!(!run(&mut detector, &fan, 96_000).is_empty());
            let mut shots = noise(144_000, 0.05);
            for at in [24_000, 72_000, 120_000] {
                for (a, b) in shots.iter_mut().zip(click(144_000, at, 0.9)) {
                    *a += b;
                }
            }
            let found = run(&mut detector, &shots, 240_000);
            for at in [24_000_u64, 72_000, 120_000] {
                assert!(
                    found
                        .iter()
                        .any(|c| c.onset_index.abs_diff(240_000 + at) <= 48),
                    "margin {snr_margin_db}: shot at {at} in {found:?}"
                );
            }
            // The wait for the new noise floor is visible (A10).
            if snr_margin_db > 6.0 {
                assert_eq!(detector.stats().late_rearms, 1);
                assert_eq!(found.len(), 3, "margin {snr_margin_db}");
            }
        }
    }

    /// FR-SHOT-003 "Rise time in noise": a sharp click keeps a short rise
    /// when 10 % of its peak is below the noise, and a slow sound keeps its
    /// long rise.
    #[test]
    fn fr_shot_003_the_rise_time_in_noise_is_the_rise_of_the_sound() {
        let ultra = OnsetConfig {
            abs_threshold_db: -50.0,
            snr_margin_db: 12.0,
            ..OnsetConfig::default()
        };
        // An envelope floor of about −57 dBFS.
        let bed = noise(48_000 * 41, 0.001_7);
        let rises = |sound: &dyn Fn(usize) -> f32| {
            let mut detector = OnsetDetector::new(ultra, 48_000).expect("detector");
            let mut signal = bed.clone();
            for second in 1..=40 {
                for k in 0..4_800 {
                    signal[second * 48_000 + k] += sound(k);
                }
            }
            let found = run(&mut detector, &signal, 0);
            assert!(found.len() >= 36, "{}", found.len());
            assert!(found[0].features.snr_db < 20.0, "{:?}", found[0]);
            let mut rises: Vec<f64> = found.iter().map(|c| c.features.rise_ms).collect();
            rises.sort_unstable_by(f64::total_cmp);
            rises
        };
        let tone =
            |k: usize| libm::sinf(2.0 * core::f32::consts::PI * 3000.0 * k as f32 / 48_000.0);
        // −41 dBFS, about 16 dB above the noise.
        let sharp = rises(&|k| 0.009 * libm::expf(-(k as f32) / 96.0) * tone(k));
        assert!(sharp[sharp.len() * 9 / 10] <= 3.0, "sharp {sharp:?}");
        // An attack of 20 ms.
        let slow = rises(&|k| 0.009 * (k as f32 / 960.0).min(1.0) * tone(k));
        assert!(slow[slow.len() / 10] > 5.0, "slow {slow:?}");
    }

    /// FR-SHOT-001 "Change of the high-pass": the step of the new filter is
    /// not a candidate.
    #[test]
    fn fr_shot_001_a_change_of_the_high_pass_is_not_a_sound() {
        let mut detector = OnsetDetector::new(OnsetConfig::default(), 48_000).expect("detector");
        // A microphone with a large DC offset.
        let offset = vec![0.2_f32; 48_000];
        assert!(run(&mut detector, &offset, 0).is_empty());
        for (step, hp_hz) in [500.0, 2000.0, 100.0].into_iter().enumerate() {
            let config = OnsetConfig {
                hp_hz,
                ..OnsetConfig::default()
            };
            detector.set_config(config).expect("config");
            let first = 48_000 * (step as u64 + 1);
            assert!(run(&mut detector, &offset, first).is_empty(), "{hp_hz} Hz");
        }
    }

    #[test]
    fn fr_shot_009_snippet_policy_and_rejected_cap() {
        use crate::settings::SaveSnippets::{Accepted, AcceptedAndRejected, Off};
        assert_eq!(snippet_store(Off, true, 0), SnippetStore::Policy);
        assert_eq!(snippet_store(Accepted, true, 0), SnippetStore::Store);
        assert_eq!(snippet_store(Accepted, false, 0), SnippetStore::Policy);
        assert_eq!(
            snippet_store(AcceptedAndRejected, false, 299),
            SnippetStore::Store
        );
        assert_eq!(
            snippet_store(AcceptedAndRejected, false, SNIPPET_REJECTED_CAP),
            SnippetStore::Capped
        );
        // The cap applies to rejected candidates only.
        assert_eq!(
            snippet_store(AcceptedAndRejected, true, 1000),
            SnippetStore::Store
        );
    }

    #[test]
    fn fr_shot_009_snippet_covers_onset_window_as_pcm16() {
        let mut detector = OnsetDetector::new(OnsetConfig::default(), 48_000).expect("detector");
        let signal = click(48_000, 20_000, 0.5);
        let candidates = run(&mut detector, &signal[..23_500], 0);
        assert!(candidates.len() == 1);
        let onset = candidates[0].onset_index;
        assert_eq!(detector.snippet(onset), SnippetStatus::Pending);
        run(&mut detector, &signal[23_500..], 23_500);
        let SnippetStatus::Ready(pcm) = detector.snippet(onset) else {
            panic!("snippet not ready");
        };
        assert_eq!(pcm.len(), 9_600 + 19_200);
        assert_eq!(
            pcm[9_600 - (onset - 20_000) as usize + 10],
            to_pcm16(signal[20_010])
        );
        assert!(pcm[..9_000].iter().all(|&s| s == 0));
        // Near the stream start the window is zero-padded.
        let SnippetStatus::Ready(early) = detector.snippet(100) else {
            panic!("padded snippet");
        };
        assert_eq!(early.len(), 28_800);
        // Five seconds later the window has been overwritten.
        let silence = vec![0.0_f32; 5 * 48_000];
        run(&mut detector, &silence, 48_000);
        assert_eq!(detector.snippet(onset), SnippetStatus::Lost);
        assert_eq!(to_pcm16(2.0), 32767);
        assert_eq!(to_pcm16(-1.0), -32767);
        assert_eq!(to_pcm16(f32::NAN), 0);
    }

    #[test]
    fn fr_shot_001_gaps_are_filled_or_restart_and_are_counted() {
        let mut detector = OnsetDetector::new(OnsetConfig::default(), 48_000).expect("detector");
        let signal = click(4_800, 1_000, 0.5);
        let mut out = Vec::new();
        // Samples 0..=1100 then a 4 000-sample gap: the candidate still
        // completes, filled with silence.
        for (index, &x) in signal.iter().enumerate().take(1_101) {
            detector.process(x, index as u64, &mut |c| out.push(c));
        }
        detector.process(0.0, 5_101, &mut |c| out.push(c));
        assert_eq!(out.len(), 1);
        assert_eq!(detector.stats().gaps, 1);
        assert_eq!(detector.stats().gap_samples, 4_000);
        // Stale and non-finite samples are counted.
        detector.process(0.0, 3_000, &mut |c| out.push(c));
        detector.process(f32::NAN, 5_102, &mut |c| out.push(c));
        assert_eq!(detector.stats().stale, 1);
        assert_eq!(detector.stats().non_finite, 1);
        // A trigger, then a gap of 2 s: restart and abort.
        for index in 0..100_u64 {
            detector.process(signal[1_000 + index as usize], 10_000 + index, &mut |c| {
                out.push(c)
            });
        }
        detector.process(0.0, 200_000, &mut |c| out.push(c));
        let stats = detector.stats();
        assert_eq!(stats.restarts, 1);
        assert_eq!(stats.aborted, 1);
        assert_eq!(detector.snippet(10_000), SnippetStatus::Lost);
    }
}
