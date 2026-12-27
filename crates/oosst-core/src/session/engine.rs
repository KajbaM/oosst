//! The pure, event-sourced session state machine and phase engine.
//!
//! Implements FR-SES-002/003 (lifecycle, pause), FR-MOD-001 (phase engine as
//! a pure function of events and time), FR-MOD-008 (target-swap break) and
//! FR-MOD-007 (ISSF-conformity tracking) per docs/12 §2–§3.

use super::events::{
    Effect, NonConformity, PhaseEndReason, SessionError, SessionEvent, SessionStatus, Shot,
    StepKind,
};
use super::preset::{secs_to_us, EndCondition, Phase, PhaseKind, Preset, ShotKind, StartMode};
use super::schedule::{self, Draws, Schedule, TimelineEvent, TimelineItem};
use crate::settings::{OutOfWindowPolicy, SessionSettings};
use std::collections::{BTreeMap, BTreeSet};

/// Inputs fixed at `session.new` (docs/17 §3.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionConfig {
    /// Creation time on the session monotonic clock, µs.
    pub created_us: i64,
    /// Target chosen in the New-session dialog; the first phase's
    /// `target_id` takes precedence (docs/12 §3.1: no swap before phase 1).
    pub target_id: String,
    /// Seed for random preset durations (docs/14 §1, A15).
    pub seed: u64,
}

/// Session rules resolved from the preset and [`SessionSettings`] (A3: the
/// defaults live in the settings schema, never here).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRules {
    /// Preset `pause_stops_timer` AND `session.pause_stops_timer`: either can
    /// opt out (docs/21 Q-SES-1).
    pub pause_stops_timer: bool,
    /// `session.out_of_window_policy`; `None` uses each phase's policy.
    pub out_of_window_override: Option<OutOfWindowPolicy>,
    /// `session.discard_undo_s` in µs.
    pub discard_undo_us: i64,
}

/// One step of the run plan: a preset phase, or a target swap the station
/// inserts when the target face changes (docs/12 §3.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanStep {
    Phase {
        phase_index: usize,
        target_id: String,
    },
    TargetSwap {
        from: String,
        to: String,
    },
}

/// A pause interval (docs/16 §4.3 `pause_interval`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PauseInterval {
    pub start_us: i64,
    pub end_us: Option<i64>,
}

/// A `timer.skip` jump of the phase clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSkip {
    pub t_us: i64,
    pub amount_us: i64,
}

/// The times when a switch of the session (preview, sighter) changed. A
/// shot decision can come after the change, and the value at the shot time
/// counts (docs/12 §4, Q-SES-3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SwitchChanges(Vec<i64>);

impl SwitchChanges {
    /// Sets `value` to `on` at `t_us`. An equal value is no change.
    pub(crate) fn set(&mut self, value: &mut bool, on: bool, t_us: i64) {
        if *value != on {
            *value = on;
            self.0.push(t_us);
        }
    }

    /// The value at `t_us`, when the value is `now` at present: each later
    /// change inverted it.
    pub(crate) fn at(&self, now: bool, t_us: i64) -> bool {
        let later = self.0.iter().rev().take_while(|at| **at > t_us).count();
        now ^ (later % 2 == 1)
    }

    /// The time of the last change.
    pub(crate) fn last(&self) -> Option<i64> {
        self.0.last().copied()
    }
}

/// One executed plan step (docs/16 §4.3 `phase` row).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseRun {
    pub step: usize,
    pub t_start_us: i64,
    pub t_end_us: Option<i64>,
    pub end_reason: Option<PhaseEndReason>,
    pub schedule: Option<Schedule>,
    pub extended_us: i64,
    pub skips: Vec<TimeSkip>,
    pub(crate) timeline: Vec<TimelineItem>,
}

