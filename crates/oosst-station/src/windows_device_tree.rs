//! The Windows device tree (configuration manager): the parents of a
//! device node, the device interfaces of a class and the speed of a USB
//! hub port. The camera adapter (FR-CAP-001, FR-CAP-002) and the WASAPI
//! inputs (FR-CAP-009) find the USB device, its serial number and its link
//! speed here (windows-support design 2 and 6). The pure rules are in
//! `camera::mf_model` and `audio::endpoint`.

use crate::camera::mf_model::usb_speed_mbps;
use std::ffi::c_void;
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_Registry_PropertyW, CM_Get_Device_IDW, CM_Get_Device_Interface_ListW,
    CM_Get_Device_Interface_List_SizeW, CM_Get_Parent, CM_Locate_DevNodeW, CM_DRP_ADDRESS,
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_LOCATE_DEVNODE_NORMAL, CR_BUFFER_SMALL, CR_SUCCESS,
    MAX_DEVICE_ID_LEN,
};
use windows::Win32::Devices::Usb::{
    GUID_DEVINTERFACE_USB_HUB, IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX,
    IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX_V2, USB_NODE_CONNECTION_INFORMATION_EX,
    USB_NODE_CONNECTION_INFORMATION_EX_V2, USB_PROTOCOLS,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;

/// The device tree is not deeper than this on a normal system. The limit
/// stops the walk on an unexpected loop.
const MAX_PARENTS: usize = 16;

/// The `SupportedUsbProtocols` of the V2 request: USB 1.1, 2.0 and 3.0.
const USB_PROTOCOLS_ALL: u32 = 0b111;

/// A null-terminated UTF-16 copy of a text.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// The device node of a device instance id, or `None` when the device is
/// not in the device tree.
fn locate(instance: &str) -> Option<u32> {
    let wide = wide(instance);
    let mut node = 0_u32;
    // SAFETY: `wide` is a null-terminated UTF-16 text that lives for the
    // call, and the out pointer points to a local value.
    let result =
        unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(wide.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) };
    (result == CR_SUCCESS).then_some(node)
}

