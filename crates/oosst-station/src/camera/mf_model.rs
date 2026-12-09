//! The pure model of the Media Foundation camera adapter (windows-support
//! design 2 and 5, ADR-019, docs/14 §8.2).
//!
//! The functions here make no Windows call. The Windows adapter (task 2.1)
//! reads numbers from Media Foundation and from the KS property sets. These
//! functions map the numbers into the camera model of the V4L2 adapter:
//! - the V4L2 FourCC of `SourceFormat` (FR-CAP-004);
//! - `DeviceIdentity` and the stable camera id (FR-CAP-001, docs/21
//!   Q-CAP-1);
//! - the control descriptions of `controls.rs`, with the same keys
//!   (FR-CAP-005 to FR-CAP-007);
//! - the `DriverStamp` of `frame_time.rs` (FR-CAP-003, A7).
//!
//! A GUID is a `u128` in the order of its text form (`GUID::to_u128` of
//! the `windows` crate), so this module needs no Windows type.

use super::controls::{ControlInput, ControlKind, ControlSpec, FLAG_INACTIVE, FLAG_READ_ONLY};
use super::frame_time::{DriverStamp, ExposurePoint};
use oosst_core::devices::identity::DeviceIdentity;
use serde_json::{json, Value};
use ControlKind::{Boolean, Integer, Menu};
use KsSet::{CameraControl, VideoProcAmp};

/// The last 96 bits of each FourCC-based video subtype:
/// `{XXXXXXXX-0000-0010-8000-00AA00389B71}`.
const SUBTYPE_TAIL: u128 = 0x0000_0010_8000_00aa_0038_9b71;

/// The video subtype whose first GUID field (`Data1`) is `data1`. For a
/// FourCC, `Data1` is the four characters as a little-endian `u32`.
const fn subtype(data1: u32) -> u128 {
    ((data1 as u128) << 96) | SUBTYPE_TAIL
}

/// `MFVideoFormat_MJPG`: FourCC `MJPG`.
pub const MF_VIDEO_FORMAT_MJPG: u128 = subtype(0x4750_4a4d);
/// `MFVideoFormat_YUY2`: FourCC `YUY2`.
pub const MF_VIDEO_FORMAT_YUY2: u128 = subtype(0x3259_5559);
/// `MFVideoFormat_UYVY`: FourCC `UYVY`.
pub const MF_VIDEO_FORMAT_UYVY: u128 = subtype(0x5956_5955);
/// `MFVideoFormat_NV12`: FourCC `NV12`.
pub const MF_VIDEO_FORMAT_NV12: u128 = subtype(0x3231_564e);
/// `MFVideoFormat_I420`: FourCC `I420`.
pub const MF_VIDEO_FORMAT_I420: u128 = subtype(0x3032_3449);
/// `MFVideoFormat_IYUV`: FourCC `IYUV`, the same layout as I420.
pub const MF_VIDEO_FORMAT_IYUV: u128 = subtype(0x5655_5949);
/// `MFVideoFormat_L8`: `D3DFMT_L8` (50), 8-bit luminance.
pub const MF_VIDEO_FORMAT_L8: u128 = subtype(0x0000_0032);
/// `MFVideoFormat_L16`: `D3DFMT_L16` (81), 16-bit little-endian luminance.
pub const MF_VIDEO_FORMAT_L16: u128 = subtype(0x0000_0051);
/// FourCC `Y800` of the UVC format descriptor: 8-bit grey. The SDK has no
/// name for it.
pub const FOURCC_Y800: u128 = subtype(0x3030_3859);
/// FourCC `Y8  ` of the UVC format descriptor: 8-bit grey.
pub const FOURCC_Y8: u128 = subtype(0x2020_3859);
/// FourCC `Y16 ` of the UVC format descriptor: 16-bit grey.
pub const FOURCC_Y16: u128 = subtype(0x2036_3159);

/// The V4L2 FourCC that the station uses for a video subtype. `None`: the
/// station cannot read the subtype, and the adapter refuses the mode with
/// a message (A10). Implements FR-CAP-004 (windows-support design 2).
pub fn fourcc_of_subtype(subtype: u128) -> Option<&'static str> {
    Some(match subtype {
        MF_VIDEO_FORMAT_MJPG => "MJPG",
        MF_VIDEO_FORMAT_YUY2 => "YUYV",
        MF_VIDEO_FORMAT_UYVY => "UYVY",
        MF_VIDEO_FORMAT_NV12 => "NV12",
        MF_VIDEO_FORMAT_I420 | MF_VIDEO_FORMAT_IYUV => "YU12",
        MF_VIDEO_FORMAT_L8 | FOURCC_Y800 | FOURCC_Y8 => "GREY",
        MF_VIDEO_FORMAT_L16 | FOURCC_Y16 => "Y16 ",
        _ => return None,
    })
}