/// Complete engine state. Derived data (totals, summary) is computed from it.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionState {
    pub preset: Preset,
    pub rules: SessionRules,
    pub config: SessionConfig,
    pub status: SessionStatus,
    /// Engine time: the latest event or tick, µs.
    pub now_us: i64,
    pub preview: bool,
    pub sighter: bool,
    pub(crate) preview_changes: SwitchChanges,
    pub(crate) sighter_changes: SwitchChanges,
    pub current_target_id: String,
    pub plan: Vec<PlanStep>,
    /// Index into `plan` of the active step.
    pub current_step: Option<usize>,
    pub runs: Vec<PhaseRun>,
    pub pauses: Vec<PauseInterval>,
    pub shots: Vec<Shot>,
    pub rejections: BTreeMap<super::RejectReason, u32>,
    pub nonconformities: BTreeSet<NonConformity>,
    pub started_us: Option<i64>,
    pub ended_us: Option<i64>,
    pub discard_at_us: Option<i64>,
    pub(crate) eliminations: BTreeSet<u32>,
}

/// Builds the run plan of `preset` (docs/12 §3.1, §3.4). The initial target
/// is the first phase's `target_id`, else `session_target_id`. A phase whose
/// target differs from the previous target gets a target swap before it.
/// Returns the initial target and the plan.
pub(crate) fn build_plan(preset: &Preset, session_target_id: &str) -> (String, Vec<PlanStep>) {
    let initial_target = preset
        .phases
        .first()
        .and_then(|p| p.target_id.clone())
        .unwrap_or_else(|| session_target_id.to_owned());
    let mut plan = Vec::new();
    let mut target = initial_target.clone();
    for (phase_index, phase) in preset.phases.iter().enumerate() {
        let phase_target = phase
            .target_id
            .clone()
            .unwrap_or_else(|| initial_target.clone());
        if phase_target != target {
            plan.push(PlanStep::TargetSwap {
                from: target.clone(),
                to: phase_target.clone(),
            });
            target = phase_target.clone();
        }
        plan.push(PlanStep::Phase {
            phase_index,
            target_id: phase_target,
        });
    }
    (initial_target, plan)
}

/// The `duration_s` limit of a phase without windows, in µs: only when
/// `end_when` has `time` (docs/12 §3.1).
pub(crate) fn duration_limit(phase: &Phase) -> Option<i64> {
    phase
        .duration_s
        .filter(|_| phase.ends_on(EndCondition::Time))
        .map(secs_to_us)
}

/// Applies one event to a state: `(state', effects)` or an error with the
/// input state untouched (FR-MOD-001, docs/16 §4.3 event sourcing).
pub fn apply(
    state: &SessionState,
    event: &SessionEvent,
) -> Result<(SessionState, Vec<Effect>), SessionError> {
    let mut next = state.clone();
    let mut effects = Vec::new();
    next.handle(event, &mut effects)?;
    Ok((next, effects))
}

/// Advances time to `now_us`: opens/closes windows, emits cues, ends and
/// starts phases (FR-MOD-001). Time may not go backwards.
pub fn tick(
    state: &SessionState,
    now_us: i64,
) -> Result<(SessionState, Vec<Effect>), SessionError> {
    let mut next = state.clone();
    let effects = next.tick_mut(now_us)?;
    Ok((next, effects))
}

impl SessionState {
    /// `session.new`: validates the preset, builds the run plan and, for
    /// `start: auto` presets, starts the first phase (docs/12 §2).
    pub fn new(
        preset: Preset,
        settings: &SessionSettings,
        config: SessionConfig,
    ) -> Result<(Self, Vec<Effect>), SessionError> {
        preset.validate().map_err(SessionError::InvalidPreset)?;
        let rules = SessionRules {
            pause_stops_timer: preset.pause_stops_timer && settings.pause_stops_timer,
            out_of_window_override: settings.out_of_window_policy,
            discard_undo_us: i64::from(settings.discard_undo_s) * 1_000_000,
        };
        let (initial_target, plan) = build_plan(&preset, &config.target_id);
        let starts_free = preset
            .phases
            .first()
            .is_some_and(|phase| phase.kind == PhaseKind::Free);
        let mut state = Self {
            rules,
            status: SessionStatus::Created,
            now_us: config.created_us,
            preview: settings.preview_mode,
            sighter: settings.start_with_sighters && starts_free,
            preview_changes: SwitchChanges::default(),
            sighter_changes: SwitchChanges::default(),
            current_target_id: initial_target,
            plan,
            current_step: None,
            runs: Vec::new(),
            pauses: Vec::new(),
            shots: Vec::new(),
            rejections: BTreeMap::new(),
            nonconformities: BTreeSet::new(),
            started_us: None,
            ended_us: None,
            discard_at_us: None,
            eliminations: BTreeSet::new(),
            config,
            preset,
        };
        let mut fx = Vec::new();
        if state.preset.start == StartMode::Auto {
            let t = state.now_us;
            state.start_session(t, &mut fx);
        }
        Ok((state, fx))
    }

