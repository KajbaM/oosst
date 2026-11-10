//! The aim transform of the camera path (FR-CAL-001, FR-CAL-015;
//! docs/10 §4.7, §8).
//!
//! The non-real-time side loads the current calibration version of each
//! target for the current equipment profile from the library. It swaps
//! the versions in as one immutable map, so readers never wait (A4) and
//! never touch the library. Without a version (simulator mode, no library)
//! the transform uses the scale and zero of the camera calibration.

use super::{CameraCalibration, CameraSettingsStore};
use oosst_core::geometry::{AimTransform, CalibrationParams, ScaleParams};
use oosst_core::settings::ScaleMode;
use std::{collections::BTreeMap, sync::Arc};

/// One current calibration version (`calibration_version`, docs/16 §4.1).
#[derive(Clone, Debug, PartialEq)]
pub struct CalibrationVersion {
    pub id: String,
    pub params: CalibrationParams,
}

/// The current versions of the current equipment profile by target id.
pub type CalibrationVersions = BTreeMap<String, Arc<CalibrationVersion>>;

/// The calibration that the camera path applies to one sample.
pub(crate) struct AimCalibration {
    /// The camera calibration: image size and tracker radius.
    pub camera: CameraCalibration,
    pub transform: AimTransform,
    /// The version of `transform`; `None` without a version.
    pub version_id: Option<String>,
}

/// Returns `base` with the locked scale and the zero of a camera
/// calibration (the station settings file). Other values stay.
pub fn with_camera(base: CalibrationParams, camera: &CameraCalibration) -> CalibrationParams {
    CalibrationParams {
        scale: ScaleParams {
            mode: ScaleMode::Locked,
            s_locked: Some(camera.px_per_nominal_mm),
            ..base.scale
        },
        zero_mm: [camera.zero_x_mm, camera.zero_y_mm],
        ..base
    }
}

impl CameraSettingsStore {
    /// Replaces the current calibration versions (FR-CAL-015).
    pub fn set_calibration_versions(&self, versions: CalibrationVersions) {
        self.versions.store(Arc::new(versions));
    }

    /// Makes `version` the current version of the target.
    pub fn set_calibration_version(&self, target_id: &str, version: CalibrationVersion) {
        let version = Arc::new(version);
        self.versions.rcu(|versions| {
            let mut versions = (**versions).clone();
            versions.insert(target_id.to_owned(), Arc::clone(&version));
            versions
        });
    }

    /// The current calibration version of the target, if one is loaded.
    pub fn calibration_version(&self, target_id: &str) -> Option<Arc<CalibrationVersion>> {
        self.versions.load().get(target_id).cloned()
    }

    /// The transform of the current version for the camera and the target
    /// (FR-CAL-001, docs/10 §4.7). The camera calibration gives the raw
    /// frame size. An `auto` scale uses the camera calibration scale.
    pub(crate) fn aim_calibration(
        &self,
        device_id: &str,
        target_id: &str,
    ) -> Result<AimCalibration, String> {
        let camera = self
            .calibration_for(device_id, target_id)
            .ok_or("Lock camera scale first")?;
        let version = self.calibration_version(target_id);
        let params = match &version {
            Some(version) => version.params.clone(),
            None => with_camera(CalibrationParams::default(), &camera),
        };
        let transform = params
            .aim_transform(
                camera.image_width,
                camera.image_height,
                Some(camera.px_per_nominal_mm),
            )
            .map_err(|error| format!("Invalid calibration: {error:?}"))?;
        Ok(AimCalibration {
            camera,
            transform,
            version_id: version.map(|version| version.id.clone()),
        })
    }
}
