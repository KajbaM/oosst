//! Timeline preview of a preset (FR-MOD-005, docs/12 §6).
//!
//! The preview uses the run plan and the schedule builder of the engine, so
//! the preview and the engine agree. The function is pure: no clock and no
//! random draws (A1). It builds each step two times: with every random
//! duration at its minimum, and with every random duration at its maximum.
//! Each time in the builder is a sum of durations that are not negative, so
//! the two builds give the earliest and the latest time of each item.

use super::engine::{build_plan, duration_limit, PlanStep};
use super::events::StepKind;
use super::preset::{EndCondition, Preset, SignalType};
use super::schedule::{self, Draws, Schedule, TimelineEvent, TimelineItem};
use serde::{Serialize, Serializer};

/// The earliest and the latest value of a time, in µs (A7). The two values
/// are equal when no random duration comes before the time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct TimeRange {
    pub min_us: i64,
    pub max_us: i64,
}

impl TimeRange {
    fn new(min_us: i64, max_us: i64) -> Self {
        Self { min_us, max_us }
    }

    fn add(self, other: Self) -> Self {
        Self::new(self.min_us + other.min_us, self.max_us + other.max_us)
    }
}

/// The timeline preview of a preset (FR-MOD-005).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PresetTimeline {
    /// The run plan: preset phases and target swaps (docs/12 §3.4).
    pub steps: Vec<TimelineStep>,
    /// Every cue of the engine: preset signals and implicit cues, in time order.
    pub signals: Vec<TimelineSignal>,
    /// Sum of the step time limits. A step without a time limit counts as 0.
    pub total: TimeRange,
    /// True when a step has no time limit, so the session can take longer
    /// than `total`.
    pub open_ended: bool,
}

/// One plan step of the preview.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TimelineStep {
    /// Index in the run plan, as in `phase.started.step`.
    pub step: usize,
    /// The phase kind, or `target_swap`.
    #[serde(serialize_with = "step_kind_name")]
    pub kind: StepKind,
    /// Index in `phases[]`; `None` for a target swap.
    pub phase_index: Option<usize>,
    pub label: String,
    pub target_id: String,
    /// The `end_when` conditions of the phase; empty for a target swap.
    pub end_when: Vec<EndCondition>,
    /// Start time from the session start: the sum of the earlier step limits.
    pub start: TimeRange,
    /// The time limit of the step. `None` when the step waits for shots, a
    /// manual end or a confirmation. A phase can end before its limit when
    /// `end_when` has `shots` or `manual`.
    pub duration: Option<TimeRange>,
    /// The shooting windows, with times from the step start.
    pub windows: Vec<TimelineWindow>,
}

/// One shooting window of a windowed phase (docs/12 §3.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TimelineWindow {
    pub series_index: u32,
    pub cycle: u32,
    pub capacity: u32,
    pub open: TimeRange,
    pub close: TimeRange,
}

/// One cue of the preview (docs/12 §3.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TimelineSignal {
    pub step: usize,
    #[serde(rename = "type")]
    pub signal_type: SignalType,
    pub value: String,
    /// True for an implicit window cue or the `change_target` cue.
    pub implicit: bool,
    /// Time from the step start. `None` for a `phase_end` signal of a step
    /// without a time limit: the cue comes when the step ends.
    pub offset: Option<TimeRange>,
    /// Time from the session start (`start` of the step plus `offset`).
    pub at: Option<TimeRange>,
}

fn step_kind_name<S: Serializer>(kind: &StepKind, serializer: S) -> Result<S::Ok, S::Error> {
    match kind {
        StepKind::Phase(phase) => phase.serialize(serializer),
        StepKind::TargetSwap => serializer.serialize_str("target_swap"),
    }
}

/// The step data that the builder gives for one set of draws.
struct Built {
    schedule: Option<Schedule>,
    items: Vec<TimelineItem>,
    limit: Option<i64>,
}

