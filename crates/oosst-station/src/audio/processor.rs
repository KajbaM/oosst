//! The signal processing of each sample in the capture worker (docs/09 §3).

use super::run::AudioRun;
use oosst_core::audio::{
    AudioClock, Candidate, OnsetConfig, OnsetDetector, PeakHold, PEAK_HOLD_WINDOW_US,
};
use oosst_core::settings::Settings;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Per-sample DSP state of the capture worker (not the audio callback):
/// the core onset detector, the clock model, live settings and the
/// peak-hold meter. It only touches atomics shared with the HTTP side (A4).
pub(super) struct SampleProcessor {
    pub(super) detector: OnsetDetector,
    pub(super) clock: AudioClock,
    pub(super) rate: u64,
    pub(super) hold: PeakHold,
    pub(super) applied_settings: Arc<Settings>,
    pub(super) applied_resets: u64,
    pub(super) published_hold: f32,
    pub(super) last_publish_index: u64,
}

/// Samples between peak-hold publications when the level is falling
/// (5 ms at 48 kHz); a rising level is published immediately.
pub(super) const HOLD_PUBLISH_SAMPLES: u64 = 240;

impl SampleProcessor {
    pub(super) fn new(run: &AudioRun, rate: u32) -> Result<Self, String> {
        let settings = run.settings.load_full();
        Ok(Self {
            detector: OnsetDetector::new(OnsetConfig::from_settings(&settings.audio), rate)?,
            clock: AudioClock::new(rate)?,
            rate: u64::from(rate.max(1)),
            hold: PeakHold::new(PEAK_HOLD_WINDOW_US)?,
            applied_settings: settings,
            applied_resets: 0,
            published_hold: 0.0,
            last_publish_index: 0,
        })
    }

    /// Applies changed live settings (validated by the settings store).
    pub(super) fn refresh(&mut self, run: &AudioRun) {
        let settings = run.settings.load();
        if !Arc::ptr_eq(&settings, &self.applied_settings) {
            if let Err(error) = self
                .detector
                .set_config(OnsetConfig::from_settings(&settings.audio))
            {
                *run.error
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error);
            }
            self.applied_settings = Arc::clone(&settings);
        }
        let resets = run.peak_resets.load(Ordering::Acquire);
        if resets != self.applied_resets {
            self.applied_resets = resets;
            self.hold.clear();
            self.published_hold = 0.0;
            run.peak_hold.store(0, Ordering::Relaxed);
        }
    }

    /// Processes one sample; returns a completed candidate.
    pub(super) fn process(&mut self, run: &AudioRun, value: f32, index: u64) -> Option<Candidate> {
        let t_us = i64::try_from(index.saturating_mul(1_000_000) / self.rate).unwrap_or(i64::MAX);
        if value.is_finite() {
            let level = value.abs();
            self.hold.observe(t_us, level);
            run.max_peak.fetch_max(level.to_bits(), Ordering::Relaxed);
            if level > self.published_hold
                || index.saturating_sub(self.last_publish_index) >= HOLD_PUBLISH_SAMPLES
            {
                self.published_hold = self.hold.hold(t_us);
                self.last_publish_index = index;
                run.peak_hold
                    .store(self.published_hold.to_bits(), Ordering::Relaxed);
            }
        }
        let mut found = None;
        self.detector
            .process(value, index, &mut |candidate| found = Some(candidate));
        found
    }

    /// Publishes the meters and diagnostics (once per drained block).
    pub(super) fn publish(&self, run: &AudioRun) {
        let nf = self.detector.noise_floor_db().unwrap_or(f64::NAN);
        run.noise_floor.store(nf.to_bits(), Ordering::Relaxed);
        run.trigger_level
            .store(self.detector.threshold_db().to_bits(), Ordering::Relaxed);
        run.clock.store(Arc::new(self.clock.stats()));
        run.detector.store(Arc::new(self.detector.stats()));
    }

    /// Onset time in µs since the epoch from the clock model; the nominal
    /// rate before the first period stamp.
    pub(super) fn onset_us(&self, index: u64) -> i64 {
        self.clock.t_us(index).unwrap_or_else(|| {
            i64::try_from(index.saturating_mul(1_000_000) / self.rate).unwrap_or(i64::MAX)
        })
    }
}
