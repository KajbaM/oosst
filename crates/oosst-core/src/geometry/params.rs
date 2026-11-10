//! Parameters of one calibration version (FR-CAL-015, docs/10 §8–§9).
//!
//! `calibration_version.params_json` stores one [`CalibrationParams`]
//! value (docs/16 §4.1). The defaults come from the settings defaults, so
//! they are defined only once (A3). [`CalibrationParams::aim_transform`]
//! builds the docs/10 §4.7 transform of the version (FR-CAL-001).

use super::transform::{AimPosition, AimTransform, LensCorrection, Orientation, TransformError};
use crate::settings::{LensSettings, OrientationSettings, ScaleMode, Settings};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The scale of a calibration version (docs/10 §4.2, §9).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ScaleParams {
    pub mode: ScaleMode,
    /// Locked or manual scale s, px per nominal mm.
    pub s_locked: Option<f64>,
    /// Nominal radius R_ref of the reference feature at the scale lock, mm.
    pub r_ref_mm: Option<f64>,
    /// Time of the scale lock, ISO-8601 UTC.
    pub measured_at: Option<String>,
}

impl Default for ScaleParams {
    fn default() -> Self {
        CalibrationParams::default().scale
    }
}

/// All calibration values of one immutable calibration version
/// (FR-CAL-015, docs/10 §9).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CalibrationParams {
    pub orientation: OrientationSettings,
    pub scale: ScaleParams,
    /// Camera roll φ in degrees, counter-clockwise positive (docs/10 §4.5).
    pub roll_deg: f64,
    /// Zero offset Z in nominal mm (docs/10 §4.6).
    pub zero_mm: [f64; 2],
    /// Audio-to-video offset, µs (docs/09 §6).
    pub av_offset_us: i32,
    /// Lens values; `None` = no lens correction (docs/10 §4.4).
    pub lens: Option<LensSettings>,
    /// Reference pixel p0 in the oriented frame; `None` = image centre.
    pub reference_px: Option<[f64; 2]>,
}

impl Default for CalibrationParams {
    fn default() -> Self {
        Self::from_settings(&Settings::default())
    }
}

impl CalibrationParams {
    /// The JSON Schema of `calibration_version.params_json`.
    pub fn schema() -> Value {
        Value::from(schemars::schema_for!(CalibrationParams))
    }

    /// Takes the calibration-scope values of `settings` (FR-CAL-015).
    pub fn from_settings(settings: &Settings) -> Self {
        let calibration = &settings.calibration;
        Self {
            orientation: settings.orientation.clone(),
            scale: ScaleParams {
                mode: calibration.scale_mode,
                s_locked: calibration.scale_locked_px_per_mm,
                r_ref_mm: None,
                measured_at: None,
            },
            roll_deg: calibration.roll_deg,
            zero_mm: calibration.zero_mm,
            av_offset_us: settings.av_offset_us,
            lens: (settings.lens != LensSettings::default()).then(|| settings.lens.clone()),
            reference_px: calibration.reference_px,
        }
    }