fn build_step(preset: &Preset, step: &PlanStep, mut draws: Draws) -> Built {
    match step {
        PlanStep::Phase { phase_index, .. } => {
            let phase = &preset.phases[*phase_index];
            let (schedule, items) = schedule::build(phase, &mut draws);
            // As `SessionState::run_limit` without extensions.
            let limit = schedule
                .as_ref()
                .map(|s| s.end_us)
                .or_else(|| duration_limit(phase));
            Built {
                schedule,
                items,
                limit,
            }
        }
        PlanStep::TargetSwap { .. } => Built {
            schedule: None,
            items: schedule::target_swap_timeline(),
            limit: None,
        },
    }
}

/// Calculates the timeline preview of a valid preset (FR-MOD-005, docs/12
/// §6). `session_target_id` is the target of the New session dialog. It
/// changes the plan only when the first phase has no `target_id`.
pub fn preset_timeline(preset: &Preset, session_target_id: &str) -> PresetTimeline {
    let (_, plan) = build_plan(preset, session_target_id);
    let mut steps = Vec::with_capacity(plan.len());
    let mut signals = Vec::new();
    let mut start = TimeRange::new(0, 0);
    let mut open_ended = false;
    for (index, plan_step) in plan.iter().enumerate() {
        let lo = build_step(preset, plan_step, Draws::min());
        let hi = build_step(preset, plan_step, Draws::max());
        let duration = lo
            .limit
            .zip(hi.limit)
            .map(|(min, max)| TimeRange::new(min, max));
        // The builder gives the same items in the same order for each draw.
        for (a, b) in lo.items.iter().zip(&hi.items) {
            let TimelineEvent::Cue {
                signal_type,
                value,
                implicit,
            } = &a.event
            else {
                continue;
            };
            let offset = a
                .due(lo.limit)
                .zip(b.due(hi.limit))
                .map(|(min, max)| TimeRange::new(min, max));
            // The engine ends the step at its limit: a later cue never comes.
            // The cue and the limit must be from the same draws.
            if let (Some(o), Some(d)) = (offset, duration) {
                if o.max_us > d.max_us {
                    continue;
                }
            }
            signals.push(TimelineSignal {
                step: index,
                signal_type: *signal_type,
                value: value.clone(),
                implicit: *implicit,
                offset,
                at: offset.map(|o| start.add(o)),
            });
        }
        let windows = match (&lo.schedule, &hi.schedule) {
            (Some(a), Some(b)) => a
                .slots
                .iter()
                .zip(&b.slots)
                .map(|(x, y)| TimelineWindow {
                    series_index: x.series_index,
                    cycle: x.cycle,
                    capacity: x.capacity,
                    open: TimeRange::new(x.open_us, y.open_us),
                    close: TimeRange::new(x.close_us, y.close_us),
                })
                .collect(),
            _ => Vec::new(),
        };
        let (kind, phase_index, label, target_id, end_when) = match plan_step {
            PlanStep::Phase {
                phase_index,
                target_id,
            } => {
                let phase = &preset.phases[*phase_index];
                (
                    StepKind::Phase(phase.kind),
                    Some(*phase_index),
                    phase.label.clone(),
                    target_id.clone(),
                    phase.end_when.clone(),
                )
            }
            PlanStep::TargetSwap { to, .. } => (
                StepKind::TargetSwap,
                None,
                "target_swap".to_owned(),
                to.clone(),
                Vec::new(),
            ),
        };
        steps.push(TimelineStep {
            step: index,
            kind,
            phase_index,
            label,
            target_id,
            end_when,
            start,
            duration,
            windows,
        });
        match duration {
            Some(d) => start = start.add(d),
            None => open_ended = true,
        }
    }
    // Time order; a cue without a time comes at the end of its step.
    signals.sort_by_key(|s| {
        let end = steps[s.step].duration.map_or(i64::MAX, |d| d.min_us);
        (s.step, s.offset.map_or(end, |o| o.min_us))
    });
    PresetTimeline {
        steps,
        signals,
        total: start,
        open_ended,
    }
}
