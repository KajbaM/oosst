//! The KS camera controls of the Media Foundation adapter (FR-CAP-005 to
//! FR-CAP-007, windows-support design 5, docs/14 §8.2).
//!
//! `IAMCameraControl` and `IAMVideoProcAmp` of the media source give the
//! KS properties. `mf_model` maps them into the control model of the V4L2
//! adapter, so the API and the UI are the same on both platforms.

use super::com::error_text;
use crate::camera::controls::{describe, reapply_order, validate};
use crate::camera::mf_model::{
    exposure_log2_to_us, ks_entry, ks_write, model_controls, KsControl, KsRange, KsSet, KsValue,
    KsWrite, ModelControl, KS_CONTROLS,
};
use crate::camera::CameraControl;
use serde_json::Value;
use std::collections::BTreeMap;
use windows::core::Interface;
use windows::Win32::Media::DirectShow::{
    CameraControl_Exposure, IAMCameraControl, IAMVideoProcAmp,
};
use windows::Win32::Media::MediaFoundation::IMFMediaSource;

/// The two KS control interfaces of one media source. A source without
/// one of them has no properties of that set.
pub struct KsDevice {
    camera: Option<IAMCameraControl>,
    video: Option<IAMVideoProcAmp>,
}

impl KsDevice {
    pub fn of(source: &IMFMediaSource) -> Self {
        Self {
            camera: source.cast().ok(),
            video: source.cast().ok(),
        }
    }

    /// `GetRange` of a property, `None` when the device does not have it.
    fn range(&self, entry: &KsControl) -> Option<KsRange> {
        let (mut minimum, mut maximum, mut step, mut default, mut caps) = (0, 0, 0, 0, 0);
        // SAFETY: each out pointer points to a local `i32`.
        let result = unsafe {
            match entry.set {
                KsSet::CameraControl => self.camera.as_ref()?.GetRange(
                    entry.property,
                    &mut minimum,
                    &mut maximum,
                    &mut step,
                    &mut default,
                    &mut caps,
                ),
                KsSet::VideoProcAmp => self.video.as_ref()?.GetRange(
                    entry.property,
                    &mut minimum,
                    &mut maximum,
                    &mut step,
                    &mut default,
                    &mut caps,
                ),
            }
        };
        result.ok().map(|()| KsRange {
            minimum,
            maximum,
            step,
            default,
            caps,
        })
    }

    /// `Get` of a property: the value and the mode now.
    fn get(&self, set: KsSet, property: i32) -> Option<KsValue> {
        let (mut value, mut flags) = (0, 0);
        // SAFETY: both out pointers point to local `i32` values.
        let result = unsafe {
            match set {
                KsSet::CameraControl => self.camera.as_ref()?.Get(property, &mut value, &mut flags),
                KsSet::VideoProcAmp => self.video.as_ref()?.Get(property, &mut value, &mut flags),
            }
        };
        result.ok().map(|()| KsValue { value, flags })
    }

    /// `Set` of a property.
    fn set(&self, write: KsWrite) -> Result<(), String> {
        let missing = || "Control is not supported by this camera".to_owned();
        // SAFETY: plain calls with values; the interfaces are valid.
        let result = unsafe {
            match write.set {
                KsSet::CameraControl => self.camera.as_ref().ok_or_else(missing)?.Set(
                    write.property,
                    write.value,
                    write.flags,
                ),
                KsSet::VideoProcAmp => self.video.as_ref().ok_or_else(missing)?.Set(
                    write.property,
                    write.value,
                    write.flags,
                ),
            }
        };
        result.map_err(|error| error_text("The camera refused the value", &error))
    }

    /// The model controls of all properties that the device has. A
    /// property whose `GetRange` fails is not listed; the debug log names
    /// these properties (A10).
    pub fn model(&self) -> Vec<ModelControl> {
        let mut controls = Vec::new();
        let mut skipped = Vec::new();
        for entry in KS_CONTROLS {
            match self.range(entry) {
                Some(range) => controls.extend(model_controls(
                    entry,
                    range,
                    self.get(entry.set, entry.property),
                )),
                None => skipped.push(entry.name),
            }
        }
        if !skipped.is_empty() {
            tracing::debug!(
                properties = skipped.join("; "),
                "The camera does not have these KS properties"
            );
        }
        controls
    }

