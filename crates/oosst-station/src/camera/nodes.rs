//! Stable camera ids on Linux (FR-CAP-001, FR-CAP-008, docs/14 §8.1).
//!
//! The Windows adapter uses the same id format and the same identity
//! match (`mf_model.rs`, docs/21 Q-CAP-1). Only the node list reads Linux
//! devices.
//!
//! The id of a V4L2 node is, in this order:
//! 1. its `/dev/v4l/by-id` alias (udev makes it from the USB vendor,
//!    product and serial number);
//! 2. for a USB device without an alias: `usb-<vendor>_<product>-<serial
//!    or port>-index<N>`;
//! 3. the node name (`video0`), for devices that are not on USB.
//!
//! The station stores the identity of the selected camera. When the stored
//! id is not found (for example a `videoN` id after the nodes were
//! renumbered, or a by-id alias that changed), the node whose identity
//! matches the stored identity takes the stored id. The saved mode,
//! controls and calibrations therefore stay with the camera.

use oosst_core::devices::identity::{match_identity, DeviceIdentity, IdentityMatch};
#[cfg(target_os = "linux")]
use std::path::Path;
use std::{collections::BTreeMap, path::PathBuf};

/// One V4L2 node with its stable id.
#[derive(Clone, Debug)]
pub struct Node {
    pub id: String,
    pub path: PathBuf,
    pub identity: DeviceIdentity,
    /// The USB link speed. Only the V4L2 adapter reads it (sysfs).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub speed_mbps: Option<u32>,
}

/// The id of a node without a by-id alias.
pub fn fallback_id(node_name: &str, identity: &DeviceIdentity) -> String {
    match (&identity.vendor_id, &identity.product_id) {
        (Some(vendor), Some(product)) => {
            let place = identity
                .serial
                .as_deref()
                .or(identity.usb_port.as_deref())
                .unwrap_or(node_name);
            let place: String = place
                .chars()
                .map(|character| {
                    if character.is_ascii_alphanumeric() || character == '.' || character == '-' {
                        character
                    } else {
                        '_'
                    }
                })
                .collect();
            format!(
                "usb-{vendor}_{product}-{place}-index{}",
                identity.interface.unwrap_or(0)
            )
        }
        _ => node_name.to_owned(),
    }
}

/// Gives each node whose identity matches exactly one stored identity the
/// stored id, when no node has that id already. Nodes that already have a
/// stored id are not candidates. It logs at debug level only, because the
/// device watcher calls it every 500 ms.
pub fn assign_stored_ids(nodes: &mut [Node], stored: &BTreeMap<String, DeviceIdentity>) {
    for (stored_id, identity) in stored {
        if nodes.iter().any(|node| &node.id == stored_id) {
            continue;
        }
        let free: Vec<usize> = (0..nodes.len())
            .filter(|&index| !stored.contains_key(&nodes[index].id))
            .collect();
        let candidates: Vec<DeviceIdentity> = free
            .iter()
            .map(|&index| nodes[index].identity.clone())
            .collect();
        match match_identity(identity, &candidates) {
            IdentityMatch::Unique(position) => {
                let index = free[position];
                tracing::debug!(
                    camera = stored_id,
                    path = %nodes[index].path.display(),
                    was = nodes[index].id,
                    "Camera found again by its USB identity"
                );
                nodes[index].id = stored_id.clone();
            }
            IdentityMatch::Ambiguous(_) => tracing::debug!(
                camera = stored_id,
                "More than one connected camera matches the saved camera; select the camera again"
            ),
            IdentityMatch::None => {}
        }
    }
}

/// The by-id alias of a node, if udev made one.
#[cfg(target_os = "linux")]
fn by_id_alias(by_id_dir: &Path, path: &Path) -> Option<String> {
    let target = std::fs::canonicalize(path).ok()?;
    std::fs::read_dir(by_id_dir)
        .ok()?
        .flatten()
        .find(|entry| std::fs::canonicalize(entry.path()).ok().as_ref() == Some(&target))
        .and_then(|entry| entry.file_name().to_str().map(str::to_owned))
}

/// Lists the V4L2 nodes with their stable ids. The list does not have the
/// image and video processors of a board (FR-CAP-001).
#[cfg(target_os = "linux")]
pub fn list(stored: &BTreeMap<String, DeviceIdentity>) -> Vec<Node> {
    let sys_root = Path::new(super::sysfs::SYS_ROOT);
    let mut nodes: Vec<Node> = v4l::context::enum_devices()
        .into_iter()
        .filter_map(|node| {
            let path = node.path().to_path_buf();
            let node_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("unknown-camera")
                .to_owned();
            if super::sysfs::is_processor(sys_root, &node_name) {
                return None;
            }
            let (identity, speed_mbps) = super::sysfs::video_identity(sys_root, &node_name);
            let id = by_id_alias(Path::new("/dev/v4l/by-id"), &path)
                .unwrap_or_else(|| fallback_id(&node_name, &identity));
            Some(Node {
                id,
                path,
                identity,
                speed_mbps,
            })
        })
        .collect();
    assign_stored_ids(&mut nodes, stored);
    nodes.sort_by(|left, right| left.id.cmp(&right.id));
    nodes
}

