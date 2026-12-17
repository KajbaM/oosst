//! Trace/episode, audio and shot-detection settings (appendix A, docs/09).

use super::AutoOr;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "session", "x-apply" = "live"))]
pub struct TraceSettings {
    /// Gap that breaks the trace; `auto` = max(40, 3.5 × frame period) ms.
    #[schemars(extend("x-scope" = "equip"))]
    pub gap_break_ms: AutoOr<10, 500>,
    /// Longest interpolated gap; `auto` = 2.5 × frame period ms.
    #[schemars(extend("x-scope" = "equip"))]
    pub interp_max_ms: AutoOr<0, 200>,
    /// Invisible time that starts a new episode.
    #[schemars(range(min = 200, max = 10000))]
    pub trace_gap_ms: u32,
    #[schemars(range(min = 0, max = 30000))]
    pub trace_min_duration_ms: u32,
    /// Follow-through recorded after a shot.
    #[schemars(range(min = 500, max = 5000))]
    pub post_shot_ms: u32,
    pub store_nonshot: bool,
    /// Continuous time outside the whole target canvas before a held trace
    /// is released and the shot re-arms (FR-LIVE-002, docs/17 §4.2).
    #[schemars(range(min = 100, max = 10000), extend("x-scope" = "app"))]
    pub outside_hold_ms: u32,
}

impl Default for TraceSettings {
    fn default() -> Self {
        Self {
            gap_break_ms: AutoOr::Auto,
            interp_max_ms: AutoOr::Auto,
            trace_gap_ms: 1500,
            trace_min_duration_ms: 2000,
            post_shot_ms: 1500,
            store_nonshot: true,
            outside_hold_ms: 1500,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChannelMode {
    #[default]
    Max,
    Mix,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum SaveSnippets {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "accepted")]
    Accepted,
    #[default]
    #[serde(rename = "accepted+rejected")]
    AcceptedAndRejected,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AudioPreset {
    #[default]
    Standard,
    UltraSensitive,
    LiveCartridge,
    Custom,
}

/// Audio capture and onset detection (docs/09 §3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct AudioSettings {
    /// Input device; `null` prefers the camera's microphone, else the default.
    #[schemars(extend("x-oosst-level" = "basic", "x-apply" = "restart"))]
    pub device_id: Option<String>,
    pub channel_mode: ChannelMode,
    /// High-pass corner frequency in Hz.
    #[schemars(range(min = 0.0, max = 8000.0))]
    pub hp_hz: f64,
    /// Absolute onset threshold in dBFS.
    #[schemars(range(min = -80.0, max = 0.0), extend("x-oosst-level" = "basic"))]
    pub abs_threshold_db: f64,
    #[schemars(range(min = 0.0, max = 60.0))]
    pub snr_margin_db: f64,
    #[schemars(range(min = 0.05, max = 0.9))]
    pub onset_fraction: f64,
    #[schemars(range(min = 0.2, max = 20.0))]
    pub max_rise_ms: f64,
    #[schemars(range(min = 50, max = 5000))]
    pub refractory_ms: u32,
    #[schemars(range(min = 0.0, max = 40.0))]
    pub rel_margin_db: f64,
    #[schemars(range(min = 0.0, max = 1.0))]
    pub fingerprint_min: f64,
    #[schemars(extend("x-scope" = "app"))]
    pub save_snippets: SaveSnippets,
    /// Threshold bundle (docs/09 §5.1a); editing a value switches to `custom`.
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub preset: AudioPreset,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            device_id: None,
            channel_mode: ChannelMode::Max,
            hp_hz: 1000.0,
            abs_threshold_db: -30.0,
            snr_margin_db: 20.0,
            onset_fraction: 0.3,
            max_rise_ms: 3.0,
            refractory_ms: 500,
            rel_margin_db: 12.0,
            fingerprint_min: 0.6,
            save_snippets: SaveSnippets::AcceptedAndRejected,
            preset: AudioPreset::Standard,
        }
    }
}

/// Fire kind of a shot, `live` or `dry` (FR-SHOT-015, docs/09 §5.1b).
/// The term differs from the shot kind (match, sighter, calibration).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FireKind {
    Dry,
    Live,
}

impl FireKind {
    pub const ALL: [FireKind; 2] = [FireKind::Dry, FireKind::Live];

    pub fn as_str(self) -> &'static str {
        match self {
            FireKind::Dry => "dry",
            FireKind::Live => "live",
        }
    }

    /// The other fire kind.
    pub fn other(self) -> Self {
        match self {
            FireKind::Dry => FireKind::Live,
            FireKind::Live => FireKind::Dry,
        }
    }
}

/// Classification stages G1-G7 for one fire mode (docs/09 §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GateSet {
    #[serde(rename = "G1")]
    pub g1: bool,
    #[serde(rename = "G2")]
    pub g2: bool,
    #[serde(rename = "G3")]
    pub g3: bool,
    #[serde(rename = "G4")]
    pub g4: bool,
    #[serde(rename = "G5")]
    pub g5: bool,
    /// Applies only once a fingerprint is trained.
    #[serde(rename = "G6")]
    pub g6: bool,
    #[serde(rename = "G7")]
    pub g7: bool,
}

impl GateSet {
    const fn with_motion_confirmation(g7: bool) -> Self {
        Self {
            g1: true,
            g2: true,
            g3: true,
            g4: true,
            g5: true,
            g6: true,
            g7,
        }
    }
}

/// Per-fire-mode gate switches. G7 defaults: dry off, air off (optional),
/// cartridge on (docs/09 §5 table).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct FireModeGates {
    pub dry: GateSet,
    pub air: GateSet,
    pub cartridge: GateSet,
}

impl Default for FireModeGates {
    fn default() -> Self {
        Self {
            dry: GateSet::with_motion_confirmation(false),
            air: GateSet::with_motion_confirmation(false),
            cartridge: GateSet::with_motion_confirmation(true),
        }
    }
}

/// Deliberate per-fire-mode shot delay in µs (docs/09 §6.1).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "calib"))]
pub struct FireModeDelays {
    #[schemars(range(min = -20000, max = 20000))]
    pub dry: i32,
    #[schemars(range(min = -20000, max = 20000))]
    pub air: i32,
    #[schemars(range(min = -20000, max = 20000))]
    pub cartridge: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct ShotSettings {
    /// G4: valid tracking required before the shot.
    #[schemars(range(min = 0, max = 5000))]
    pub min_tracking_before_ms: u32,
    /// G7 confirmation window after the shot.
    #[schemars(range(min = 10, max = 300))]
    pub confirm_window_ms: u32,
    #[schemars(range(min = 10.0, max = 5000.0))]
    pub confirm_speed_mm_s: f64,
    pub gates: FireModeGates,
    pub delay_us: FireModeDelays,
}

impl Default for ShotSettings {
    fn default() -> Self {
        Self {
            min_tracking_before_ms: 300,
            confirm_window_ms: 60,
            confirm_speed_mm_s: 300.0,
            gates: FireModeGates::default(),
            delay_us: FireModeDelays::default(),
        }
    }
}
