//! Audio shot detection (docs/09): level meter helpers, the onset
//! pipeline (clock model, high-pass, envelope, noise floor, onset, features,
//! snippets), classification gates G1–G7, the shot fingerprint, the live
//! or dry label and the decision timing rule. Everything here is pure (A1);
//! the station feeds samples, host timestamps and camera context.

pub mod channels;
pub mod classify;
pub mod clock;
pub mod context;
pub mod drift;
pub mod dsp;
pub mod event_record;
pub mod features;
pub mod fft;
pub mod fingerprint;
pub mod gates;
pub mod onset;
pub mod synth;
pub mod what_if;

#[cfg(test)]
mod classify_tests;
#[cfg(test)]
mod corpus_tests;

pub use classify::{
    classify, classify_candidate, FireKind, GunType, Label, SessionFireMode, TaughtFingerprints,
};
pub use clock::{AudioClock, ClockStats};
pub use context::{DecisionTiming, DecisionTrigger, MotionParams, MotionSample};
pub use event_record::RecordedGateInput;
pub use features::Features;
pub use fingerprint::Fingerprint;
pub use gates::{
    evaluate, AcceptedHistory, AimingContext, FireMode, GateDecision, GateInputs, GateParams,
    GateStatus, MotionEvidence, RejectReason, SessionGate, SoundVerdict,
};
pub use onset::{
    snippet_store, Candidate, OnsetConfig, OnsetDetector, SnippetStatus, SnippetStore,
    SNIPPET_REJECTED_CAP,
};
pub use what_if::{what_if, WhatIfDecision};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default)]
pub struct ThresholdSettings {
    pub threshold_dbfs: f64,
    pub refractory_ms: u32,
}

/// Defaults and ranges come from `audio.abs_threshold_db` and
/// `audio.refractory_ms` in the settings schema (A3).
impl Default for ThresholdSettings {
    fn default() -> Self {
        let audio = crate::settings::AudioSettings::default();
        Self {
            threshold_dbfs: audio.abs_threshold_db,
            refractory_ms: audio.refractory_ms,
        }
    }
}

impl ThresholdSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !self.threshold_dbfs.is_finite() {
            return Err("audio.abs_threshold_db: must be a finite number".into());
        }
        crate::settings::Settings::validate_leaf(
            "audio.abs_threshold_db",
            &serde_json::json!(self.threshold_dbfs),
        )
        .and_then(|()| {
            crate::settings::Settings::validate_leaf(
                "audio.refractory_ms",
                &serde_json::json!(self.refractory_ms),
            )
        })
        .map_err(|e| e.to_string())
    }
}

pub struct ThresholdDetector {
    threshold: f32,
    refractory_samples: u64,
    next_allowed: u64,
    above: bool,
}

impl ThresholdDetector {
    pub fn new(settings: ThresholdSettings, sample_rate: u32) -> Result<Self, String> {
        settings.validate()?;
        if sample_rate == 0 {
            return Err("Audio sample rate must be positive".into());
        }
        Ok(Self {
            threshold: libm::pow(10.0, settings.threshold_dbfs / 20.0) as f32,
            refractory_samples: u64::from(sample_rate) * u64::from(settings.refractory_ms) / 1000,
            next_allowed: 0,
            above: false,
        })
    }

    /// Changes the trigger level without resetting the refractory state, so
    /// calibration can adjust it while capture runs (FR-SHOT-013).
    pub fn set_threshold_dbfs(&mut self, threshold_dbfs: f64) -> Result<(), String> {
        ThresholdSettings {
            threshold_dbfs,
            ..ThresholdSettings::default()
        }
        .validate()?;
        self.threshold = libm::pow(10.0, threshold_dbfs / 20.0) as f32;
        Ok(())
    }

    pub fn process(&mut self, sample: f32, sample_index: u64) -> bool {
        if !sample.is_finite() {
            return false;
        }
        let level = sample.abs();
        if level < self.threshold * 0.5 {
            self.above = false;
        }
        if level >= self.threshold && !self.above {
            self.above = true;
            if sample_index >= self.next_allowed {
                self.next_allowed = sample_index.saturating_add(self.refractory_samples);
                return true;
            }
        }
        false
    }
}

/// Window of the calibration meter's peak-hold marker (docs/09 §9): the
/// largest sample magnitude of roughly the last 1.5 s, so a short shot
/// transient stays visible between UI polls.
pub const PEAK_HOLD_WINDOW_US: i64 = 1_500_000;

const PEAK_HOLD_BUCKETS: usize = 30;

/// Rolling maximum of |sample| over a time window (FR-SHOT-013).
///
/// Time is injected (A1, A7). The window is kept in fixed buckets of
/// `window / 30`, so memory is constant and a peak expires between
/// `window - bucket` and `window` after it was observed.
#[derive(Clone, Debug)]
pub struct PeakHold {
    bucket_us: i64,
    /// `(bucket index, max |sample|)`; a slot is stale when its index is
    /// older than the window.
    buckets: [(i64, f32); PEAK_HOLD_BUCKETS],
}