/// The two halves of a packed attribute: `MF_MT_FRAME_SIZE` gives (width,
/// height), `MF_MT_FRAME_RATE` gives (numerator, denominator) of the frame
/// rate. Implements FR-CAP-004 (windows-support design 4).
pub fn unpack_pair(packed: u64) -> (u32, u32) {
    ((packed >> 32) as u32, (packed & 0xffff_ffff) as u32)
}

/// The USB fields of a symbolic link or a device instance id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsbLink {
    /// USB vendor id, 4 lowercase hex digits.
    pub vendor_id: String,
    /// USB product id, 4 lowercase hex digits.
    pub product_id: String,
    /// `mi_NN`: the USB interface number of the video function of a
    /// composite device (hexadecimal in the link).
    pub interface: Option<u32>,
    /// The instance segment, in lowercase.
    pub instance: String,
    /// The USB serial number. Only the instance segment of a device that
    /// is not composite and has no `&` is a serial number.
    pub serial: Option<String>,
}

/// The segments of a link in lowercase, without the `\\?\` prefix:
/// enumerator, device, instance, then the interface class and the
/// reference string. A device instance id uses `\` as separator.
fn segments(link: &str) -> Vec<String> {
    let lower = link.trim().to_ascii_lowercase();
    let body = lower.strip_prefix(r"\\?\").unwrap_or(&lower);
    body.split(['#', '\\']).map(str::to_owned).collect()
}

/// Four hex digits, or `None`.
fn hex4(text: &str) -> Option<String> {
    (text.len() == 4 && text.chars().all(|character| character.is_ascii_hexdigit()))
        .then(|| text.to_owned())
}

/// The USB fields of a symbolic link such as
/// `\\?\usb#vid_0c46&pid_64ab&mi_00#6&2a1f3c5&0&0000#{…}\global`, or of a
/// device instance id. The case of the text has no effect. `None`: the
/// device is not on USB, or the link has no valid vendor and product id.
/// Implements FR-CAP-001 (windows-support design 2).
pub fn parse_usb_link(link: &str) -> Option<UsbLink> {
    let segments = segments(link);
    let [enumerator, device, instance, ..] = segments.as_slice() else {
        return None;
    };
    if enumerator != "usb" || instance.is_empty() || instance.starts_with('{') {
        return None;
    }
    let (mut vendor_id, mut product_id, mut interface) = (None, None, None);
    for item in device.split('&') {
        if let Some(hex) = item.strip_prefix("vid_") {
            vendor_id = hex4(hex);
        } else if let Some(hex) = item.strip_prefix("pid_") {
            product_id = hex4(hex);
        } else if let Some(hex) = item.strip_prefix("mi_") {
            interface = Some(u32::from_str_radix(hex, 16).ok()?);
        }
    }
    let serial = (interface.is_none() && !instance.contains('&')).then(|| instance.clone());
    Some(UsbLink {
        vendor_id: vendor_id?,
        product_id: product_id?,
        interface,
        instance: instance.clone(),
        serial,
    })
}

/// The identity of a camera from its symbolic link and its friendly name.
/// Without a serial number, the instance segment takes the place of the
/// USB port: it changes when the user connects the camera to another
/// port. Implements FR-CAP-001 (windows-support design 2, docs/21
/// Q-CAP-1).
pub fn link_identity(link: &str, name: &str) -> DeviceIdentity {
    let mut identity = DeviceIdentity {
        name: name.to_owned(),
        ..DeviceIdentity::default()
    };
    if let Some(usb) = parse_usb_link(link) {
        identity.usb_port = usb.serial.is_none().then(|| usb.instance.clone());
        identity.vendor_id = Some(usb.vendor_id);
        identity.product_id = Some(usb.product_id);
        identity.serial = usb.serial;
        identity.interface = usb.interface;
    }
    identity
}

/// The device instance id of a symbolic link, for example
/// `usb\vid_0c46&pid_64ab&mi_00\6&2a1f3c5&0&0000`, in lowercase (the
/// configuration manager ignores the case). `None`: the link has no
/// enumerator, device and instance segment.
pub fn link_instance_id(link: &str) -> Option<String> {
    let segments = segments(link);
    let [enumerator, device, instance, ..] = segments.as_slice() else {
        return None;
    };
    (!enumerator.is_empty()
        && !device.is_empty()
        && !instance.is_empty()
        && !instance.starts_with('{'))
    .then(|| format!(r"{enumerator}\{device}\{instance}"))
}

/// The identity of a camera from its symbolic link, its friendly name and
/// the instance ids of the parents of its device, the nearest parent
/// first. The link of a composite camera (camera and microphone) has no
/// serial number; the parent USB device of the same vendor and product
/// has it. With that serial number the id does not change with the USB
/// port, and the camera and its microphone have the same serial number.
/// Without it, the identity is [`link_identity`]. Implements FR-CAP-001
/// (windows-support design 2, docs/21 Q-CAP-1).
pub fn device_identity(link: &str, name: &str, parents: &[String]) -> DeviceIdentity {
    let mut identity = link_identity(link, name);
    if identity.serial.is_some() || identity.vendor_id.is_none() {
        return identity;
    }
    let serial = parents
        .iter()
        .filter_map(|parent| parse_usb_link(parent))
        .filter(|parent| {
            Some(&parent.vendor_id) == identity.vendor_id.as_ref()
                && Some(&parent.product_id) == identity.product_id.as_ref()
        })
        .find_map(|parent| parent.serial);
    if serial.is_some() {
        identity.serial = serial;
        identity.usb_port = None;
    }
    identity
}

/// The device instance id of the USB device of a camera: the device of
/// its link when the camera is not composite, else the parent USB device
/// of the same vendor and product id (`parents`, the nearest parent
/// first). The hub port of this device gives the link speed (FR-CAP-002).
/// `None`: the camera is not on USB, or no parent is its USB device.
pub fn usb_device_instance(link: &str, parents: &[String]) -> Option<String> {
    let usb = parse_usb_link(link)?;
    if usb.interface.is_none() {
        return link_instance_id(link);
    }
    parents
        .iter()
        .find(|parent| {
            parse_usb_link(parent).is_some_and(|device| {
                device.interface.is_none()
                    && device.vendor_id == usb.vendor_id
                    && device.product_id == usb.product_id
            })
        })
        .cloned()
}

/// The USB link speed, Mbit/s, of a hub port: `speed` is the
/// `USB_DEVICE_SPEED` of `IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX`
/// (0 low, 1 full, 2 high, 3 SuperSpeed), and `v2_flags` the flags of
/// `IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX_V2`, when the hub gives
/// them. A SuperSpeed device can report high speed in the older
/// structure; the V2 flags tell the speed it operates at (bit 0
/// SuperSpeed, bit 2 SuperSpeedPlus). Low speed (1.5 Mbit/s) is 1, as on
/// Linux. Implements FR-CAP-002 (docs/21 Q-CAP-2).
pub fn usb_speed_mbps(speed: u8, v2_flags: Option<u32>) -> Option<u32> {
    match v2_flags {
        Some(flags) if flags & 0b100 != 0 => return Some(10_000),
        Some(flags) if flags & 0b001 != 0 => return Some(5_000),
        _ => {}
    }
    match speed {
        0 => Some(1),
        1 => Some(12),
        2 => Some(480),
        3 => Some(5_000),
        _ => None,
    }
}

/// The stable camera id of a symbolic link and the parents of its device
/// ([`device_identity`]), in the format of the V4L2
/// adapter: `usb-<vendor>_<product>-<serial or instance>-index<N>`, with
/// N the `mi_NN` interface number (0 for a device that is not
/// composite). A camera that is not on USB gets an id from its link. The
/// interface class and the case of the link have no effect. Implements
/// FR-CAP-001 (windows-support design 2, docs/21 Q-CAP-1).
pub fn camera_id_in_tree(link: &str, parents: &[String]) -> String {
    super::nodes::fallback_id(&link_name(link), &device_identity(link, "", parents))
}

/// The id of a camera that is not on USB: the enumerator, device and
/// instance segments of the link, without the interface class.
fn link_name(link: &str) -> String {
    let name: String = segments(link)
        .iter()
        .take_while(|segment| !segment.starts_with('{'))
        .filter(|segment| !segment.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() {
        "unknown-camera".to_owned()
    } else {
        name
    }
}

/// µs per second.
const MICROS: u64 = 1_000_000;

/// The exposure time, µs, of a `CameraControl_Exposure` value. The value
/// v means 2^v s, so -6 is 15 625 µs. The result is rounded to the nearest
/// µs (a tie rounds up). The integer calculation is exact, so 2^-7 s gives
/// 7 813 µs on each platform. `None`: the time is less than 0.5 µs or more
/// than `u32::MAX` µs. Implements FR-CAP-003, FR-CAP-007 (docs/14 §8.2).
pub fn exposure_log2_to_us(value: i32) -> Option<u32> {
    let scale = 1_u64.checked_shl(value.unsigned_abs())?;
    let exposure_us = if value >= 0 {
        MICROS.checked_mul(scale)?
    } else {
        (MICROS + scale / 2) / scale
    };
    u32::try_from(exposure_us).ok().filter(|&us| us > 0)
}

/// The `CameraControl_Exposure` value of an exposure time, µs: the
/// nearest integer of log2 seconds (the limit between -7 and -6 is 2^-6.5
/// s). `None` for 0 µs. Implements FR-CAP-007 (docs/14 §8.2).
// The adapter writes the log2 value of the exposure menu; only the tests
// convert a time to it yet.
#[cfg_attr(all(windows, not(test)), allow(dead_code))]
pub fn exposure_us_to_log2(exposure_us: u32) -> Option<i32> {
    if exposure_us == 0 {
        return None;
    }
    // The result is in -20..=12, so the conversion cannot saturate.
    Some(libm::round(libm::log2(f64::from(exposure_us) / 1e6)) as i32)
}

/// The KS property set of a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KsSet {
    /// `IAMCameraControl` (`PROPSETID_VIDCAP_CAMERACONTROL`).
    CameraControl = 0,
    /// `IAMVideoProcAmp` (`PROPSETID_VIDCAP_VIDEOPROCAMP`).
    VideoProcAmp = 1,
}

/// `CameraControl_Flags_Auto` and `VideoProcAmp_Flags_Auto`.
pub const KS_FLAG_AUTO: i32 = 0x0001;
/// `CameraControl_Flags_Manual` and `VideoProcAmp_Flags_Manual`.
pub const KS_FLAG_MANUAL: i32 = 0x0002;

/// The native unit of a KS property (DirectShow `CameraControlProperty`
/// and `VideoProcAmpProperty`). V4L2 can use a different unit for the same
/// key, so a stored value is valid only on one platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KsUnit {
    /// A scale of the device.
    None,
    /// log2 seconds. The display unit is µs.
    Log2Seconds,
    Degrees,
    /// Hundredths of a degree.
    CentiDegrees,
    Millimetres,
    /// The f-stop × 10.
    FStopTenths,
    /// The gamma × 100.
    GammaHundredths,
    Kelvin,
}

