//! Audio input list and selection (FR-CAP-009, docs/09 §2, docs/21 Q-AUD-1).
//!
//! Input ids are stable: `mic:<name>` (see
//! `oosst_core::devices::identity::audio_input_ids`). Two special ids
//! exist: `auto` (the camera's microphone, else the system default; the
//! default of `audio.device_id`) and `default` (the system default input).
//! The station resolves the id each time it opens the input, so a
//! reconnected microphone is found again by its name.

use miniaudio::{Context, DeviceId, DeviceIdAndName, RawContext};
use oosst_core::devices::identity::{
    audio_input_ids, choose_microphone, AudioInputInfo, DeviceIdentity, MicChoice, MicReason,
    MicSelection,
};
use serde_json::{json, Value};

/// The input that the station opens, and why.
pub struct Resolved {
    /// `None` opens the system default input.
    pub device: Option<DeviceId>,
    pub id: String,
    pub name: String,
    pub reason: MicReason,
    pub listed: Listed,
}

impl Resolved {
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "name": self.name, "reason": self.reason})
    }
}

/// The inputs of the system at one time.
pub struct Listed {
    ids: Vec<String>,
    infos: Vec<AudioInputInfo>,
    devices: Vec<DeviceId>,
    /// The index of the default input, when the system tells it.
    default: Option<usize>,
}

impl Listed {
    /// `{id, name}` of the input that the system uses for its default input
    /// (FR-CAP-014). `source` is the server id of the input of the running
    /// stream ([`super::source`]). On Windows, the audio library follows the
    /// default input, so the default input of the list is the used one.
    /// Null: the system does not tell the input. ALSA without a sound server
    /// has only the name "default".
    pub fn used(&self, source: Option<&str>) -> Value {
        let index = match source {
            Some(source) => self.devices.iter().position(|id| is_server_id(id, source)),
            None if cfg!(windows) => self.default,
            None => None,
        };
        index.map_or(
            Value::Null,
            |index| json!({"id": self.ids[index], "name": self.infos[index].name}),
        )
    }
}

/// True when `id` is the input `source` of the sound server.
fn is_server_id(id: &DeviceId, source: &str) -> bool {
    // SAFETY: `DeviceId` is `repr(transparent)` over `ma_device_id`, a union
    // of plain values. miniaudio sets the complete union to zero before it
    // writes the id, so each byte is initialised, and the array has the
    // size of the union.
    let bytes: [u8; 256] = unsafe { std::ptr::from_ref(id).cast::<[u8; 256]>().read() };
    let end = bytes.iter().position(|byte| *byte == 0);
    end.is_some_and(|end| &bytes[..end] == source.as_bytes())
}

/// The names, the ids and the default index of the capture devices.
type CaptureDevices = (Vec<String>, Vec<DeviceId>, Option<usize>);

