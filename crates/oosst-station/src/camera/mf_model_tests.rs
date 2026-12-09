//! Tests of the Media Foundation model (windows-support task 2.0). They run
//! in the Linux `cargo test`; no Windows call is necessary.

use super::*;
use crate::camera::controls::{disabled_reason, reapply_order, validate};
use crate::camera::frame_time::{frame_time, FrameTimeSource};
use crate::camera::nodes::check_id;
use crate::sim::controls as sim;
use oosst_core::devices::identity::{match_identity, IdentityMatch};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// A composite camera (video and microphone) as Media Foundation lists it.
/// The id of a link without the parents of its device.
fn camera_id(link: &str) -> String {
    camera_id_in_tree(link, &[])
}

const COMPOSITE: &str = r"\\?\usb#vid_0c46&pid_64ab&mi_00#6&2a1f3c5&0&0000#{e5323777-f976-4f5b-9b55-b94699c46e44}\global";
/// The same camera as the configuration manager lists it: other case,
/// other interface class.
const COMPOSITE_UPPER: &str = r"\\?\USB#VID_0C46&PID_64AB&MI_00#6&2A1F3C5&0&0000#{65E8773D-8F56-11D0-A3B9-00A0C9223196}\GLOBAL";
/// A camera that is not composite and has a USB serial number.
const WITH_SERIAL: &str =
    r"\\?\usb#vid_046d&pid_0825#a1b2c3d4#{e5323777-f976-4f5b-9b55-b94699c46e44}\global";
/// A camera that is not composite and has no USB serial number.
const NO_SERIAL: &str =
    r"\\?\usb#vid_046d&pid_0825#5&1a2b3c4d&0&2#{e5323777-f976-4f5b-9b55-b94699c46e44}\global";
/// A camera that is not on USB.
const ROOT: &str = r"\\?\root#image#0000#{e5323777-f976-4f5b-9b55-b94699c46e44}\global";
/// A software camera.
const SOFTWARE: &str =
    r"\\?\SWD#VCAMDEVAPI#B486E21F1D4BC970#{E5323777-F976-4F5B-9B55-B94699C46E44}\GLOBAL";

/// A GUID from its text form, as `GUID::to_u128` of the `windows` crate
/// gives it.
fn guid(text: &str) -> u128 {
    u128::from_str_radix(&text.replace('-', ""), 16).expect("GUID text")
}

fn entry(set: KsSet, property: i32) -> &'static KsControl {
    KS_CONTROLS
        .iter()
        .find(|entry| entry.set == set && entry.property == property)
        .expect("table entry")
}

#[test]
fn fr_cap_004_mf_subtypes_map_to_the_fourcc_of_the_station() {
    let cases = [
        ("47504A4D-0000-0010-8000-00AA00389B71", "MJPG"), // MFVideoFormat_MJPG
        ("32595559-0000-0010-8000-00AA00389B71", "YUYV"), // MFVideoFormat_YUY2
        ("59565955-0000-0010-8000-00AA00389B71", "UYVY"), // MFVideoFormat_UYVY
        ("3231564E-0000-0010-8000-00AA00389B71", "NV12"), // MFVideoFormat_NV12
        ("30323449-0000-0010-8000-00AA00389B71", "YU12"), // MFVideoFormat_I420
        ("56555949-0000-0010-8000-00AA00389B71", "YU12"), // MFVideoFormat_IYUV
        ("00000032-0000-0010-8000-00AA00389B71", "GREY"), // MFVideoFormat_L8
        ("30303859-0000-0010-8000-00AA00389B71", "GREY"), // FourCC Y800
        ("20203859-0000-0010-8000-00AA00389B71", "GREY"), // FourCC "Y8  "
        ("00000051-0000-0010-8000-00AA00389B71", "Y16 "), // MFVideoFormat_L16
        ("20363159-0000-0010-8000-00AA00389B71", "Y16 "), // FourCC "Y16 "
    ];
    for (text, fourcc) in cases {
        assert_eq!(fourcc_of_subtype(guid(text)), Some(fourcc), "{text}");
        // The luma decoder and the dataset writer read each FourCC.
        assert!(
            oosst_core::dataset::FrameFormat::from_fourcc(fourcc).is_some(),
            "{fourcc}"
        );
    }
    assert_eq!(fourcc_of_subtype(MF_VIDEO_FORMAT_YUY2), Some("YUYV"));
}

