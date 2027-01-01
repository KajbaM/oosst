//! The aim transform of the camera path (FR-CAL-001, FR-CAL-015;
//! docs/10 §4.7, §8).
//!
//! The non-real-time side loads the current calibration version of each
//! target for the current equipment profile from the library. It swaps
//! the versions in as one immutable map, so readers never wait (A4) and
//! never touch the library. Without a version (simulator mode, no library)
//! the transform uses the scale and zero of the camera calibration.

use super::{CameraCalibration, CameraSettingsStore};
use oosst_core::geometry::{AimPosition, AimTransform, CalibrationParams, ScaleParams};
use oosst_core::settings::ScaleMode;
use oosst_core::vision::ScaleHints;
use serde_json::{json, Value};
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
            frame_px: Some([camera.image_width, camera.image_height]),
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

    /// Makes the vision thread read the camera calibrations again. It looks
    /// only for a new `Arc` of the versions (A4). Without this, a frame
    /// between a new version and its camera calibration leaves the tracker
    /// without a scale (FR-CAL-007 "New station").
    pub(super) fn announce_calibrations(&self) {
        self.versions.rcu(|versions| (**versions).clone());
    }

    /// Writes the zero and a locked scale of a new current version to the
    /// camera calibration of the selected camera and the target, so the
    /// settings file agrees with the version (docs/10 §8). Does nothing
    /// without such a camera calibration.
    pub fn mirror_version(
        &self,
        target_id: &str,
        params: &CalibrationParams,
    ) -> Result<(), String> {
        let Some(device_id) = self.snapshot().selected_device_id else {
            return Ok(());
        };
        let key = super::calibration_key(&device_id, target_id);
        if !self.snapshot().calibrations.contains_key(&key) {
            return Ok(());
        }
        self.update(|settings| {
            let Some(camera) = settings.calibrations.get_mut(&key) else {
                return;
            };
            [camera.zero_x_mm, camera.zero_y_mm] = params.zero_mm;
            if let ScaleParams {
                mode: ScaleMode::Locked,
                s_locked: Some(s),
                r_ref_mm,
                frame_px,
                ..
            } = params.scale
            {
                // The scale is valid for its image size only. Two equipment
                // profiles can use the camera with different sizes.
                let frame = frame_px.unwrap_or([camera.image_width, camera.image_height]);
                if camera.px_per_nominal_mm != s
                    || [camera.image_width, camera.image_height] != frame
                {
                    // The warning belongs to the scale lock before.
                    camera.quality_warning = None;
                    camera.saved_unix_ms = Some(super::unix_ms_now());
                }
                [camera.image_width, camera.image_height] = frame;
                camera.px_per_nominal_mm = s;
                if let Some(r_ref) = r_ref_mm {
                    camera.radius_px = Some(s * r_ref);
                }
            }
        })
    }

    /// Adds the camera calibration of the selected camera and the target
    /// from the first scale lock of the calibration wizard (FR-CAL-007).
    /// Does nothing when the camera has a calibration for the target, or
    /// when `params` has no locked scale with its image size: then the scale
    /// is not from this lock.
    pub fn add_calibration(
        &self,
        target_id: &str,
        params: &CalibrationParams,
    ) -> Result<(), String> {
        let Some(device_id) = self.snapshot().selected_device_id else {
            return Ok(());
        };
        let ScaleParams {
            mode: ScaleMode::Locked,
            s_locked: Some(s),
            r_ref_mm,
            frame_px: Some([image_width, image_height]),
            ..
        } = params.scale
        else {
            return Ok(());
        };
        let key = super::calibration_key(&device_id, target_id);
        if self.snapshot().calibrations.contains_key(&key) {
            // [`Self::mirror_version`] wrote the values.
            return Ok(());
        }
        let [zero_x_mm, zero_y_mm] = params.zero_mm;
        let calibration = CameraCalibration {
            target_id: target_id.to_owned(),
            px_per_nominal_mm: s,
            image_width,
            image_height,
            zero_x_mm,
            zero_y_mm,
            quality_warning: None,
            radius_px: r_ref_mm.map(|r_ref| s * r_ref),
            saved_unix_ms: Some(super::unix_ms_now()),
        };
        self.update(|settings| {
            settings.calibrations.insert(key, calibration);
        })
    }

    /// Sets the zero of each camera calibration in the settings file to 0,
    /// except for the targets of `versions` with the selected camera. After
    /// a change of the equipment profile, the other zeros belong to the
    /// former profile (docs/10 §8). Returns the number of changed zeros.
    pub fn clear_former_zeros(&self, versions: &CalibrationVersions) -> Result<usize, String> {
        let snapshot = self.snapshot();
        let former: Vec<String> = snapshot
            .calibrations
            .iter()
            .filter(|(key, camera)| {
                let current = snapshot.selected_device_id.as_deref().is_some_and(|id| {
                    versions.contains_key(&camera.target_id)
                        && **key == super::calibration_key(id, &camera.target_id)
                });
                !current && (camera.zero_x_mm, camera.zero_y_mm) != (0.0, 0.0)
            })
            .map(|(key, _)| key.clone())
            .collect();
        if former.is_empty() {
            return Ok(0);
        }
        self.update(|settings| {
            for key in &former {
                if let Some(camera) = settings.calibrations.get_mut(key) {
                    [camera.zero_x_mm, camera.zero_y_mm] = [0.0, 0.0];
                }
            }
        })?;
        Ok(former.len())
    }

    /// The current calibration version of the target, if one is loaded.
    pub fn calibration_version(&self, target_id: &str) -> Option<Arc<CalibrationVersion>> {
        self.versions.load().get(target_id).cloned()
    }

    /// All current versions. The vision thread compares the `Arc` to see a
    /// new version; it never reads the library (A4).
    pub(crate) fn calibration_versions(&self) -> Arc<CalibrationVersions> {
        self.versions.load_full()
    }

    /// The scale hints of the tracker for the camera and the target in a
    /// W×H frame (docs/10 §4.2, FR-CAL-004). A locked scale of the current
    /// version gives the expected radius s_locked × R_ref. Else the camera
    /// calibration gives it. A camera calibration of another frame size
    /// gives no hints. While the scale lock measures the radius, the
    /// tracker does not hold it.
    pub(crate) fn tracker_scale(
        &self,
        device_id: &str,
        target_id: Option<&str>,
        (width, height): (u32, u32),
        measure_radius: bool,
    ) -> ScaleHints {
        let Some(target_id) = target_id else {
            return ScaleHints::default();
        };
        let Some(camera) = self
            .calibration_for(device_id, target_id)
            .filter(|c| c.image_width == width && c.image_height == height)
        else {
            return ScaleHints::default();
        };
        let locked =
            self.calibration_version(target_id)
                .and_then(|version| match version.params.scale {
                    ScaleParams {
                        mode: ScaleMode::Locked,
                        s_locked: Some(s),
                        r_ref_mm: Some(r_ref),
                        ..
                    } if s > 0.0 && r_ref > 0.0 => Some((s, s * r_ref)),
                    _ => None,
                });
        let (px_per_mm, radius_px) = match locked {
            Some((s, radius)) => (s, Some(radius)),
            None => (camera.px_per_nominal_mm, camera.radius_px),
        };
        ScaleHints {
            r_expected: radius_px.filter(|_| !measure_radius),
            radius_locked: radius_px.is_some() && !measure_radius,
            px_per_mm: Some(px_per_mm),
        }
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

    /// The calibrated centre of each calibrated target of the camera, in
    /// raw pixels of a W×H frame: the raw pixel that gives the aim point
    /// (0, 0), that is p0 adjusted for Z (docs/08 §8.2). A calibration of
    /// another frame size has no centre. The preview thread calls it.
    pub fn calibrated_centres(&self, device_id: &str, width: u32, height: u32) -> Value {
        let prefix = format!("{device_id}|");
        self.snapshot()
            .calibrations
            .iter()
            .filter(|(key, camera)| {
                key.starts_with(&prefix)
                    && (camera.image_width, camera.image_height) == (width, height)
            })
            .filter_map(|(_, camera)| {
                let calibration = self.aim_calibration(device_id, &camera.target_id).ok()?;
                let origin = AimPosition {
                    x_mm: 0.0,
                    y_mm: 0.0,
                };
                let (u, v) = calibration.transform.aim_to_raw(origin).ok()?;
                Some(json!({"target_id": camera.target_id, "u": u, "v": v}))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::settings::OrientationSettings;
    use serde_json::json;

    /// docs/08 §8.2: the calibrated centre is p0 adjusted for Z, in raw
    /// pixels, from the current version of each calibrated target.
    #[test]
    fn fr_det_012_calibrated_centre_follows_the_current_version() {
        let store = CameraSettingsStore::with_test_frames(&[]);
        let camera = "synthetic-audio-camera";
        // The settings-file calibration: 96×96 px, zero 0.
        assert_eq!(
            store.calibrated_centres(camera, 96, 96),
            json!([{"target_id": "issf_10m_air_pistol", "u": 47.5, "v": 47.5}])
        );
        let params = CalibrationParams {
            orientation: OrientationSettings {
                rotate: 90,
                ..OrientationSettings::default()
            },
            scale: ScaleParams {
                mode: ScaleMode::Locked,
                s_locked: Some(2.0),
                ..ScaleParams::default()
            },
            zero_mm: [2.0, 0.0],
            ..CalibrationParams::default()
        };
        store.set_calibration_version(
            "issf_10m_air_pistol",
            CalibrationVersion {
                id: "v".to_owned(),
                params,
            },
        );
        // a_cam = −Z = (−2, 0) mm: 4 px right of the oriented centre,
        // then rotate 90 back to the raw frame.
        assert_eq!(
            store.calibrated_centres(camera, 96, 96),
            json!([{"target_id": "issf_10m_air_pistol", "u": 47.5, "v": 43.5}])
        );
        // A frame of another size has no calibrated centre.
        assert_eq!(store.calibrated_centres(camera, 640, 480), json!([]));
        assert_eq!(store.calibrated_centres("other", 96, 96), json!([]));
    }

    /// FR-CAL-015, docs/10 §8: two equipment profiles use one camera with two
    /// image sizes. The settings entry takes the image size with the scale.
    #[test]
    fn fr_cal_015_the_settings_entry_takes_the_image_size_of_the_version() {
        const TARGET: &str = "issf_10m_air_pistol";
        let camera = "synthetic-audio-camera";
        let store = CameraSettingsStore::with_test_frames(&[]);
        let mode = |width, height| super::super::CameraModeSetting {
            fourcc: "MJPG".to_owned(),
            width,
            height,
            interval_numerator: 1,
            interval_denominator: 60,
        };
        let use_mode = |width, height| {
            store
                .update(|settings| {
                    settings
                        .modes
                        .insert(camera.to_owned(), mode(width, height));
                })
                .expect("mode");
        };
        let params = |s, frame_px| CalibrationParams {
            scale: ScaleParams {
                mode: ScaleMode::Locked,
                s_locked: Some(s),
                r_ref_mm: Some(29.75),
                frame_px,
                ..ScaleParams::default()
            },
            ..CalibrationParams::default()
        };
        let entry = || store.calibration_for(camera, TARGET).expect("entry");
        // The entry of 96×96 px is no scale for another image size.
        assert!(store.has_scale(TARGET), "no mode is known");
        use_mode(640, 480);
        assert!(!store.has_scale(TARGET));

        store
            .update(|settings| {
                for entry in settings.calibrations.values_mut() {
                    entry.quality_warning = Some("too small".to_owned());
                }
            })
            .expect("warning");
        store
            .mirror_version(TARGET, &params(2.0, Some([640, 480])))
            .expect("mirror");
        assert_eq!((entry().image_width, entry().image_height), (640, 480));
        assert_eq!(entry().quality_warning, None, "the warning of the old lock");
        assert!(store.has_scale(TARGET));
        use_mode(1280, 720);
        assert!(!store.has_scale(TARGET));
        // An older version does not know its image size.
        store
            .mirror_version(TARGET, &params(4.0, None))
            .expect("mirror");
        assert_eq!((entry().image_width, entry().px_per_nominal_mm), (640, 4.0));

        // Only a scale with its image size makes a new entry.
        store
            .add_calibration("other", &params(4.0, None))
            .expect("add");
        assert!(store.calibration_for(camera, "other").is_none());
        // The vision thread sees the new entry (FR-CAL-007).
        let before = store.calibration_versions();
        store
            .add_calibration("other", &params(4.0, Some([1280, 720])))
            .expect("add");
        assert!(store.has_scale("other"));
        let after = store.calibration_versions();
        assert!(!Arc::ptr_eq(&before, &after));
        // Another change of the settings does not build the tracker again.
        store
            .update(|settings| settings.selected_device_id = None)
            .expect("update");
        assert!(Arc::ptr_eq(&after, &store.calibration_versions()));
    }

    /// docs/10 §4.2: the locked scale of the current version gives the
    /// expected radius s_locked × R_ref and the radius gate (FR-CAL-004).
    #[test]
    fn fr_cal_004_tracker_radius_comes_from_the_locked_scale_of_the_version() {
        let store = CameraSettingsStore::with_test_frames(&[]);
        let camera = "synthetic-audio-camera";
        let target = Some("issf_10m_air_pistol");
        // The settings-file calibration has no radius: no gate.
        let scale = store.tracker_scale(camera, target, (96, 96), false);
        assert_eq!(scale.r_expected, None);
        assert!(!scale.radius_locked);
        assert_eq!(scale.px_per_mm, Some(1.0));
        let version = |mode| CalibrationVersion {
            id: "v".to_owned(),
            params: CalibrationParams {
                scale: ScaleParams {
                    mode,
                    s_locked: Some(2.0),
                    r_ref_mm: Some(29.75),
                    ..ScaleParams::default()
                },
                ..CalibrationParams::default()
            },
        };
        let before = store.calibration_versions();
        store.set_calibration_version("issf_10m_air_pistol", version(ScaleMode::Locked));
        assert!(!Arc::ptr_eq(&before, &store.calibration_versions()));
        let scale = store.tracker_scale(camera, target, (96, 96), false);
        assert_eq!(scale.r_expected, Some(59.5));
        assert!(scale.radius_locked);
        assert_eq!(scale.px_per_mm, Some(2.0));
        // The scale lock measures the radius: no gate.
        let scale = store.tracker_scale(camera, target, (96, 96), true);
        assert_eq!(scale.r_expected, None);
        assert!(!scale.radius_locked);
        // Another frame size, or no target: no hints.
        assert_eq!(
            store.tracker_scale(camera, target, (640, 480), false),
            ScaleHints::default()
        );
        assert_eq!(
            store.tracker_scale(camera, None, (96, 96), false),
            ScaleHints::default()
        );
        // An auto scale keeps the camera calibration.
        store.set_calibration_version("issf_10m_air_pistol", version(ScaleMode::Auto));
        let scale = store.tracker_scale(camera, target, (96, 96), false);
        assert_eq!((scale.r_expected, scale.px_per_mm), (None, Some(1.0)));
    }
}
