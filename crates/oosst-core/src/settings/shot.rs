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
    /// A shooting window with this time or less for each shot is a
    /// rapid-fire window: its shots need no target exit between them
    /// (FR-TRK-006). 0 = each shot needs a target exit.
    #[schemars(range(min = 0, max = 60))]
    pub rapid_fire_shot_s: u32,
    /// Takes the position of a live shot from the aim before the shot when
    /// the next frame shows a sudden movement (FR-SHOT-016). Off by default:
    /// a camera cannot tell recoil from a trigger jerk.
    pub recoil_correction: bool,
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
            rapid_fire_shot_s: 10,
            recoil_correction: false,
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
    /// Refractory time after a shot (G3). A basic setting since the change
    /// `simple-shot-trigger` (FR-SET-003, design decision 1).
    #[schemars(range(min = 50, max = 5000), extend("x-oosst-level" = "basic"))]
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
    // `Live` comes first: the schema order gives the option order in the
    // UI, and `live` is the default label of untaught shots.
    Live,
    Dry,
}

impl FireKind {
    pub const ALL: [FireKind; 2] = [FireKind::Live, FireKind::Dry];

    pub fn as_str(self) -> &'static str {
        match self {
            FireKind::Live => "live",
            FireKind::Dry => "dry",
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

/// Classification stages G1-G7 (FR-SHOT-004, docs/09 §5). One gate set
/// applies to all shots. The decision, the `sound` message and the stored
/// sound events keep the codes G1 to G7 (`audio::GateDecision::NAMES`).
/// The schema gives the code of each key in `x-oosst-gate`, so the UI
/// reads the stage order from the schema (A3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct GateSet {
    /// G1: accept a sound only during a running session.
    #[schemars(extend("x-oosst-gate" = "G1"))]
    pub session: bool,
    /// G2: the sound is loud and sharp.
    #[schemars(extend("x-oosst-gate" = "G2"))]
    pub level: bool,
    /// G3: wait the refractory time after a shot.
    #[schemars(extend("x-oosst-gate" = "G3"))]
    pub refractory: bool,
    /// G4: the gun aims at the target.
    #[schemars(extend("x-oosst-gate" = "G4"))]
    pub aiming: bool,
    /// G5: the sound is not much quieter than the recent shots.
    #[schemars(extend("x-oosst-gate" = "G5"))]
    pub relative_level: bool,
    /// G6: the sound is like a taught shot. Applies only with a fingerprint.
    #[schemars(extend("x-oosst-gate" = "G6"))]
    pub fingerprint: bool,
    /// G7: the target moves after the shot (recoil). Checks only a live
    /// candidate with the fire mode `cartridge`.
    #[schemars(extend("x-oosst-gate" = "G7"))]
    pub recoil: bool,
}

/// Defaults decided by the project owner on 2026-12-16 (docs/21
/// Q-SHOT-8): G1 to G5 and G7 on, G6 off.
impl Default for GateSet {
    fn default() -> Self {
        Self {
            session: true,
            level: true,
            refractory: true,
            aiming: true,
            relative_level: true,
            fingerprint: false,
            recoil: true,
        }
    }
}

/// Deliberate shot delay of each fire kind in µs (docs/09 §6.1).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "calib"))]
pub struct FireKindDelays {
    #[schemars(range(min = -20000, max = 20000))]
    pub dry: i32,
    #[schemars(range(min = -20000, max = 20000))]
    pub live: i32,
}

impl FireKindDelays {
    /// The delay of `kind`, µs.
    pub fn get(&self, kind: FireKind) -> i32 {
        match kind {
            FireKind::Dry => self.dry,
            FireKind::Live => self.live,
        }
    }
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
    pub gates: GateSet,
    pub delay_us: FireKindDelays,
    /// Fire kind of a shot before the user teaches a fingerprint
    /// (FR-SHOT-015, decided 2026-12-16).
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub untaught_fire_kind: FireKind,
}

impl Default for ShotSettings {
    fn default() -> Self {
        Self {
            min_tracking_before_ms: 300,
            confirm_window_ms: 60,
            confirm_speed_mm_s: 300.0,
            gates: GateSet::default(),
            delay_us: FireKindDelays::default(),
            untaught_fire_kind: FireKind::Live,
        }
    }
}