/// One KS property and its place in the control model.
#[derive(Clone, Copy, Debug)]
pub struct KsControl {
    pub set: KsSet,
    /// The property id of the set (`KSPROPERTY_VIDCAP_*`).
    pub property: i32,
    /// The model key: the V4L2 control id of the same function, else a key
    /// of the KS block.
    pub key: u32,
    /// The V4L2 name of the control.
    pub name: &'static str,
    pub kind: ControlKind,
    pub unit: KsUnit,
    /// The V4L2 control of the automatic mode (key, name). `None`: the
    /// automatic mode gets a key of the KS block.
    pub auto: Option<(u32, &'static str)>,
    /// Menu labels as `index: label`.
    pub menu: &'static [&'static str],
}

// V4L2 control ids (linux/v4l2-controls.h): the keys of the V4L2 adapter.
const V4L2_CID_BRIGHTNESS: u32 = 0x0098_0900;
const V4L2_CID_CONTRAST: u32 = 0x0098_0901;
const V4L2_CID_SATURATION: u32 = 0x0098_0902;
const V4L2_CID_HUE: u32 = 0x0098_0903;
const V4L2_CID_AUTO_WHITE_BALANCE: u32 = 0x0098_090c;
const V4L2_CID_GAMMA: u32 = 0x0098_0910;
const V4L2_CID_AUTOGAIN: u32 = 0x0098_0912;
const V4L2_CID_GAIN: u32 = 0x0098_0913;
const V4L2_CID_POWER_LINE_FREQUENCY: u32 = 0x0098_0918;
const V4L2_CID_HUE_AUTO: u32 = 0x0098_0919;
const V4L2_CID_WHITE_BALANCE_TEMPERATURE: u32 = 0x0098_091a;
const V4L2_CID_SHARPNESS: u32 = 0x0098_091b;
const V4L2_CID_BACKLIGHT_COMPENSATION: u32 = 0x0098_091c;
const V4L2_CID_AUTOBRIGHTNESS: u32 = 0x0098_0920;
const V4L2_CID_EXPOSURE_AUTO: u32 = 0x009a_0901;
const V4L2_CID_EXPOSURE_ABSOLUTE: u32 = 0x009a_0902;
const V4L2_CID_EXPOSURE_AUTO_PRIORITY: u32 = 0x009a_0903;
const V4L2_CID_PAN_ABSOLUTE: u32 = 0x009a_0908;
const V4L2_CID_TILT_ABSOLUTE: u32 = 0x009a_0909;
const V4L2_CID_FOCUS_ABSOLUTE: u32 = 0x009a_090a;
const V4L2_CID_FOCUS_AUTO: u32 = 0x009a_090c;
const V4L2_CID_ZOOM_ABSOLUTE: u32 = 0x009a_090d;
const V4L2_CID_IRIS_ABSOLUTE: u32 = 0x009a_0911;

