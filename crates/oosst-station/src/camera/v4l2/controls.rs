//! The camera controls of the Linux camera adapter (FR-CAP-005 to
//! FR-CAP-007). The rules that do not need a device are in
//! `camera/controls.rs`.

use super::open_node;
use crate::camera::adapter::reapply_on_open;
use crate::camera::controls::{
    describe, is_control_class, reapply_error, reapply_order, validate, ControlInput, ControlKind,
    ControlSpec,
};
use crate::camera::{CameraControl, CameraSettingsStore};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use v4l::{
    control::{Control, Value as ControlValue},
    prelude::*,
    v4l2, v4l_sys,
};

const NEXT_CTRL: u32 = 0x8000_0000;
const NEXT_COMPOUND: u32 = 0x4000_0000;

/// Writes the stored control values in the defined order when
/// `camera.reapply_on_open` is true (FR-CAP-007). Gives the errors by
/// control id.
pub(super) fn reapply(
    device: &Device,
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<BTreeMap<String, String>, String> {
    let mut reapply_errors = BTreeMap::new();
    let saved_controls = settings.saved_controls(id);
    if saved_controls.is_empty() || !reapply_on_open(settings) {
        return Ok(reapply_errors);
    }
    let specs = raw_controls(device)?;
    let order = reapply_order(&specs, &saved_controls);
    for (control_id, saved_value) in order {
        // Each write can change the flags of other controls (an auto mode
        // makes its manual value active), so read the descriptions again.
        let result = raw_controls(device)
            .and_then(|controls| {
                controls
                    .into_iter()
                    .find(|control| control.id.to_string() == *control_id)
                    .ok_or_else(|| "Saved camera control no longer exists".to_owned())
            })
            .and_then(|control| apply_control(device, &control, saved_value));
        if let Some(error) = reapply_error(saved_value, result) {
            reapply_errors.insert(control_id.clone(), error);
        }
    }
    Ok(reapply_errors)
}

/// The controls of the camera (FR-CAP-005). With `write`, the stored values
/// are applied again first; without it, the read does not change the camera.
pub fn controls(
    id: &str,
    settings: &CameraSettingsStore,
    write: bool,
) -> Result<Vec<CameraControl>, String> {
    let (device, _) = open_node(id, settings)?;
    let saved_controls = settings.saved_controls(id);
    if write {
        settings.set_reapply_errors(id, reapply(&device, id, settings)?);
    }
    let mut reapply_errors = settings.reapply_errors(id);
    let specs = raw_controls(&device)?;
    Ok(specs
        .iter()
        .map(|spec| {
            let current = if spec.kind.has_value() {
                device
                    .control(spec.id)
                    .map(|control| control_value_json(control.value))
                    .unwrap_or(Value::Null)
            } else {
                Value::Null
            };
            let key = spec.id.to_string();
            describe(
                spec,
                &specs,
                current,
                saved_controls.get(&key).cloned(),
                reapply_errors.remove(&key),
            )
        })
        .collect())
}

pub fn set_control(
    id: &str,
    control_id: &str,
    value: &Value,
    settings: &CameraSettingsStore,
) -> Result<Value, String> {
    let control_id_key = control_id.to_owned();
    let control_id = control_id
        .parse::<u32>()
        .map_err(|_| "Invalid control identifier".to_owned())?;
    let (device, _) = open_node(id, settings)?;
    let description = raw_controls(&device)?
        .into_iter()
        .find(|description| description.id == control_id)
        .ok_or_else(|| "Control is not supported by this camera".to_owned())?;
    let read_back = apply_control(&device, &description, value)?;
    // A button has no value to store or re-apply.
    if description.kind.has_value() {
        settings.save_control(id, &control_id_key, read_back.clone())?;
    }
    Ok(read_back)
}

/// Writes one control and reads it back (FR-CAP-006).
fn apply_control(
    device: &Device,
    description: &ControlSpec,
    value: &Value,
) -> Result<Value, String> {
    let requested_value = match validate(description, value)? {
        ControlInput::Integer(number) => ControlValue::Integer(number),
        ControlInput::Boolean(state) => ControlValue::Boolean(state),
        ControlInput::Press => ControlValue::None,
    };
    device
        .set_control(Control {
            id: description.id,
            value: requested_value,
        })
        .map_err(|error| error.to_string())?;
    if !description.kind.has_value() {
        return Ok(Value::Null);
    }
    device
        .control(description.id)
        .map(|control| control_value_json(control.value))
        .map_err(|error| error.to_string())
}

fn raw_controls(device: &Device) -> Result<Vec<ControlSpec>, String> {
    // The ioctl fills this ABI struct; its result is checked before reading its fields.
    let mut query: v4l_sys::v4l2_query_ext_ctrl = unsafe { std::mem::zeroed() };
    let mut controls = Vec::new();
    loop {
        query.id |= NEXT_CTRL | NEXT_COMPOUND;
        let result = unsafe {
            v4l2::ioctl(
                device.handle().fd(),
                v4l2::vidioc::VIDIOC_QUERY_EXT_CTRL,
                &mut query as *mut _ as *mut std::ffi::c_void,
            )
        };
        match result {
            Ok(()) if is_control_class(query.type_) => {}
            Ok(()) => {
                let name = query
                    .name
                    .iter()
                    .take_while(|byte| **byte != 0)
                    // `c_char` is `i8` on x86-64 and `u8` on aarch64; the
                    // byte keeps its bits on both (NFR-PORT-006).
                    .map(|byte| byte.to_ne_bytes()[0])
                    .collect::<Vec<_>>();
                let menu = if query.type_ == 3 || query.type_ == 9 {
                    Some(menu_items(
                        device,
                        query.id,
                        query.minimum,
                        query.maximum,
                        query.type_,
                    ))
                } else {
                    None
                };
                controls.push(ControlSpec {
                    id: query.id,
                    kind: ControlKind::from_v4l2(query.type_),
                    name: String::from_utf8_lossy(&name).into_owned(),
                    minimum: query.minimum,
                    maximum: query.maximum,
                    step: query.step,
                    default: query.default_value,
                    flags: query.flags,
                    menu,
                });
            }
            Err(error) if error.raw_os_error() == Some(libc::EINVAL) => break,
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(controls)
}

fn menu_items(
    device: &Device,
    control_id: u32,
    minimum: i64,
    maximum: i64,
    kind: u32,
) -> Vec<String> {
    (minimum..=maximum)
        .filter_map(|index| {
            let mut item: v4l_sys::v4l2_querymenu = unsafe { std::mem::zeroed() };
            item.id = control_id;
            item.index = u32::try_from(index).ok()?;
            // The ioctl fills this ABI struct; its result is checked before reading its fields.
            let result = unsafe {
                v4l2::ioctl(
                    device.handle().fd(),
                    v4l2::vidioc::VIDIOC_QUERYMENU,
                    &mut item as *mut _ as *mut std::ffi::c_void,
                )
            };
            if result.is_err() {
                return None;
            }
            if kind == 9 {
                // Integer-menu controls return the menu value in this union field.
                let value = unsafe { item.__bindgen_anon_1.value };
                Some(format!("{index}: {value}"))
            } else {
                // Menu controls return the label in this union field.
                let name = unsafe { item.__bindgen_anon_1.name };
                let label = name
                    .iter()
                    .take_while(|byte| **byte != 0)
                    .copied()
                    .collect::<Vec<_>>();
                Some(format!("{index}: {}", String::from_utf8_lossy(&label)))
            }
        })
        .collect()
}

fn control_value_json(value: ControlValue) -> Value {
    match value {
        ControlValue::Boolean(value) => json!(value),
        ControlValue::Integer(value) => json!(value),
        ControlValue::String(value) => json!(value),
        ControlValue::None => Value::Null,
        ControlValue::CompoundU8(value) => json!(value),
        ControlValue::CompoundU16(value) => json!(value),
        ControlValue::CompoundU32(value) => json!(value),
        ControlValue::CompoundPtr(value) => json!(value),
    }
}