#[test]
fn fr_cap_004_unknown_mf_subtypes_are_refused() {
    for text in [
        "00000014-0000-0010-8000-00AA00389B71", // MFVideoFormat_RGB24
        "34363248-0000-0010-8000-00AA00389B71", // MFVideoFormat_H264
        "47504A4D-0000-0010-8000-00AA00389B72", // MJPG with another tail
        "00000000-0000-0000-0000-000000000000",
    ] {
        assert_eq!(fourcc_of_subtype(guid(text)), None, "{text}");
    }
}

#[test]
fn fr_cap_004_frame_size_and_frame_rate_attributes_unpack() {
    // MF_MT_FRAME_SIZE: the width is in the high 32 bits.
    assert_eq!(unpack_pair((640_u64 << 32) | 480), (640, 480));
    // MF_MT_FRAME_RATE: the numerator is in the high 32 bits.
    assert_eq!(unpack_pair((30_000_u64 << 32) | 1_001), (30_000, 1_001));
}

#[test]
fn fr_cap_001_composite_link_gives_vendor_product_interface_and_instance() {
    assert_eq!(
        parse_usb_link(COMPOSITE),
        Some(UsbLink {
            vendor_id: "0c46".to_owned(),
            product_id: "64ab".to_owned(),
            interface: Some(0),
            instance: "6&2a1f3c5&0&0000".to_owned(),
            serial: None,
        })
    );
    let hex = parse_usb_link(&COMPOSITE.replace("mi_00", "mi_0a")).expect("USB link");
    assert_eq!(hex.interface, Some(10), "mi_NN is hexadecimal");
    assert_eq!(
        link_identity(COMPOSITE, "USB Camera"),
        DeviceIdentity {
            name: "USB Camera".to_owned(),
            vendor_id: Some("0c46".to_owned()),
            product_id: Some("64ab".to_owned()),
            serial: None,
            product: None,
            usb_port: Some("6&2a1f3c5&0&0000".to_owned()),
            interface: Some(0),
        }
    );
}

#[test]
fn fr_cap_001_serial_number_comes_only_from_a_link_that_is_not_composite() {
    let identity = link_identity(WITH_SERIAL, "Webcam");
    assert_eq!(identity.usb_id().as_deref(), Some("046d:0825"));
    assert_eq!(identity.serial.as_deref(), Some("a1b2c3d4"));
    assert_eq!((identity.usb_port, identity.interface), (None, None));
    let identity = link_identity(NO_SERIAL, "Webcam");
    assert_eq!(identity.serial, None, "a generated instance has '&'");
    assert_eq!(identity.usb_port.as_deref(), Some("5&1a2b3c4d&0&2"));
    let composite = COMPOSITE.replace("6&2a1f3c5&0&0000", "abc123");
    assert_eq!(link_identity(&composite, "Camera").serial, None);
}

#[test]
fn fr_cap_001_links_are_read_without_regard_to_case() {
    assert_eq!(
        link_identity(COMPOSITE_UPPER, "USB Camera"),
        link_identity(COMPOSITE, "USB Camera")
    );
    // The interface class and the reference string are not part of the id.
    assert_eq!(camera_id(COMPOSITE_UPPER), camera_id(COMPOSITE));
    // A device instance id has the same USB fields.
    assert_eq!(
        parse_usb_link(r"USB\VID_0C46&PID_64AB&MI_00\6&2A1F3C5&0&0000"),
        parse_usb_link(COMPOSITE)
    );
}