/// `V4L2_EXPOSURE_MANUAL` and `V4L2_EXPOSURE_APERTURE_PRIORITY`: the
/// values of `Auto Exposure`. A KS automatic exposure keeps the iris, so
/// it is the aperture priority mode.
const EXPOSURE_MANUAL: i64 = 1;
const EXPOSURE_APERTURE_PRIORITY: i64 = 3;
const EXPOSURE_MENU: &[&str] = &["1: Manual Mode", "3: Aperture Priority Mode"];

/// The first key of the KS block: the model keys of KS functions that
/// V4L2 does not define. The block is after the private keys of the
/// simulated camera (`0x0098_19xx`).
const KS_BLOCK: u32 = 0x0098_1a00;

/// A key of the KS block: 0x40 keys for each property set, two keys for
/// each property (value, automatic mode).
const fn ks_block_key(set: KsSet, property: i32, auto: bool) -> u32 {
    KS_BLOCK + (set as u32) * 0x40 + (property as u32) * 2 + (auto as u32)
}

const fn ks(
    set: KsSet,
    property: i32,
    key: u32,
    name: &'static str,
    kind: ControlKind,
    unit: KsUnit,
    auto: Option<(u32, &'static str)>,
) -> KsControl {
    KsControl {
        set,
        property,
        key,
        name,
        kind,
        unit,
        auto,
        menu: &[],
    }
}

/// The KS properties that the adapter reads, in the order of the property
/// ids (`KSPROPERTY_VIDCAP_CAMERACONTROL`, `KSPROPERTY_VIDCAP_VIDEOPROCAMP`).
/// `IAMCameraControl` names the ids 0 to 6 and `IAMVideoProcAmp` names the
/// ids 0 to 9. Id 19 is `KSPROPERTY_CAMERACONTROL_AUTO_EXPOSURE_PRIORITY`
/// and id 13 is `KSPROPERTY_VIDEOPROCAMP_POWERLINE_FREQUENCY`. The adapter
/// skips a property when `GetRange` fails. Implements FR-CAP-005,
/// FR-CAP-007 (windows-support design 5, docs/14 §8.2).
#[rustfmt::skip]
pub const KS_CONTROLS: &[KsControl] = &[
    ks(CameraControl, 0, V4L2_CID_PAN_ABSOLUTE, "Pan, Absolute", Integer, KsUnit::Degrees, None),
    ks(CameraControl, 1, V4L2_CID_TILT_ABSOLUTE, "Tilt, Absolute", Integer, KsUnit::Degrees, None),
    ks(CameraControl, 2, ks_block_key(CameraControl, 2, false), "Roll, Absolute", Integer, KsUnit::Degrees, None),
    ks(CameraControl, 3, V4L2_CID_ZOOM_ABSOLUTE, "Zoom, Absolute", Integer, KsUnit::Millimetres, None),
    ks(CameraControl, 4, V4L2_CID_EXPOSURE_ABSOLUTE, "Exposure Time, Absolute", Menu, KsUnit::Log2Seconds,
        Some((V4L2_CID_EXPOSURE_AUTO, "Auto Exposure"))),
    ks(CameraControl, 5, V4L2_CID_IRIS_ABSOLUTE, "Iris, Absolute", Integer, KsUnit::FStopTenths, None),
    ks(CameraControl, 6, V4L2_CID_FOCUS_ABSOLUTE, "Focus, Absolute", Integer, KsUnit::Millimetres,
        Some((V4L2_CID_FOCUS_AUTO, "Focus, Automatic Continuous"))),
    ks(CameraControl, 19, V4L2_CID_EXPOSURE_AUTO_PRIORITY, "Exposure, Dynamic Framerate", Boolean, KsUnit::None, None),
    ks(VideoProcAmp, 0, V4L2_CID_BRIGHTNESS, "Brightness", Integer, KsUnit::None,
        Some((V4L2_CID_AUTOBRIGHTNESS, "Brightness, Automatic"))),
    ks(VideoProcAmp, 1, V4L2_CID_CONTRAST, "Contrast", Integer, KsUnit::None, None),
    ks(VideoProcAmp, 2, V4L2_CID_HUE, "Hue", Integer, KsUnit::CentiDegrees,
        Some((V4L2_CID_HUE_AUTO, "Hue, Automatic"))),
    ks(VideoProcAmp, 3, V4L2_CID_SATURATION, "Saturation", Integer, KsUnit::None, None),
    ks(VideoProcAmp, 4, V4L2_CID_SHARPNESS, "Sharpness", Integer, KsUnit::None, None),
    ks(VideoProcAmp, 5, V4L2_CID_GAMMA, "Gamma", Integer, KsUnit::GammaHundredths, None),
    ks(VideoProcAmp, 6, ks_block_key(VideoProcAmp, 6, false), "Color Enable", Boolean, KsUnit::None, None),
    ks(VideoProcAmp, 7, V4L2_CID_WHITE_BALANCE_TEMPERATURE, "White Balance Temperature", Integer, KsUnit::Kelvin,
        Some((V4L2_CID_AUTO_WHITE_BALANCE, "White Balance, Automatic"))),
    ks(VideoProcAmp, 8, V4L2_CID_BACKLIGHT_COMPENSATION, "Backlight Compensation", Integer, KsUnit::None, None),
    ks(VideoProcAmp, 9, V4L2_CID_GAIN, "Gain", Integer, KsUnit::None,
        Some((V4L2_CID_AUTOGAIN, "Gain, Automatic"))),
    // The KS values are the values of the V4L2 menu.
    KsControl {
        menu: &["0: Disabled", "1: 50 Hz", "2: 60 Hz", "3: Auto"],
        ..ks(VideoProcAmp, 13, V4L2_CID_POWER_LINE_FREQUENCY, "Power Line Frequency", Menu, KsUnit::None, None)
    },
];

/// The model key of the automatic mode of a KS property.
fn auto_key(entry: &KsControl) -> u32 {
    entry.auto.map_or_else(
        || ks_block_key(entry.set, entry.property, true),
        |auto| auto.0,
    )
}

/// The model name of the automatic mode of a KS property. It contains
/// "auto", so the station re-applies it first (docs/21 Q-CAP-6).
fn auto_name(entry: &KsControl) -> String {
    entry.auto.map_or_else(
        || format!("{}, Automatic", entry.name.trim_end_matches(", Absolute")),
        |auto| auto.1.to_owned(),
    )
}

/// The result of `GetRange` of `IAMCameraControl` or `IAMVideoProcAmp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KsRange {
    pub minimum: i32,
    pub maximum: i32,
    pub step: i32,
    pub default: i32,
    /// `KS_FLAG_AUTO` and `KS_FLAG_MANUAL`: the modes of the property.
    pub caps: i32,
}