/// The parent device node of a node.
fn parent(node: u32) -> Option<u32> {
    let mut parent = 0_u32;
    // SAFETY: `node` is a device node from the configuration manager, and
    // the out pointer points to a local value.
    (unsafe { CM_Get_Parent(&mut parent, node, 0) } == CR_SUCCESS).then_some(parent)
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
pub fn parents(instance: &str) -> Vec<String> {
    let mut chain = Vec::new();
    let Some(mut node) = locate(instance) else {
        return chain;
    };
    for _ in 0..MAX_PARENTS {
        let Some(next) = parent(node) else {
            break;
        };
        match instance_id(next) {
            Some(id) => chain.push(id),
            None => break,
        }
        node = next;
    }
    chain
}

/// The paths of the present device interfaces of a class, of one device
/// when `instance` is given. It does not open a device.
pub fn interface_list(class: &GUID, instance: Option<&str>) -> Result<Vec<String>, String> {
    let instance = instance.map(wide);
    let filter = instance
        .as_ref()
        .map_or(PCWSTR::null(), |instance| PCWSTR(instance.as_ptr()));
    // The list can grow between the two calls; try again then.
    for _ in 0..3 {
        let mut length = 0_u32;
        // SAFETY: the out pointer points to a local value, the GUID lives
        // for the call, and `filter` is null or a null-terminated text that
        // lives for the call.
        let result = unsafe {
            CM_Get_Device_Interface_List_SizeW(
                &mut length,
                class,
                filter,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if result != CR_SUCCESS {
            return Err(format!("The device interface list failed ({})", result.0));
        }
        let mut buffer = vec![0_u16; length as usize];
        // SAFETY: the buffer has `length` elements, as the size call gave.
        let result = unsafe {
            CM_Get_Device_Interface_ListW(
                class,
                filter,
                &mut buffer,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if result == CR_BUFFER_SMALL {
            continue;
        }
        if result != CR_SUCCESS {
            return Err(format!("The device interface list failed ({})", result.0));
        }
        // A list of null-terminated strings, with one more null at the end.
        return Ok(buffer
            .split(|&unit| unit == 0)
            .filter(|path| !path.is_empty())
            .map(String::from_utf16_lossy)
            .collect());
    }
    Err("The device interface list changed during the read".to_owned())
}

/// The bus address of a device node: the hub port number of a USB device.
fn address(node: u32) -> Option<u32> {
    let mut value = 0_u32;
    let mut length = std::mem::size_of::<u32>() as u32;
    // SAFETY: the buffer is a local `u32` and `length` gives its size.
    let result = unsafe {
        CM_Get_DevNode_Registry_PropertyW(
            node,
            CM_DRP_ADDRESS,
            None,
            Some((&raw mut value).cast::<c_void>()),
            &mut length,
            0,
        )
    };
    (result == CR_SUCCESS && length == std::mem::size_of::<u32>() as u32).then_some(value)
}

/// The `Speed` of a hub port (`USB_DEVICE_SPEED`).
fn port_speed(hub: HANDLE, port: u32) -> Option<u8> {
    let mut info = USB_NODE_CONNECTION_INFORMATION_EX {
        ConnectionIndex: port,
        ..Default::default()
    };
    let size = std::mem::size_of::<USB_NODE_CONNECTION_INFORMATION_EX>() as u32;
    let buffer = (&raw mut info).cast::<c_void>();
    // SAFETY: `hub` is an open hub handle; the request reads and writes
    // `size` bytes of the local structure.
    unsafe {
        DeviceIoControl(
            hub,
            IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX,
            Some(buffer.cast_const()),
            size,
            Some(buffer),
            size,
            None,
            None,
        )
    }
    .ok()?;
    Some(info.Speed)
}

/// The V2 flags of a hub port: the SuperSpeed and SuperSpeedPlus bits.
/// `None` when the hub does not give them (USB 2.0 hubs, older systems).
fn port_flags(hub: HANDLE, port: u32) -> Option<u32> {
    let size = std::mem::size_of::<USB_NODE_CONNECTION_INFORMATION_EX_V2>() as u32;
    let mut info = USB_NODE_CONNECTION_INFORMATION_EX_V2 {
        ConnectionIndex: port,
        Length: size,
        SupportedUsbProtocols: USB_PROTOCOLS {
            ul: USB_PROTOCOLS_ALL,
        },
        ..Default::default()
    };
    let buffer = (&raw mut info).cast::<c_void>();
    // SAFETY: as in `port_speed`.
    unsafe {
        DeviceIoControl(
            hub,
            IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX_V2,
            Some(buffer.cast_const()),
            size,
            Some(buffer),
            size,
            None,
            None,
        )
    }
    .ok()?;
    let flags = info.Flags;
    // SAFETY: both members of the union are a `u32` bit field.
    Some(unsafe { flags.ul })
}

/// The link speed, Mbit/s, of a USB device: the speed of its port on the
/// parent hub. `None` when the device, the hub or the port is not found,
/// or the hub does not answer (FR-CAP-002, docs/21 Q-CAP-2).
pub fn usb_port_speed(device_instance: &str) -> Option<u32> {
    let node = locate(device_instance)?;
    let port = address(node)?;
    let hub = instance_id(parent(node)?)?;
    let path = interface_list(&GUID_DEVINTERFACE_USB_HUB, Some(&hub))
        .ok()?
        .into_iter()
        .next()?;
    let path = wide(&path);
    // SAFETY: `path` is a null-terminated UTF-16 text that lives for the
    // call. The handle is closed below.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            GENERIC_WRITE.0,
            FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .ok()?;
    let speed = port_speed(handle, port);
    let flags = port_flags(handle, port);
    // SAFETY: `handle` is the open handle of `CreateFileW`, closed once.
    let _ = unsafe { CloseHandle(handle) };
    tracing::debug!(device_instance, hub, port, ?speed, ?flags, "USB port speed");
    usb_speed_mbps(speed?, flags)
}