#[test]
fn fr_cap_001_camera_id_has_the_format_of_the_linux_usb_id() {
    assert_eq!(
        camera_id(COMPOSITE),
        "usb-0c46_64ab-6_2a1f3c5_0_0000-index0"
    );
    assert_eq!(
        camera_id(&COMPOSITE.replace("mi_00", "mi_02")),
        "usb-0c46_64ab-6_2a1f3c5_0_0000-index2"
    );
    assert_eq!(camera_id(WITH_SERIAL), "usb-046d_0825-a1b2c3d4-index0");
    assert_eq!(camera_id(NO_SERIAL), "usb-046d_0825-5_1a2b3c4d_0_2-index0");
    for link in [COMPOSITE, WITH_SERIAL, NO_SERIAL, ROOT, SOFTWARE, ""] {
        assert!(check_id(&camera_id(link)).is_ok(), "{link}");
    }
}

#[test]
fn fr_cap_001_link_that_is_not_usb_gives_an_id_from_the_link() {
    for link in [ROOT, SOFTWARE] {
        assert_eq!(
            link_identity(link, "Virtual Camera"),
            DeviceIdentity {
                name: "Virtual Camera".to_owned(),
                ..DeviceIdentity::default()
            }
        );
    }
    assert_eq!(camera_id(ROOT), "root-image-0000");
    assert_eq!(camera_id(SOFTWARE), "swd-vcamdevapi-b486e21f1d4bc970");
    // A USB link without a valid vendor id is not read as USB.
    let bad = r"\\?\usb#vid_xyz&pid_0825#1#{e5323777-f976-4f5b-9b55-b94699c46e44}\global";
    assert_eq!(link_identity(bad, "Camera").vendor_id, None);
    assert_eq!(camera_id(bad), "usb-vid_xyz_pid_0825-1");
    assert_eq!(camera_id(""), "unknown-camera");
}

/// The parents of the camera function of the USB camera `32e6:9221` in
/// the Windows VMs (2026-12-09), the nearest parent first.
fn composite_parents(serial: &str) -> Vec<String> {
    vec![
        format!(r"USB\VID_0C46&PID_64AB\{serial}"),
        r"USB\ROOT_HUB30\4&1d2c3b4a&0&0".to_owned(),
        r"PCI\VEN_1B36&DEV_000D&SUBSYS_11001AF4&REV_01\3&2411e6fe&0&10".to_owned(),
    ]
}

#[test]
fn fr_cap_001_composite_camera_takes_the_serial_of_its_usb_device() {
    assert_eq!(
        link_instance_id(COMPOSITE).as_deref(),
        Some(r"usb\vid_0c46&pid_64ab&mi_00\6&2a1f3c5&0&0000")
    );
    assert_eq!(link_instance_id(ROOT).as_deref(), Some(r"root\image\0000"));
    assert_eq!(link_instance_id(""), None);
    let parents = composite_parents("SN0042");
    let identity = device_identity(COMPOSITE, "USB Camera", &parents);
    assert_eq!(identity.serial.as_deref(), Some("sn0042"));
    assert_eq!((identity.usb_port, identity.interface), (None, Some(0)));
    assert_eq!(
        camera_id_in_tree(COMPOSITE, &parents),
        "usb-0c46_64ab-sn0042-index0"
    );
    // The id does not change with the USB port: the instance segment of
    // the link is not used when the serial number is known.
    let moved = COMPOSITE.replace("2a1f3c5", "9f9f9f9");
    assert_eq!(
        camera_id_in_tree(&moved, &parents),
        "usb-0c46_64ab-sn0042-index0"
    );
    // The camera and its microphone have the same serial number, so the
    // microphone of this camera is found and a camera of the same model is
    // not this camera.
    let microphone = crate::audio::endpoint::usb_identity(
        "Microphone (USB Camera)",
        &[
            vec![r"USB\VID_0C46&PID_64AB&MI_02\6&2A1F3C5&0&0002".to_owned()],
            parents.clone(),
        ]
        .concat(),
    )
    .expect("USB microphone");
    assert_eq!(microphone.serial, identity.serial);
    // Without a serial number on the USB device, or without the parents,
    // the instance segment stays the place.
    let generated = composite_parents("5&3a4b5c6d&0&2");
    assert_eq!(
        device_identity(COMPOSITE, "USB Camera", &generated),
        link_identity(COMPOSITE, "USB Camera")
    );
    assert_eq!(camera_id_in_tree(COMPOSITE, &[]), camera_id(COMPOSITE));
    // A parent of another device does not give its serial number.
    let other = vec![r"USB\VID_046D&PID_0825\A1B2C3D4".to_owned()];
    assert_eq!(
        device_identity(COMPOSITE, "USB Camera", &other).serial,
        None
    );
    // A link with its own serial number keeps it.
    assert_eq!(
        device_identity(WITH_SERIAL, "Webcam", &parents),
        link_identity(WITH_SERIAL, "Webcam")
    );
}

