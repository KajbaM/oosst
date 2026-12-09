//! The Windows device tree (configuration manager): the parents of a
//! device node. The camera adapter (FR-CAP-001) and the WASAPI inputs
//! (FR-CAP-009) find the USB device and its serial number in the parents
//! (windows-support design 2 and 6).

use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_IDW, CM_Get_Parent, CM_Locate_DevNodeW, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
    MAX_DEVICE_ID_LEN,
};

/// The device tree is not deeper than this on a normal system. The limit
/// stops the walk on an unexpected loop.
const MAX_PARENTS: usize = 16;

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
pub fn parents(instance: &str) -> Vec<String> {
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