/// The result of `Get`: the value and the mode now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KsValue {
    pub value: i32,
    pub flags: i32,
}

/// One model control and its current value.
#[derive(Clone, Debug)]
pub struct ModelControl {
    pub spec: ControlSpec,
    pub current: Value,
}

/// The most menu items of an exposure control. A larger range gives an
/// integer control without labels.
const MAX_EXPOSURE_ITEMS: i64 = 64;

/// The value menu of a property, filtered to the range.
fn value_menu(entry: &KsControl, range: &KsRange) -> Option<Vec<String>> {
    if entry.unit == KsUnit::Log2Seconds {
        let step = i64::from(range.step.max(1));
        let count = (i64::from(range.maximum) - i64::from(range.minimum)) / step + 1;
        if !(1..=MAX_EXPOSURE_ITEMS).contains(&count) {
            return None;
        }
        return Some(
            (0..count)
                .map(|index| i64::from(range.minimum) + index * step)
                .map(
                    |value| match i32::try_from(value).ok().and_then(exposure_log2_to_us) {
                        Some(exposure_us) => format!("{value}: {exposure_us} µs"),
                        None => format!("{value}: 2^{value} s"),
                    },
                )
                .collect(),
        );
    }
    let in_range =
        |index: i64| (i64::from(range.minimum)..=i64::from(range.maximum)).contains(&index);
    (!entry.menu.is_empty()).then(|| {
        entry
            .menu
            .iter()
            .filter(|item| {
                item.split(':')
                    .next()
                    .and_then(|index| index.trim().parse().ok())
                    .is_some_and(in_range)
            })
            .map(|item| (*item).to_owned())
            .collect()
    })
}