    /// Builds the aim transform of this version for a raw frame W×H
    /// (FR-CAL-001, docs/10 §4.7). A `locked` or `manual` scale uses
    /// `s_locked`. An `auto` scale uses `estimate_px_per_mm`, the running
    /// estimate of the caller (docs/10 §4.2).
    pub fn aim_transform(
        &self,
        raw_width_px: u32,
        raw_height_px: u32,
        estimate_px_per_mm: Option<f64>,
    ) -> Result<AimTransform, TransformError> {
        let px_per_mm = match self.scale.mode {
            ScaleMode::Locked | ScaleMode::Manual => self.scale.s_locked,
            ScaleMode::Auto => estimate_px_per_mm,
        }
        .ok_or(TransformError::InvalidScale)?;
        let lens = match &self.lens {
            Some(lens) => LensCorrection::from_settings(lens)?,
            None => None,
        };
        let transform = AimTransform {
            orientation: Orientation::from_settings(&self.orientation)?,
            raw_width_px,
            raw_height_px,
            reference_px: self.reference_px,
            px_per_mm,
            lens,
            roll_deg: self.roll_deg,
            zero: AimPosition {
                x_mm: self.zero_mm[0],
                y_mm: self.zero_mm[1],
            },
        };
        transform.validate()?;
        Ok(transform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{OrientationSettings, ScaleMode, Settings};

    fn locked(s_px_per_mm: f64) -> CalibrationParams {
        CalibrationParams {
            scale: ScaleParams {
                mode: ScaleMode::Locked,
                s_locked: Some(s_px_per_mm),
                r_ref_mm: Some(15.25),
                measured_at: Some("2026-11-10T10:00:00.000Z".to_owned()),
            },
            ..CalibrationParams::default()
        }
    }

    #[test]
    fn fr_cal_015_calibration_params_round_trip() {
        let params = CalibrationParams {
            orientation: OrientationSettings {
                rotate: 90,
                mirror_h: true,
                mirror_v: false,
            },
            roll_deg: 1.5,
            zero_mm: [0.5, -2.0],
            av_offset_us: 12_500,
            lens: Some(crate::settings::LensSettings {
                k1: -0.02,
                focal_px: Some(800.0),
                ..crate::settings::LensSettings::default()
            }),
            reference_px: Some([320.0, 240.0]),
            ..locked(2.0)
        };
        let text = serde_json::to_string(&params).unwrap();
        let back: CalibrationParams = serde_json::from_str(&text).unwrap();
        assert_eq!(back, params);
        let value = serde_json::to_value(&params).unwrap();
        assert_eq!(value["scale"]["s_locked"], 2.0);
        assert_eq!(value["zero_mm"], serde_json::json!([0.5, -2.0]));
        assert!(crate::settings::validate_value(&CalibrationParams::schema(), &value).is_empty());
        // An empty document gives the settings defaults (A3).
        let empty: CalibrationParams = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, CalibrationParams::default());
        assert_eq!(
            empty,
            CalibrationParams::from_settings(&Settings::default())
        );
        assert!(serde_json::from_str::<CalibrationParams>(r#"{"unknown":1}"#).is_err());
    }

    #[test]
    fn fr_cal_015_calibration_params_take_the_calibration_settings() {
        let settings = Settings::default()
            .apply_patch(&serde_json::json!({
                "orientation": {"rotate": 180},
                "calibration": {"scale_mode": "locked", "scale_locked_px_per_mm": 3.0,
                    "roll_deg": 2.0, "zero_mm": [1.0, 1.5], "reference_px": [300.0, 200.0]},
                "av_offset_us": -4000
            }))
            .unwrap();
        let params = CalibrationParams::from_settings(&settings);
        assert_eq!(params.orientation.rotate, 180);
        assert_eq!(params.scale.mode, ScaleMode::Locked);
        assert_eq!(params.scale.s_locked, Some(3.0));
        assert_eq!(params.roll_deg, 2.0);
        assert_eq!(params.zero_mm, [1.0, 1.5]);
        assert_eq!(params.reference_px, Some([300.0, 200.0]));
        assert_eq!(params.av_offset_us, -4000);
        assert_eq!(params.lens, None);
    }

    /// AT-CAL-02 and AT-CAL-04 (docs/10 §10) through the version parameters.
    #[test]
    fn fr_cal_001_calibration_params_build_the_aim_transform() {
        let mirrored = CalibrationParams {
            orientation: OrientationSettings {
                mirror_h: true,
                ..OrientationSettings::default()
            },
            ..locked(2.0)
        };
        let t = mirrored.aim_transform(640, 480, None).unwrap();
        let (u0, v0) = t.oriented_centre();
        let a = t.raw_to_aim(u0 + 10.0, v0).unwrap();
        assert!((a.x_mm - 5.0).abs() < 1e-9 && a.y_mm.abs() < 1e-9, "{a:?}");

        // a_cam = (10, 0) needs u − u0 = −20 px at s = 2.
        let rolled = CalibrationParams {
            roll_deg: 10.0,
            ..locked(2.0)
        };
        let t = rolled.aim_transform(640, 480, None).unwrap();
        let (u0, v0) = t.oriented_centre();
        let a = t.raw_to_aim(u0 - 20.0, v0).unwrap();
        assert!(
            (a.x_mm - 9.848).abs() < 5e-4 && (a.y_mm + 1.736).abs() < 5e-4,
            "{a:?}"
        );
    }

    #[test]
    fn fr_cal_001_calibration_params_resolve_the_scale_mode() {
        let auto = CalibrationParams::default();
        assert_eq!(auto.scale.mode, ScaleMode::Auto);
        assert_eq!(
            auto.aim_transform(640, 480, None),
            Err(TransformError::InvalidScale)
        );
        assert_eq!(
            auto.aim_transform(640, 480, Some(1.5)).unwrap().px_per_mm,
            1.5
        );
        // A locked scale ignores the running estimate.
        assert_eq!(
            locked(2.0)
                .aim_transform(640, 480, Some(1.5))
                .unwrap()
                .px_per_mm,
            2.0
        );
        let bad_lens = CalibrationParams {
            lens: Some(crate::settings::LensSettings {
                k1: 0.1,
                ..crate::settings::LensSettings::default()
            }),
            ..locked(2.0)
        };
        assert_eq!(
            bad_lens.aim_transform(640, 480, None),
            Err(TransformError::InvalidLens)
        );
    }
}
