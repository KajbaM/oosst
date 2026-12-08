//! The USB identity of a Windows audio input (FR-CAP-009, docs/21
//! Q-AUD-1, windows-support design 6).
//!
//! On Windows the station lists the inputs through WASAPI. An input is an
//! audio endpoint with the device instance id `SWD\MMDEVAPI\<endpoint id>`.
//! The parent of the endpoint in the device tree is the device of the
//! sound function, for example `USB\VID_0C46&PID_64AB&MI_02\6&2A1F3C5&0&0002`
//! for the microphone of a USB camera. The Windows adapter reads the chain of
//! parents with the configuration manager. The function here finds the USB
//! identity in that chain. It is pure, so the Linux tests cover it.

use crate::camera::mf_model::parse_usb_link;
use oosst_core::devices::identity::DeviceIdentity;

/// The device instance id of a WASAPI endpoint id.
pub fn endpoint_instance_id(endpoint: &str) -> String {
    format!(r"SWD\MMDEVAPI\{endpoint}")
}

/// The USB identity of an input from the instance ids of its parents, the
/// nearest parent first. The first USB device in the chain gives the vendor
/// and product id. A parent that is not composite gives the serial number,
/// when it has one. `None`: no parent is a USB device (for example an
/// HD Audio codec). Implements FR-CAP-009 (windows-support design 6).
pub fn usb_identity(name: &str, parents: &[String]) -> Option<DeviceIdentity> {
    let mut links = parents.iter().filter_map(|parent| parse_usb_link(parent));
    let first = links.next()?;
    let serial = first.serial.clone().or_else(|| {
        links
            .filter(|link| link.vendor_id == first.vendor_id && link.product_id == first.product_id)
            .find_map(|link| link.serial)
    });
    Some(DeviceIdentity {
        name: name.to_owned(),
        vendor_id: Some(first.vendor_id),
        product_id: Some(first.product_id),
        usb_port: serial.is_none().then_some(first.instance),
        serial,
        interface: first.interface,
        product: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::mf_model::link_identity;
    use oosst_core::devices::identity::{camera_microphone, AudioInputInfo};

    fn chain(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn fr_cap_009_endpoint_instance_id_is_under_mmdevapi() {
        assert_eq!(
            endpoint_instance_id("{0.0.1.00000000}.{8a4c1b2e-0000-4000-8000-000000000001}"),
            r"SWD\MMDEVAPI\{0.0.1.00000000}.{8a4c1b2e-0000-4000-8000-000000000001}"
        );
    }

    #[test]
    fn fr_cap_009_camera_microphone_parent_gives_the_usb_identity() {
        let identity = usb_identity(
            "Microphone (USB Camera)",
            &chain(&[
                r"USB\VID_0C46&PID_64AB&MI_02\6&2A1F3C5&0&0002",
                r"USB\VID_0C46&PID_64AB\5&1F4B2E1&0&3",
                r"USB\ROOT_HUB30\4&2C6B1D3&0&0",
            ]),
        )
        .expect("usb identity");
        assert_eq!(identity.name, "Microphone (USB Camera)");
        assert_eq!(identity.usb_id().as_deref(), Some("0c46:64ab"));
        assert_eq!(identity.interface, Some(2));
        assert_eq!(identity.serial, None);
        assert_eq!(identity.usb_port.as_deref(), Some("6&2a1f3c5&0&0002"));
    }

    #[test]
    fn fr_cap_009_serial_comes_from_the_composite_parent() {
        let identity = usb_identity(
            "Microphone (WN Camera)",
            &chain(&[
                r"USB\VID_1BCF&PID_2C99&MI_03\6&11AA22BB&0&0003",
                r"USB\VID_1BCF&PID_2C99\SN0042",
            ]),
        )
        .expect("usb identity");
        assert_eq!(identity.usb_id().as_deref(), Some("1bcf:2c99"));
        assert_eq!(identity.serial.as_deref(), Some("sn0042"));
        assert_eq!(identity.usb_port, None);
    }

    #[test]
    fn fr_cap_009_built_in_microphone_has_no_usb_identity() {
        assert_eq!(
            usb_identity(
                "Microphone Array (Realtek(R) Audio)",
                &chain(&[
                    r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257&SUBSYS_17AA2234&REV_1000\4&1A2B3C4D&0&0001",
                    r"PCI\VEN_8086&DEV_51C8&SUBSYS_380817AA&REV_01\3&11583659&0&FB",
                ])
            ),
            None
        );
        assert_eq!(usb_identity("No parents", &[]), None);
    }

    #[test]
    fn fr_cap_009_windows_camera_finds_its_microphone_by_usb_id() {
        let camera = link_identity(
            r"\\?\usb#vid_0c46&pid_64ab&mi_00#6&2a1f3c5&0&0000#{e5323777-f976-4f5b-9b55-b94699c46e44}\global",
            "Integrated Webcam",
        );
        let inputs = [
            AudioInputInfo {
                name: "Microphone Array (Realtek(R) Audio)".to_owned(),
                usb: None,
            },
            AudioInputInfo {
                name: "Microphone (2- USB Audio Device)".to_owned(),
                usb: usb_identity(
                    "Microphone (2- USB Audio Device)",
                    &chain(&[r"USB\VID_0C46&PID_64AB&MI_02\6&2A1F3C5&0&0002"]),
                ),
            },
        ];
        assert_eq!(camera_microphone(&camera, &inputs), Some(1));
    }
}
