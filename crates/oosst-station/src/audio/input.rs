//! Audio input list and selection (FR-CAP-009, docs/09 §2, docs/21 Q-AUD-1).
//!
//! Input ids are stable: `mic:<name>` (see
//! `oosst_core::devices::identity::audio_input_ids`). Two special ids
//! exist: `auto` (the camera's microphone, else the system default; the
//! default of `audio.device_id`) and `default` (the system default input).
//! The station resolves the id each time it opens the input, so a
//! reconnected microphone is found again by its name.

use miniaudio::{Context, DeviceId};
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

fn list(context: &Context) -> Result<Listed, String> {
    let mut names = Vec::new();
    let mut devices = Vec::new();
    context
        .with_capture_devices(|inputs| {
            for input in inputs {
                names.push(input.name().to_owned());
                devices.push(input.id().clone());
            }
        })
        .map_err(|error| error.to_string())?;
    let borrowed: Vec<&str> = names.iter().map(String::as_str).collect();
    let ids = audio_input_ids(&borrowed);
    #[cfg(target_os = "linux")]
    let infos = crate::camera::sysfs::audio_inputs(
        &borrowed,
        &crate::camera::sysfs::sound_cards(std::path::Path::new(crate::camera::sysfs::SYS_ROOT)),
    );
    #[cfg(not(target_os = "linux"))]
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

/// True when the input of `device_id` is connected (FR-EXT-002): the
/// preference rules find an input or the system default for it. The input
/// is not opened.
pub fn present(device_id: &str, camera: Option<&DeviceIdentity>) -> Result<bool, String> {
    let context = Context::new(&[], None).map_err(|error| error.to_string())?;
    let listed = list(&context)?;
    Ok(!matches!(
        choose_microphone(
            MicSelection::parse(Some(device_id)),
            &listed.ids,
            &listed.infos,
            camera,
        ),
        MicChoice::Missing
    ))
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
        MicChoice::Missing => Err(format!(
            "Microphone lost: the selected input {} is not connected",
            device_id.strip_prefix("mic:").unwrap_or(device_id)
        )),
    }
}
