//! Preset errors and semantic validation (FR-MOD-005, docs/12 §3.1, §3.2,
//! §6): rules the JSON Schema cannot express, such as windowed phases
//! without `duration_s`, windows of at least 1 s, shot limits that match
//! `end_when`, and signal anchors that exist in the phase.

use super::preset::{
    DurationSpec, EndCondition, Phase, Preset, SignalAnchor, Windows, MAX_DURATION_S, MAX_PHASES,
    MAX_SIGNALS, MAX_WINDOWS, MIN_WINDOW_S, PRESET_SCHEMA,
};
use std::fmt;

/// Why a preset was rejected. Every problem is reported (FR-MOD-005).
#[derive(Clone, Debug, PartialEq)]
pub enum PresetError {
    /// The JSON does not match the `oosst.preset.v1` structure.
    Parse(String),
    /// Semantic problems found by [`Preset::validate`].
    Invalid(Vec<PresetProblem>),
}

impl fmt::Display for PresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(msg) => write!(f, "preset JSON is not oosst.preset.v1: {msg}"),
            Self::Invalid(problems) => {
                f.write_str("invalid preset: ")?;
                for (i, p) in problems.iter().enumerate() {
                    if i > 0 {
                        f.write_str("; ")?;
                    }
                    write!(f, "{p}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for PresetError {}

/// One semantic problem. `phase` is the zero-based phase index.
#[derive(Clone, Debug, PartialEq)]
pub enum PresetProblem {
    WrongSchema(String),
    InvalidId(String),
    NoPhases,
    TooManyPhases,
    Phase { phase: usize, problem: PhaseProblem },
}

impl fmt::Display for PresetProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongSchema(s) => write!(f, "schema is {s:?}, expected {PRESET_SCHEMA:?}"),
            Self::InvalidId(s) => write!(f, "id {s:?} must match ^[a-z0-9_]+$"),
            Self::NoPhases => f.write_str("a preset needs at least one phase"),
            Self::TooManyPhases => write!(f, "a preset has at most {MAX_PHASES} phases"),
            Self::Phase { phase, problem } => write!(f, "phase {phase}: {problem}"),
        }
    }
}

impl PresetProblem {
    /// The JSON path of the field with the problem, for example
    /// `phases[1].windows.open_s` (FR-MOD-005). A problem of a signal gives
    /// `phases[i].signals`. A problem of a final stage gives
    /// `phases[i].windows.stages[].shots`, because the problem has no stage
    /// index.
    pub fn path(&self) -> String {
        match self {
            Self::WrongSchema(_) => "schema".into(),
            Self::InvalidId(_) => "id".into(),
            Self::NoPhases | Self::TooManyPhases => "phases".into(),
            Self::Phase { phase, problem } => format!("phases[{phase}].{}", problem.field()),
        }
    }
}

/// Phase-level problems (docs/12 §3.1, §3.2, §6).
#[derive(Clone, Debug, PartialEq)]
pub enum PhaseProblem {
    EmptyEndWhen,
    /// `end_when` has `time` but there is neither `duration_s` nor `windows`.
    TimeEndWithoutLimit,
    /// `duration_s` is set but `end_when` lacks `time`, so it would be ignored.
    DurationWithoutTimeEnd,
    /// docs/12 §3.2: windowed phases must have `duration_s: null`.
    DurationWithWindows,
    /// `max_shots` is set but `end_when` lacks `shots`, so it would be ignored.
    MaxShotsWithoutShotsEnd,
    /// `end_when` has `shots` but the quota is missing or zero.
    ShotsEndWithoutQuota,
    ShotsEndWithoutAcceptShots,
    MissingShotKind,
    /// `max_shots` exceeds what the window schedule can admit.
    MaxShotsExceedsWindows {
        max_shots: u32,
        capacity: u32,
    },
    ZeroSeriesSize,
    InvalidNumber {
        field: &'static str,
    },
    RandomRangeReversed {
        field: &'static str,
    },
    WindowTooShort {
        field: &'static str,
    },
    ZeroCount {
        field: &'static str,
    },
    /// A count above its limit (docs/12 §6).
    TooMany {
        field: &'static str,
        max: u32,
    },
    /// A time above [`MAX_DURATION_S`].
    TooLong {
        field: &'static str,
    },
    EliminationNotIncreasing,
    /// A `window_open`/`window_close`/`series_start` signal in a phase without windows.
    WindowSignalWithoutWindows,
    /// `phase_start` signals need offset ≥ 0; `phase_end` signals need offset ≤ 0.
    SignalOffsetOutsidePhase,
    /// A negative `phase_end` offset needs a known phase end (duration or windows).
    CountdownWithoutLimit,
    EmptyTargetId,
}