#[test]
fn fr_cap_002_usb_device_of_a_camera_link() {
    // A composite camera: the parent USB device of the same vendor and
    // product id, not the interface of the link.
    assert_eq!(
        usb_device_instance(COMPOSITE, &composite_parents("SN0042")).as_deref(),
        Some(r"USB\VID_0C46&PID_64AB\SN0042")
    );
    // A device that is not composite is the device of its link.
    assert_eq!(
        usb_device_instance(WITH_SERIAL, &[]).as_deref(),
        link_instance_id(WITH_SERIAL).as_deref()
    );
    // No USB device: a link that is not USB, or no parent of this camera.
    assert_eq!(usb_device_instance(ROOT, &[]), None);
    assert_eq!(usb_device_instance(COMPOSITE, &[]), None);
    let other = vec![r"USB\VID_046D&PID_0825\A1B2C3D4".to_owned()];
    assert_eq!(usb_device_instance(COMPOSITE, &other), None);
}

#[test]
fn fr_cap_002_usb_speed_from_the_hub_port() {
    // `USB_DEVICE_SPEED`: low, full, high and SuperSpeed.
    assert_eq!(usb_speed_mbps(0, None), Some(1), "1.5 Mbit/s, as on Linux");
    assert_eq!(usb_speed_mbps(1, None), Some(12));
    assert_eq!(usb_speed_mbps(2, None), Some(480));
    assert_eq!(usb_speed_mbps(3, None), Some(5_000));
    assert_eq!(usb_speed_mbps(9, None), None);
    // The V2 flags: operating at SuperSpeed (bit 0) or SuperSpeedPlus
    // (bit 2). A SuperSpeed device can report high speed in the older
    // structure.
    assert_eq!(usb_speed_mbps(2, Some(0b0001)), Some(5_000));
    assert_eq!(usb_speed_mbps(2, Some(0b0101)), Some(10_000));
    // Capable but not operating at SuperSpeed (bits 1 and 3): the speed of
    // the older structure.
    assert_eq!(usb_speed_mbps(2, Some(0b1010)), Some(480));
}

#[test]
fn fr_cap_008_equal_cameras_without_serial_differ_by_their_instance() {
    let first = link_identity(COMPOSITE, "USB Camera");
    let second = link_identity(&COMPOSITE.replace("2a1f3c5", "3b2e4d6"), "USB Camera");
    assert_eq!(
        match_identity(&second, &[first.clone(), second.clone()]),
        IdentityMatch::Unique(1)
    );
    // On a new port, the only camera of this model is found again.
    let moved = link_identity(&COMPOSITE.replace("2a1f3c5", "9f9f9f9"), "USB Camera");
    assert_eq!(match_identity(&first, &[moved]), IdentityMatch::Unique(0));
}

