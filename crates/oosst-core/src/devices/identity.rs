//! Device identity and device selection rules (FR-CAP-001, FR-CAP-008,
//! FR-CAP-009, docs/09 §2, docs/14 §8.1).
//!
//! A device path such as `/dev/video0` can change when the user connects
//! the camera again or connects other cameras. The station therefore
//! stores the identity of the selected device: the USB vendor id, product
//! id and serial number, the USB port and the V4L2 interface index. When
//! the stored id is not found, [`match_identity`] finds the same device
//! again.

use serde::{Deserialize, Serialize};

/// The identity of one device node.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceIdentity {
    /// The driver name of the device (for example the V4L2 card name).
    pub name: String,
    /// USB vendor id, 4 lowercase hex digits (for example `046d`).
    pub vendor_id: Option<String>,
    /// USB product id, 4 lowercase hex digits.
    pub product_id: Option<String>,
    /// USB serial number string, when the device has one.
    pub serial: Option<String>,
    /// USB product string (for example `WN Camera`).
    pub product: Option<String>,
    /// The USB port path in sysfs (for example `3-2.1`). It changes when
    /// the user connects the device to a different port.
    pub usb_port: Option<String>,
    /// The V4L2 node index inside the device (sysfs `index`). One UVC
    /// camera has a capture node (0) and a metadata node (1).
    pub interface: Option<u32>,
}

impl DeviceIdentity {
    /// `vendor:product`, for example `046d:0825`, when both are known.
    pub fn usb_id(&self) -> Option<String> {
        Some(format!(
            "{}:{}",
            self.vendor_id.as_deref()?,
            self.product_id.as_deref()?
        ))
    }

    fn has_usb_id(&self) -> bool {
        self.vendor_id.is_some() && self.product_id.is_some()
    }

    fn same_usb_id(&self, other: &Self) -> bool {
        self.has_usb_id()
            && eq_ignore_case(self.vendor_id.as_deref(), other.vendor_id.as_deref())
            && eq_ignore_case(self.product_id.as_deref(), other.product_id.as_deref())
    }
}

fn eq_ignore_case(left: Option<&str>, right: Option<&str>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
        _ => false,
    }
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// The result of [`match_identity`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdentityMatch {
    /// No candidate is the stored device.
    None,
    /// Exactly one candidate is the stored device (its index).
    Unique(usize),
    /// More than one candidate can be the stored device. The station does
    /// not guess: the user must select the device again.
    Ambiguous(Vec<usize>),
}

/// Finds the stored device among the connected candidates (FR-CAP-001).
///
/// Rules, in this order:
/// 1. A USB device must have the same vendor id and product id.
/// 2. When the stored device has a serial number, the serial number must
///    be the same. The USB port can be different.
/// 3. When the stored device has no serial number and more than one
///    candidate is left, only candidates on the same USB port stay.
/// 4. When both identities have an interface index, it must be the same.
/// 5. A device without a USB id must have the same name and interface.
pub fn match_identity(stored: &DeviceIdentity, candidates: &[DeviceIdentity]) -> IdentityMatch {
    let same_interface = |candidate: &DeviceIdentity| match (stored.interface, candidate.interface)
    {
        (Some(left), Some(right)) => left == right,
        _ => true,
    };
    let mut found: Vec<usize> = candidates
        .iter()
        .enumerate()
        .filter(|(_, candidate)| same_interface(candidate))
        .filter(|(_, candidate)| {
            if stored.has_usb_id() {
                if !stored.same_usb_id(candidate) {
                    return false;
                }
                match non_empty(stored.serial.as_deref()) {
                    Some(serial) => non_empty(candidate.serial.as_deref()) == Some(serial),
                    None => true,
                }
            } else {
                !candidate.has_usb_id() && !stored.name.is_empty() && candidate.name == stored.name
            }
        })
        .map(|(index, _)| index)
        .collect();
    if found.len() > 1 && non_empty(stored.serial.as_deref()).is_none() {
        let same_port: Vec<usize> = found
            .iter()
            .copied()
            .filter(|&index| {
                stored.usb_port.is_some() && candidates[index].usb_port == stored.usb_port
            })
            .collect();
        if !same_port.is_empty() {
            found = same_port;
        }
    }
    match found.as_slice() {
        [] => IdentityMatch::None,
        [index] => IdentityMatch::Unique(*index),
        _ => IdentityMatch::Ambiguous(found),
    }
}