impl PhaseProblem {
    /// The field of the phase with the problem, relative to the phase.
    pub fn field(&self) -> String {
        match self {
            Self::EmptyEndWhen | Self::TimeEndWithoutLimit | Self::ShotsEndWithoutQuota => {
                "end_when".into()
            }
            Self::DurationWithoutTimeEnd | Self::DurationWithWindows => "duration_s".into(),
            Self::MaxShotsWithoutShotsEnd | Self::MaxShotsExceedsWindows { .. } => {
                "max_shots".into()
            }
            Self::ShotsEndWithoutAcceptShots => "accept_shots".into(),
            Self::MissingShotKind => "shot_kind".into(),
            Self::ZeroSeriesSize => "series_size".into(),
            Self::InvalidNumber {
                field: "duration_s",
            }
            | Self::TooLong {
                field: "duration_s",
            } => "duration_s".into(),
            Self::InvalidNumber { field: "offset_s" }
            | Self::TooLong { field: "offset_s" }
            | Self::TooMany {
                field: "signals", ..
            }
            | Self::WindowSignalWithoutWindows
            | Self::SignalOffsetOutsidePhase
            | Self::CountdownWithoutLimit => "signals".into(),
            Self::InvalidNumber { field }
            | Self::RandomRangeReversed { field }
            | Self::WindowTooShort { field }
            | Self::ZeroCount { field }
            | Self::TooMany { field, .. }
            | Self::TooLong { field } => format!("windows.{field}"),
            Self::EliminationNotIncreasing => "windows.elimination_after_shots".into(),
            Self::EmptyTargetId => "target_id".into(),
        }
    }
}

impl fmt::Display for PhaseProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEndWhen => f.write_str("end_when must list at least one condition"),
            Self::TimeEndWithoutLimit => {
                f.write_str("end_when contains \"time\" but there is no duration_s or windows")
            }
            Self::DurationWithoutTimeEnd => {
                f.write_str("duration_s is set but end_when does not contain \"time\"")
            }
            Self::DurationWithWindows => {
                f.write_str("phases with windows must have duration_s null (docs/12 §3.2)")
            }
            Self::MaxShotsWithoutShotsEnd => {
                f.write_str("max_shots is set but end_when does not contain \"shots\"")
            }
            Self::ShotsEndWithoutQuota => {
                f.write_str("end_when contains \"shots\" but the shot limit is missing or zero")
            }
            Self::ShotsEndWithoutAcceptShots => {
                f.write_str("end_when contains \"shots\" but accept_shots is false")
            }
            Self::MissingShotKind => f.write_str("accept_shots is true but shot_kind is null"),
            Self::MaxShotsExceedsWindows {
                max_shots,
                capacity,
            } => write!(
                f,
                "max_shots {max_shots} exceeds the {capacity} shots the windows admit"
            ),
            Self::ZeroSeriesSize => f.write_str("series_size must be at least 1"),
            Self::InvalidNumber { field } => {
                write!(f, "{field} must be a finite, non-negative number")
            }
            Self::RandomRangeReversed { field } => {
                write!(
                    f,
                    "{field}: random range must be [min, max] with min <= max"
                )
            }
            Self::WindowTooShort { field } => {
                write!(f, "{field} must be at least {MIN_WINDOW_S} s (docs/12 §6)")
            }
            Self::ZeroCount { field } => write!(f, "{field} must be at least 1"),
            Self::TooMany { field, max } => write!(f, "{field} must be at most {max}"),
            Self::TooLong { field } => write!(f, "{field} must be at most {MAX_DURATION_S} s"),
            Self::EliminationNotIncreasing => {
                f.write_str("elimination_after_shots must be strictly increasing")
            }
            Self::WindowSignalWithoutWindows => {
                f.write_str("window/series signals need windows in the same phase")
            }
            Self::SignalOffsetOutsidePhase => f.write_str(
                "phase_start signals need offset_s >= 0 and phase_end signals offset_s <= 0",
            ),
            Self::CountdownWithoutLimit => {
                f.write_str("a negative phase_end offset needs duration_s or windows")
            }
            Self::EmptyTargetId => f.write_str("target_id must not be empty"),
        }
    }
}

impl Preset {
    /// Parses and validates a preset document (FR-MOD-001, FR-MOD-005).
    pub fn from_json(json: &str) -> Result<Self, PresetError> {
        let preset: Self =
            serde_json::from_str(json).map_err(|e| PresetError::Parse(e.to_string()))?;
        preset.validate()?;
        Ok(preset)
    }

