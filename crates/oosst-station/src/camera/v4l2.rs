//! The Linux camera adapter (V4L2, docs/14 §8.1): the device nodes. The
//! modes, the controls and the capture stream are in the folder `v4l2`. The
//! camera pipeline in `platform.rs` uses this adapter.

#[path = "v4l2/capture.rs"]
mod capture;
#[path = "v4l2/controls.rs"]
mod controls;
#[path = "v4l2/exposure.rs"]
mod exposure;
#[path = "v4l2/modes.rs"]
mod modes;

pub(super) use capture::open_source;
pub use controls::{controls, set_control};
pub use modes::{modes, set_mode};

use super::nodes::{self, Node};
use super::{CameraDevice, CameraSettingsStore};
use std::{path::Path, time::Duration};
use v4l::{prelude::*, video::Capture};

/// Opens the device node of a camera id.
fn open_node(id: &str, settings: &CameraSettingsStore) -> Result<(Device, Node), String> {
    let node = find_node(id, settings)?;
    let device = Device::with_path(&node.path).map_err(|error| open_error(&node.path, error))?;
    Ok((device, node))
}

/// The identity of the camera when its node is present.
pub fn presence(
    id: &str,
    settings: &CameraSettingsStore,
) -> Option<oosst_core::devices::identity::DeviceIdentity> {
    find_node(id, settings).ok().map(|node| node.identity)
}

/// The device node of a camera id: by its id, or by its stored USB
/// identity after a renumbering (FR-CAP-001, FR-CAP-008).
fn find_node(id: &str, settings: &CameraSettingsStore) -> Result<Node, String> {
    nodes::check_id(id)?;
    nodes::list(&settings.identities())
        .into_iter()
        .find(|node| node.id == id)
        .ok_or_else(|| format!("Camera {id} is not connected"))
}

/// The system makes the node of a new camera first and sets its access
/// rights a moment later.
const NEW_NODE: Duration = Duration::from_secs(5);

/// True when the node is so new that the system can still change its rights.
fn is_new_node(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|node| node.created().or_else(|_| node.modified()))
        .is_ok_and(|made| made.elapsed().is_ok_and(|age| age < NEW_NODE))
}

fn open_error(path: &Path, error: std::io::Error) -> String {
    let denied = error.kind() == std::io::ErrorKind::PermissionDenied;
    if denied && is_new_node(path) {
        format!(
            "Cannot open {} yet: the system sets the access rights of the new camera.",
            path.display()
        )
    } else if denied {
        format!(
            "Cannot open {}: permission denied. Add this user to the video group, then sign out and back in.",
            path.display()
        )
    } else {
        format!("Cannot open {}: {error}", path.display())
    }
}

/// False for a node that never gives pictures, for example the metadata
/// node that the UVC driver makes beside each camera. It is not a camera, so
/// the camera list leaves it out (FR-CAP-001). `capabilities` are the ones
/// of the node, not of the complete device.
fn gives_pictures(capabilities: v4l::capability::Flags) -> bool {
    use v4l::capability::Flags;
    capabilities.intersects(Flags::VIDEO_CAPTURE | Flags::VIDEO_CAPTURE_MPLANE)
}

pub fn enumerate(settings: &CameraSettingsStore) -> Result<Vec<CameraDevice>, String> {
    Ok(nodes::list(&settings.identities())
        .into_iter()
        .filter_map(describe_node)
        .collect())
}

/// The camera of a device node, or `None` for a node that never gives
/// pictures. A node that does not open stays in the list with the reason.
fn describe_node(node: Node) -> Option<CameraDevice> {
    let mut camera = CameraDevice {
        name: if node.identity.name.is_empty() {
            node.id.clone()
        } else {
            oosst_core::devices::identity::camera_display_name(&node.identity.name).to_owned()
        },
        id: node.id,
        path: node.path.display().to_string(),
        bus: None,
        driver: None,
        available: false,
        diagnostic: None,
        identity: Some(node.identity),
        usb_speed_mbps: node.speed_mbps,
    };
    let opened = Device::with_path(&node.path).map_err(|error| open_error(&node.path, error));
    let caps = opened.and_then(|device| {
        let caps = device.query_caps().map_err(|error| error.to_string())?;
        Ok((device, caps))
    });
    match caps {
        Ok((_, caps)) if !gives_pictures(caps.capabilities) => return None,
        Ok((device, caps)) => {
            let single_planar_capture = caps
                .capabilities
                .contains(v4l::capability::Flags::VIDEO_CAPTURE);
            let has_capture_formats = device
                .enum_formats()
                .is_ok_and(|formats| !formats.is_empty());
            camera.available = single_planar_capture && has_capture_formats;
            camera.diagnostic = (!camera.available).then(|| {
                "This V4L2 node does not expose a supported video-capture stream".to_owned()
            });
            camera.bus = Some(caps.bus);
            camera.driver = Some(caps.driver);
        }
        Err(error) => camera.diagnostic = Some(error),
    }
    Some(camera)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FR-CAP-001: the metadata node of a UVC camera is not a camera.
    #[test]
    fn fr_cap_001_a_metadata_node_is_not_a_camera() {
        use v4l::capability::Flags;
        let streaming = Flags::STREAMING | Flags::EXT_PIX_FORMAT;
        assert!(gives_pictures(streaming | Flags::VIDEO_CAPTURE));
        // A multi-planar camera stays in the list with its diagnostic.
        assert!(gives_pictures(streaming | Flags::VIDEO_CAPTURE_MPLANE));
        assert!(!gives_pictures(streaming | Flags::META_CAPTURE));
        assert!(!gives_pictures(streaming | Flags::VIDEO_OUTPUT));
    }

    /// FR-CAP-008: a new node without rights waits for the system, and only
    /// an old node needs the group.
    #[test]
    fn fr_cap_008_a_new_node_without_rights_does_not_name_the_group() {
        let denied = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let folder = std::env::temp_dir().join(format!("oosst-node-{}", uuid::Uuid::now_v7()));
        std::fs::write(&folder, "").expect("new node");
        let text = open_error(&folder, denied());
        assert!(text.contains(" yet: the system sets"), "{text}");
        std::fs::remove_file(&folder).expect("delete");
        // The computer made this node at its start.
        let text = open_error(Path::new("/dev/null"), denied());
        assert!(text.contains("Add this user to the video group"), "{text}");
    }
}
