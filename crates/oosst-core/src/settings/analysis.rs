//! Metrics, analysis, session, live, display, preview, UI and storage
//! settings (appendix A, docs/11, docs/12, docs/13).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AimingZone {
    #[default]
    Card,
    ScoringArea,
    BlackX2,
    Episode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TenACenter {
    #[default]
    MpiSession,
    MpiSeries,
    MpiCausal,
    Aap,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DaMode {
    #[default]
    CenterToShot,
    AapToShot,
    MpiToShot,
}

/// Weights of the experimental release-quality score (docs/11 §3.2):
/// `100 − min(v_cap, v·v_w) − min(a_cap, a·|a_w|) − min(aapdev_cap,
/// aapdev·aapdev_w) + inward·inward_w − min(mr_cap, mr·mr_w)`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ReleaseQualityWeights {
    pub v: f64,
    pub v_cap: f64,
    pub a: f64,
    pub a_cap: f64,
    pub aapdev: f64,
    pub aapdev_cap: f64,
    pub inward: f64,
    pub mr: f64,
    pub mr_cap: f64,
}

impl Default for ReleaseQualityWeights {
    fn default() -> Self {
        Self {
            v: 6.0,
            v_cap: 30.0,
            a: 0.2,
            a_cap: 20.0,
            aapdev: 4.0,
            aapdev_cap: 20.0,
            inward: 5.0,
            mr: 3.0,
            mr_cap: 15.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "session", "x-apply" = "live"))]
pub struct MetricsSettings {
    /// Control window C before the shot (docs/11 §2).
    #[schemars(range(min = 200, max = 5000))]
    pub control_time_ms: u32,
    #[schemars(range(min = 50, max = 1000))]
    pub s2_window_ms: u32,
    pub aiming_zone: AimingZone,
    pub ten_a_center: TenACenter,
    pub da_mode: DaMode,
    #[schemars(range(min = 0, max = 100))]
    pub speed_smoothing_ms: u32,
    #[schemars(range(min = 100, max = 1500))]
    pub followthrough_ms: u32,
    #[schemars(extend("x-scope" = "app", "x-leaf" = true))]
    pub release_quality_weights: ReleaseQualityWeights,
}