    /// In-place [`apply`]; transactional (the state is unchanged on error).
    pub fn apply_mut(&mut self, event: &SessionEvent) -> Result<Vec<Effect>, SessionError> {
        let mut next = self.clone();
        let mut fx = Vec::new();
        next.handle(event, &mut fx)?;
        *self = next;
        Ok(fx)
    }

    /// In-place [`tick`].
    pub fn tick_mut(&mut self, now_us: i64) -> Result<Vec<Effect>, SessionError> {
        if now_us < self.now_us {
            return Err(SessionError::TimeWentBackwards {
                now_us: self.now_us,
                t_us: now_us,
            });
        }
        let mut fx = Vec::new();
        self.advance(now_us, &mut fx);
        Ok(fx)
    }

    /// The start of the current preview, µs. `None` when preview is off or
    /// on since the creation of the session (FR-PAR-008).
    pub fn preview_since(&self) -> Option<i64> {
        self.preview_changes.last().filter(|_| self.preview)
    }

    /// The preset phase of plan step `step`, if it is not a target swap.
    pub fn step_phase(&self, step: usize) -> Option<(usize, &Phase)> {
        match self.plan.get(step)? {
            PlanStep::Phase { phase_index, .. } => self
                .preset
                .phases
                .get(*phase_index)
                .map(|p| (*phase_index, p)),
            PlanStep::TargetSwap { .. } => None,
        }
    }

    /// The kind that a shot gets now (FR-SES-005). `None` when the session
    /// accepts no shots now.
    pub fn current_shot_kind(&self) -> Option<ShotKind> {
        let (_, phase) = self.step_phase(self.current_step?)?;
        let kind = phase.shot_kind.filter(|_| phase.accept_shots)?;
        Some(if phase.kind == PhaseKind::Free && self.sighter {
            ShotKind::Sighter
        } else {
            kind
        })
    }

    /// The active run (last run while a step is active).
    pub fn current_run(&self) -> Option<&PhaseRun> {
        self.current_step?;
        self.runs.last()
    }

    /// True when phase timers do not advance right now (docs/12 §2).
    pub fn timer_frozen(&self) -> bool {
        self.status == SessionStatus::Paused && self.rules.pause_stops_timer
    }

    /// Phase-elapsed time of `run` at absolute time `t_us`, excluding pauses
    /// when `pause_stops_timer`, including `timer.skip` jumps.
    pub fn run_elapsed(&self, run: &PhaseRun, t_us: i64) -> i64 {
        let end = run.t_end_us.map_or(t_us, |e| t_us.min(e));
        let mut elapsed = end - run.t_start_us;
        if self.rules.pause_stops_timer {
            elapsed -= self.paused_between(run.t_start_us, end);
        }
        elapsed
            + run
                .skips
                .iter()
                .filter(|s| s.t_us <= end)
                .map(|s| s.amount_us)
                .sum::<i64>()
    }

    /// Paused time overlapping `[from, to)`, open pauses up to `to`.
    pub fn paused_between(&self, from: i64, to: i64) -> i64 {
        self.pauses
            .iter()
            .map(|p| {
                let s = p.start_us.max(from);
                let e = p.end_us.unwrap_or(to).min(to);
                (e - s).max(0)
            })
            .sum()
    }

    /// Phase-elapsed end limit of `run` (duration + extensions, or schedule end).
    pub fn run_limit(&self, run: &PhaseRun) -> Option<i64> {
        if let Some(schedule) = &run.schedule {
            return Some(schedule.end_us);
        }
        let (_, phase) = self.step_phase(run.step)?;
        duration_limit(phase).map(|d| d + run.extended_us)
    }