    /// Parses and validates the preset document of a client (FR-MOD-005,
    /// NFR-SEC-003). The error names the path of each refused field.
    ///
    /// # Errors
    ///
    /// As [`Preset::from_json`].
    pub fn from_client(document: serde_json::Value) -> Result<Self, PresetError> {
        let preset: Self = crate::settings::parse_client_value(document)
            .map_err(|errors| PresetError::Parse(errors.join("; ")))?;
        preset.validate()?;
        Ok(preset)
    }

    /// Checks the semantic rules of docs/12 §3 that the JSON Schema cannot
    /// express, reporting every problem found.
    pub fn validate(&self) -> Result<(), PresetError> {
        let mut problems = Vec::new();
        if self.schema != PRESET_SCHEMA {
            problems.push(PresetProblem::WrongSchema(self.schema.clone()));
        }
        let id_ok = !self.id.is_empty()
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !id_ok {
            problems.push(PresetProblem::InvalidId(self.id.clone()));
        }
        if self.phases.is_empty() {
            problems.push(PresetProblem::NoPhases);
        }
        if self.phases.len() > MAX_PHASES {
            problems.push(PresetProblem::TooManyPhases);
        }
        for (index, phase) in self.phases.iter().take(MAX_PHASES).enumerate() {
            for problem in validate_phase(phase) {
                problems.push(PresetProblem::Phase {
                    phase: index,
                    problem,
                });
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(PresetError::Invalid(problems))
        }
    }
}

fn valid_number(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn check_duration(
    spec: Option<&DurationSpec>,
    field: &'static str,
    min_window: bool,
    out: &mut Vec<PhaseProblem>,
) {
    let Some(spec) = spec else { return };
    let (lo, hi) = match spec {
        DurationSpec::Fixed(s) => (*s, *s),
        DurationSpec::Random { random } => (random[0], random[1]),
    };
    if !valid_number(lo) || !valid_number(hi) {
        out.push(PhaseProblem::InvalidNumber { field });
        return;
    }
    if lo.max(hi) > MAX_DURATION_S {
        out.push(PhaseProblem::TooLong { field });
    }
    if lo > hi {
        out.push(PhaseProblem::RandomRangeReversed { field });
    }
    if min_window && lo < MIN_WINDOW_S {
        out.push(PhaseProblem::WindowTooShort { field });
    }
}

/// A count of windows or of shots in a window: at most [`MAX_WINDOWS`],
/// and with `needed` at least 1.
fn check_count(count: u32, field: &'static str, needed: bool, out: &mut Vec<PhaseProblem>) {
    if needed && count == 0 {
        out.push(PhaseProblem::ZeroCount { field });
    }
    if count > MAX_WINDOWS {
        out.push(PhaseProblem::TooMany {
            field,
            max: MAX_WINDOWS,
        });
    }
}

fn validate_windows(windows: &Windows, out: &mut Vec<PhaseProblem>) {
    match windows {
        Windows::Series(w) => {
            check_count(w.count, "count", true, out);
            check_count(w.shots, "shots", false, out);
            check_duration(w.ready_s.as_ref(), "ready_s", false, out);
            check_duration(
                w.attention_delay_s.as_ref(),
                "attention_delay_s",
                false,
                out,
            );
            check_duration(Some(&w.open_s), "open_s", true, out);
            check_duration(w.between_s.as_ref(), "between_s", false, out);
        }
        Windows::Duel(w) => {
            check_count(w.series, "series", true, out);
            check_count(w.shots_per_series, "shots_per_series", true, out);
            // Each cycle of a series is a window.
            if w.series <= MAX_WINDOWS
                && w.shots_per_series <= MAX_WINDOWS
                && w.series * w.shots_per_series > MAX_WINDOWS
            {
                out.push(PhaseProblem::TooMany {
                    field: "series",
                    max: MAX_WINDOWS / w.shots_per_series,
                });
            }
            check_duration(
                Some(&DurationSpec::Fixed(w.hidden_s)),
                "hidden_s",
                false,
                out,
            );
            check_duration(
                Some(&DurationSpec::Fixed(w.visible_s)),
                "visible_s",
                true,
                out,
            );
            check_duration(w.ready_s.as_ref(), "ready_s", false, out);
            check_duration(
                w.attention_delay_s.as_ref(),
                "attention_delay_s",
                false,
                out,
            );
            check_duration(w.between_series_s.as_ref(), "between_series_s", false, out);
        }
        Windows::FinalSeries(w) => {
            if w.stages.is_empty() {
                out.push(PhaseProblem::ZeroCount { field: "stages" });
            }
            if w.stages.len() > MAX_WINDOWS as usize {
                out.push(PhaseProblem::TooMany {
                    field: "stages",
                    max: MAX_WINDOWS,
                });
                return;
            }
            let fixed = |v: Option<f64>| v.map(DurationSpec::Fixed);
            check_duration(
                fixed(w.load_to_start_s).as_ref(),
                "load_to_start_s",
                false,
                out,
            );
            check_duration(fixed(w.between_s).as_ref(), "between_s", false, out);
            for stage in &w.stages {
                check_count(stage.shots, "stages[].shots", true, out);
                check_duration(
                    Some(&DurationSpec::Fixed(stage.time_s)),
                    "stages[].time_s",
                    true,
                    out,
                );
            }
            if w.elimination_after_shots.windows(2).any(|p| p[0] >= p[1]) {
                out.push(PhaseProblem::EliminationNotIncreasing);
            }
        }
    }
}

fn validate_phase(phase: &Phase) -> Vec<PhaseProblem> {
    let mut out = Vec::new();
    if phase.end_when.is_empty() {
        out.push(PhaseProblem::EmptyEndWhen);
    }
    if let Some(d) = phase.duration_s {
        if !valid_number(d) {
            out.push(PhaseProblem::InvalidNumber {
                field: "duration_s",
            });
        } else if d > MAX_DURATION_S {
            out.push(PhaseProblem::TooLong {
                field: "duration_s",
            });
        }
        if phase.windows.is_some() {
            out.push(PhaseProblem::DurationWithWindows);
        }
        if !phase.ends_on(EndCondition::Time) {
            out.push(PhaseProblem::DurationWithoutTimeEnd);
        }
    }
    let has_limit = phase.duration_s.is_some() || phase.windows.is_some();
    if phase.ends_on(EndCondition::Time) && !has_limit {
        out.push(PhaseProblem::TimeEndWithoutLimit);
    }
    if phase.max_shots.is_some() && !phase.ends_on(EndCondition::Shots) {
        out.push(PhaseProblem::MaxShotsWithoutShotsEnd);
    }
    if phase.ends_on(EndCondition::Shots) {
        if phase.quota().unwrap_or(0) == 0 {
            out.push(PhaseProblem::ShotsEndWithoutQuota);
        }
        if !phase.accept_shots {
            out.push(PhaseProblem::ShotsEndWithoutAcceptShots);
        }
    }
    if phase.accept_shots && phase.shot_kind.is_none() {
        out.push(PhaseProblem::MissingShotKind);
    }
    if phase.series_size == Some(0) {
        out.push(PhaseProblem::ZeroSeriesSize);
    }
    if let Some(windows) = &phase.windows {
        validate_windows(windows, &mut out);
        let capacity = windows.capacity();
        if let Some(max_shots) = phase.max_shots {
            if max_shots > capacity {
                out.push(PhaseProblem::MaxShotsExceedsWindows {
                    max_shots,
                    capacity,
                });
            }
        }
    }
    if phase.signals.len() > MAX_SIGNALS {
        out.push(PhaseProblem::TooMany {
            field: "signals",
            max: MAX_SIGNALS as u32,
        });
        return out;
    }
    for signal in &phase.signals {
        if !signal.offset_s.is_finite() {
            out.push(PhaseProblem::InvalidNumber { field: "offset_s" });
            continue;
        }
        if signal.offset_s.abs() > MAX_DURATION_S {
            out.push(PhaseProblem::TooLong { field: "offset_s" });
        }
        match signal.at {
            SignalAnchor::PhaseStart if signal.offset_s < 0.0 => {
                out.push(PhaseProblem::SignalOffsetOutsidePhase);
            }
            SignalAnchor::PhaseEnd if signal.offset_s > 0.0 => {
                out.push(PhaseProblem::SignalOffsetOutsidePhase);
            }
            SignalAnchor::PhaseEnd if signal.offset_s < 0.0 && !has_limit => {
                out.push(PhaseProblem::CountdownWithoutLimit);
            }
            SignalAnchor::WindowOpen | SignalAnchor::WindowClose | SignalAnchor::SeriesStart
                if phase.windows.is_none() =>
            {
                out.push(PhaseProblem::WindowSignalWithoutWindows);
            }
            _ => {}
        }
    }
    if phase.target_id.as_deref() == Some("") {
        out.push(PhaseProblem::EmptyTargetId);
    }
    out
}