#[test]
fn fr_cap_007_exposure_log2_seconds_to_us_and_back() {
    assert_eq!(exposure_log2_to_us(-6), Some(15_625));
    assert_eq!(exposure_log2_to_us(-7), Some(7_813), "7812.5 µs rounds up");
    assert_eq!(exposure_log2_to_us(-13), Some(122));
    assert_eq!(exposure_log2_to_us(0), Some(1_000_000));
    assert_eq!(exposure_log2_to_us(12), Some(4_096_000_000));
    assert_eq!(exposure_log2_to_us(13), None, "more than u32::MAX µs");
    assert_eq!(exposure_log2_to_us(-21), None, "less than 0.5 µs");
    assert_eq!(exposure_log2_to_us(i32::MIN), None);
    assert_eq!(exposure_log2_to_us(i32::MAX), None);
    assert_eq!(exposure_us_to_log2(15_625), Some(-6));
    assert_eq!(exposure_us_to_log2(10_000), Some(-7));
    // 2^-6.5 s = 11 048 µs is the limit between -7 and -6.
    assert_eq!(exposure_us_to_log2(11_000), Some(-7));
    assert_eq!(exposure_us_to_log2(11_100), Some(-6));
    assert_eq!(exposure_us_to_log2(0), None);
    for value in -20..=12 {
        let exposure_us = exposure_log2_to_us(value).expect("in range");
        assert_eq!(exposure_us_to_log2(exposure_us), Some(value), "{value}");
    }
}

#[test]
fn fr_cap_007_ks_property_ids_and_flags_are_the_sdk_values() {
    assert_eq!((KS_FLAG_AUTO, KS_FLAG_MANUAL), (1, 2));
    let table: Vec<(KsSet, i32, &str)> = KS_CONTROLS
        .iter()
        .map(|entry| (entry.set, entry.property, entry.name))
        .collect();
    let camera = KsSet::CameraControl;
    let amp = KsSet::VideoProcAmp;
    assert_eq!(
        table,
        [
            (camera, 0, "Pan, Absolute"),
            (camera, 1, "Tilt, Absolute"),
            (camera, 2, "Roll, Absolute"),
            (camera, 3, "Zoom, Absolute"),
            (camera, 4, "Exposure Time, Absolute"),
            (camera, 5, "Iris, Absolute"),
            (camera, 6, "Focus, Absolute"),
            (camera, 19, "Exposure, Dynamic Framerate"),
            (amp, 0, "Brightness"),
            (amp, 1, "Contrast"),
            (amp, 2, "Hue"),
            (amp, 3, "Saturation"),
            (amp, 4, "Sharpness"),
            (amp, 5, "Gamma"),
            (amp, 6, "Color Enable"),
            (amp, 7, "White Balance Temperature"),
            (amp, 8, "Backlight Compensation"),
            (amp, 9, "Gain"),
            (amp, 13, "Power Line Frequency"),
        ]
    );
}

#[test]
fn fr_cap_007_ks_table_uses_the_v4l2_keys_of_the_same_function() {
    let exposure = entry(KsSet::CameraControl, 4);
    assert_eq!(exposure.key.to_string(), "10094850");
    assert_eq!(exposure.key, sim::EXPOSURE_ABSOLUTE);
    assert_eq!(auto_key(exposure), sim::AUTO_EXPOSURE);
    assert_eq!(auto_name(exposure), "Auto Exposure");
    assert_eq!(exposure.unit, KsUnit::Log2Seconds);
    let brightness = entry(KsSet::VideoProcAmp, 0);
    assert_eq!(brightness.key, sim::BRIGHTNESS);
    assert_eq!(auto_key(brightness), 0x0098_0920, "V4L2_CID_AUTOBRIGHTNESS");
    let gain = entry(KsSet::VideoProcAmp, 9);
    assert_eq!(gain.key, 0x0098_0913, "V4L2_CID_GAIN");
    assert_eq!(auto_key(gain), 0x0098_0912, "V4L2_CID_AUTOGAIN");
    let white = entry(KsSet::VideoProcAmp, 7);
    assert_eq!(white.key, 0x0098_091a, "V4L2_CID_WHITE_BALANCE_TEMPERATURE");
    assert_eq!(auto_key(white), 0x0098_090c, "V4L2_CID_AUTO_WHITE_BALANCE");
    assert_eq!(white.unit, KsUnit::Kelvin);
    let focus = entry(KsSet::CameraControl, 6);
    assert_eq!((focus.key, auto_key(focus)), (0x009a_090a, 0x009a_090c));
    assert_eq!(
        entry(KsSet::VideoProcAmp, 13).key,
        sim::POWER_LINE_FREQUENCY
    );
    assert_eq!(
        entry(KsSet::CameraControl, 19).key,
        sim::EXPOSURE_DYNAMIC_FRAMERATE
    );
    // KS functions without a V4L2 control get keys of the KS block.
    assert_eq!(entry(KsSet::CameraControl, 2).key, 0x0098_1a04);
    assert_eq!(auto_key(entry(KsSet::CameraControl, 0)), 0x0098_1a01);
    assert_eq!(auto_name(entry(KsSet::CameraControl, 0)), "Pan, Automatic");
    assert_eq!(entry(KsSet::VideoProcAmp, 6).key, 0x0098_1a4c);
    // Each key is unique. Only the automatic modes have "auto" in the
    // name, so they are re-applied first (docs/21 Q-CAP-6).
    let mut keys = BTreeSet::new();
    for entry in KS_CONTROLS {
        assert!(keys.insert(entry.key), "{}", entry.name);
        assert!(keys.insert(auto_key(entry)), "{}", entry.name);
        assert!(!entry.name.to_ascii_lowercase().contains("auto"));
        assert!(auto_name(entry).to_ascii_lowercase().contains("auto"));
    }
}

