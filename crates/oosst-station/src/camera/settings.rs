//! The stored camera settings and the data types of the camera API (docs/17).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct CameraSettings {
    /// Only for the change to the settings document: a station of 0.10.0 or
    /// older kept `trace.outside_hold_ms` here.
    pub trace: oosst_core::trace::TraceSettings,
    pub schema_version: u32,
    pub selected_device_id: Option<String>,
    pub controls: BTreeMap<String, BTreeMap<String, Value>>,
    pub modes: BTreeMap<String, CameraModeSetting>,
    pub calibrations: BTreeMap<String, CameraCalibration>,
    /// USB identity of each selected camera by its id (FR-CAP-001). The
    /// station finds the camera again by this identity when its id is not
    /// found, for example after `/dev/video*` renumbering.
    pub identities: BTreeMap<String, oosst_core::devices::identity::DeviceIdentity>,
    /// The current equipment profile (FR-PRO-002). The New session dialog
    /// will choose it per session (FR-SES-001).
    pub selected_equipment_id: Option<String>,
}

impl CameraSettings {
    /// Removes a stored warning about a disc of more than 250 px: the setup
    /// range has no upper limit any more (NFR-ACC-003).
    pub(super) fn drop_former_size_warnings(&mut self) {
        for calibration in self.calibrations.values_mut() {
            let former = calibration
                .quality_warning
                .as_deref()
                .is_some_and(|text| text.ends_with("60-250 px is recommended"));
            let large = calibration
                .radius_px
                .is_some_and(|r| oosst_core::vision::quality::in_setup_range(2.0 * r));
            if former && large {
                calibration.quality_warning = None;
            }
        }
    }
}

impl Default for CameraSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            trace: oosst_core::trace::TraceSettings::default(),
            selected_device_id: None,
            controls: BTreeMap::new(),
            modes: BTreeMap::new(),
            calibrations: BTreeMap::new(),
            identities: BTreeMap::new(),
            selected_equipment_id: None,
        }
    }
}

/// The camera part of an equipment profile (`equipment_profile.camera_json`,
/// docs/16 §4.1, §4.7; FR-PRO-002, FR-CAP-007): the identity and id of the
/// last camera used, the mode and the control values by control id. The
/// control values apply to the selected camera.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct EquipmentCamera {
    pub device_id: Option<String>,
    pub identity: Option<oosst_core::devices::identity::DeviceIdentity>,
    pub mode: Option<CameraModeSetting>,
    pub controls: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct CameraModeSetting {
    pub fourcc: String,
    pub width: u32,
    pub height: u32,
    pub interval_numerator: u32,
    pub interval_denominator: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CameraCalibration {
    pub target_id: String,
    pub px_per_nominal_mm: f64,
    pub image_width: u32,
    pub image_height: u32,
    pub zero_x_mm: f64,
    pub zero_y_mm: f64,
    #[serde(default)]
    pub quality_warning: Option<String>,
    /// Black-disk radius observed at scale lock, px (R_ref · s); drives the
    /// tracker's expected radius and radius gate. `None` for calibrations
    /// saved before it was recorded: tracking then runs with the radius
    /// unlocked.
    #[serde(default)]
    pub radius_px: Option<f64>,
    /// When the calibration was last saved (scale lock or zero change),
    /// Unix ms; drives the calibration-age warning (docs/13 §3, FR-UI-004).
    /// `None` for calibrations saved before it was recorded.
    #[serde(default)]
    pub saved_unix_ms: Option<u64>,
}

pub struct CameraCircleObservation {
    pub image_width: u32,
    pub image_height: u32,
    pub center_x_px: f64,
    pub center_y_px: f64,
    pub radius_px: f64,
    pub confidence: f64,
}

#[derive(Serialize)]
pub struct CameraDevice {
    pub id: String,
    pub name: String,
    pub path: String,
    pub bus: Option<String>,
    pub driver: Option<String>,
    pub available: bool,
    pub diagnostic: Option<String>,
    /// Name, USB vendor:product, serial number and port (FR-CAP-001).
    pub identity: Option<oosst_core::devices::identity::DeviceIdentity>,
    /// USB link speed, Mbit/s (480 = USB 2.0), when known.
    pub usb_speed_mbps: Option<u32>,
}

#[derive(Serialize)]
pub struct CameraControl {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub minimum: i64,
    pub maximum: i64,
    pub step: u64,
    pub default: i64,
    pub current: Value,
    pub read_only: bool,
    pub inactive: bool,
    pub grabbed: bool,
    /// Why the control cannot be changed now (docs/13 §7.1), for example
    /// "Inactive while Auto Exposure is on".
    pub disabled_reason: Option<String>,
    pub menu: Option<Vec<String>>,
    pub saved_value: Option<Value>,
    pub reapply_error: Option<String>,
}