    /// The model control of one key: only its KS property is read.
    fn control(&self, key: u32) -> Option<ModelControl> {
        let entry = ks_entry(key)?;
        let range = self.range(entry)?;
        model_controls(entry, range, self.get(entry.set, entry.property))
            .into_iter()
            .find(|control| control.spec.id == key)
    }

    /// The exposure time now, µs, from `CameraControl_Exposure` (log2
    /// seconds). `None` when the device has no exposure property.
    pub fn exposure_us(&self) -> Option<u32> {
        self.get(KsSet::CameraControl, CameraControl_Exposure.0)
            .and_then(|now| exposure_log2_to_us(now.value))
    }

    /// The camera control interface for the exposure read-back thread.
    pub fn camera_control(&self) -> Option<IAMCameraControl> {
        self.camera.clone()
    }
}

/// The exposure time now, µs, of a camera control interface.
pub fn read_exposure_us(camera: &IAMCameraControl) -> Option<u32> {
    let (mut value, mut flags) = (0, 0);
    // SAFETY: both out pointers point to local `i32` values.
    unsafe { camera.Get(CameraControl_Exposure.0, &mut value, &mut flags) }.ok()?;
    exposure_log2_to_us(value)
}

/// Writes one model value and reads it back (FR-CAP-006). The value is
/// checked against the description of the control first.
pub fn apply(device: &KsDevice, key: u32, value: &Value) -> Result<Value, String> {
    let control = device
        .control(key)
        .ok_or_else(|| "Control is not supported by this camera".to_owned())?;
    let input = validate(&control.spec, value)?;
    let entry =
        ks_entry(key).ok_or_else(|| "Control is not supported by this camera".to_owned())?;
    let current = device
        .get(entry.set, entry.property)
        .ok_or_else(|| format!("Could not read {}", control.spec.name))?;
    device.set(ks_write(key, input, current)?)?;
    device
        .control(key)
        .map(|control| control.current)
        .ok_or_else(|| format!("Could not read {} back", control.spec.name))
}

/// Re-applies the stored values in the defined order: automatic modes
/// first, then manual values, each against the control flags now. A value
/// that the camera reads back differently is an error too (FR-CAP-007,
/// docs/16 §4.7, docs/21 Q-CAP-6). Returns the errors by control id.
pub fn reapply(device: &KsDevice, saved: &BTreeMap<String, Value>) -> BTreeMap<String, String> {
    let specs: Vec<_> = device
        .model()
        .into_iter()
        .map(|control| control.spec)
        .collect();
    let mut errors = BTreeMap::new();
    for (control_id, value) in reapply_order(&specs, saved) {
        let result = control_id
            .parse::<u32>()
            .map_err(|_| "Invalid control identifier".to_owned())
            .and_then(|key| apply(device, key, value));
        let error = match result {
            Ok(read_back) if read_back == *value => continue,
            Ok(read_back) => format!("The camera reads back {read_back} instead of {value}"),
            Err(error) => error,
        };
        errors.insert(control_id.clone(), error);
    }
    errors
}

/// The API descriptions of all controls with the stored values and the
/// re-apply errors (FR-CAP-005).
pub fn describe_all(
    device: &KsDevice,
    saved: &BTreeMap<String, Value>,
    mut errors: BTreeMap<String, String>,
) -> Vec<CameraControl> {
    let controls = device.model();
    let specs: Vec<_> = controls
        .iter()
        .map(|control| control.spec.clone())
        .collect();
    controls
        .into_iter()
        .map(|control| {
            let key = control.spec.id.to_string();
            describe(
                &control.spec,
                &specs,
                control.current,
                saved.get(&key).cloned(),
                errors.remove(&key),
            )
        })
        .collect()
}