/// The model control of the automatic mode: the `Auto Exposure` menu for
/// the exposure, else a boolean. `on` is `None` when `Get` failed. KS gives
/// no default mode, so the automatic mode is the default.
fn auto_control(entry: &KsControl, flags: u32, on: Option<bool>) -> ModelControl {
    let id = auto_key(entry);
    let menu = id == V4L2_CID_EXPOSURE_AUTO;
    let (minimum, maximum) = if menu {
        (EXPOSURE_MANUAL, EXPOSURE_APERTURE_PRIORITY)
    } else {
        (0, 1)
    };
    let current = match (menu, on) {
        (_, None) => Value::Null,
        (true, Some(true)) => json!(EXPOSURE_APERTURE_PRIORITY),
        (true, Some(false)) => json!(EXPOSURE_MANUAL),
        (false, Some(on)) => json!(on),
    };
    let spec = ControlSpec {
        id,
        kind: if menu { Menu } else { Boolean },
        name: auto_name(entry),
        minimum,
        maximum,
        step: 1,
        default: maximum,
        flags,
        menu: menu.then(|| {
            EXPOSURE_MENU
                .iter()
                .map(|item| (*item).to_owned())
                .collect()
        }),
    };
    ModelControl { spec, current }
}

/// The model controls of one KS property from its range and its current
/// value (`None` when `Get` failed). A property with an automatic mode
/// gives two controls: the automatic mode first, then the value. The
/// value is inactive while the automatic mode is on, and both are
/// read-only when the property has no manual mode. A property that gives
/// no mode is manual. Implements FR-CAP-005, FR-CAP-007 (windows-support
/// design 5, docs/14 §8.2).
pub fn model_controls(
    entry: &KsControl,
    range: KsRange,
    current: Option<KsValue>,
) -> Vec<ModelControl> {
    let has_auto = range.caps & KS_FLAG_AUTO != 0;
    let manual = range.caps & KS_FLAG_MANUAL != 0 || !has_auto;
    let in_auto = has_auto && current.is_some_and(|now| now.flags & KS_FLAG_AUTO != 0);
    let read_only = if manual { 0 } else { FLAG_READ_ONLY };
    let mut controls = Vec::with_capacity(2);
    if has_auto {
        controls.push(auto_control(entry, read_only, current.map(|_| in_auto)));
    }
    let menu = value_menu(entry, &range);
    let kind = match (entry.kind, &menu) {
        (Menu, None) => Integer,
        (kind, _) => kind,
    };
    let (minimum, maximum) = match kind {
        Boolean => (0, 1),
        _ => (i64::from(range.minimum), i64::from(range.maximum)),
    };
    controls.push(ModelControl {
        spec: ControlSpec {
            id: entry.key,
            kind,
            name: entry.name.to_owned(),
            minimum,
            maximum,
            step: u64::from(range.step.max(1).unsigned_abs()),
            default: i64::from(range.default),
            flags: read_only | if in_auto { FLAG_INACTIVE } else { 0 },
            menu,
        },
        current: current.map_or(Value::Null, |now| match kind {
            Boolean => json!(now.value != 0),
            _ => json!(now.value),
        }),
    });
    controls
}

