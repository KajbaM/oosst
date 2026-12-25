//! The camera adapter of platforms without a native adapter yet
//! (docs/21 Q-PLAT-2). Every device call fails with a clear message. The
//! camera pipeline and the simulator camera work on every platform.

use super::{CameraControl, CameraDevice, CameraModeSetting, CameraSettingsStore, FrameSource};
use serde_json::Value;

pub fn enumerate(_settings: &CameraSettingsStore) -> Result<Vec<CameraDevice>, String> {
    Err("Camera enumeration is not implemented for this platform yet".to_owned())
}

pub fn presence(
    _id: &str,
    _settings: &CameraSettingsStore,
) -> Option<oosst_core::devices::identity::DeviceIdentity> {
    None
}

pub fn modes(_id: &str, _settings: &CameraSettingsStore) -> Result<Value, String> {
    Err("Camera enumeration is not implemented for this platform yet".to_owned())
}

pub fn set_mode(
    _id: &str,
    _mode: &CameraModeSetting,
    _settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    Err("Camera mode selection is not implemented for this platform yet".to_owned())
}

pub fn preview_frame(_id: &str, _settings: &CameraSettingsStore) -> Result<Vec<u8>, String> {
    Err("Camera preview is not implemented for this platform yet".to_owned())
}

pub(super) fn open_source(
    _id: &str,
    _settings: &CameraSettingsStore,
) -> Result<Box<dyn FrameSource>, String> {
    Err("Native camera capture is not implemented for this platform".to_owned())
}

pub fn controls(
    _id: &str,
    _settings: &CameraSettingsStore,
    _write: bool,
) -> Result<Vec<CameraControl>, String> {
    Err("Camera controls are not implemented for this platform yet".to_owned())
}

pub fn set_control(
    _id: &str,
    _control_id: &str,
    _value: &Value,
    _settings: &CameraSettingsStore,
) -> Result<Value, String> {
    Err("Camera controls are not implemented for this platform yet".to_owned())
}