fn range(minimum: i32, maximum: i32, default: i32, caps: i32) -> KsRange {
    KsRange {
        minimum,
        maximum,
        step: 1,
        default,
        caps,
    }
}

#[test]
fn fr_cap_005_ks_range_builds_the_model_description() {
    let brightness = entry(KsSet::VideoProcAmp, 0);
    let current = KsValue {
        value: 140,
        flags: KS_FLAG_MANUAL,
    };
    let mut steps = range(-64, 64, 0, KS_FLAG_MANUAL);
    steps.step = 2;
    let controls = model_controls(brightness, steps, Some(current));
    assert_eq!(controls.len(), 1, "no automatic mode");
    let spec = &controls[0].spec;
    assert_eq!(
        (spec.id, spec.kind, spec.name.as_str()),
        (sim::BRIGHTNESS, ControlKind::Integer, "Brightness")
    );
    assert_eq!(
        (spec.minimum, spec.maximum, spec.step, spec.default),
        (-64, 64, 2, 0)
    );
    assert_eq!((spec.flags, spec.menu.clone()), (0, None));
    assert_eq!(controls[0].current, json!(140));
    assert!(validate(spec, &json!(10)).is_ok());
    assert!(validate(spec, &json!(11)).is_err(), "step");
    // A failed `Get` gives no current value.
    let controls = model_controls(brightness, range(0, 255, 128, KS_FLAG_MANUAL), None);
    assert_eq!(controls[0].current, Value::Null);
    // A boolean and a menu property.
    let color = model_controls(
        entry(KsSet::VideoProcAmp, 6),
        range(0, 1, 1, 2),
        Some(current),
    );
    assert_eq!(
        (color[0].spec.kind, &color[0].current),
        (ControlKind::Boolean, &json!(true))
    );
    let power = model_controls(
        entry(KsSet::VideoProcAmp, 13),
        range(0, 2, 1, KS_FLAG_MANUAL),
        Some(KsValue {
            value: 1,
            flags: KS_FLAG_MANUAL,
        }),
    );
    assert_eq!(power[0].spec.kind, ControlKind::Menu);
    assert_eq!(
        power[0].spec.menu.as_deref(),
        Some(
            &[
                "0: Disabled".to_owned(),
                "1: 50 Hz".to_owned(),
                "2: 60 Hz".to_owned()
            ][..]
        )
    );
}