/// One audio input as the audio library lists it, with the USB identity
/// of its sound card when the station can find it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioInputInfo {
    pub name: String,
    pub usb: Option<DeviceIdentity>,
}

/// Stable ids of audio inputs (FR-CAP-009): `mic:<name>`. The second and
/// later inputs with the same name get `#2`, `#3` and so on, in list
/// order. The name does not change when the device is connected again,
/// but the list index can change.
pub fn audio_input_ids(names: &[&str]) -> Vec<String> {
    let mut ids = Vec::with_capacity(names.len());
    for (index, name) in names.iter().enumerate() {
        let before = names[..index].iter().filter(|other| *other == name).count();
        if before == 0 {
            ids.push(format!("mic:{name}"));
        } else {
            ids.push(format!("mic:{name}#{}", before + 1));
        }
    }
    ids
}

/// Words of a name in lowercase, without punctuation.
fn words(name: &str) -> String {
    name.split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The part of a V4L2 card name before a colon. UVC drivers often repeat
/// the product name: `WN Camera: WN Camera`.
fn camera_product_name(camera: &DeviceIdentity) -> String {
    let name = camera
        .product
        .as_deref()
        .filter(|product| !product.trim().is_empty())
        .unwrap_or(&camera.name);
    words(name.split(':').next().unwrap_or(name))
}

/// The name of a camera for the user. The UVC driver of Linux makes the card
/// name from the product and the function (`WN Camera: WN Camera`) and cuts
/// it after 31 characters, so the second part is often only a repetition
/// (FR-CAP-001).
pub fn camera_display_name(name: &str) -> &str {
    match name.split_once(": ") {
        Some((product, function)) if product.starts_with(function.trim()) => product,
        _ => name,
    }
}

/// A PulseAudio or PipeWire monitor source records an output, not a
/// microphone (FR-CAP-015).
pub fn is_monitor(name: &str) -> bool {
    name.trim_start().to_lowercase().starts_with("monitor of")
}

/// The input that belongs to the camera (docs/09 §2): the same USB device,
/// else an input whose name contains the camera's product name (at least
/// 4 characters). Monitor sources are never selected.
pub fn camera_microphone(camera: &DeviceIdentity, inputs: &[AudioInputInfo]) -> Option<usize> {
    let candidates = || {
        inputs
            .iter()
            .enumerate()
            .filter(|(_, input)| !is_monitor(&input.name))
    };
    let same_device = candidates().find(|(_, input)| {
        input.usb.as_ref().is_some_and(|usb| {
            camera.same_usb_id(usb)
                && match (
                    non_empty(camera.serial.as_deref()),
                    non_empty(usb.serial.as_deref()),
                ) {
                    (Some(left), Some(right)) => left == right,
                    _ => true,
                }
        })
    });
    if let Some((index, _)) = same_device {
        return Some(index);
    }
    let product = camera_product_name(camera);
    if product
        .chars()
        .filter(|character| *character != ' ')
        .count()
        < 4
    {
        return None;
    }
    candidates()
        .find(|(_, input)| words(&input.name).contains(&product))
        .map(|(index, _)| index)
}

/// The microphone selection of `audio.device_id` (appendix A).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicSelection<'a> {
    /// `null`: the camera's microphone, else the system default.
    Auto,
    /// `default`: the system default input.
    SystemDefault,
    /// One input by its stable id.
    Input(&'a str),
}

impl<'a> MicSelection<'a> {
    /// `None` and `auto` are [`MicSelection::Auto`]; `default` is the
    /// system default; any other value is an input id.
    pub fn parse(device_id: Option<&'a str>) -> Self {
        match device_id {
            None | Some("auto") | Some("") => MicSelection::Auto,
            Some("default") => MicSelection::SystemDefault,
            Some(id) => MicSelection::Input(id),
        }
    }
}

/// Why the station opens an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MicReason {
    /// The user selected this input.
    Selected,
    /// Automatic selection found the camera's microphone.
    CameraMicrophone,
    /// Automatic selection found no camera microphone.
    NoCameraMicrophone,
    /// The user selected the system default.
    SystemDefault,
}

/// The input that the station opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MicChoice {
    /// The input at this index of the list.
    Input(usize, MicReason),
    /// The system default input.
    SystemDefault(MicReason),
    /// The selected input is not connected, or no input is connected at
    /// all. The station does not use a different microphone in its place:
    /// a wrong microphone can detect the shots of other shooters. It
    /// reports the input as lost and tries again.
    Missing,
}