impl PeakHold {
    pub fn new(window_us: i64) -> Result<Self, String> {
        let buckets = PEAK_HOLD_BUCKETS as i64;
        if window_us < buckets {
            return Err(format!("Peak-hold window must be at least {buckets} µs"));
        }
        Ok(Self {
            bucket_us: window_us / buckets,
            buckets: [(i64::MIN, 0.0); PEAK_HOLD_BUCKETS],
        })
    }

    fn slot(&self, t_us: i64) -> (i64, usize) {
        let index = t_us.div_euclid(self.bucket_us);
        (index, index.rem_euclid(PEAK_HOLD_BUCKETS as i64) as usize)
    }

    /// Records one sample (or a block peak) observed at `t_us`.
    pub fn observe(&mut self, t_us: i64, sample: f32) {
        if !sample.is_finite() {
            return;
        }
        let (index, slot) = self.slot(t_us);
        let bucket = &mut self.buckets[slot];
        if bucket.0 != index {
            *bucket = (index, 0.0);
        }
        bucket.1 = bucket.1.max(sample.abs());
    }

    /// Largest magnitude observed within the window ending at `now_us`.
    pub fn hold(&self, now_us: i64) -> f32 {
        let (now, _) = self.slot(now_us);
        let oldest = now - PEAK_HOLD_BUCKETS as i64;
        self.buckets
            .iter()
            .filter(|(index, _)| *index > oldest && *index <= now)
            .map(|(_, peak)| *peak)
            .fold(0.0, f32::max)
    }

    pub fn clear(&mut self) {
        self.buckets = [(i64::MIN, 0.0); PEAK_HOLD_BUCKETS];
    }
}

pub fn peak_dbfs(peak: f32) -> f64 {
    if !peak.is_finite() || peak <= 0.0 {
        return -120.0;
    }
    (20.0 * libm::log10(f64::from(peak))).max(-120.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_shot_001_threshold_rearms_and_rejects_echoes_at_native_rates() {
        for rate in [44_100, 48_000] {
            let mut detector =
                ThresholdDetector::new(ThresholdSettings::default(), rate).expect("detector");
            assert!(!detector.process(0.01, 0));
            assert!(detector.process(-0.2, 1));
            assert!(!detector.process(0.3, 2));
            assert!(!detector.process(0.0, 3));
            assert!(!detector.process(0.3, u64::from(rate) / 4));
            assert!(!detector.process(0.0, u64::from(rate) / 2));
            assert!(detector.process(0.2, u64::from(rate)));
            assert!(!detector.process(f32::NAN, u64::from(rate) + 1));
        }
    }

    #[test]
    fn fr_shot_013_peak_hold_keeps_the_window_maximum_and_expires_it() {
        let mut hold = PeakHold::new(PEAK_HOLD_WINDOW_US).expect("window");
        assert_eq!(hold.hold(0), 0.0);
        hold.observe(10_000, -0.5);
        hold.observe(20_000, 0.1);
        hold.observe(30_000, f32::NAN);
        assert_eq!(hold.hold(30_000), 0.5);
        // Still held well inside the window, even with quieter samples.
        hold.observe(1_000_000, 0.2);
        assert_eq!(hold.hold(1_000_000), 0.5);
        assert_eq!(hold.hold(1_400_000), 0.5);
        // Expired once the window has passed; the later sample remains.
        assert_eq!(hold.hold(1_510_000), 0.2);
        assert_eq!(hold.hold(2_510_000), 0.0);
        // A bucket slot reused after wrap-around starts from zero.
        hold.observe(3_000_000, 0.05);
        assert_eq!(hold.hold(3_000_000), 0.05);
        hold.observe(3_010_000, 0.3);
        hold.clear();
        assert_eq!(hold.hold(3_010_000), 0.0);
        assert!(PeakHold::new(10).is_err());
    }

    #[test]
    fn fr_shot_013_threshold_changes_live_and_is_validated() {
        let mut detector =
            ThresholdDetector::new(ThresholdSettings::default(), 48_000).expect("detector");
        assert!(!detector.process(0.02, 0));
        detector.set_threshold_dbfs(-40.0).expect("valid threshold");
        assert!(detector.process(0.02, 1));
        assert!(detector.set_threshold_dbfs(-90.0).is_err());
        assert!(detector.set_threshold_dbfs(f64::NAN).is_err());
    }

    #[test]
    fn fr_shot_001_threshold_configuration_and_levels_are_checked() {
        assert!(ThresholdDetector::new(
            ThresholdSettings {
                threshold_dbfs: f64::NAN,
                ..Default::default()
            },
            48_000
        )
        .is_err());
        assert!(ThresholdDetector::new(ThresholdSettings::default(), 0).is_err());
        assert_eq!(peak_dbfs(0.0), -120.0);
        assert!((peak_dbfs(0.1) + 20.0).abs() < 0.001);
    }
}