#[test]
fn fr_cap_005_exposure_in_auto_mode_is_inactive_and_shows_us() {
    let exposure = entry(KsSet::CameraControl, 4);
    let current = KsValue {
        value: -6,
        flags: KS_FLAG_AUTO,
    };
    let controls = model_controls(exposure, range(-13, -1, -6, 3), Some(current));
    let specs: Vec<ControlSpec> = controls
        .iter()
        .map(|control| control.spec.clone())
        .collect();
    let (auto, value) = (&controls[0], &controls[1]);
    assert_eq!(
        (auto.spec.id, auto.spec.kind),
        (sim::AUTO_EXPOSURE, ControlKind::Menu)
    );
    assert_eq!(
        auto.spec.menu.as_deref(),
        Some(
            &[
                "1: Manual Mode".to_owned(),
                "3: Aperture Priority Mode".to_owned()
            ][..]
        )
    );
    assert_eq!(auto.current, json!(3));
    assert!(auto.spec.is_auto() && !auto.spec.inactive());
    assert_eq!(
        (value.spec.id, value.spec.kind),
        (sim::EXPOSURE_ABSOLUTE, ControlKind::Menu)
    );
    assert!(value.spec.inactive());
    assert_eq!(value.current, json!(-6));
    let menu = value.spec.menu.clone().expect("exposure menu");
    assert_eq!(menu.len(), 13);
    assert_eq!(menu[0], "-13: 122 µs");
    assert_eq!(menu[7], "-6: 15625 µs");
    assert_eq!(
        disabled_reason(&value.spec, &specs).as_deref(),
        Some("Inactive while Auto Exposure is on")
    );
    assert!(validate(&value.spec, &json!(-7)).is_err(), "inactive");
    // In manual mode the value control is active and takes a menu value.
    let manual = model_controls(
        exposure,
        range(-13, -1, -6, 3),
        Some(KsValue {
            value: -7,
            flags: 2,
        }),
    );
    assert_eq!(manual[0].current, json!(1));
    assert!(!manual[1].spec.inactive());
    assert!(validate(&manual[1].spec, &json!(-7)).is_ok());
    assert!(validate(&manual[1].spec, &json!(-14)).is_err());
    // A property with only an automatic mode is read-only.
    let auto_only = model_controls(exposure, range(-13, -1, -6, KS_FLAG_AUTO), Some(current));
    assert!(auto_only.iter().all(|control| control.spec.read_only()));
}

#[test]
fn fr_cap_007_auto_modes_are_reapplied_first_on_windows() {
    let mut specs = Vec::new();
    for (set, property) in [
        (KsSet::VideoProcAmp, 0),
        (KsSet::CameraControl, 4),
        (KsSet::VideoProcAmp, 7),
    ] {
        let controls = model_controls(entry(set, property), range(-13, 6500, 0, 3), None);
        specs.extend(controls.into_iter().map(|control| control.spec));
    }
    let saved: BTreeMap<String, Value> = specs
        .iter()
        .map(|spec| (spec.id.to_string(), json!(1)))
        .collect();
    let order: Vec<String> = reapply_order(&specs, &saved)
        .into_iter()
        .map(|(id, _)| id.clone())
        .collect();
    let autos: Vec<String> = [0x0098_090c_u32, 0x0098_0920, sim::AUTO_EXPOSURE]
        .iter()
        .map(u32::to_string)
        .collect();
    let mut first: Vec<String> = order[..3].to_vec();
    first.sort();
    let mut expected = autos.clone();
    expected.sort();
    assert_eq!(first, expected);
    assert_eq!(order.len(), 6);
}

