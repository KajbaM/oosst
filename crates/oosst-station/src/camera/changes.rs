//! The changes of the camera settings and of the camera part of the equipment
//! profile (FR-CAP-007, FR-PRO-002).

use super::{
    bandwidth, calibration_key, unix_ms_now, CameraCalibration, CameraModeSetting, CameraSettings,
    CameraSettingsStore, EquipmentCamera,
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{atomic::Ordering, Arc, Mutex},
};

impl CameraSettingsStore {
    /// The value of `trace.outside_hold_ms` that a station of 0.10.0 or
    /// older kept in this file. `None` = the default.
    pub fn former_trace_hold(&self) -> Option<u32> {
        let hold = self.snapshot().trace.outside_hold_ms;
        let default = oosst_core::trace::TraceSettings::default().outside_hold_ms;
        (hold != default).then_some(hold)
    }

    /// Removes the value of [`Self::former_trace_hold`]: the settings
    /// document has it now.
    pub fn forget_trace_hold(&self) -> Result<(), String> {
        self.update(|settings| settings.trace = oosst_core::trace::TraceSettings::default())
    }

    /// Changes the settings and saves them. Nothing changes when the save
    /// fails. Equal settings are not written again.
    pub(super) fn update(&self, update: impl FnOnce(&mut CameraSettings)) -> Result<(), String> {
        self.update_then(update, || ())
    }