/// Applies the microphone preference and fallback rules (FR-CAP-009,
/// docs/09 §2, docs/21 Q-AUD-1). With no input at all, every selection is
/// missing: the system default has no input to open. When all inputs are
/// monitors, the system default is one of them, so it is missing too
/// (FR-CAP-015).
pub fn choose_microphone(
    selection: MicSelection<'_>,
    ids: &[String],
    inputs: &[AudioInputInfo],
    camera: Option<&DeviceIdentity>,
) -> MicChoice {
    if ids.is_empty() {
        return MicChoice::Missing;
    }
    let only_monitors = inputs.iter().all(|input| is_monitor(&input.name));
    match selection {
        MicSelection::SystemDefault if only_monitors => MicChoice::Missing,
        MicSelection::SystemDefault => MicChoice::SystemDefault(MicReason::SystemDefault),
        MicSelection::Input(id) => ids
            .iter()
            .position(|candidate| candidate == id)
            .map_or(MicChoice::Missing, |index| {
                MicChoice::Input(index, MicReason::Selected)
            }),
        MicSelection::Auto => camera
            .and_then(|camera| camera_microphone(camera, inputs))
            .map_or(
                if only_monitors {
                    MicChoice::Missing
                } else {
                    MicChoice::SystemDefault(MicReason::NoCameraMicrophone)
                },
                |index| MicChoice::Input(index, MicReason::CameraMicrophone),
            ),
    }
}