#[test]
fn fr_cap_006_model_writes_map_to_ks_set_calls() {
    let current = KsValue {
        value: -6,
        flags: KS_FLAG_AUTO,
    };
    let exposure = |value, flags| KsWrite {
        set: KsSet::CameraControl,
        property: 4,
        value,
        flags,
    };
    assert_eq!(
        ks_write(sim::EXPOSURE_ABSOLUTE, ControlInput::Integer(-7), current),
        Ok(exposure(-7, KS_FLAG_MANUAL))
    );
    // A change of the automatic mode keeps the value.
    assert_eq!(
        ks_write(sim::AUTO_EXPOSURE, ControlInput::Integer(1), current),
        Ok(exposure(-6, KS_FLAG_MANUAL))
    );
    assert_eq!(
        ks_write(sim::AUTO_EXPOSURE, ControlInput::Integer(3), current),
        Ok(exposure(-6, KS_FLAG_AUTO))
    );
    assert!(ks_write(sim::AUTO_EXPOSURE, ControlInput::Integer(0), current).is_err());
    let white = |value, flags| KsWrite {
        set: KsSet::VideoProcAmp,
        property: 7,
        value,
        flags,
    };
    let kelvin = KsValue {
        value: 4600,
        flags: KS_FLAG_MANUAL,
    };
    assert_eq!(
        ks_write(0x0098_090c, ControlInput::Boolean(true), kelvin),
        Ok(white(4600, KS_FLAG_AUTO))
    );
    assert_eq!(
        ks_write(0x0098_091a, ControlInput::Integer(5000), kelvin),
        Ok(white(5000, KS_FLAG_MANUAL))
    );
    assert_eq!(
        ks_write(0x0098_1a4c, ControlInput::Boolean(false), kelvin).map(|write| write.value),
        Ok(0)
    );
    // The property of a key: the value key and the key of the automatic
    // mode give the same property.
    for key in [sim::EXPOSURE_ABSOLUTE, sim::AUTO_EXPOSURE] {
        let entry = ks_entry(key).expect("exposure");
        assert_eq!((entry.set, entry.property), (KsSet::CameraControl, 4));
    }
    assert_eq!(ks_entry(0x0098_1a4c).map(|entry| entry.property), Some(6));
    assert!(ks_entry(sim::SENSOR_TEMPERATURE).is_none());
    assert!(ks_write(sim::BRIGHTNESS, ControlInput::Integer(1 << 40), kelvin).is_err());
    assert!(ks_write(sim::BRIGHTNESS, ControlInput::Press, kelvin).is_err());
    assert!(ks_write(sim::SENSOR_TEMPERATURE, ControlInput::Integer(1), kelvin).is_err());
}

#[test]
fn fr_cap_003_hundred_ns_units_and_qpc_ticks_to_us() {
    assert_eq!(hns_to_us(155_000_009), 15_500_000);
    assert_eq!(hns_to_us(-1), -1, "rounds down");
    assert_eq!(qpc_to_us(10_000_000, 10_000_000), Some(1_000_000));
    // The ACPI timer frequency: no product of i64 overflows.
    assert_eq!(qpc_to_us(3_579_545 * 3_600, 3_579_545), Some(3_600_000_000));
    assert_eq!(qpc_to_us(i64::MAX, 10_000_000), Some(i64::MAX / 10));
    assert_eq!(qpc_to_us(i64::MAX, 1), None, "the result is not an i64");
    assert_eq!(qpc_to_us(1, 0), None);
    assert_eq!(qpc_to_us(1, -1), None);
}

#[test]
fn fr_cap_003_mf_timestamps_give_end_of_exposure_stamps() {
    let stamp = |t_us| {
        Some(DriverStamp {
            t_us,
            point: ExposurePoint::End,
        })
    };
    // The device timestamp wins over the sample time.
    assert_eq!(mf_stamp(Some(123_456_789), Some(10)), stamp(12_345_678));
    assert_eq!(mf_stamp(None, Some(123_456_789)), stamp(12_345_678));
    assert_eq!(mf_stamp(Some(0), Some(50)), stamp(5), "zero is not set");
    assert_eq!(mf_stamp(Some(u64::MAX), Some(50)), stamp(5));
    assert_eq!(mf_stamp(None, Some(0)), None);
    assert_eq!(mf_stamp(None, Some(-50)), None);
    assert_eq!(mf_stamp(None, None), None);
}

#[test]
fn fr_cap_003_mf_device_timestamp_gives_the_mid_exposure_frame_time() {
    // QPC at 10 MHz. The session starts at QPC 1 000 s.
    let frequency = 10_000_000;
    let origin_us = qpc_to_us(1_000 * frequency, frequency);
    // The frame ends its exposure at session time 2 s; exposure 2^-9 s.
    let device_hns = 1_002_000_000 * 10;
    let exposure_us = exposure_log2_to_us(-9);
    assert_eq!(exposure_us, Some(1_953));
    let time = frame_time(
        mf_stamp(Some(device_hns), None),
        exposure_us,
        origin_us,
        2_004_000,
    );
    assert_eq!(time.t_us, 2_000_000 - 976);
    assert_eq!(time.source, FrameTimeSource::MidExposure);
}
