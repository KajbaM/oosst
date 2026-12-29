//! The Windows camera adapter (Media Foundation, ADR-019, windows-support
//! design 2 to 5): device enumeration, modes, KS controls, the
//! single-frame preview and the capture stream. The camera pipeline in
//! `platform.rs` uses this adapter, as it uses `v4l2.rs` on Linux.
//!
//! The pure mappings are in `mf_model.rs` and `mf_stream.rs`; the Linux
//! tests cover them. This module only makes the Windows calls.
//!
//! Each device call enters COM and starts Media Foundation for its own
//! duration (`com::Session`). The capture stream keeps both on the
//! pipeline thread until the stream ends.

mod capture;
mod com;
mod devices;
mod ks;
mod reader;

use super::adapter::{reapply_on_open, start_mode};
use super::jpeg::{encode_preview_jpeg, preview_quality};
use super::luma::FrameGeometry;
use super::mf_stream::modes_report;
use super::{CameraControl, CameraDevice, CameraModeSetting, CameraSettingsStore, FrameSource};
use com::Session;
use ks::KsDevice;
use serde_json::Value;
use std::collections::BTreeMap;

/// The cameras of Media Foundation (FR-CAP-001). The list does not open a
/// device.
pub fn enumerate(settings: &CameraSettingsStore) -> Result<Vec<CameraDevice>, String> {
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
                usb_speed_mbps: camera.speed_mbps,
                identity: Some(camera.identity.clone()),
                path: camera.link.clone(),
                id: camera.id.clone(),
            })
            .collect())
    };
    list().inspect_err(|error| tracing::warn!(%error, "Could not list the cameras"))
}

/// The identity of the camera when it is connected. It does not open the
/// device (FR-CAP-008).
pub fn presence(
    id: &str,
    settings: &CameraSettingsStore,
) -> Option<oosst_core::devices::identity::DeviceIdentity> {
    devices::presence(id, settings)
}

/// The native modes of the camera (FR-CAP-002).
pub fn modes(id: &str, settings: &CameraSettingsStore) -> Result<Value, String> {
    let _session = Session::start()?;
    let camera = devices::find(id, settings)?;
    let device = camera.open()?;
    let reader = reader::reader(&device)?;
    let types: Vec<_> = reader::native_types(&reader)?
        .into_iter()
        .map(|(native, _)| native)
        .collect();
    Ok(super::bandwidth::annotate_modes(
        modes_report(id, &types),
        camera.speed_mbps,
    ))
}

/// Checks a mode against the native types of the camera, selects it once
/// on the device and stores it (FR-CAP-002).
pub fn set_mode(
    id: &str,
    requested: &CameraModeSetting,
    settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    if requested.width == 0
        || requested.height == 0
        || requested.interval_numerator == 0
        || requested.interval_denominator == 0
    {
        return Err("Resolution and frame interval must be positive".to_owned());
    }
    if requested.fourcc.len() != 4 {
        return Err("Pixel format must be a four-character code".to_owned());
    }
    let _session = Session::start()?;
    let camera = devices::find(id, settings)?;
    let device = camera.open()?;
    let reader = reader::reader(&device)?;
    let types = reader::native_types(&reader)?;
    reader::select(&reader, &types, requested)?;
    settings.save_mode(id, requested.clone())?;
    Ok(requested.clone())
}

/// Opens the camera in its saved mode, or in the start mode of the
/// `camera.*` keys. The stored control values are re-applied first when
/// `camera.reapply_on_open` is true (FR-CAP-007, docs/21 Q-CAP-6).
fn open(id: &str, settings: &CameraSettingsStore) -> Result<capture::MfSource, String> {
    let mode = start_mode(id, settings)?;
    let session = Session::start()?;
    let (device, ks) = {
        let camera = devices::find(id, settings)?;
        if let Err(error) = settings.refresh_identity(id, &camera.identity) {
            tracing::warn!(camera = id, %error, "Could not store the camera identity");
        }
        // The mode list needs a second open of the device, so the limit has
        // no suggested mode here.
        settings.note_usb_limit(
            id,
            super::bandwidth::usb_limit(&mode, &Value::Null, camera.speed_mbps),
        );
        let device = camera.open()?;
        let ks = KsDevice::of(&device.source);
        (device, ks)
    };
    if reapply_on_open(settings) {
        let errors = ks::reapply(&ks, &settings.saved_controls(id));
        for (control, error) in &errors {
            tracing::warn!(camera = id, control, %error, "Could not re-apply a camera control");
        }
        settings.set_reapply_errors(id, errors);
    }
    // `session` moves into the source last, so each COM object of this
    // function is released before COM stops.
    let source = capture::open(session, device, ks, &mode)?;
    settings.note_open_mode(id, &mode)?;
    Ok(source)
}

/// One JPEG frame of the camera for the setup view.
pub fn preview_frame(id: &str, settings: &CameraSettingsStore) -> Result<Vec<u8>, String> {
    let mut source = open(id, settings)?;
    let format = source.format().clone();
    for attempt in 1..=8 {
        let frame = source.next_frame()?;
        if frame.bytes.is_empty() || frame.damaged {
            tracing::warn!(
                camera = id,
                attempt,
                "Retrying empty or damaged camera frame"
            );
            continue;
        }
        let geometry = FrameGeometry {
            width: format.width,
            height: format.height,
            stride: format.stride,
            fourcc: &format.fourcc,
            y16_bits: settings.tracking.app.load().camera.y16_bits,
        };
        match encode_preview_jpeg(&frame.bytes, &geometry, preview_quality(settings)) {
            Ok(jpeg) => return Ok(jpeg),
            Err(error) if error.starts_with("Camera returned an incomplete") => {
                tracing::warn!(camera = id, attempt, %error, "Retrying incomplete camera frame");
            }
            Err(error) => return Err(error),
        }
    }
    Err("Camera did not return a complete frame after eight captures".to_owned())
}

/// Opens the capture stream of the camera (windows-support design 3).
pub(super) fn open_source(
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<Box<dyn FrameSource>, String> {
    open(id, settings).map(|source| Box::new(source) as Box<dyn FrameSource>)
}

/// The KS controls of the camera (FR-CAP-005). Like the V4L2 adapter, it
/// re-applies the stored values first with `write` when
/// `camera.reapply_on_open` is true, because the device can lose them
/// (FR-CAP-007). Without `write`, the read does not change the camera.
pub fn controls(
    id: &str,
    settings: &CameraSettingsStore,
    write: bool,
) -> Result<Vec<CameraControl>, String> {
    let _session = Session::start()?;
    let camera = devices::find(id, settings)?;
    let device = camera.open()?;
    let ks = KsDevice::of(&device.source);
    let saved = settings.saved_controls(id);
    if write {
        let errors = if reapply_on_open(settings) {
            ks::reapply(&ks, &saved)
        } else {
            BTreeMap::new()
        };
        settings.set_reapply_errors(id, errors);
    }
    Ok(ks::describe_all(&ks, &saved, settings.reapply_errors(id)))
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

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
