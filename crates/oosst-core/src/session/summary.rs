//! Derived session data: totals by kind, series and phase (FR-SCO-005,
//! FR-SES-007), the session summary (docs/12 §7, FR-SES-004 data,
//! FR-MOD-007), the timer view and upcoming cues (FR-MOD-004, FR-SES-010).
//! All values are integers (A16).

use super::engine::SessionState;
use super::events::{NonConformity, RejectReason, SessionStatus, Shot, ShotStatus, StepKind};
use super::preset::{ShotKind, SignalType};
use super::schedule::TimelineEvent;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Totals over valid shots, using the counted values (docs/16 §4.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub shots: u32,
    pub total_int: u32,
    pub total_tenths: u32,
    pub inner_tens: u32,
    pub out_of_window: u32,
}

impl Totals {
    /// Adds `shot` when it counts in statistics (`valid`).
    pub fn add(&mut self, shot: &Shot) {
        if !shot.status.counts_in_statistics() {
            return;
        }
        self.shots += 1;
        self.total_int += shot.counted_int;
        self.total_tenths += shot.counted_tenths;
        if shot.score.is_some_and(|s| s.inner_ten) && shot.counted_int > 0 {
            self.inner_tens += 1;
        }
        if shot.out_of_window {
            self.out_of_window += 1;
        }
    }
}

/// One derived series row (docs/16 §4.3 `series`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesRow {
    pub run: usize,
    pub phase_index: usize,
    pub kind: ShotKind,
    pub series_index: u32,
    /// Set in windowed phases, where the series is the window.
    pub window_index: Option<u32>,
    pub totals: Totals,
}

/// Totals of one phase run, per shot kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhaseTotals {
    pub run: usize,
    pub phase_index: usize,
    pub label: String,
    pub by_kind: BTreeMap<ShotKind, Totals>,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// Session summary data (docs/12 §7). Metric averages and episodes are
/// computed by the metrics module, not here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub by_kind: BTreeMap<ShotKind, Totals>,
    pub phases: Vec<PhaseTotals>,
    pub series: Vec<SeriesRow>,
    /// Valid shots per kind and integer ring (real score, not counted value).
    pub ring_counts: BTreeMap<ShotKind, BTreeMap<u32, u32>>,
    /// Indices into `series` of the best and worst full match series.
    pub best_match_series: Option<usize>,
    pub worst_match_series: Option<usize>,
    pub deleted_shots: u32,
    pub unscored_shots: u32,
    /// Shots the user excluded from statistics (FR-SES-005). Summaries
    /// stored before this field read 0. The field is left out when it is 0,
    /// so stored summaries keep their form (A12).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub excluded_shots: u32,
    pub out_of_window_shots: u32,
    pub rejected: BTreeMap<RejectReason, u32>,
    pub active_us: i64,
    pub paused_us: i64,
    pub issf_conform: bool,
    pub nonconformities: Vec<NonConformity>,
}

/// Totals per shot kind over the whole session (FR-SCO-005).
pub fn totals_by_kind(state: &SessionState) -> BTreeMap<ShotKind, Totals> {
    totals_by_kind_of(&state.shots)
}

/// Totals per shot kind over a shot list (FR-SCO-005, FR-DATA-007).
pub fn totals_by_kind_of(shots: &[Shot]) -> BTreeMap<ShotKind, Totals> {
    let mut map: BTreeMap<ShotKind, Totals> = BTreeMap::new();
    for shot in shots {
        if shot.status.counts_in_statistics() {
            map.entry(shot.kind).or_default().add(shot);
        }
    }
    map
}

/// Derived series rows, ordered by run, kind and series (FR-SES-007).
pub fn series_rows(state: &SessionState) -> Vec<SeriesRow> {
    series_rows_of(&state.shots)
}

/// Derived series rows of a shot list (FR-SES-007, FR-DATA-007).
/// Calibration shots are in no series (FR-CAL-010).
pub fn series_rows_of(shots: &[Shot]) -> Vec<SeriesRow> {
    let mut map: BTreeMap<(usize, ShotKind, u32), SeriesRow> = BTreeMap::new();
    let in_series = |s: &&Shot| s.status != ShotStatus::Deleted && s.kind != ShotKind::Calibration;
    for shot in shots.iter().filter(in_series) {
        let row = map
            .entry((shot.run, shot.kind, shot.series_index))
            .or_insert_with(|| SeriesRow {
                run: shot.run,
                phase_index: shot.phase_index,
                kind: shot.kind,
                series_index: shot.series_index,
                window_index: shot.window_index,
                totals: Totals::default(),
            });
        row.totals.add(shot);
    }
    map.into_values().collect()
}

