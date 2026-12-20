//! Station, network, camera, orientation, calibration and lens settings
//! (appendix A, first three tables).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "app", "x-apply" = "restart"))]
pub struct StationSettings {
    /// Listen port; when the default is busy the station tries 8081-8089.
    #[schemars(range(min = 1024, max = 65535))]
    pub port: u16,
    /// Open the default browser when the station starts.
    pub open_browser: bool,
    #[schemars(extend("x-apply" = "live"))]
    pub log_level: LogLevel,
    /// Library directory; `null` uses the OS default (docs/16 §2).
    pub data_dir: Option<String>,
    /// Keep data next to the executable.
    pub portable: bool,
    /// Lane label; `null` uses the host name.
    #[schemars(extend("x-oosst-level" = "basic", "x-apply" = "live"))]
    pub lane_name: Option<String>,
    #[schemars(range(min = 1, max = 999), extend("x-oosst-level" = "basic", "x-apply" = "live"))]
    pub lane_number: u16,
}

impl Default for StationSettings {
    fn default() -> Self {
        Self {
            port: 8080,
            open_browser: true,
            log_level: LogLevel::Info,
            data_dir: None,
            portable: false,
            lane_name: None,
            lane_number: 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "app", "x-apply" = "restart"))]
pub struct NetworkSettings {
    /// Bind 0.0.0.0 and enable pairing (docs/17 §2).
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub lan_enabled: bool,
    /// Announce over mDNS while LAN access is enabled.
    pub mdns: bool,
    #[schemars(range(min = 60, max = 1800), extend("x-apply" = "live"))]
    pub pairing_ttl_s: u32,
    /// Host of the QR codes: an IPv4 address or a LAN host name, without
    /// the port. `null` uses the first LAN address of the rank order
    /// (FR-SET-008, docs/17 §4.8).
    #[schemars(extend("x-apply" = "live", "x-format" = "lan-host"))]
    pub qr_host: Option<String>,
    #[schemars(range(min = 1, max = 64), extend("x-apply" = "live"))]
    pub client_queue_max_mb: u32,
    /// Per-channel replay buffer for reconnecting clients (A6).
    #[schemars(range(min = 30, max = 600))]
    pub aim_replay_buffer_s: u32,
    /// Minutes after the start of a `--headless` station in which one LAN
    /// client can claim the role `owner`, while no owner client exists.
    /// 0 turns the claim off (FR-NET-003, docs/17 §2).
    #[schemars(range(min = 0, max = 120))]
    pub owner_claim_minutes: u32,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            lan_enabled: false,
            mdns: true,
            pairing_ttl_s: 300,
            qr_host: None,
            client_queue_max_mb: 4,
            aim_replay_buffer_s: 120,
            owner_claim_minutes: 30,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "restart"))]
pub struct CameraSettings {
    /// Stable device id; `null` selects the first camera.
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub device_id: Option<String>,
    /// Pixel format (FourCC); `null` picks the best for fps (GREY > MJPEG > YUYV).
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub format: Option<String>,
    #[schemars(range(min = 1, max = 16384), extend("x-oosst-level" = "basic"))]
    pub width: u32,
    #[schemars(range(min = 1, max = 16384), extend("x-oosst-level" = "basic"))]
    pub height: u32,
    /// Frame rate; `null` uses the highest available at the resolution.
    #[schemars(extend("x-oosst-level" = "basic", "exclusiveMinimum" = 0))]
    pub fps: Option<f64>,
    #[schemars(range(min = 2, max = 8))]
    pub buffer_count: u32,
    /// Driver control values by control name (enumerated per device).
    #[schemars(extend("x-apply" = "live"))]
    pub controls: BTreeMap<String, i64>,
    /// Re-apply `controls` whenever the device is (re)opened.
    #[schemars(extend("x-apply" = "live"))]
    pub reapply_on_open: bool,
    /// Significant bits of a Y16 sample; `y8 = y16 >> (bits − 8)`
    /// (FR-CAP-004, docs/08 §2).
    #[schemars(range(min = 8, max = 16), extend("x-apply" = "live"))]
    pub y16_bits: u8,
}

impl Default for CameraSettings {
    fn default() -> Self {
        Self {
            device_id: None,
            format: None,
            width: 640,
            height: 480,
            fps: None,
            buffer_count: 4,
            controls: BTreeMap::new(),
            reapply_on_open: true,
            y16_bits: crate::vision::luma::Y16_DEFAULT_BITS,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "calib", "x-apply" = "live"))]
pub struct OrientationSettings {
    /// Clockwise image rotation in degrees (docs/10 §3).
    #[schemars(extend("x-oosst-level" = "basic", "enum" = [0, 90, 180, 270]))]
    pub rotate: u16,
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub mirror_h: bool,
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub mirror_v: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScaleMode {
    Locked,
    /// Before the calibration wizard has locked a scale.
    #[default]
    Auto,
    Manual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationScope {
    #[default]
    FromNow,
    Series,
    Session,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct HoleDetectionSettings {
    /// Live-fire hole detection auto-calibration (M10). Off by default.
    pub enabled: bool,
    #[schemars(range(min = 0.1, max = 1.0))]
    pub lambda: f64,
    #[schemars(range(min = 1, max = 10))]
    pub k: u32,
}

impl Default for HoleDetectionSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            lambda: 0.5,
            k: 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "calib", "x-apply" = "live"))]
pub struct CalibrationSettings {
    /// `locked` after the calibration wizard; `auto` before.
    pub scale_mode: ScaleMode,
    #[schemars(extend("x-oosst-level" = "basic", "exclusiveMinimum" = 0))]
    pub scale_locked_px_per_mm: Option<f64>,
    #[schemars(range(min = 0.005, max = 0.5))]
    pub scale_ema_alpha: f64,
    #[schemars(range(min = -45.0, max = 45.0), extend("x-oosst-level" = "basic"))]
    pub roll_deg: f64,
    /// Zero offset Z in nominal mm (docs/10 §4).
    #[schemars(inner(range(min = -500.0, max = 500.0)), extend("x-oosst-level" = "basic"))]
    pub zero_mm: [f64; 2],
    /// Reference pixel (u0, v0); `null` uses the image centre.
    pub reference_px: Option<[f64; 2]>,
    #[schemars(extend("x-scope" = "client", "enum" = [0.1, 0.25, 0.5, 1.0, 2.0]))]
    pub nudge_step_mm: f64,
    #[schemars(extend("x-scope" = "app"))]
    pub default_scope: CalibrationScope,
    #[schemars(range(min = 3, max = 20), extend("x-scope" = "app"))]
    pub mpi_shots: u32,
    pub hole_detection: HoleDetectionSettings,
}

impl Default for CalibrationSettings {
    fn default() -> Self {
        Self {
            scale_mode: ScaleMode::Auto,
            scale_locked_px_per_mm: None,
            scale_ema_alpha: 0.05,
            roll_deg: 0.0,
            zero_mm: [0.0, 0.0],
            reference_px: None,
            nudge_step_mm: 0.5,
            default_scope: CalibrationScope::FromNow,
            mpi_shots: 5,
            hole_detection: HoleDetectionSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct LensSettings {
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub focal_mm: Option<f64>,
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub pixel_pitch_mm: Option<f64>,
}
