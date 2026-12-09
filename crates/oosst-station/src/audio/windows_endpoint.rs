//! The device tree of a WASAPI input (FR-CAP-009, windows-support
//! design 6). The pure rule is in [`super::endpoint`].

use super::endpoint::{endpoint_instance_id, usb_identity};
use crate::windows_device_tree::parents;
use miniaudio::DeviceId;
use oosst_core::devices::identity::DeviceIdentity;

/// The WASAPI endpoint id of a miniaudio input, for example
/// `{0.0.1.00000000}.{8a4c…}`. `None`: the id is empty.
fn wasapi_id(id: &DeviceId) -> Option<String> {
    // SAFETY: `DeviceId` is `repr(transparent)` over `ma_device_id`. With
    // the WASAPI back end, miniaudio writes the endpoint id as a
    // null-terminated UTF-16 text in the `wasapi` member of the union. The
    // member is a fixed array, so the read stays inside the value.
    let wide: [u16; 64] =
        unsafe { (*std::ptr::from_ref(id).cast::<miniaudio_sys::ma_device_id>()).wasapi };
    let end = wide
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(wide.len());
    (end > 0).then(|| String::from_utf16_lossy(&wide[..end]))
}

/// The USB identity of a WASAPI input, when its sound device is on USB.
/// Implements FR-CAP-009 (windows-support design 6).
pub fn input_usb_identity(id: &DeviceId, name: &str) -> Option<DeviceIdentity> {
    let endpoint = wasapi_id(id)?;
    let chain = parents(&endpoint_instance_id(&endpoint));
    tracing::debug!(name, endpoint, ?chain, "audio input device tree");
    usb_identity(name, &chain)
}
