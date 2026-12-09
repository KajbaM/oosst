//! The camera list and the presence check of the Media Foundation adapter
//! (FR-CAP-001, FR-CAP-008, windows-support design 4).

use super::com::{error_text, take_co_string};
use crate::camera::mf_model::{camera_id_in_tree, device_identity, link_instance_id};
use crate::camera::nodes::{assign_stored_ids, check_id, Node};
use crate::camera::CameraSettingsStore;
use oosst_core::devices::identity::DeviceIdentity;
use std::collections::BTreeMap;
use std::path::PathBuf;
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW,
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows::Win32::Media::KernelStreaming::KSCATEGORY_VIDEO_CAMERA;
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFAttributes, IMFMediaSource, MFCreateAttributes, MFEnumDeviceSources,
    MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
};
use windows::Win32::System::Com::CoTaskMemFree;

/// The instance ids of the parents of the device of a symbolic link, the
/// nearest parent first. Empty when the link has no device instance or the
/// device is not in the device tree.
fn link_parents(link: &str) -> Vec<String> {
    link_instance_id(link)
        .map(|instance| crate::windows_device_tree::parents(&instance))
        .unwrap_or_default()
}

/// One video capture device of Media Foundation with its stable id.
pub struct Camera {
    pub id: String,
    /// The symbolic link of the device interface.
    pub link: String,
    pub identity: DeviceIdentity,
    activate: IMFActivate,
}

impl Camera {
    /// Creates the media source of the device. The device does not stream
    /// yet.
    pub fn open(&self) -> Result<Device, String> {
        // SAFETY: `activate` is a valid activation object of a video
        // capture device; the result is a new reference.
        unsafe { self.activate.ActivateObject::<IMFMediaSource>() }
            .map(|source| Device { source })
            .map_err(|error| error_text("Could not open the camera", &error))
    }
}

/// The media source of an open device. The drop shuts the source down.
pub struct Device {
    pub source: IMFMediaSource,
}

impl Drop for Device {
    fn drop(&mut self) {
        // The source reader shuts the source down when it is released, so
        // a second shutdown can fail with `MF_E_SHUTDOWN`.
        // SAFETY: `source` is a valid media source.
        let _ = unsafe { self.source.Shutdown() };
    }
}

/// A string attribute, or `None` when the attribute is not set.
fn string_attribute(attributes: &IMFAttributes, key: &GUID) -> Option<String> {
    let mut text = PWSTR::null();
    let mut length = 0_u32;
    // SAFETY: both out pointers point to local values. On success, COM
    // allocated the string and the caller owns it.
    unsafe { attributes.GetAllocatedString(key, &mut text, &mut length) }.ok()?;
    // SAFETY: the string comes from `GetAllocatedString` and is freed once.
    Some(unsafe { take_co_string(text) })
}

/// The activation objects of the video capture devices. The caller holds
/// a `com::Session`.
fn activates() -> Result<Vec<IMFActivate>, String> {
    let mut attributes: Option<IMFAttributes> = None;
    // SAFETY: the out pointer points to a local value.
    unsafe { MFCreateAttributes(&mut attributes, 1) }
        .map_err(|error| error_text("Could not list the cameras", &error))?;
    let attributes = attributes.ok_or_else(|| "Could not list the cameras".to_owned())?;
    // SAFETY: both pointers point to constant GUIDs.
    unsafe {
        attributes.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )
    }
    .map_err(|error| error_text("Could not list the cameras", &error))?;
    let mut array: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0_u32;
    // SAFETY: the out pointers point to local values.
    unsafe { MFEnumDeviceSources(&attributes, &mut array, &mut count) }
        .map_err(|error| error_text("Could not list the cameras", &error))?;
    if array.is_null() {
        return Ok(Vec::new());
    }
    // SAFETY: `MFEnumDeviceSources` gives an array of `count` interface
    // pointers from `CoTaskMemAlloc`. The caller owns the array and each
    // reference. `take` moves each reference out, so each is released
    // once, then the array is freed once.
    let list = unsafe {
        let slots = std::slice::from_raw_parts_mut(array, count as usize);
        let list: Vec<IMFActivate> = slots.iter_mut().filter_map(Option::take).collect();
        CoTaskMemFree(Some(array as *const _));
        list
    };
    Ok(list)
}

