//! The start values of a capture (FR-CAP-009).

use oosst_core::audio::ThresholdSettings;
use oosst_core::settings::Settings;
use serde::Serialize;
use serde_json::{json, Value};

/// The values of `POST /api/v1/audio/start`. The three numeric fields are
/// written through to the settings (`audio.abs_threshold_db`,
/// `audio.refractory_ms`, `av_offset_us`), so the schema stays the single
/// source (A3).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AudioConfig {
    pub device_id: String,
    pub threshold_dbfs: f64,
    pub refractory_ms: u32,
    pub av_offset_ms: f64,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self::from_settings("auto", &Settings::default())
    }
}

impl AudioConfig {
    pub(crate) fn from_settings(device_id: &str, settings: &Settings) -> Self {
        Self {
            device_id: device_id.to_owned(),
            threshold_dbfs: settings.audio.abs_threshold_db,
            refractory_ms: settings.audio.refractory_ms,
            av_offset_ms: f64::from(settings.av_offset_us) / 1000.0,
        }
    }

    /// The settings patch of the start request's numeric fields.
    pub fn settings_patch(&self) -> Result<Value, String> {
        ThresholdSettings {
            threshold_dbfs: self.threshold_dbfs,
            refractory_ms: self.refractory_ms,
        }
        .validate()?;
        if !self.av_offset_ms.is_finite() || !(-200.0..=200.0).contains(&self.av_offset_ms) {
            return Err("A/V offset must be between -200 and 200 ms".to_owned());
        }
        let mut patch = json!({
            "audio": {"abs_threshold_db": self.threshold_dbfs, "refractory_ms": self.refractory_ms},
            "av_offset_us": libm::round(self.av_offset_ms * 1000.0) as i64,
        });
        // The selected input is remembered across restarts (FR-CAP-009).
        // `auto` is the schema default `null`. The simulated microphone is
        // never stored, so a simulator run does not change the saved input.
        match self.device_id.as_str() {
            crate::sim::MICROPHONE_ID => {}
            "auto" | "" => patch["audio"]["device_id"] = Value::Null,
            id => patch["audio"]["device_id"] = json!(id),
        }
        Ok(patch)
    }
}