/// Totals per phase run and kind (FR-SCO-005).
pub fn phase_totals(state: &SessionState) -> Vec<PhaseTotals> {
    state
        .runs
        .iter()
        .enumerate()
        .filter_map(|(run, r)| {
            let (phase_index, phase) = state.step_phase(r.step)?;
            let mut by_kind: BTreeMap<ShotKind, Totals> = BTreeMap::new();
            for shot in state.shots.iter().filter(|s| s.run == run) {
                if shot.status.counts_in_statistics() {
                    by_kind.entry(shot.kind).or_default().add(shot);
                }
            }
            Some(PhaseTotals {
                run,
                phase_index,
                label: phase.label.clone(),
                by_kind,
            })
        })
        .collect()
}

/// The informative final elimination points emitted so far (FR-MOD-006):
/// match shot numbers in increasing order.
pub fn elimination_points(state: &SessionState) -> Vec<u32> {
    state.eliminations.iter().copied().collect()
}

/// Active session time (excluding pauses) and paused time up to engine time.
pub fn active_and_paused_us(state: &SessionState) -> (i64, i64) {
    let Some(start) = state.started_us else {
        return (0, 0);
    };
    let end = state.ended_us.unwrap_or(state.now_us);
    let paused = state.paused_between(start, end);
    (end - start - paused, paused)
}

/// Builds the session summary (docs/12 §7).
pub fn summary(state: &SessionState) -> SessionSummary {
    let (active_us, paused_us) = active_and_paused_us(state);
    let mut summary = SessionSummary {
        by_kind: BTreeMap::new(),
        phases: phase_totals(state),
        best_match_series: None,
        worst_match_series: None,
        series: Vec::new(),
        ring_counts: BTreeMap::new(),
        deleted_shots: 0,
        unscored_shots: 0,
        excluded_shots: 0,
        out_of_window_shots: 0,
        rejected: state.rejections.clone(),
        active_us,
        paused_us,
        issf_conform: state.nonconformities.is_empty(),
        nonconformities: state.nonconformities.iter().copied().collect(),
    };
    derive_shot_parts(&mut summary, &state.shots);
    summary
}

/// Recompute job (FR-DATA-007, docs/16 §6): rebuilds every shot-derived
/// part of a stored summary from `shots` (totals by kind, phase and
/// series, ring counts, best and worst series, status counts). The parts
/// that come from the session timeline (rejections, active and paused
/// time, conformity) stay as stored. A phase run keeps its stored label.
#[must_use]
pub fn resummarize(previous: &SessionSummary, shots: &[Shot]) -> SessionSummary {
    let mut summary = previous.clone();
    for phase in &mut summary.phases {
        phase.by_kind = totals_by_kind_of(
            &shots
                .iter()
                .filter(|s| s.run == phase.run)
                .cloned()
                .collect::<Vec<_>>(),
        );
    }
    derive_shot_parts(&mut summary, shots);
    summary
}

fn derive_shot_parts(summary: &mut SessionSummary, shots: &[Shot]) {
    let series = series_rows_of(shots);
    let mut ring_counts: BTreeMap<ShotKind, BTreeMap<u32, u32>> = BTreeMap::new();
    for shot in shots.iter().filter(|s| s.status.counts_in_statistics()) {
        *ring_counts
            .entry(shot.kind)
            .or_default()
            .entry(shot.score.map_or(0, |sc| u32::from(sc.score_int)))
            .or_insert(0) += 1;
    }
    let key = |i: &usize| {
        let t = series[*i].totals;
        (t.total_int, t.total_tenths)
    };
    let match_series: Vec<usize> = (0..series.len())
        .filter(|i| series[*i].kind == ShotKind::Match)
        .collect();
    let count = |pred: &dyn Fn(&Shot) -> bool| shots.iter().filter(|s| pred(s)).count() as u32;
    summary.by_kind = totals_by_kind_of(shots);
    summary.best_match_series = match_series.iter().copied().max_by_key(key);
    summary.worst_match_series = match_series.iter().copied().min_by_key(key);
    summary.series = series;
    summary.ring_counts = ring_counts;
    summary.deleted_shots = count(&|s| s.status == ShotStatus::Deleted);
    summary.unscored_shots = count(&|s| s.status == ShotStatus::Unscored);
    summary.excluded_shots = count(&|s| s.status == ShotStatus::Excluded);
    summary.out_of_window_shots = count(&|s| s.out_of_window && s.status != ShotStatus::Deleted);
}

