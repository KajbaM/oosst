//! The device tree of a WASAPI input (FR-CAP-009, windows-support
//! design 6). The pure rule is in [`super::endpoint`].

use super::endpoint::{endpoint_instance_id, usb_identity};
use miniaudio::DeviceId;
use oosst_core::devices::identity::DeviceIdentity;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_IDW, CM_Get_Parent, CM_Locate_DevNodeW, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
    MAX_DEVICE_ID_LEN,
};

/// The device tree is not deeper than this on a normal system. The limit
/// stops the walk on an unexpected loop.
const MAX_PARENTS: usize = 16;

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

/// The device instance id of a device node.
fn instance_id(node: u32) -> Option<String> {
    let mut buffer = [0_u16; MAX_DEVICE_ID_LEN as usize + 1];
    // SAFETY: the buffer is valid for its full length, and the function
    // writes a null-terminated text into it.
    let result = unsafe { CM_Get_Device_IDW(node, &mut buffer, 0) };
    if result != CR_SUCCESS {
        return None;
    }
    let end = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..end]))
}

/// The instance ids of the parents of a device, the nearest parent first.
/// Empty when the device is not in the device tree.
fn parents(instance: &str) -> Vec<String> {
    let wide: Vec<u16> = instance.encode_utf16().chain(Some(0)).collect();
    let mut node = 0_u32;
    // SAFETY: `wide` is a null-terminated UTF-16 text that lives for the
    // call.
    let result =
        unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(wide.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) };
    let mut chain = Vec::new();
    if result != CR_SUCCESS {
        return chain;
    }
    for _ in 0..MAX_PARENTS {
        let mut parent = 0_u32;
        // SAFETY: `node` is a device node from the configuration manager.
        if unsafe { CM_Get_Parent(&mut parent, node, 0) } != CR_SUCCESS {
            break;
        }
        match instance_id(parent) {
            Some(id) => chain.push(id),
            None => break,
        }
        node = parent;
    }
    chain
}

/// The USB identity of a WASAPI input, when its sound device is on USB.
/// Implements FR-CAP-009 (windows-support design 6).
pub fn input_usb_identity(id: &DeviceId, name: &str) -> Option<DeviceIdentity> {
    let endpoint = wasapi_id(id)?;
    let chain = parents(&endpoint_instance_id(&endpoint));
    tracing::debug!(name, endpoint, ?chain, "audio input device tree");
    usb_identity(name, &chain)
}
