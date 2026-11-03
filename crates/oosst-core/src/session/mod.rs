//! Session state machine and preset/phase engine (docs/12, milestone M1).
//!
//! This first part models `oosst.preset.v1` presets (docs/12 §3) with
//! loading and semantic validation (FR-MOD-001/002/005).

mod preset;
mod validate;

pub use preset::{
    DisciplineSelector, DuelWindows, DurationSpec, EndCondition, FinalSeriesWindows, FinalStage,
    Phase, PhaseKind, Preset, ScoringTotals, SeriesWindows, ShotKind, Signal, SignalAnchor,
    SignalType, StartMode, Windows, DEFAULT_LOAD_TO_START_S, MIN_WINDOW_S, PRESET_SCHEMA,
};
pub use validate::{PhaseProblem, PresetError, PresetProblem};