    pub(crate) fn set_status(&mut self, to: SessionStatus, t: i64, fx: &mut Vec<Effect>) {
        let from = self.status;
        if from != to {
            self.status = to;
            fx.push(Effect::StatusChanged { from, to, t_us: t });
        }
    }

    pub(crate) fn close_pause(&mut self, t: i64) {
        if let Some(p) = self.pauses.last_mut() {
            if p.end_us.is_none() {
                p.end_us = Some(t);
            }
        }
    }

    pub(crate) fn start_session(&mut self, t: i64, fx: &mut Vec<Effect>) {
        self.started_us = Some(t);
        self.set_status(SessionStatus::Running, t, fx);
        self.start_step(0, t, fx);
    }

    pub(crate) fn end_session(&mut self, t: i64, to: SessionStatus, fx: &mut Vec<Effect>) {
        if self.current_step.is_some() {
            self.close_run(t, PhaseEndReason::SessionEnded, fx);
            self.current_step = None;
        }
        self.close_pause(t);
        self.ended_us = Some(t);
        self.set_status(to, t, fx);
    }

    fn start_step(&mut self, step: usize, t: i64, fx: &mut Vec<Effect>) {
        let Some(plan_step) = self.plan.get(step).cloned() else {
            self.current_step = None;
            if self.preset.auto_end {
                self.end_session(t, SessionStatus::Ended, fx);
            }
            return;
        };
        self.current_step = Some(step);
        let mut run = PhaseRun {
            step,
            t_start_us: t,
            t_end_us: None,
            end_reason: None,
            schedule: None,
            extended_us: 0,
            skips: Vec::new(),
            timeline: Vec::new(),
        };
        match plan_step {
            PlanStep::Phase {
                phase_index,
                target_id,
            } => {
                let phase = &self.preset.phases[phase_index];
                let mut draws = Draws::new(self.config.seed, step);
                let (schedule, timeline) = schedule::build(phase, &mut draws);
                fx.push(Effect::PhaseStarted {
                    step,
                    phase_index: Some(phase_index),
                    kind: StepKind::Phase(phase.kind),
                    label: phase.label.clone(),
                    target_id: target_id.clone(),
                    t_us: t,
                });
                if let Some(schedule) = &schedule {
                    fx.push(Effect::ScheduleResolved {
                        step,
                        schedule: schedule.clone(),
                    });
                }
                run.schedule = schedule;
                run.timeline = timeline;
                self.current_target_id = target_id;
            }
            PlanStep::TargetSwap { from, to } => {
                fx.push(Effect::PhaseStarted {
                    step,
                    phase_index: None,
                    kind: StepKind::TargetSwap,
                    label: "target_swap".into(),
                    target_id: to.clone(),
                    t_us: t,
                });
                fx.push(Effect::TargetSwapRequired {
                    step,
                    from,
                    to: to.clone(),
                    t_us: t,
                });
                run.timeline = schedule::target_swap_timeline();
                self.current_target_id = to;
            }
        }
        self.runs.push(run);
    }

    /// Ends the active step and starts the next one at `t`.
    pub(crate) fn finish_step(&mut self, t: i64, reason: PhaseEndReason, fx: &mut Vec<Effect>) {
        let Some(step) = self.current_step else {
            return;
        };
        self.close_run(t, reason, fx);
        self.start_step(step + 1, t, fx);
    }

    fn close_run(&mut self, t: i64, reason: PhaseEndReason, fx: &mut Vec<Effect>) {
        let Some(index) = self.runs.len().checked_sub(1) else {
            return;
        };
        // `phase_end` cues at offset 0 fire whenever the phase ends.
        let step = self.runs[index].step;
        let mut cues = Vec::new();
        for item in &mut self.runs[index].timeline {
            if !item.done && item.anchor == schedule::Anchor::BeforeEnd(0) {
                item.done = true;
                cues.push(item.event.clone());
            }
        }
        for event in cues {
            self.emit_timeline(step, &event, t, fx);
        }
        let run = &mut self.runs[index];
        run.t_end_us = Some(t);
        run.end_reason = Some(reason);
        fx.push(Effect::PhaseEnded {
            step,
            reason,
            t_us: t,
        });
    }