/// The names and ids of the capture devices. `Context::with_capture_devices`
/// makes a slice from a null pointer when the system has no audio device at
/// all, which is undefined behaviour and aborts a debug build. This function
/// checks the pointer first.
fn capture_devices(context: &Context) -> Result<CaptureDevices, String> {
    let raw: &RawContext = context;
    let mut infos: *mut miniaudio_sys::ma_device_info = std::ptr::null_mut();
    let mut count: miniaudio_sys::ma_uint32 = 0;
    // SAFETY: `RawContext` is `repr(transparent)` over an initialised
    // `ma_context`, and miniaudio locks the context for the call. The
    // playback outputs may be null.
    let result = unsafe {
        miniaudio_sys::ma_context_get_devices(
            std::ptr::from_ref(raw).cast_mut().cast(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut infos,
            &mut count,
        )
    };
    if i64::from(result) != i64::from(miniaudio_sys::MA_SUCCESS) {
        return Err(format!(
            "Could not list the audio inputs (miniaudio result {result})"
        ));
    }
    if infos.is_null() || count == 0 {
        return Ok((Vec::new(), Vec::new(), None));
    }
    // SAFETY: miniaudio returned `count` initialised device infos at `infos`.
    // They stay valid until the next device list of this context, and this
    // function copies them first. `DeviceIdAndName` is `repr(transparent)`
    // over `ma_device_info`.
    let (inputs, raw) = unsafe {
        (
            std::slice::from_raw_parts(infos.cast::<DeviceIdAndName>(), count as usize),
            std::slice::from_raw_parts(infos, count as usize),
        )
    };
    let (mut names, mut ids, mut default) = (Vec::new(), Vec::new(), None);
    for (input, info) in inputs.iter().zip(raw) {
        if cfg!(target_os = "linux") && is_alsa_null(input.id()) {
            continue;
        }
        if info.isDefault != 0 {
            default = Some(names.len());
        }
        names.push(input.name().to_owned());
        ids.push(input.id().clone());
    }
    Ok((names, ids, default))
}

/// True for the ALSA device `null`. It is not a microphone: it gives only
/// zero samples ("Discard all samples (playback) or generate zero samples
/// (capture)"). A Linux system without a sound server lists it first, also
/// when no microphone is connected (FR-CAP-009).
fn is_alsa_null(id: &DeviceId) -> bool {
    // SAFETY: `DeviceId` is `repr(transparent)` over `ma_device_id`, a union
    // of plain values. miniaudio sets the complete union to zero before it
    // writes the id, so each byte is initialised, and the read of 5 bytes
    // stays inside the value.
    let start: [u8; 5] = unsafe { std::ptr::from_ref(id).cast::<[u8; 5]>().read() };
    &start == b"null\0"
}

fn list(context: &Context) -> Result<Listed, String> {
    let (names, devices, default) = capture_devices(context)?;
    let borrowed: Vec<&str> = names.iter().map(String::as_str).collect();
    let ids = audio_input_ids(&borrowed);
    #[cfg(target_os = "linux")]
    let infos = crate::camera::sysfs::audio_inputs(
        &borrowed,
        &crate::camera::sysfs::sound_cards(std::path::Path::new(crate::camera::sysfs::SYS_ROOT)),
    );
    #[cfg(windows)]
    let infos = names
        .iter()
        .zip(&devices)
        .map(|(name, device)| AudioInputInfo {
            name: name.clone(),
            usb: super::windows_endpoint::input_usb_identity(device, name),
        })
        .collect();
    #[cfg(not(any(target_os = "linux", windows)))]
    let infos = names
        .iter()
        .map(|name| AudioInputInfo {
            name: name.clone(),
            usb: None,
        })
        .collect();
    Ok(Listed {
        ids,
        infos,
        devices,
        default,
    })
}

/// `GET /api/v1/devices/audio`: the special ids, then every input with
/// `camera_microphone` true for the input that belongs to the camera.
pub fn devices_json(camera: Option<&DeviceIdentity>) -> Result<Value, String> {
    let context = Context::new(&[], None).map_err(|error| error.to_string())?;
    let listed = list(&context)?;
    let camera_input = camera
        .and_then(|camera| oosst_core::devices::identity::camera_microphone(camera, &listed.infos));
    let mut devices = vec![
        json!({"id": "auto", "name": "Automatic: camera microphone, else system default"}),
        json!({"id": "default", "name": "System default input"}),
    ];
    for (index, (id, info)) in listed.ids.iter().zip(&listed.infos).enumerate() {
        devices.push(json!({
            "id": id,
            "name": info.name,
            "usb_id": info.usb.as_ref().and_then(DeviceIdentity::usb_id),
            "camera_microphone": camera_input == Some(index),
        }));
    }
    Ok(json!(devices))
}

/// The input that the preference rules choose for `device_id` now
/// (FR-EXT-002, FR-CAP-009), and the inputs of the system. The input is not
/// opened. `Missing` means that the input is not connected.
pub fn choice(
    device_id: &str,
    camera: Option<&DeviceIdentity>,
) -> Result<(MicChoice, Listed), String> {
    let context = Context::new(&[], None).map_err(|error| error.to_string())?;
    let listed = list(&context)?;
    let choice = choose_microphone(
        MicSelection::parse(Some(device_id)),
        &listed.ids,
        &listed.infos,
        camera,
    );
    Ok((choice, listed))
}

/// The loss reason of a missing input (FR-CAP-008, FR-CAP-009). `auto`
/// and `default` are missing only when no input is connected at all.
fn missing_reason(device_id: &str) -> String {
    match MicSelection::parse(Some(device_id)) {
        MicSelection::Input(_) => format!(
            "Microphone lost: the selected input {} is not connected",
            device_id.strip_prefix("mic:").unwrap_or(device_id)
        ),
        MicSelection::Auto | MicSelection::SystemDefault => {
            "Microphone lost: no audio input is connected".to_owned()
        }
    }
}

/// The text of a failed open or start of the native input on the system
/// `os` (FR-CAP-009, A10). An access error names the system setting that
/// blocks the microphone: the privacy settings on Windows
/// (`windows-native-texts`), the `audio` group on Linux (NFR-INST-005).
/// Other errors keep the miniaudio text.
pub fn open_error(error: miniaudio::Error, os: &str) -> String {
    match (error, os) {
        (miniaudio::Error::AccessDenied, "windows") => "Windows blocks access to the microphone. \
            Open Settings > Privacy > Microphone and allow desktop apps to use the microphone."
            .to_owned(),
        (miniaudio::Error::AccessDenied, "linux") => "Linux denies access to the audio input. \
            Add your user to the audio group: the Diagnostics view shows the command."
            .to_owned(),
        _ => error.to_string(),
    }
}

/// Applies the preference and fallback rules to `device_id`. A selected
/// input that is not connected is an error: the station does not use a
/// different microphone in its place (docs/21 Q-AUD-1).
pub fn resolve(
    context: &Context,
    device_id: &str,
    camera: Option<&DeviceIdentity>,
) -> Result<Resolved, String> {
    let listed = list(context)?;
    match choose_microphone(
        MicSelection::parse(Some(device_id)),
        &listed.ids,
        &listed.infos,
        camera,
    ) {
        MicChoice::Input(index, reason) => Ok(Resolved {
            device: Some(listed.devices[index].clone()),
            id: listed.ids[index].clone(),
            name: listed.infos[index].name.clone(),
            reason,
            listed,
        }),
        MicChoice::SystemDefault(reason) => Ok(Resolved {
            device: None,
            id: "default".to_owned(),
            name: "System default input".to_owned(),
            reason,
            listed,
        }),
        MicChoice::Missing => Err(missing_reason(device_id)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        config::AudioConfig,
        run::{AudioRun, MONITOR_IS_DEFAULT},
    };
    use super::*;

    /// The id of an input with the text `name`.
    fn id(name: &str) -> DeviceId {
        // SAFETY: `DeviceId` is `repr(transparent)` over a union of plain
        // values, for which zero is a valid content.
        let mut id: DeviceId = unsafe { std::mem::zeroed() };
        // SAFETY: the union is longer than each name of these tests.
        unsafe {
            std::ptr::copy_nonoverlapping(
                name.as_ptr(),
                std::ptr::from_mut(&mut id).cast::<u8>(),
                name.len(),
            );
        }
        id
    }

    /// FR-CAP-014: the server id of the stream gives the microphone. Without
    /// it, only Windows takes the default input of the list.
    #[test]
    fn fr_cap_014_the_used_input_comes_from_the_server_id() {
        let info = |name: &str| AudioInputInfo {
            name: name.to_owned(),
            usb: None,
        };
        let listed = Listed {
            ids: vec!["mic:Mic".to_owned(), "mic:Mic#2".to_owned()],
            infos: vec![info("Mic"), info("Mic")],
            devices: vec![id("alsa_input.a"), id("alsa_input.ab")],
            default: Some(0),
        };
        let second = json!({"id": "mic:Mic#2", "name": "Mic"});
        assert_eq!(listed.used(Some("alsa_input.ab")), second);
        assert_eq!(listed.used(Some("alsa_input.gone")), Value::Null);
        let default = listed.used(None);
        if cfg!(windows) {
            assert_eq!(default, json!({"id": "mic:Mic", "name": "Mic"}));
        } else {
            assert_eq!(default, Value::Null);
        }
    }

    /// FR-CAP-014: a move of the default stream changes the microphone of
    /// the status and the input id of the next sounds. A selected input
    /// keeps its id.
    #[test]
    fn fr_cap_014_a_moved_default_stream_changes_the_microphone() {
        let listed = Listed {
            ids: vec!["mic:A".to_owned(), "mic:B".to_owned()],
            infos: ["A", "B"]
                .map(|name| AudioInputInfo {
                    name: name.to_owned(),
                    usb: None,
                })
                .to_vec(),
            devices: vec![id("a"), id("b")],
            default: None,
        };
        let run = |reason, input: Value| {
            let run = AudioRun::new(
                AudioConfig::default(),
                std::time::Instant::now(),
                std::sync::Arc::default(),
            );
            *run.input.write().expect("input") = Some(input);
            *run.input_reason.write().expect("reason") = Some(reason);
            run
        };
        let used = |run: &AudioRun, source: Option<&str>| {
            run.observe_source(source.map(str::to_owned));
            run.name_default_input(&listed).expect("a microphone");
            run.input.read().expect("input").as_ref().expect("input")["device"]["id"].clone()
        };
        let default = run(MicReason::SystemDefault, json!({"id": "default"}));
        assert_eq!(used(&default, None), Value::Null);
        let moved_from = |run: &AudioRun| {
            run.input.read().expect("input").as_ref().expect("input")["moved_from"]["name"].clone()
        };
        assert_eq!(used(&default, Some("a")), "mic:A");
        assert_eq!(moved_from(&default), Value::Null);
        assert_eq!(used(&default, Some("b")), "mic:B");
        assert_eq!(moved_from(&default), "A");
        // The stream has no input for a short time during a move.
        assert_eq!(used(&default, None), "mic:B");
        assert_eq!(moved_from(&default), "A");
        assert_eq!(used(&default, Some("a")), "mic:A");
        assert_eq!(moved_from(&default), Value::Null);
        let selected = run(MicReason::Selected, json!({"id": "mic:A"}));
        assert_eq!(used(&selected, Some("b")), Value::Null);
    }

    /// FR-CAP-015: the monitor of the speakers never replaces the microphone,
    /// but the user can select it.
    #[test]
    fn fr_cap_015_a_monitor_is_not_the_default_microphone() {
        let listed = Listed {
            ids: vec!["mic:Monitor of Speaker".to_owned()],
            infos: vec![AudioInputInfo {
                name: "Monitor of Speaker".to_owned(),
                usb: None,
            }],
            devices: vec![id("speaker.monitor")],
            default: None,
        };
        let result = |reason| {
            let run = AudioRun::new(
                AudioConfig::default(),
                std::time::Instant::now(),
                std::sync::Arc::default(),
            );
            *run.input.write().expect("input") = Some(json!({}));
            *run.input_reason.write().expect("reason") = Some(reason);
            run.observe_source(Some("speaker.monitor".to_owned()));
            run.name_default_input(&listed)
        };
        for reason in [MicReason::SystemDefault, MicReason::NoCameraMicrophone] {
            assert_eq!(result(reason), Err(MONITOR_IS_DEFAULT));
        }
        assert_eq!(result(MicReason::Selected), Ok(()));
    }

    /// FR-CAP-009: the ALSA device `null` is not a microphone.
    #[test]
    fn fr_cap_009_the_alsa_null_device_is_not_an_input() {
        assert!(is_alsa_null(&id("null")));
        for name in ["", ":3,0", "hw:CARD=VGA,DEV=0", "nullo", "default"] {
            assert!(!is_alsa_null(&id(name)), "{name}");
        }
    }

    /// FR-CAP-009, A10: a microphone that the system blocks gives the
    /// setting that blocks it, not the miniaudio text "access denied".
    #[test]
    fn fr_cap_009_blocked_microphone_names_the_system_setting() {
        let windows = open_error(miniaudio::Error::AccessDenied, "windows");
        assert!(
            windows.starts_with("Windows blocks access to the microphone."),
            "{windows}"
        );
        assert!(
            windows.contains("Settings > Privacy > Microphone"),
            "{windows}"
        );
        let linux = open_error(miniaudio::Error::AccessDenied, "linux");
        assert!(linux.contains("audio group"), "{linux}");
        // Other errors and other systems keep the miniaudio text.
        assert_eq!(
            open_error(miniaudio::Error::Busy, "windows"),
            miniaudio::Error::Busy.to_string()
        );
        assert_eq!(
            open_error(miniaudio::Error::AccessDenied, "macos"),
            "access denied"
        );
    }

    /// FR-CAP-008, A10: the loss reason names the missing input, or says
    /// that no input is connected (not the miniaudio text "generic").
    #[test]
    fn fr_cap_008_missing_input_reason_names_the_cause() {
        assert_eq!(
            missing_reason("mic:USB Audio"),
            "Microphone lost: the selected input USB Audio is not connected"
        );
        for selection in ["auto", "default"] {
            assert_eq!(
                missing_reason(selection),
                "Microphone lost: no audio input is connected"
            );
        }
    }
}