impl Default for MetricsSettings {
    fn default() -> Self {
        Self {
            control_time_ms: 1000,
            s2_window_ms: 250,
            aiming_zone: AimingZone::Card,
            ten_a_center: TenACenter::MpiSession,
            da_mode: DaMode::CenterToShot,
            speed_smoothing_ms: 20,
            followthrough_ms: 500,
            release_quality_weights: ReleaseQualityWeights::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ProbabilitySettings {
    #[schemars(range(min = 0.0, max = 20.0))]
    pub sigma_ammo_mm: f64,
    #[schemars(range(min = 1000, max = 100000))]
    pub samples: u32,
}

impl Default for ProbabilitySettings {
    fn default() -> Self {
        Self {
            sigma_ammo_mm: 0.0,
            samples: 10_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "client", "x-apply" = "live"))]
pub struct AnalysisSettings {
    pub probability: ProbabilitySettings,
    #[schemars(range(min = 2, max = 20))]
    pub moving_average_window: u32,
    #[schemars(range(min = 0.5, max = 10.0))]
    pub aiming_time_bucket_s: f64,
    #[schemars(range(min = 3, max = 20))]
    pub min_n_correlation: u32,
}

impl Default for AnalysisSettings {
    fn default() -> Self {
        Self {
            probability: ProbabilitySettings::default(),
            moving_average_window: 5,
            aiming_time_bucket_s: 2.0,
            min_n_correlation: 5,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutOfWindowPolicy {
    #[default]
    Flag,
    Zero,
    Reject,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "session", "x-apply" = "live"))]
pub struct SessionSettings {
    #[schemars(extend("x-oosst-level" = "basic", "x-scope" = "app"))]
    pub default_preset: String,
    /// A session that starts with a free phase starts with the sighter
    /// toggle on (FR-SES-005, docs/12 §4).
    #[schemars(extend("x-oosst-level" = "basic", "x-scope" = "app"))]
    pub start_with_sighters: bool,
    pub pause_stops_timer: bool,
    #[schemars(range(min = 0, max = 60), extend("x-scope" = "app"))]
    pub discard_undo_s: u32,
    /// `null` uses the preset's policy.
    pub out_of_window_policy: Option<OutOfWindowPolicy>,
    /// Tracking without accepting shots (FR-PAR-008).
    pub preview_mode: bool,
}

impl Default for SessionSettings {
    fn default() -> Self {
        Self {
            default_preset: "free_training".into(),
            start_with_sighters: true,
            pause_stops_timer: true,
            discard_undo_s: 10,
            out_of_window_policy: None,
            preview_mode: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AutoReplaySettings {
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub enabled: bool,
    #[schemars(range(min = 0, max = 10000))]
    pub pause_ms: u32,
    #[schemars(range(min = 10, max = 400))]
    pub speed_pct: u32,
}

impl Default for AutoReplaySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            pause_ms: 1000,
            speed_pct: 100,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "client", "x-apply" = "live"))]
pub struct LiveSettings {
    pub auto_replay: AutoReplaySettings,
    /// Replay loop window around the shot (FR-REP-002, docs/13 §6.1).
    pub replay_loop: ReplayLoopSettings,
}

/// Replay loop window relative to the shot: from `before_ms` before to
/// `after_ms` after (docs/13 §6.1, default −3 s … +1.5 s).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ReplayLoopSettings {
    #[schemars(range(min = 100, max = 30000))]
    pub before_ms: u32,
    #[schemars(range(min = 0, max = 10000))]
    pub after_ms: u32,
}

impl Default for ReplayLoopSettings {
    fn default() -> Self {
        Self {
            before_ms: 3000,
            after_ms: 1500,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScoreMode {
    #[default]
    Decimal,
    Integer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    #[default]
    Time,
    Speed,
    ScoreZone,
    GroupDistance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Palette {
    #[default]
    Default,
    CvdSafe,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TraceColorPreset {
    #[default]
    OosstDefault,
    Custom,
}

impl TraceColorPreset {
    /// True for a stored value of the removed `classic` preset: `classic`,
    /// or a legacy value that ends in `_classic` (it named a commercial
    /// trainer, NFR-MAIN-007). Such a value loads as `oosst_default`
    /// (FR-PAR-002, docs/21 Q-UX-2).
    pub fn is_removed_classic(value: &str) -> bool {
        value == "classic" || value.ends_with("_classic")
    }
}

/// Reads `oosst_default` and `custom`. A stored value of the removed
/// `classic` preset reads as `oosst_default`, so stored settings keep
/// working (A12, FR-PAR-002). The station logs this migration (A10).
impl<'de> Deserialize<'de> for TraceColorPreset {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        const VARIANTS: &[&str] = &["oosst_default", "custom"];
        let value = String::deserialize(deserializer)?;
        match value.as_str() {
            "oosst_default" => Ok(Self::OosstDefault),
            "custom" => Ok(Self::Custom),
            removed if Self::is_removed_classic(removed) => Ok(Self::OosstDefault),
            other => Err(serde::de::Error::unknown_variant(other, VARIANTS)),
        }
    }
}

/// One interval of the colour-interval model (docs/13 §10.2), relative to
/// the shot. Later intervals win where they overlap.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ColorInterval {
    #[schemars(range(min = -10000, max = 10000))]
    pub begin_ms: i32,
    #[schemars(range(min = -10000, max = 10000))]
    pub end_ms: i32,
    #[schemars(extend("x-format" = "color-hex"))]
    pub color: String,
}

/// Custom time-mode colours, used when the preset is `custom`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TraceColors {
    #[schemars(extend("x-format" = "color-hex"))]
    pub before: String,
    #[schemars(extend("x-format" = "color-hex"))]
    pub after: String,
    #[schemars(length(max = 16))]
    pub intervals: Vec<ColorInterval>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShotMarker {
    #[default]
    TrueCalibre,
    FixedPx,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
// Plain comments, not doc comments: the schema stays a plain string enum.
pub enum ShowShots {
    None,
    // The shots of one series.
    #[default]
    Series,
    // All shots of the session. The old view-setting value `all` reads as
    // `session`.
    #[serde(alias = "all")]
    Session,
    // Only the newest shot.
    Last,
    // Only the selected shot.
    Selected,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum GroupOverlay {
    #[default]
    Mpi,
    EnclosingCircle,
    ExtremeSpread,
    R50,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DisplayScope {
    #[default]
    Series,
    Session,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ZoomMode {
    FitCard,
    FitScoring,
    #[default]
    FitBlack,
    #[serde(rename = "fit_9")]
    Fit9,
    Auto,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Smoothing {
    #[default]
    Off,
    OneEuro,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShowInterpolated {
    Hidden,
    #[default]
    Dashed,
    Solid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Signals {
    #[default]
    Play,
    Visual,
    Mute,
}

/// Per-browser view settings (docs/13 §1), stored under `oosst.v1.view.*`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "client", "x-apply" = "live"))]
pub struct DisplaySettings {
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub theme: Theme,
    #[schemars(extend("x-oosst-level" = "basic", "enum" = ["en"]))]
    pub language: String,
    /// `null` follows the session's totals mode.
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub score_mode: Option<ScoreMode>,
    pub color_mode: ColorMode,
    pub palette: Palette,
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub trace_color_preset: TraceColorPreset,
    /// Custom colours; `null` uses the preset.
    #[schemars(extend("x-leaf" = true))]
    pub trace_colors: Option<TraceColors>,
    /// Highlight the newest part of the live trace; 0 = off.
    #[schemars(range(min = 0, max = 500))]
    pub trace_heading_ms: u32,
    #[schemars(range(min = 1.0, max = 30.0))]
    pub speed_max_rings_per_s: f64,
    #[schemars(range(min = 1.0, max = 6.0))]
    pub trace_line_width_px: f64,
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub shot_marker: ShotMarker,
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub show_shots: ShowShots,
    pub group_overlay: BTreeSet<GroupOverlay>,
    pub scope: DisplayScope,
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub zoom: ZoomMode,
    /// Animate the change between two zoom levels (FR-PAR-003 "smooth zoom").
    /// The browser setting "reduced motion" stops the animation.
    pub smooth_zoom: bool,
    pub ghost_previous: bool,
    pub smoothing: Smoothing,
    pub spike_delay: bool,
    pub show_interpolated: ShowInterpolated,
    pub on_target_glow: bool,
    pub distance_mode: bool,
    /// `null`: `play` on the shooter display, `visual` elsewhere.
    pub signals: Option<Signals>,
    /// Colour of the target paper on the canvas (`#rrggbb`).
    #[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))]
    pub paper_color: String,
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub show_rings: bool,
    /// The dashed ring of the inner ten (FR-LIVE-001).
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub show_inner_ten: bool,
    /// The score of each ring, where it has space (FR-LIVE-001).
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub show_ring_numbers: bool,
    /// Score labels next to the shot markers.
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub show_scores: bool,
    /// Linear colour change of 100 ms around each time-colour boundary.
    pub fade_colors: bool,
    /// `auto`: the speed colours span the fastest movement of the trace;
    /// `fixed`: 0 to `speed_max_rings_per_s`.
    pub speed_scale: SpeedScale,
    /// Longest drawn trace history in seconds; 0 = unlimited.
    #[schemars(range(min = 0.0, max = 120.0), extend("x-oosst-level" = "basic"))]
    pub max_trace_s: f64,
    /// The live average aiming point of the control window.
    pub show_aap: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpeedScale {
    #[default]
    Auto,
    Fixed,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            language: "en".into(),
            score_mode: None,
            color_mode: ColorMode::Time,
            palette: Palette::Default,
            trace_color_preset: TraceColorPreset::OosstDefault,
            trace_colors: None,
            trace_heading_ms: 0,
            speed_max_rings_per_s: 6.0,
            trace_line_width_px: 2.0,
            shot_marker: ShotMarker::TrueCalibre,
            show_shots: ShowShots::Series,
            group_overlay: [GroupOverlay::Mpi, GroupOverlay::EnclosingCircle].into(),
            scope: DisplayScope::Series,
            zoom: ZoomMode::FitBlack,
            smooth_zoom: true,
            ghost_previous: true,
            smoothing: Smoothing::Off,
            spike_delay: true,
            show_interpolated: ShowInterpolated::Dashed,
            on_target_glow: true,
            distance_mode: false,
            signals: None,
            paper_color: "#edece5".into(),
            show_rings: true,
            show_inner_ten: true,
            show_ring_numbers: true,
            show_scores: false,
            fade_colors: false,
            speed_scale: SpeedScale::Auto,
            max_trace_s: 0.0,
            show_aap: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "client", "x-apply" = "live"))]
pub struct PreviewSettings {
    #[schemars(range(min = 1, max = 60))]
    pub max_fps: u32,
    #[schemars(range(min = 160, max = 1920))]
    pub max_width: u32,
    #[schemars(range(min = 30, max = 95), extend("x-scope" = "app"))]
    pub jpeg_quality: u32,
}

impl Default for PreviewSettings {
    fn default() -> Self {
        Self {
            max_fps: 25,
            max_width: 640,
            jpeg_quality: 70,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct FooterSettings {
    #[schemars(range(min = 50, max = 100))]
    pub fps_warn_pct: u32,
    #[schemars(range(min = 10, max = 500))]
    pub latency_warn_ms: u32,
    #[schemars(range(min = 50.0, max = 100.0))]
    pub tracking_warn_pct: f64,
    #[schemars(range(min = 10, max = 100))]
    pub cpu_warn_pct: u32,
    /// Calibration age (days) after which the UI warns (docs/13 §3).
    #[schemars(range(min = 1, max = 365))]
    pub calibration_age_warn_days: u32,
    /// Light modulation (percent of the mean brightness) at which the
    /// station warns about flicker (FR-PAR-011, docs/06 §5.3).
    #[schemars(range(min = 0.5, max = 20.0))]
    pub flicker_warn_pct: f64,
}

impl Default for FooterSettings {
    fn default() -> Self {
        Self {
            fps_warn_pct: 95,
            latency_warn_ms: 60,
            tracking_warn_pct: 98.0,
            cpu_warn_pct: 80,
            calibration_age_warn_days: 14,
            flicker_warn_pct: 2.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "app", "x-apply" = "live"))]
pub struct UiSettings {
    pub footer: FooterSettings,
}

/// Coach view settings (FR-COACH-005, docs/13 §5.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "app", "x-apply" = "live"))]
pub struct CoachSettings {
    /// The quick tags of the notes panel, in this order: up to 20 tags of
    /// 1 to 40 characters.
    #[schemars(
        length(max = 20),
        inner(length(min = 1, max = 40)),
        extend("uniqueItems" = true)
    )]
    pub quick_tags: Vec<String>,
}

impl Default for CoachSettings {
    fn default() -> Self {
        Self {
            quick_tags: [
                "flinch",
                "good follow-through",
                "late",
                "breathing",
                "trigger",
            ]
            .map(str::to_owned)
            .to_vec(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Compression {
    None,
    #[default]
    Zstd,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "app", "x-apply" = "live"))]
pub struct StorageSettings {
    #[schemars(range(min = 0, max = 60))]
    pub backups_keep: u32,
    #[schemars(range(min = 100, max = 10000))]
    pub chunk_target_ms: u32,
    pub compress: Compression,
    #[schemars(range(min = 100, max = 5000))]
    pub stream_flush_ms: u32,
    /// Free space of the data folder below this is low in the readiness
    /// checklist (FR-PRO-003, docs/13 §3).
    #[schemars(range(min = 0, max = 1_000_000))]
    pub min_free_mb: u32,
}

impl Default for StorageSettings {
    fn default() -> Self {
        Self {
            backups_keep: 7,
            chunk_target_ms: 1000,
            compress: Compression::Zstd,
            stream_flush_ms: 1000,
            min_free_mb: 1024,
        }
    }
}
