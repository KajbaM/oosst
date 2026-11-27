//! The camera adapter of platforms without a native adapter yet
//! (docs/21 Q-PLAT-2). Every call fails with a clear message.

use super::{
    CameraCalibration, CameraCircleObservation, CameraControl, CameraDevice, CameraModeSetting,
    CameraSettingsStore,
};
use serde_json::Value;

pub fn enumerate(_settings: &CameraSettingsStore) -> Vec<CameraDevice> {
    Vec::new()
}

pub fn presence(
    _id: &str,
    _settings: &CameraSettingsStore,
) -> Option<oosst_core::devices::identity::DeviceIdentity> {
    None
}

pub fn ensure_session_capture(
    _id: String,
    _settings: std::sync::Arc<CameraSettingsStore>,
) -> Result<(), String> {
    Err("Native camera capture is not implemented for this platform".to_owned())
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

pub fn stream_preview(
    _id: &str,
    _settings: &CameraSettingsStore,
    _frames: tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    _limits: super::preview::PreviewLimits,
) -> Result<(), String> {
    Err("Camera preview is not implemented for this platform yet".to_owned())
}

pub fn detect_target(
    _id: &str,
    _settings: &CameraSettingsStore,
) -> Result<Option<CameraCircleObservation>, String> {
    Err("Camera target detection is not implemented for this platform yet".to_owned())
}

pub fn lock_scale(
    _id: &str,
    _target_id: &str,
    _black_diameter_mm: f64,
    _settings: &CameraSettingsStore,
) -> Result<CameraCalibration, String> {
    Err("Camera calibration is not implemented for this platform yet".to_owned())
}

pub fn set_zero(
    _id: &str,
    _target_id: &str,
    _zero_x_mm: f64,
    _zero_y_mm: f64,
    _settings: &CameraSettingsStore,
) -> Result<CameraCalibration, String> {
    Err("Camera calibration is not implemented for this platform yet".to_owned())
}

pub fn capture_aim(
    _id: &str,
    _target_id: &str,
    _settings: &CameraSettingsStore,
) -> Result<oosst_core::AimPosition, String> {
    Err("Camera aim detection is not implemented for this platform yet".to_owned())
}

pub fn controls(_id: &str, _settings: &CameraSettingsStore) -> Result<Vec<CameraControl>, String> {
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