    /// As [`Self::update`], then calls `saved` before another change of the
    /// settings can start. A failed save does not call it.
    pub(super) fn update_then(
        &self,
        update: impl FnOnce(&mut CameraSettings),
        saved: impl FnOnce(),
    ) -> Result<(), String> {
        let _writer = self
            .save
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let former = self.snapshot();
        let mut settings = former.clone();
        update(&mut settings);
        if self.persist {
            let serialize = |settings: &CameraSettings| {
                serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())
            };
            let serialized = serialize(&settings)?;
            let equal = serialized == serialize(&former)?;
            if equal && self.path.exists() && !self.damaged.is_marked() {
                saved();
                return Ok(());
            }
            self.damaged
                .set_aside(&self.path)
                .and_then(|()| {
                    use crate::stored_file::{replace, Access};
                    replace(&self.path, &serialized, Access::Default)
                })
                .map_err(|error| format!("Could not persist camera settings: {error}"))?;
        }
        let calibrated = settings.calibrations != former.calibrations;
        *self
            .settings
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = settings;
        if calibrated {
            self.announce_calibrations();
        }
        saved();
        Ok(())
    }

    pub(super) fn save_device(
        &self,
        device_id: &str,
        identity: Option<oosst_core::devices::identity::DeviceIdentity>,
    ) -> Result<(), String> {
        // The current equipment profile uses the selected camera. The mode
        // and the control values of another camera do not apply to it: the
        // profile gets the last values of the selected camera (FR-PRO-002).
        // A profile without a camera keeps its values when the station has
        // none for this camera.
        let known = self.snapshot();
        let mode = known.modes.get(device_id).cloned();
        let controls = known.controls.get(device_id).cloned();
        let stored = identity.clone();
        let select = |settings: &mut CameraSettings| {
            settings.selected_device_id = Some(device_id.to_owned());
            if let Some(identity) = stored {
                settings.identities.insert(device_id.to_owned(), identity);
            }
        };
        self.update_then(select, || {
            self.update_equipment(|camera| {
                let other_camera = camera
                    .device_id
                    .as_deref()
                    .is_some_and(|id| id != device_id);
                let no_camera = camera.device_id.is_none();
                if other_camera || (no_camera && mode.is_some()) {
                    camera.mode = mode;
                }
                if other_camera || (no_camera && controls.is_some()) {
                    camera.controls = controls.unwrap_or_default();
                }
                camera.device_id = Some(device_id.to_owned());
                camera.identity = identity;
            });
        })?;
        // The link belongs to the selected camera (FR-CAP-008). A preview
        // of this camera can run already.
        if known.selected_device_id.as_deref() != Some(device_id) {
            self.link.idle();
            // The selection needs a connected camera. Without this, the
            // absence of the former camera stays until the next check.
            self.link.set_present(Some(device_id), true);
            if self.capture_delivers(device_id) {
                self.link.connected(device_id);
            }
        }
        Ok(())
    }

    /// True when the capture of the camera runs and gave a frame.
    pub(super) fn capture_delivers(&self, device_id: &str) -> bool {
        self.performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .is_some_and(|counters| {
                counters.elapsed_us.load(Ordering::Acquire) == 0
                    && counters.first_frame_us.load(Ordering::Relaxed) != 0
            })
    }

    /// True for the camera that is selected now.
    pub(super) fn is_selected(&self, device_id: &str) -> bool {
        self.settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .selected_device_id
            .as_deref()
            == Some(device_id)
    }

    /// Stores the identity of an opened camera when it changed (for example
    /// a new USB port), so the next reconnect finds the camera. A camera
    /// without a stored identity gets one only when it is the selected
    /// camera (for example settings from an older station version).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(super) fn refresh_identity(
        &self,
        device_id: &str,
        identity: &oosst_core::devices::identity::DeviceIdentity,
    ) -> Result<(), String> {
        let (current, selected) = {
            let settings = self
                .settings
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                settings.identities.get(device_id).cloned(),
                settings.selected_device_id.as_deref() == Some(device_id),
            )
        };
        if current.as_ref() == Some(identity) || (current.is_none() && !selected) {
            return Ok(());
        }
        self.update(|settings| {
            settings
                .identities
                .insert(device_id.to_owned(), identity.clone());
        })
    }

    /// The stored camera identities by id.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(super) fn identities(
        &self,
    ) -> BTreeMap<String, oosst_core::devices::identity::DeviceIdentity> {
        self.settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .identities
            .clone()
    }

    /// The current equipment profile id and its camera part.
    pub fn equipment(&self) -> Option<(String, EquipmentCamera)> {
        self.equipment
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Makes `id` the current equipment profile with its camera part
    /// (FR-PRO-002). Its control values and mode apply at the next
    /// (re)open of the camera. The selection is saved in the settings file.
    pub fn set_equipment(&self, id: &str, camera: EquipmentCamera) -> Result<(), String> {
        *self
            .equipment
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((id.to_owned(), camera));
        if self.snapshot().selected_equipment_id.as_deref() == Some(id) {
            return Ok(());
        }
        // The fallback was for the saved mode of the former profile.
        self.fallback_modes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        self.update(|settings| settings.selected_equipment_id = Some(id.to_owned()))
    }

    /// The per-device values of the selected camera, as an equipment camera
    /// part. Before FR-CAP-007 the station stored the control values per
    /// camera; they become the content of the default profile.
    pub fn legacy_camera(&self) -> EquipmentCamera {
        let settings = self.snapshot();
        let device = settings.selected_device_id.clone();
        let get = |device: &String| {
            (
                settings.identities.get(device).cloned(),
                settings.modes.get(device).cloned(),
                settings.controls.get(device).cloned().unwrap_or_default(),
            )
        };
        let (identity, mode, controls) = device.as_ref().map(get).unwrap_or_default();
        EquipmentCamera {
            device_id: device,
            identity,
            mode,
            controls,
        }
    }

    /// Changes the camera part of the current profile. Returns false when
    /// no profile is current.
    pub(super) fn update_equipment(&self, change: impl FnOnce(&mut EquipmentCamera)) -> bool {
        let mut equipment = self
            .equipment
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        equipment
            .as_mut()
            .map(|(_, camera)| change(camera))
            .is_some()
    }

    /// Changes the camera part of the current profile when it applies to
    /// the camera `device_id` (see [`Self::equipment_for`]). A change on
    /// another camera does not touch the profile (FR-PRO-002).
    pub(super) fn update_equipment_for(
        &self,
        device_id: &str,
        change: impl FnOnce(&mut EquipmentCamera),
    ) {
        self.update_equipment(|camera| {
            if camera.device_id.as_deref().is_none_or(|id| id == device_id) {
                change(camera);
            }
        });
    }

    /// The camera part of the current profile when it applies to the
    /// camera `device_id` (the profile camera, or a profile without one).
    pub(super) fn equipment_for(&self, device_id: &str) -> Option<Option<EquipmentCamera>> {
        self.equipment().map(|(_, camera)| {
            camera
                .device_id
                .as_deref()
                .is_none_or(|id| id == device_id)
                .then_some(camera)
        })
    }

    /// Stores a control value in the current equipment profile
    /// (FR-CAP-007). The settings file keeps the last value per camera,
    /// which applies when no profile is current.
    pub(super) fn save_control(
        &self,
        device_id: &str,
        control_id: &str,
        value: Value,
    ) -> Result<(), String> {
        let last = value.clone();
        let store = |settings: &mut CameraSettings| {
            let controls = settings.controls.entry(device_id.to_owned()).or_default();
            controls.insert(control_id.to_owned(), last);
        };
        self.update_then(store, || {
            self.update_equipment_for(device_id, |camera| {
                camera.controls.insert(control_id.to_owned(), value);
            });
            // The camera has the new value, so the former error is old.
            if let Some(errors) = self
                .reapply_errors
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get_mut(device_id)
            {
                errors.remove(control_id);
            }
        })
    }

    /// Saves the mode that the user selected. It replaces a fallback mode.
    pub(super) fn save_mode(&self, device_id: &str, mode: CameraModeSetting) -> Result<(), String> {
        let last = mode.clone();
        let store = |settings: &mut CameraSettings| {
            settings.modes.insert(device_id.to_owned(), last);
        };
        self.update_then(store, || {
            self.set_fallback_mode(device_id, None);
            self.update_equipment_for(device_id, |camera| camera.mode = Some(mode));
        })
    }

    /// The saved modes for the camera, best first: the mode of the current
    /// profile, then the last mode of this camera.
    pub(super) fn saved_modes(&self, device_id: &str) -> Vec<CameraModeSetting> {
        let mut modes: Vec<CameraModeSetting> = self.saved_mode(device_id).into_iter().collect();
        if let Some(last) = self.snapshot().modes.get(device_id) {
            if !modes.contains(last) {
                modes.push(last.clone());
            }
        }
        modes
    }

    /// The saved mode of the camera: the mode of the current profile, else
    /// the last mode of this camera.
    pub(super) fn saved_mode(&self, device_id: &str) -> Option<CameraModeSetting> {
        self.equipment_for(device_id)
            .flatten()
            .and_then(|camera| camera.mode)
            .or_else(|| self.snapshot().modes.get(device_id).cloned())
    }

    /// The mode that the camera uses: the fallback mode, else the saved
    /// mode.
    pub(crate) fn mode_for(&self, device_id: &str) -> Option<CameraModeSetting> {
        self.fallback_mode(device_id)
            .or_else(|| self.saved_mode(device_id))
    }

    /// The mode that opened in place of the saved mode, if any.
    pub fn fallback_mode(&self, device_id: &str) -> Option<CameraModeSetting> {
        self.fallback_modes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .cloned()
    }

    /// The lock that the start of a capture of this camera holds.
    pub(super) fn capture_start(&self, device_id: &str) -> Arc<Mutex<()>> {
        let mut starts = self
            .capture_starts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(starts.entry(device_id.to_owned()).or_default())
    }

    /// The camera is not connected. The next open finds its modes again.
    pub fn forget_fallback_mode(&self, device_id: &str) {
        self.set_fallback_mode(device_id, None);
    }

    /// The errors of the last re-apply of the stored values of a camera.
    pub(super) fn reapply_errors(&self, device_id: &str) -> BTreeMap<String, String> {
        self.reapply_errors
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Keeps the errors of a re-apply, for the reads of the control list
    /// that do not write to the camera.
    pub(super) fn set_reapply_errors(&self, device_id: &str, errors: BTreeMap<String, String>) {
        self.reapply_errors
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(device_id.to_owned(), errors);
    }

    pub(super) fn set_fallback_mode(&self, device_id: &str, mode: Option<CameraModeSetting>) {
        let mut modes = self
            .fallback_modes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match mode {
            Some(mode) => modes.insert(device_id.to_owned(), mode),
            None => modes.remove(device_id),
        };
    }

    /// Notes the mode that the camera opened with (FR-CAP-002). A camera
    /// can lose its saved mode for a time, for example at a slower USB
    /// port. Then the saved mode stays, and the camera uses `mode` as a
    /// fallback. A camera without a saved mode of its own saves `mode`.
    #[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
    pub(super) fn note_open_mode(
        &self,
        device_id: &str,
        mode: &CameraModeSetting,
    ) -> Result<(), String> {
        let is_mode = |saved: &CameraModeSetting| bandwidth::same_mode(saved, mode);
        if self.saved_mode(device_id).as_ref().is_some_and(is_mode) {
            self.set_fallback_mode(device_id, None);
            return Ok(());
        }
        // The mode of a profile without a camera can be from another camera.
        // It is a mode of this camera when the station knows this camera.
        let of_profile = self
            .equipment()
            .is_some_and(|(_, camera)| camera.device_id.as_deref() == Some(device_id));
        let known = self.snapshot().modes.contains_key(device_id);
        if known || (of_profile && self.saved_mode(device_id).is_some()) {
            self.set_fallback_mode(device_id, Some(mode.clone()));
            return Ok(());
        }
        self.save_mode(device_id, mode.clone())
    }

    /// The saved mode and the mode in use, while the camera uses a fallback
    /// mode (A10).
    pub fn mode_fallback(&self, device_id: &str) -> Option<(CameraModeSetting, CameraModeSetting)> {
        Some((self.saved_mode(device_id)?, self.fallback_mode(device_id)?))
    }

    pub(super) fn save_calibration(
        &self,
        device_id: &str,
        calibration: CameraCalibration,
    ) -> Result<(), String> {
        self.update(|settings| {
            settings.calibrations.insert(
                calibration_key(device_id, &calibration.target_id),
                calibration,
            );
        })
    }

    pub(super) fn save_zero(
        &self,
        device_id: &str,
        target_id: &str,
        zero_x_mm: f64,
        zero_y_mm: f64,
    ) -> Result<CameraCalibration, String> {
        if !zero_x_mm.is_finite() || !zero_y_mm.is_finite() {
            return Err("Calibration zero must be finite".to_owned());
        }
        if zero_x_mm.abs() > 500.0 || zero_y_mm.abs() > 500.0 {
            return Err("Calibration zero must be within 500 mm in either direction".to_owned());
        }
        let key = calibration_key(device_id, target_id);
        let mut updated = None;
        self.update(|settings| {
            if let Some(calibration) = settings.calibrations.get_mut(&key) {
                calibration.zero_x_mm = zero_x_mm;
                calibration.zero_y_mm = zero_y_mm;
                calibration.saved_unix_ms = Some(unix_ms_now());
                updated = Some(calibration.clone());
            }
        })?;
        updated.ok_or_else(|| "Lock the camera scale for this target first".to_owned())
    }

    pub(crate) fn calibration_for(
        &self,
        device_id: &str,
        target_id: &str,
    ) -> Option<CameraCalibration> {
        self.snapshot()
            .calibrations
            .get(&calibration_key(device_id, target_id))
            .cloned()
    }

    pub(super) fn saved_controls(&self, device_id: &str) -> BTreeMap<String, Value> {
        if let Some(camera) = self.equipment_for(device_id) {
            return camera.map(|camera| camera.controls).unwrap_or_default();
        }
        self.snapshot()
            .controls
            .get(device_id)
            .cloned()
            .unwrap_or_default()
    }
}