/// One `Set` call of `IAMCameraControl` or `IAMVideoProcAmp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KsWrite {
    pub set: KsSet,
    pub property: i32,
    pub value: i32,
    pub flags: i32,
}

/// The KS property of a model key: the key of its value or of its
/// automatic mode. The adapter reads the property with `Get` before it
/// makes a write with [`ks_write`]. Implements FR-CAP-006 (windows-support
/// design 5).
pub fn ks_entry(key: u32) -> Option<&'static KsControl> {
    KS_CONTROLS
        .iter()
        .find(|entry| entry.key == key || auto_key(entry) == key)
}

/// The KS write of a validated model value. A value write sets the manual
/// mode. A change of the automatic mode keeps `current`, the value that
/// `Get` gives now. Implements FR-CAP-006 (windows-support design 5).
pub fn ks_write(key: u32, input: ControlInput, current: KsValue) -> Result<KsWrite, String> {
    let entry =
        ks_entry(key).ok_or_else(|| "Control is not supported by this camera".to_owned())?;
    let auto = entry.key != key;
    let write = |value, flags| KsWrite {
        set: entry.set,
        property: entry.property,
        value,
        flags,
    };
    let mode = |on| {
        write(
            current.value,
            if on { KS_FLAG_AUTO } else { KS_FLAG_MANUAL },
        )
    };
    match (auto, input) {
        (false, ControlInput::Integer(number)) => i32::try_from(number)
            .map(|value| write(value, KS_FLAG_MANUAL))
            .map_err(|_| format!("{number} is out of the range of {}", entry.name)),
        (false, ControlInput::Boolean(on)) => Ok(write(i32::from(on), KS_FLAG_MANUAL)),
        (true, ControlInput::Boolean(on)) => Ok(mode(on)),
        (true, ControlInput::Integer(EXPOSURE_APERTURE_PRIORITY)) => Ok(mode(true)),
        (true, ControlInput::Integer(EXPOSURE_MANUAL)) => Ok(mode(false)),
        _ => Err(format!("{} does not accept this value", auto_name(entry))),
    }
}