/// True when a running capture must open its input again (FR-CAP-009,
/// docs/09 §2). The selection is `auto`, and one of these cases applies:
///
/// - The running input is the system default because no camera microphone
///   was found, and the preference rules now find the camera microphone.
///   This is the case when the camera is plugged in after the capture
///   started, or comes back after an unplug.
/// - The running input is the microphone of a camera that is not the
///   selected camera any more (`camera_changed`).
///
/// A selection of the user never changes.
pub fn auto_reopens(
    selection: MicSelection<'_>,
    running: MicReason,
    camera_changed: bool,
    now: &MicChoice,
) -> bool {
    selection == MicSelection::Auto
        && match running {
            MicReason::NoCameraMicrophone => {
                matches!(now, MicChoice::Input(_, MicReason::CameraMicrophone))
            }
            MicReason::CameraMicrophone => camera_changed && *now != MicChoice::Missing,
            MicReason::Selected | MicReason::SystemDefault => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usb(vendor: &str, product: &str, serial: Option<&str>, port: &str) -> DeviceIdentity {
        DeviceIdentity {
            name: "WN Camera: WN Camera".to_owned(),
            vendor_id: Some(vendor.to_owned()),
            product_id: Some(product.to_owned()),
            serial: serial.map(str::to_owned),
            product: Some("WN Camera".to_owned()),
            usb_port: Some(port.to_owned()),
            interface: Some(0),
        }
    }

    /// FR-CAP-001 "Name that the driver repeats".
    #[test]
    fn fr_cap_001_the_camera_list_shows_a_repeated_name_once() {
        for (name, shown) in [
            ("WN Camera: WN Camera", "WN Camera"),
            ("Integrated Camera: Integrated C", "Integrated Camera"),
            ("Camera A: Front", "Camera A: Front"),
            ("WN Camera", "WN Camera"),
            ("", ""),
        ] {
            assert_eq!(camera_display_name(name), shown);
        }
    }

    #[test]
    fn fr_cap_001_serial_number_finds_the_camera_on_another_port() {
        let stored = usb("1bcf", "2c99", Some("SN1"), "3-1");
        let candidates = [
            usb("1bcf", "2c99", Some("SN2"), "3-1"),
            usb("1bcf", "2c99", Some("SN1"), "1-4"),
        ];
        assert_eq!(
            match_identity(&stored, &candidates),
            IdentityMatch::Unique(1)
        );
        let other = [usb("1bcf", "2c99", Some("SN2"), "3-1")];
        assert_eq!(match_identity(&stored, &other), IdentityMatch::None);
    }

    #[test]
    fn fr_cap_001_vendor_and_product_must_match() {
        let stored = usb("1bcf", "2c99", None, "3-1");
        let candidates = [usb("046d", "0825", None, "3-1")];
        assert_eq!(match_identity(&stored, &candidates), IdentityMatch::None);
        let upper = [usb("1BCF", "2C99", None, "1-1")];
        assert_eq!(match_identity(&stored, &upper), IdentityMatch::Unique(0));
    }

    #[test]
    fn fr_cap_001_without_serial_the_port_separates_two_equal_cameras() {
        let stored = usb("1bcf", "2c99", None, "3-2");
        let candidates = [
            usb("1bcf", "2c99", None, "3-1"),
            usb("1bcf", "2c99", None, "3-2"),
        ];
        assert_eq!(
            match_identity(&stored, &candidates),
            IdentityMatch::Unique(1)
        );
        let moved = [
            usb("1bcf", "2c99", None, "1-1"),
            usb("1bcf", "2c99", None, "1-2"),
        ];
        assert_eq!(
            match_identity(&stored, &moved),
            IdentityMatch::Ambiguous(vec![0, 1])
        );
    }

    #[test]
    fn fr_cap_001_interface_index_excludes_the_metadata_node() {
        let stored = usb("1bcf", "2c99", Some("SN1"), "3-1");
        let mut metadata = stored.clone();
        metadata.interface = Some(1);
        assert_eq!(
            match_identity(&stored, &[metadata.clone(), stored.clone()]),
            IdentityMatch::Unique(1)
        );
        assert_eq!(match_identity(&stored, &[metadata]), IdentityMatch::None);
    }

    #[test]
    fn fr_cap_001_non_usb_devices_match_by_name() {
        let stored = DeviceIdentity {
            name: "Dummy video device".to_owned(),
            interface: Some(0),
            ..DeviceIdentity::default()
        };
        let candidates = [
            usb("1bcf", "2c99", None, "3-1"),
            DeviceIdentity {
                name: "Dummy video device".to_owned(),
                ..DeviceIdentity::default()
            },
        ];
        assert_eq!(
            match_identity(&stored, &candidates),
            IdentityMatch::Unique(1)
        );
        assert_eq!(
            usb("1bcf", "2c99", None, "").usb_id().as_deref(),
            Some("1bcf:2c99")
        );
        assert_eq!(stored.usb_id(), None);
    }

    #[test]
    fn fr_cap_009_input_ids_use_the_name_and_number_duplicates() {
        assert_eq!(
            audio_input_ids(&["Mic", "WN Camera Mono", "Mic"]),
            ["mic:Mic", "mic:WN Camera Mono", "mic:Mic#2"]
        );
    }

    fn inputs() -> Vec<AudioInputInfo> {
        vec![
            AudioInputInfo {
                name: "Monitor of WN Camera".to_owned(),
                usb: None,
            },
            AudioInputInfo {
                name: "Built-in Audio Analog Stereo".to_owned(),
                usb: None,
            },
            AudioInputInfo {
                name: "WN Camera Mono".to_owned(),
                usb: None,
            },
        ]
    }

    #[test]
    fn fr_cap_009_camera_microphone_is_found_by_usb_identity_or_name() {
        let camera = usb("1bcf", "2c99", Some("SN1"), "3-1");
        assert_eq!(camera_microphone(&camera, &inputs()), Some(2));
        let mut by_usb = inputs();
        by_usb[1].usb = Some(usb("1bcf", "2c99", Some("SN1"), "3-1"));
        assert_eq!(camera_microphone(&camera, &by_usb), Some(1));
        by_usb[1].usb = Some(usb("1bcf", "2c99", Some("SN9"), "3-1"));
        assert_eq!(
            camera_microphone(&camera, &by_usb),
            Some(2),
            "another camera of the same model is not this camera"
        );
        let short = DeviceIdentity {
            name: "Cam".to_owned(),
            ..DeviceIdentity::default()
        };
        assert_eq!(camera_microphone(&short, &inputs()), None);
    }

    /// Without any input (a Windows PC after the unplug of its only USB
    /// microphone), `auto` and `default` have no input to open: the input
    /// is lost, and the presence check shows it as not connected.
    #[test]
    fn fr_cap_009_no_input_at_all_is_missing() {
        let camera = usb("1bcf", "2c99", None, "3-1");
        for selection in [MicSelection::Auto, MicSelection::SystemDefault] {
            assert_eq!(
                choose_microphone(selection, &[], &[], Some(&camera)),
                MicChoice::Missing
            );
            assert_eq!(
                choose_microphone(selection, &[], &[], None),
                MicChoice::Missing
            );
        }
    }

    /// A computer with speakers and without a microphone: the system default
    /// is the monitor of the speakers.
    #[test]
    fn fr_cap_015_only_monitors_are_no_microphone() {
        let list = &inputs()[..1];
        let ids = audio_input_ids(&["Monitor of WN Camera"]);
        for selection in [MicSelection::Auto, MicSelection::SystemDefault] {
            assert_eq!(
                choose_microphone(selection, &ids, list, None),
                MicChoice::Missing
            );
        }
        // The user can select a monitor, for example for a recorded sound.
        assert_eq!(
            choose_microphone(MicSelection::Input(&ids[0]), &ids, list, None),
            MicChoice::Input(0, MicReason::Selected)
        );
    }

    #[test]
    fn fr_cap_009_preference_and_fallback_rules() {
        let list = inputs();
        let names: Vec<&str> = list.iter().map(|input| input.name.as_str()).collect();
        let ids = audio_input_ids(&names);
        let camera = usb("1bcf", "2c99", None, "3-1");
        assert_eq!(MicSelection::parse(None), MicSelection::Auto);
        assert_eq!(MicSelection::parse(Some("auto")), MicSelection::Auto);
        assert_eq!(
            MicSelection::parse(Some("default")),
            MicSelection::SystemDefault
        );
        assert_eq!(
            choose_microphone(MicSelection::Auto, &ids, &list, Some(&camera)),
            MicChoice::Input(2, MicReason::CameraMicrophone)
        );
        assert_eq!(
            choose_microphone(MicSelection::Auto, &ids, &list, None),
            MicChoice::SystemDefault(MicReason::NoCameraMicrophone)
        );
        assert_eq!(
            choose_microphone(MicSelection::SystemDefault, &ids, &list, Some(&camera)),
            MicChoice::SystemDefault(MicReason::SystemDefault)
        );
        assert_eq!(
            choose_microphone(
                MicSelection::Input("mic:Built-in Audio Analog Stereo"),
                &ids,
                &list,
                Some(&camera)
            ),
            MicChoice::Input(1, MicReason::Selected)
        );
        assert_eq!(
            choose_microphone(MicSelection::Input("mic:Gone"), &ids, &list, Some(&camera)),
            MicChoice::Missing,
            "a lost selected input is never replaced by another input"
        );
    }

    /// The camera is plugged in after the capture started, or it comes
    /// back after an unplug. `auto` then runs on the system default
    /// (`NoCameraMicrophone`), and the camera microphone is listed again.
    /// The station opens the camera microphone. No other case reopens a
    /// running input.
    #[test]
    fn fr_cap_009_auto_reopens_when_the_camera_microphone_returns() {
        let camera_mic = MicChoice::Input(2, MicReason::CameraMicrophone);
        let fallback = MicChoice::SystemDefault(MicReason::NoCameraMicrophone);
        assert!(auto_reopens(
            MicSelection::Auto,
            MicReason::NoCameraMicrophone,
            false,
            &camera_mic
        ));
        // Still no camera microphone, or already on it: no reopen.
        assert!(!auto_reopens(
            MicSelection::Auto,
            MicReason::NoCameraMicrophone,
            false,
            &fallback
        ));
        assert!(!auto_reopens(
            MicSelection::Auto,
            MicReason::CameraMicrophone,
            false,
            &camera_mic
        ));
        // A selection of the user is never changed.
        assert!(!auto_reopens(
            MicSelection::SystemDefault,
            MicReason::SystemDefault,
            false,
            &camera_mic
        ));
        assert!(!auto_reopens(
            MicSelection::Input("mic:Built-in Audio Analog Stereo"),
            MicReason::Selected,
            false,
            &MicChoice::Input(1, MicReason::Selected)
        ));
        assert!(!auto_reopens(
            MicSelection::Auto,
            MicReason::NoCameraMicrophone,
            false,
            &MicChoice::Missing
        ));
    }

    /// FR-CAP-009 "Another camera": `auto` leaves the microphone of the
    /// former camera, also when the new camera has no microphone.
    #[test]
    fn fr_cap_009_auto_reopens_after_a_change_of_the_camera() {
        let camera_mic = MicChoice::Input(1, MicReason::CameraMicrophone);
        let fallback = MicChoice::SystemDefault(MicReason::NoCameraMicrophone);
        for now in [&camera_mic, &fallback] {
            assert!(auto_reopens(
                MicSelection::Auto,
                MicReason::CameraMicrophone,
                true,
                now
            ));
        }
        for (selection, running, now) in [
            (
                MicSelection::Auto,
                MicReason::CameraMicrophone,
                &MicChoice::Missing,
            ),
            (MicSelection::Auto, MicReason::NoCameraMicrophone, &fallback),
            (
                MicSelection::Input("mic:Mic"),
                MicReason::Selected,
                &camera_mic,
            ),
        ] {
            assert!(!auto_reopens(selection, running, true, now));
        }
    }
}