    /// Next absolute time something is due in the active run.
    pub(super) fn next_due(&self) -> Option<i64> {
        if !matches!(self.status, SessionStatus::Running | SessionStatus::Paused)
            || self.timer_frozen()
        {
            return None;
        }
        let run = self.current_run()?;
        let limit = self.run_limit(run);
        let elapsed = self.run_elapsed(run, self.now_us);
        let item_due = run
            .timeline
            .iter()
            .filter(|i| !i.done)
            .filter_map(|i| i.due(limit))
            .min();
        let due = match (item_due, limit) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }?;
        Some(self.now_us + (due - elapsed).max(0))
    }

    /// Moves engine time to `t`, processing everything due on the way.
    pub(crate) fn advance(&mut self, t: i64, fx: &mut Vec<Effect>) {
        while let Some(at) = self.next_due().filter(|at| *at <= t) {
            self.now_us = self.now_us.max(at);
            let now = self.now_us;
            self.process_due(now, fx);
        }
        if self.status == SessionStatus::Discarded {
            if let Some(at) = self.discard_at_us.filter(|at| *at <= t) {
                self.now_us = self.now_us.max(at);
                self.set_status(SessionStatus::Deleted, at, fx);
                fx.push(Effect::DiscardCommitted { t_us: at });
            }
        }
        self.now_us = self.now_us.max(t);
    }

    fn process_due(&mut self, t: i64, fx: &mut Vec<Effect>) {
        let Some(index) = self.runs.len().checked_sub(1) else {
            return;
        };
        let run = &self.runs[index];
        let limit = self.run_limit(run);
        let elapsed = self.run_elapsed(run, t);
        let step = run.step;
        let mut due: Vec<(i64, usize)> = run
            .timeline
            .iter()
            .enumerate()
            .filter(|(_, i)| !i.done)
            .filter_map(|(k, i)| i.due(limit).filter(|d| *d <= elapsed).map(|d| (d, k)))
            .collect();
        due.sort_unstable();
        let mut events = Vec::with_capacity(due.len());
        for (_, k) in due {
            let item = &mut self.runs[index].timeline[k];
            item.done = true;
            events.push(item.event.clone());
        }
        for event in &events {
            self.emit_timeline(step, event, t, fx);
        }
        if limit.is_some_and(|l| elapsed >= l) {
            let reason = if self.runs[index].schedule.is_some() {
                PhaseEndReason::ScheduleComplete
            } else {
                PhaseEndReason::Time
            };
            self.finish_step(t, reason, fx);
        }
    }

    fn emit_timeline(&self, step: usize, event: &TimelineEvent, t: i64, fx: &mut Vec<Effect>) {
        let slot = |k: usize| {
            self.runs
                .last()
                .and_then(|r| r.schedule.as_ref())
                .and_then(|s| s.slots.get(k))
        };
        match event {
            TimelineEvent::Cue {
                signal_type,
                value,
                implicit,
            } => fx.push(Effect::Cue {
                step,
                signal_type: *signal_type,
                value: value.clone(),
                implicit: *implicit,
                t_us: t,
            }),
            TimelineEvent::SeriesStart { series_index } => fx.push(Effect::SeriesStarted {
                step,
                series_index: *series_index,
                t_us: t,
            }),
            TimelineEvent::WindowOpen { slot: k } => {
                if let Some(s) = slot(*k) {
                    fx.push(Effect::WindowOpened {
                        step,
                        series_index: s.series_index,
                        cycle: s.cycle,
                        capacity: s.capacity,
                        t_us: t,
                    });
                }
            }
            TimelineEvent::WindowClose { slot: k } => {
                if let Some(s) = slot(*k) {
                    fx.push(Effect::WindowClosed {
                        step,
                        series_index: s.series_index,
                        cycle: s.cycle,
                        t_us: t,
                    });
                }
            }
        }
    }
}