/// 100 ns units (Media Foundation sample time and device timestamp) to µs,
/// rounded down. Implements FR-CAP-003 (A7, docs/14 §4).
pub fn hns_to_us(hns: i64) -> i64 {
    hns.div_euclid(10)
}

/// QPC ticks to µs, rounded down. The product uses `i128`, so it cannot
/// overflow. `None`: the frequency is not positive, or the result is not
/// an `i64`. Implements FR-CAP-003 (A7, windows-support design 3).
pub fn qpc_to_us(ticks: i64, frequency: i64) -> Option<i64> {
    if frequency <= 0 {
        return None;
    }
    let micros = (i128::from(ticks) * 1_000_000).div_euclid(i128::from(frequency));
    i64::try_from(micros).ok()
}

/// The driver stamp of one Media Foundation sample (FR-CAP-003, A7,
/// windows-support design 3, docs/08 §1).
///
/// - `device_timestamp_hns`: `MFSampleExtension_DeviceTimestamp`, QPC in
///   100 ns units. It wins when it is set and not zero.
/// - `sample_time_hns`: the sample time, QPC in 100 ns units for a capture
///   source. `frame_time` refuses a stamp that is not near the arrival, so
///   a sample time on another clock gives the arrival time and the flag.
///
/// The documentation does not tell which point of the exposure the stamp
/// marks. The station reads it as the end of the exposure, as a V4L2 stamp
/// without `TSTAMP_SRC_SOE`: a driver cannot stamp a frame before the
/// frame is complete unless it reads the UVC PTS. The tap test (FR-CAL-006)
/// verifies this reading (docs/21 A-CAP-1).
pub fn mf_stamp(
    device_timestamp_hns: Option<u64>,
    sample_time_hns: Option<i64>,
) -> Option<DriverStamp> {
    let device = device_timestamp_hns.and_then(|hns| i64::try_from(hns).ok());
    let hns = device
        .filter(|hns| *hns > 0)
        .or(sample_time_hns.filter(|hns| *hns > 0))?;
    Some(DriverStamp {
        t_us: hns_to_us(hns),
        point: ExposurePoint::End,
    })
}

#[cfg(test)]
#[path = "mf_model_tests.rs"]
mod tests;
