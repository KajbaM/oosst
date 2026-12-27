//! Preset model (`oosst.preset.v1`) with loading and semantic validation.
//!
//! Implements FR-MOD-001/002/005 (validation part) per docs/12 §3 and
//! `schemas/preset.v1.schema.json`. The serde types mirror the schema; the
//! [`Preset::validate`] pass checks the rules the JSON Schema cannot express
//! (docs/12 §3.2 windowed-phase rules, §6 "window shorter than 1 s", missing
//! shot limits, signal anchors).

use crate::settings::OutOfWindowPolicy;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The only accepted value of the preset `schema` field (A12).
pub const PRESET_SCHEMA: &str = "oosst.preset.v1";

/// Shortest allowed shooting window, docs/12 §6 ("a window shorter than 1 s").
pub const MIN_WINDOW_S: f64 = 1.0;

/// The most phases of a preset (docs/12 §6). The limits below keep the
/// schedule and the timeline small: the station and the editor build them
/// for each preset.
pub const MAX_PHASES: usize = 100;

/// The most windows of one phase, and the most shots of one window.
pub const MAX_WINDOWS: u32 = 1_000;

/// The most signals of one phase.
pub const MAX_SIGNALS: usize = 100;

/// The longest duration and signal offset, 24 h.
pub const MAX_DURATION_S: f64 = 86_400.0;

/// `final_series.load_to_start_s` when omitted: docs/12 §3.2 ("`load_to_start_s` (5)").
pub const DEFAULT_LOAD_TO_START_S: f64 = 5.0;

/// A session mode preset (docs/12 §3.1, FR-MOD-001).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub schema: String,
    pub id: String,
    pub name: String,
    pub discipline: DisciplineSelector,
    pub scoring_totals: ScoringTotals,
    /// Schema default `manual`: match presets wait for Start (docs/12 §2).
    #[serde(default)]
    pub start: StartMode,
    /// Schema default `true` (docs/12 §2).
    #[serde(default = "schema_default_true")]
    pub pause_stops_timer: bool,
    /// Schema default `true`: the session ends when the last phase completes.
    #[serde(default = "schema_default_true")]
    pub auto_end: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    pub phases: Vec<Phase>,
}

fn schema_default_true() -> bool {
    true
}

/// Discipline id, list of ids, prefix wildcard (`10m_*`) or `*` (docs/12 §3.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum DisciplineSelector {
    One(String),
    Many(Vec<String>),
}

