//! The Windows camera adapter (Media Foundation, ADR-019, windows-support
//! design 2 to 5): device enumeration, presence and the KS controls. The
//! modes, the single-frame preview and the capture stream follow in the
//! next pull request (the source reader); until then they fail with a
//! clear message, as on other platforms.
//!
//! The pure mappings are in `mf_model.rs` and `mf_stream.rs`; the Linux
//! tests cover them. This module only makes the Windows calls.
//!
//! Each device call enters COM and starts Media Foundation for its own
//! duration (`com::Session`).
// The capture stream of the next pull request uses the rest of `com` and
// `ks` (the capture priority, the QPC clock, the exposure read).
#![allow(dead_code)]

mod com;
mod devices;
mod ks;

use super::platform::reapply_on_open;
use super::{CameraControl, CameraDevice, CameraModeSetting, CameraSettingsStore, FrameSource};
use com::Session;
use ks::KsDevice;
use serde_json::Value;
use std::collections::BTreeMap;

/// The cameras of Media Foundation (FR-CAP-001). The list does not open a
/// device. An error gives an empty list and a warning in the log.
pub fn enumerate(settings: &CameraSettingsStore) -> Vec<CameraDevice> {
    let list = || -> Result<Vec<CameraDevice>, String> {
        let _session = Session::start()?;
        Ok(devices::list(&settings.identities())?
            .into_iter()
            .map(|camera| CameraDevice {
                name: if camera.identity.name.is_empty() {
                    camera.id.clone()
                } else {
                    camera.identity.name.clone()
                },
                bus: camera
                    .identity
                    .vendor_id
                    .is_some()
                    .then(|| "usb".to_owned()),
                driver: Some("Media Foundation".to_owned()),
                available: true,
                diagnostic: None,
                usb_speed_mbps: None,
                identity: Some(camera.identity.clone()),
                path: camera.link.clone(),
                id: camera.id.clone(),
            })
            .collect())
    };
    list().unwrap_or_else(|error| {
        tracing::warn!(%error, "Could not list the cameras");
        Vec::new()
    })
}

/// The identity of the camera when it is connected. It does not open the
/// device (FR-CAP-008).
pub fn presence(
    id: &str,
    settings: &CameraSettingsStore,
) -> Option<oosst_core::devices::identity::DeviceIdentity> {
    devices::presence(id, settings)
}

pub fn modes(_id: &str, _settings: &CameraSettingsStore) -> Result<Value, String> {
    Err("Camera modes are not implemented on Windows yet".to_owned())
}

pub fn set_mode(
    _id: &str,
    _mode: &CameraModeSetting,
    _settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    Err("Camera mode selection is not implemented on Windows yet".to_owned())
}

pub fn preview_frame(_id: &str, _settings: &CameraSettingsStore) -> Result<Vec<u8>, String> {
    Err("Camera preview is not implemented on Windows yet".to_owned())
}

pub(super) fn open_source(
    _id: &str,
    _settings: &CameraSettingsStore,
) -> Result<Box<dyn FrameSource>, String> {
    Err("Native camera capture is not implemented on Windows yet".to_owned())
}

/// The KS controls of the camera (FR-CAP-005). Like the V4L2 adapter, it
/// re-applies the stored values first when `camera.reapply_on_open` is
/// true, because the device can lose them (FR-CAP-007).
pub fn controls(id: &str, settings: &CameraSettingsStore) -> Result<Vec<CameraControl>, String> {
    let _session = Session::start()?;
    let camera = devices::find(id, settings)?;
    let device = camera.open()?;
    let ks = KsDevice::of(&device.source);
    let saved = settings.saved_controls(id);
    let errors = if reapply_on_open(settings) {
        ks::reapply(&ks, &saved)
    } else {
        BTreeMap::new()
    };
    Ok(ks::describe_all(&ks, &saved, errors))
}

/// Writes one control, reads it back and stores the read-back value
/// (FR-CAP-006, FR-CAP-007).
pub fn set_control(
    id: &str,
    control_id: &str,
    value: &Value,
    settings: &CameraSettingsStore,
) -> Result<Value, String> {
    let key = control_id
        .parse::<u32>()
        .map_err(|_| "Invalid control identifier".to_owned())?;
    let _session = Session::start()?;
    let camera = devices::find(id, settings)?;
    let device = camera.open()?;
    let read_back = ks::apply(&KsDevice::of(&device.source), key, value)?;
    settings.save_control(id, control_id, read_back.clone())?;
    Ok(read_back)
}
