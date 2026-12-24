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
}

impl Resolved {
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "name": self.name, "reason": self.reason})
    }
}

struct Listed {
    ids: Vec<String>,
    infos: Vec<AudioInputInfo>,
    devices: Vec<DeviceId>,
}

/// The names and ids of the capture devices. `Context::with_capture_devices`
/// makes a slice from a null pointer when the system has no audio device at
/// all, which is undefined behaviour and aborts a debug build. This function
/// checks the pointer first.
fn capture_devices(context: &Context) -> Result<(Vec<String>, Vec<DeviceId>), String> {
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
        return Ok((Vec::new(), Vec::new()));
    }
    // SAFETY: miniaudio returned `count` initialised device infos at `infos`.
    // They stay valid until the next device list of this context, and this
    // function copies them first. `DeviceIdAndName` is `repr(transparent)`
    // over `ma_device_info`.
    let inputs =
        unsafe { std::slice::from_raw_parts(infos.cast::<DeviceIdAndName>(), count as usize) };
    Ok(inputs
        .iter()
        .filter(|input| !(cfg!(target_os = "linux") && is_alsa_null(input.id())))
        .map(|input| (input.name().to_owned(), input.id().clone()))
        .unzip())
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
    let (names, devices) = capture_devices(context)?;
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
/// (FR-EXT-002, FR-CAP-009). The input is not opened. `Missing` means
/// that the input is not connected.
pub fn choice(device_id: &str, camera: Option<&DeviceIdentity>) -> Result<MicChoice, String> {
    let context = Context::new(&[], None).map_err(|error| error.to_string())?;
    let listed = list(&context)?;
    Ok(choose_microphone(
        MicSelection::parse(Some(device_id)),
        &listed.ids,
        &listed.infos,
        camera,
    ))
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
        }),
        MicChoice::SystemDefault(reason) => Ok(Resolved {
            device: None,
            id: "default".to_owned(),
            name: "System default input".to_owned(),
            reason,
        }),
        MicChoice::Missing => Err(missing_reason(device_id)),
    }
}

#[cfg(test)]
mod tests {
    use super::{is_alsa_null, missing_reason, open_error};

    /// FR-CAP-009: the ALSA device `null` is not a microphone.
    #[test]
    fn fr_cap_009_the_alsa_null_device_is_not_an_input() {
        let id = |name: &str| {
            // SAFETY: `DeviceId` is `repr(transparent)` over a union of
            // plain values, for which zero is a valid content.
            let mut id: miniaudio::DeviceId = unsafe { std::mem::zeroed() };
            // SAFETY: the union is longer than each name of this test.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    name.as_ptr(),
                    std::ptr::from_mut(&mut id).cast::<u8>(),
                    name.len(),
                );
            }
            id
        };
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