/// Window state for the timer channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowView {
    pub series_index: u32,
    pub cycle: u32,
    pub open: bool,
    /// Time until the window opens (closed) or closes (open), µs.
    pub remaining_us: i64,
}

/// Timer-channel snapshot (docs/17 §3.5 `timer`, FR-SES-010).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerView {
    pub status: SessionStatus,
    pub step: Option<usize>,
    pub kind: Option<StepKind>,
    pub label: Option<String>,
    pub elapsed_us: Option<i64>,
    pub remaining_us: Option<i64>,
    pub window: Option<WindowView>,
    /// Shots still needed to fill the phase quota (FR-LIVE-005); `None`
    /// when the phase has no quota. Older stored views read `None`. The
    /// field is left out when it is `None`, so stored views keep their form
    /// (A12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shots_left: Option<u32>,
    pub timer_running: bool,
    pub active_us: i64,
    pub preview: bool,
    pub sighter: bool,
}

/// Snapshot of phase timer and window state at engine time.
pub fn timer_view(state: &SessionState) -> TimerView {
    let (active_us, _) = active_and_paused_us(state);
    let mut view = TimerView {
        status: state.status,
        step: state.current_step,
        kind: None,
        label: None,
        elapsed_us: None,
        remaining_us: None,
        window: None,
        shots_left: None,
        timer_running: false,
        active_us,
        preview: state.preview,
        sighter: state.sighter,
    };
    let Some(run) = state.current_run() else {
        return view;
    };
    let elapsed = state.run_elapsed(run, state.now_us);
    view.elapsed_us = Some(elapsed);
    view.remaining_us = state.run_limit(run).map(|l| (l - elapsed).max(0));
    view.timer_running = matches!(state.status, SessionStatus::Running) || {
        state.status == SessionStatus::Paused && !state.timer_frozen()
    };
    match state.step_phase(run.step) {
        Some((_, phase)) => {
            view.kind = Some(StepKind::Phase(phase.kind));
            view.label = Some(phase.label.clone());
            let run_index = state.runs.len().saturating_sub(1);
            // A hold drill takes no shots, so it has no shots left to show.
            view.shots_left = phase
                .quota()
                .filter(|&quota| phase.accept_shots && quota > 0)
                .map(|quota| quota.saturating_sub(state.quota_count(run_index)));
        }
        None => {
            view.kind = Some(StepKind::TargetSwap);
            view.label = Some("target_swap".into());
        }
    }
    if let Some(schedule) = &run.schedule {
        view.window = match schedule.open_slot_at(elapsed) {
            Some(k) => {
                let s = &schedule.slots[k];
                Some(WindowView {
                    series_index: s.series_index,
                    cycle: s.cycle,
                    open: true,
                    remaining_us: s.close_us - elapsed,
                })
            }
            None => schedule
                .slots
                .iter()
                .find(|s| s.open_us > elapsed)
                .map(|s| WindowView {
                    series_index: s.series_index,
                    cycle: s.cycle,
                    open: false,
                    remaining_us: s.open_us - elapsed,
                }),
        };
    }
    view
}

/// A cue predicted for absolute time `t_us`, assuming no pause intervenes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpcomingCue {
    pub signal_type: SignalType,
    pub value: String,
    pub t_us: i64,
}

/// Cues of the active phase due within `horizon_us`, so the station can send
/// `signal.cue` ≥ 200 ms ahead (docs/17 §3.5, FR-MOD-004). Empty while the
/// timer is frozen.
pub fn upcoming_cues(state: &SessionState, horizon_us: i64) -> Vec<UpcomingCue> {
    let running = matches!(state.status, SessionStatus::Running | SessionStatus::Paused)
        && !state.timer_frozen();
    let Some(run) = state.current_run().filter(|_| running) else {
        return Vec::new();
    };
    let elapsed = state.run_elapsed(run, state.now_us);
    let limit = state.run_limit(run);
    let mut cues: Vec<UpcomingCue> = run
        .timeline
        .iter()
        .filter(|i| !i.done)
        .filter_map(|i| {
            let due = i.due(limit)?;
            let TimelineEvent::Cue {
                signal_type, value, ..
            } = &i.event
            else {
                return None;
            };
            (due - elapsed <= horizon_us).then(|| UpcomingCue {
                signal_type: *signal_type,
                value: value.clone(),
                t_us: state.now_us + (due - elapsed).max(0),
            })
        })
        .collect();
    cues.sort_by_key(|c| c.t_us);
    cues
}
