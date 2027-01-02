//! Session state machine and preset/phase engine (docs/12, milestone M1).
//!
//! Pure and event-sourced (A1, docs/16 §4.3): [`SessionState::new`] handles
//! `session.new`, [`apply`] maps `(state, event)` to `(state', effects)` and
//! [`tick`] advances time, opening and closing windows, emitting cues and
//! ending phases. Time is `i64` µs on the session monotonic clock (A7);
//! random preset durations come from a ChaCha8 stream seeded at creation
//! (A15). Scores arrive already computed by [`crate::score_shot`] as integer
//! tenths (A16). The station owns one state inside its session actor (A5)
//! and persists the events; audio and network are not handled here.
//!
//! Requirements: FR-SES-002/003/005/006/007/010/011, FR-MOD-001/002/003/
//! 004/006/007/008/009, FR-SCO-005, FR-PAR-008 (engine parts).

mod checks;
mod commands;
mod engine;
mod events;
mod metadata;
mod preset;
mod ranking;
mod schedule;
mod shots;
mod summary;
mod timeline;
mod validate;

pub use engine::{
    apply, tick, PauseInterval, PhaseRun, PlanStep, SessionConfig, SessionRules, SessionState,
    TimeSkip,
};
pub use events::{
    AuditAction, Command, Effect, NonConformity, PhaseEndReason, RejectReason, SessionError,
    SessionEvent, SessionStatus, Shot, ShotId, ShotInput, ShotScore, ShotStatus, StepKind,
};
pub use metadata::{
    validate_annotation, MetaError, SessionMetaPatch, ANNOTATION_TEXT_MAX_CHARS, CONDITIONS_MAX,
    CONDITION_NAME_MAX_CHARS, CONDITION_VALUE_MAX_CHARS, NOTES_MAX_CHARS, TAGS_MAX, TAG_MAX_CHARS,
    TITLE_MAX_CHARS,
};
pub use preset::{
    DisciplineSelector, DuelWindows, DurationSpec, EndCondition, FinalSeriesWindows, FinalStage,
    Phase, PhaseKind, Preset, ScoringTotals, SeriesWindows, ShotKind, Signal, SignalAnchor,
    SignalType, StartMode, Windows, DEFAULT_LOAD_TO_START_S, MIN_WINDOW_S, PRESET_SCHEMA,
};
pub use ranking::{rank, RankBy, RankEntry, RankInput, RankShot, RankStep, Ranked};
pub use schedule::{Schedule, WindowSlot};
pub use shots::{renumber_shots, NumberingRule, RapidWindow};
pub use summary::{
    active_and_paused_us, elimination_points, phase_totals, resummarize, series_rows,
    series_rows_of, summary, timer_view, totals_by_kind, totals_by_kind_of, upcoming_cues,
    PhaseTotals, SeriesRow, SessionSummary, TimerView, Totals, UpcomingCue, WindowView,
};
pub use timeline::{
    preset_timeline, PresetTimeline, TimeRange, TimelineSignal, TimelineStep, TimelineWindow,
};
pub use validate::{PhaseProblem, PresetError, PresetProblem};

#[cfg(test)]
mod tests_allows;
#[cfg(test)]
mod tests_engine;
#[cfg(test)]
mod tests_limits;
#[cfg(test)]
mod tests_presets;
#[cfg(test)]
mod tests_props;
#[cfg(test)]
mod tests_support;
#[cfg(test)]
mod tests_timeline;