/// Checks the characters of a camera id from a request. It accepts each
/// character that udev keeps in a by-id alias: ASCII letters and digits,
/// `#+-.:=@_`, the backslash of `\x2f`, and the characters that are not
/// ASCII, for example of a product name with a trademark sign.
pub fn check_id(id: &str) -> Result<(), String> {
    let accepted = |character: char| {
        character.is_ascii_alphanumeric()
            || "#+-.:=@_\\".contains(character)
            || (!character.is_ascii() && !character.is_control())
    };
    if id.is_empty() || !id.chars().all(accepted) {
        return Err("Invalid camera identifier".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(serial: Option<&str>, port: &str, interface: u32) -> DeviceIdentity {
        DeviceIdentity {
            name: "WN Camera: WN Camera".to_owned(),
            vendor_id: Some("1bcf".to_owned()),
            product_id: Some("2c99".to_owned()),
            serial: serial.map(str::to_owned),
            product: Some("WN Camera".to_owned()),
            usb_port: Some(port.to_owned()),
            interface: Some(interface),
        }
    }

    fn node(id: &str, path: &str, identity: DeviceIdentity) -> Node {
        Node {
            id: id.to_owned(),
            path: PathBuf::from(path),
            identity,
            speed_mbps: Some(480),
        }
    }

    #[test]
    fn fr_cap_001_fallback_ids_use_the_usb_identity_not_the_node_number() {
        assert_eq!(
            fallback_id("video4", &identity(Some("SN 1"), "3-2", 0)),
            "usb-1bcf_2c99-SN_1-index0"
        );
        assert_eq!(
            fallback_id("video4", &identity(None, "3-2.1", 1)),
            "usb-1bcf_2c99-3-2.1-index1"
        );
        assert_eq!(fallback_id("video4", &DeviceIdentity::default()), "video4");
        assert!(check_id("usb-1bcf_2c99-3-2.1-index1").is_ok());
        assert!(check_id("../video0").is_err());
        assert!(check_id("").is_err());
    }

    #[test]
    fn fr_cap_001_each_alias_that_udev_can_make_is_a_valid_id() {
        for id in [
            "usb-Maker_Inc._Camera_2.0:_A+B_C#1=x@y-video-index0",
            "usb-Caméra®_HD_0001-video-index0",
            "usb-Maker_A\\x2fB-video-index0",
        ] {
            assert!(check_id(id).is_ok(), "{id}");
        }
        for id in ["a/b", "a b", "a\n", "a\u{85}", "a?b", "a%2fb", "a\"b"] {
            assert!(check_id(id).is_err(), "{id:?}");
        }
    }

    #[test]
    fn fr_cap_008_renumbered_node_keeps_the_stored_id() {
        // The camera was `video0` and is `video2` after a reconnect.
        let mut stored = BTreeMap::new();
        stored.insert("video0".to_owned(), identity(Some("SN1"), "3-2", 0));
        let mut nodes = vec![
            node("video2", "/dev/video2", identity(Some("SN1"), "1-1", 0)),
            node("video3", "/dev/video3", identity(Some("SN1"), "1-1", 1)),
        ];
        assign_stored_ids(&mut nodes, &stored);
        assert_eq!(nodes[0].id, "video0");
        assert_eq!(nodes[1].id, "video3", "the metadata node keeps its id");
    }

    #[test]
    fn fr_cap_008_present_ids_and_other_cameras_are_not_changed() {
        let mut stored = BTreeMap::new();
        stored.insert("cam-a".to_owned(), identity(Some("SN1"), "3-2", 0));
        stored.insert("cam-b".to_owned(), identity(Some("SN2"), "3-3", 0));
        let mut nodes = vec![
            node("cam-a", "/dev/video0", identity(Some("SN1"), "3-2", 0)),
            node("video4", "/dev/video4", identity(Some("SN3"), "3-3", 0)),
        ];
        assign_stored_ids(&mut nodes, &stored);
        assert_eq!(nodes[0].id, "cam-a");
        assert_eq!(
            nodes[1].id, "video4",
            "a different serial is a different camera"
        );
    }

    #[test]
    fn fr_cap_008_two_equal_cameras_without_serial_are_not_guessed() {
        let mut stored = BTreeMap::new();
        stored.insert("video0".to_owned(), identity(None, "3-2", 0));
        let mut nodes = vec![
            node("video4", "/dev/video4", identity(None, "1-1", 0)),
            node("video6", "/dev/video6", identity(None, "1-2", 0)),
        ];
        assign_stored_ids(&mut nodes, &stored);
        assert_eq!(nodes[0].id, "video4");
        assert_eq!(nodes[1].id, "video6");
    }
}