/// The video capture devices with their stable ids, sorted by id. A device
/// whose id is not found takes a stored id when its identity matches the
/// stored identity (FR-CAP-001, FR-CAP-008). The caller holds a
/// `com::Session` while it uses the result.
pub fn list(stored: &BTreeMap<String, DeviceIdentity>) -> Result<Vec<Camera>, String> {
    let activates = activates()?;
    let mut nodes: Vec<Node> = activates
        .iter()
        .map(|activate| {
            let link = string_attribute(
                activate,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
            )
            .unwrap_or_default();
            let name = string_attribute(activate, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME)
                .unwrap_or_default();
            let parents = link_parents(&link);
            Node {
                id: camera_id_in_tree(&link, &parents),
                identity: device_identity(&link, &name, &parents),
                path: PathBuf::from(link),
                speed_mbps: None,
            }
        })
        .collect();
    assign_stored_ids(&mut nodes, stored);
    let mut cameras: Vec<Camera> = nodes
        .into_iter()
        .zip(activates)
        .map(|(node, activate)| Camera {
            id: node.id,
            link: node.path.to_string_lossy().into_owned(),
            identity: node.identity,
            activate,
        })
        .collect();
    cameras.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(cameras)
}

/// The camera of an id. The caller holds a `com::Session` while it uses
/// the result.
pub fn find(id: &str, settings: &CameraSettingsStore) -> Result<Camera, String> {
    check_id(id)?;
    list(&settings.identities())?
        .into_iter()
        .find(|camera| camera.id == id)
        .ok_or_else(|| format!("Camera {id} is no longer connected"))
}

/// The symbolic links of the present camera interfaces
/// (`KSCATEGORY_VIDEO_CAMERA`) from the configuration manager. It does not
/// open a device.
fn interface_links() -> Result<Vec<String>, String> {
    // The list can grow between the two calls; try again then.
    for _ in 0..3 {
        let mut length = 0_u32;
        // SAFETY: the out pointer points to a local value, the GUID is a
        // constant and no device instance is given.
        let result = unsafe {
            CM_Get_Device_Interface_List_SizeW(
                &mut length,
                &KSCATEGORY_VIDEO_CAMERA,
                PCWSTR::null(),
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
                &KSCATEGORY_VIDEO_CAMERA,
                PCWSTR::null(),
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
            .filter(|link| !link.is_empty())
            .map(String::from_utf16_lossy)
            .collect());
    }
    Err("The device interface list changed during the read".to_owned())
}

/// The identity of the camera when it is present. It reads the device
/// interface list only and does not open the device (FR-CAP-001,
/// FR-CAP-008, windows-support design 4). The 500 ms device watcher calls
/// it.
pub fn presence(id: &str, settings: &CameraSettingsStore) -> Option<DeviceIdentity> {
    check_id(id).ok()?;
    let links = match interface_links() {
        Ok(links) => links,
        Err(error) => {
            tracing::debug!(camera = id, %error, "Could not read the camera interfaces");
            return None;
        }
    };
    let stored = settings.identities();
    let name = stored
        .get(id)
        .map(|identity| identity.name.clone())
        .unwrap_or_default();
    // The interface list has no friendly name, so the identity takes the
    // stored name after the match.
    let mut nodes: Vec<Node> = links
        .iter()
        .map(|link| {
            let parents = link_parents(link);
            Node {
                id: camera_id_in_tree(link, &parents),
                identity: device_identity(link, "", &parents),
                path: PathBuf::from(link),
                speed_mbps: None,
            }
        })
        .collect();
    assign_stored_ids(&mut nodes, &stored);
    nodes
        .into_iter()
        .find(|node| node.id == id)
        .map(|node| DeviceIdentity {
            name,
            ..node.identity
        })
}
