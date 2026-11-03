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