impl DisciplineSelector {
    /// True when `discipline_id` is selected by this preset.
    pub fn matches(&self, discipline_id: &str) -> bool {
        let one = |pattern: &str| match pattern.strip_suffix('*') {
            Some(prefix) => discipline_id.starts_with(prefix),
            None => pattern == discipline_id,
        };
        match self {
            Self::One(p) => one(p),
            Self::Many(list) => list.iter().any(|p| one(p)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScoringTotals {
    Integer,
    Decimal,
    DisciplineDefault,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StartMode {
    Auto,
    #[default]
    Manual,
}

/// Phase kinds of docs/12 §3.1.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PhaseKind {
    Free,
    Calibration,
    Preparation,
    Sighting,
    PreparationSighting,
    Match,
    TimedSeries,
    Duel,
    FinalStage,
    Break,
}

/// Shot kinds of docs/12 §1 (FR-SES-005).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ShotKind {
    Match,
    Sighter,
    Practice,
    Calibration,
}

impl ShotKind {
    /// The kind of the shots that are the result of a session with shots of
    /// `kinds` (FR-SCO-005): match shots, else practice shots. Sighters and
    /// calibration shots are never a result.
    #[must_use]
    pub fn of_result(kinds: impl IntoIterator<Item = ShotKind>) -> Option<ShotKind> {
        kinds
            .into_iter()
            .filter(|kind| matches!(kind, ShotKind::Match | ShotKind::Practice))
            .min()
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum EndCondition {
    Time,
    Shots,
    Manual,
}

/// One phase of a preset (docs/12 §3.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    pub kind: PhaseKind,
    pub label: String,
    #[serde(default)]
    pub shot_kind: Option<ShotKind>,
    #[serde(default)]
    pub duration_s: Option<f64>,
    #[serde(default)]
    pub max_shots: Option<u32>,
    #[serde(default)]
    pub series_size: Option<u32>,
    pub accept_shots: bool,
    #[serde(default)]
    pub windows: Option<Windows>,
    pub end_when: Vec<EndCondition>,
    /// Schema default `flag` (docs/12 §3.1, training default).
    #[serde(default)]
    pub out_of_window_policy: OutOfWindowPolicy,
    #[serde(default)]
    pub signals: Vec<Signal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
}

impl Phase {
    /// True when `cond` is listed in `end_when`.
    pub fn ends_on(&self, cond: EndCondition) -> bool {
        self.end_when.contains(&cond)
    }

    /// Shot quota: `max_shots`, or the sum of the window shot counts when
    /// `max_shots` is null (docs/12 §3.2 "End and quota").
    pub fn quota(&self) -> Option<u32> {
        self.max_shots
            .or_else(|| self.windows.as_ref().map(Windows::capacity))
    }

    /// The shots of a full series (FR-SES-007, docs/12 §4). In a windowed
    /// phase a series is one window, so its shot count is the size.
    /// `window_index` is the 1-based window of a shot, `None` in a phase
    /// without windows. `None` when a series has no fixed size.
    pub fn full_series(&self, window_index: Option<u32>) -> Option<u32> {
        let size = match (&self.windows, window_index) {
            (Some(windows), Some(index)) => windows.series_shots(index),
            _ => self.series_size,
        };
        size.filter(|&size| size > 0)
    }
}

/// A duration that is fixed or drawn uniformly per occurrence (docs/12 §3.2).
/// The random form refuses unknown fields (Q-MOD-10, A10).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum DurationSpec {
    Fixed(f64),
    Random { random: [f64; 2] },
}

impl DurationSpec {
    /// Smallest value this duration can take, in seconds.
    pub fn min_s(&self) -> f64 {
        match self {
            Self::Fixed(s) => *s,
            Self::Random { random } => random[0],
        }
    }
}

/// Window definitions (docs/12 §3.2, FR-MOD-003).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Windows {
    Series(SeriesWindows),
    Duel(DuelWindows),
    FinalSeries(FinalSeriesWindows),
}

impl Windows {
    /// Total shots the window schedule admits.
    pub fn capacity(&self) -> u32 {
        match self {
            Self::Series(w) => w.count.saturating_mul(w.shots),
            Self::Duel(w) => w.series.saturating_mul(w.shots_per_series),
            Self::FinalSeries(w) => w
                .stages
                .iter()
                .fold(0, |sum, stage| sum.saturating_add(stage.shots)),
        }
    }

    /// The shot count of the series with the 1-based `index`; `None` when
    /// the schedule does not have it.
    fn series_shots(&self, index: u32) -> Option<u32> {
        let position = index.checked_sub(1)?;
        match self {
            Self::Series(w) => (position < w.count).then_some(w.shots),
            Self::Duel(w) => (position < w.series).then_some(w.shots_per_series),
            Self::FinalSeries(w) => w.stages.get(position as usize).map(|stage| stage.shots),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesWindows {
    pub count: u32,
    pub shots: u32,
    #[serde(default)]
    pub ready_s: Option<DurationSpec>,
    #[serde(default)]
    pub attention_delay_s: Option<DurationSpec>,
    pub open_s: DurationSpec,
    #[serde(default)]
    pub between_s: Option<DurationSpec>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DuelWindows {
    pub series: u32,
    pub shots_per_series: u32,
    pub hidden_s: f64,
    pub visible_s: f64,
    #[serde(default)]
    pub ready_s: Option<DurationSpec>,
    #[serde(default)]
    pub attention_delay_s: Option<DurationSpec>,
    #[serde(default)]
    pub between_series_s: Option<DurationSpec>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinalSeriesWindows {
    #[serde(default)]
    pub load_to_start_s: Option<f64>,
    #[serde(default)]
    pub between_s: Option<f64>,
    pub stages: Vec<FinalStage>,
    #[serde(default)]
    pub elimination_after_shots: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinalStage {
    pub shots: u32,
    pub time_s: f64,
}

/// A voice, beep or light cue (docs/12 §3.3, FR-MOD-004).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    pub at: SignalAnchor,
    pub offset_s: f64,
    #[serde(rename = "type")]
    pub signal_type: SignalType,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignalAnchor {
    PhaseStart,
    PhaseEnd,
    WindowOpen,
    WindowClose,
    SeriesStart,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SignalType {
    Voice,
    Beep,
    Light,
}

/// Converts seconds to integer microseconds (A7).
pub(crate) fn secs_to_us(seconds: f64) -> i64 {
    (seconds * 1_000_000.0).round() as i64
}
