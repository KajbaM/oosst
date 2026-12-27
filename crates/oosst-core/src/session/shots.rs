//! Shot rules: acceptance, kind and window classification, out-of-window
//! policies, quotas, numbering and series (docs/12 §3.1, §3.2, §4).
//!
//! Implements FR-SES-003 (paused rejection), FR-SES-005 (kinds, statuses,
//! `out_of_window` with flag/zero/reject, sighter toggle), FR-SES-006
//! (undo/restore/delete, renumbering), FR-SES-007 (series), FR-SES-011
//! (kind change), FR-MOD-006 (elimination markers), FR-MOD-009 (quotas and
//! extra shots) and FR-PAR-008 (preview rejection).

use super::engine::{PlanStep, SessionState};
use super::events::{
    AuditAction, Command, Effect, PhaseEndReason, RejectReason, SessionError, SessionStatus, Shot,
    ShotId, ShotInput, ShotStatus,
};
use super::preset::{EndCondition, PhaseKind, ShotKind, Windows};
use crate::settings::OutOfWindowPolicy;
use std::collections::BTreeMap;

/// An open rapid-fire window ([`SessionState::rapid_window`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RapidWindow {
    /// The close time of the window on the session clock.
    pub end_us: i64,
    /// The shots that the window still takes, before the shot at the time
    /// of the question.
    pub shots_left: u32,
}

impl SessionState {
    fn reject(&mut self, t: i64, reason: RejectReason, fx: &mut Vec<Effect>) {
        *self.rejections.entry(reason).or_insert(0) += 1;
        fx.push(Effect::ShotRejected { t_us: t, reason });
    }

    /// The run whose time span contains `t` (late decisions may refer to an
    /// already ended run).
    fn run_at(&self, t: i64) -> Option<usize> {
        self.runs
            .iter()
            .rposition(|r| r.t_start_us <= t && r.t_end_us.is_none_or(|e| t < e))
    }

    /// The target of the phase that is active at `t` (docs/12 §3.4): the
    /// face of a shot at `t`, also when its decision comes after a target
    /// change.
    pub fn target_at(&self, t: i64) -> Option<&str> {
        match self.plan.get(self.runs[self.run_at(t)?].step)? {
            PlanStep::Phase { target_id, .. } => Some(target_id),
            PlanStep::TargetSwap { .. } => None,
        }
    }

    /// The newest closed phase that accepted shots: its start, its end and
    /// its target. A decision that comes after the end can still give a
    /// shot of this phase (docs/12 §4, Q-SES-3).
    pub fn last_closed_phase(&self) -> Option<(i64, i64, &str)> {
        self.runs.iter().rev().find_map(|run| {
            let end = run.t_end_us?;
            let (_, phase) = self.step_phase(run.step)?;
            let PlanStep::Phase { target_id, .. } = self.plan.get(run.step)? else {
                return None;
            };
            (phase.accept_shots && phase.shot_kind.is_some()).then_some((
                run.t_start_us,
                end,
                target_id.as_str(),
            ))
        })
    }

    /// The rapid-fire window of a shot at `t` (FR-TRK-006): the open window
    /// has two or more shots, at most `max_shot_us` for each shot, and room
    /// for a shot. `None` in each other case, and when `max_shot_us` is 0.
    pub fn rapid_window(&self, t: i64, max_shot_us: i64) -> Option<RapidWindow> {
        let run_index = self.run_at(t)?;
        let run = &self.runs[run_index];
        let schedule = run.schedule.as_ref()?;
        let elapsed = self.run_elapsed(run, t);
        let slot_index = schedule.open_slot_at(elapsed)?;
        let slot = &schedule.slots[slot_index];
        let rapid = slot.capacity >= 2
            && slot.close_us - slot.open_us <= max_shot_us.saturating_mul(slot.capacity.into());
        let used = self
            .shots
            .iter()
            .filter(|s| s.run == run_index && s.slot == Some(slot_index))
            .filter(|s| s.status != ShotStatus::Deleted)
            .count() as u32;
        let shots_left = slot.capacity.saturating_sub(used);
        (rapid && shots_left > 0).then(|| RapidWindow {
            end_us: t + (slot.close_us - elapsed),
            shots_left,
        })
    }

    /// Non-deleted shots of `run` that count towards its quota: in-window
    /// shots in windowed phases, all shots otherwise (docs/21 Q-MOD-4).
    pub fn quota_count(&self, run: usize) -> u32 {
        let windowed = self.runs[run].schedule.is_some();
        self.shots
            .iter()
            .filter(|s| s.run == run && s.status != ShotStatus::Deleted)
            .filter(|s| !windowed || (s.slot.is_some() && !s.out_of_window))
            .count() as u32
    }

    pub(crate) fn handle_shot(&mut self, t: i64, input: &ShotInput, fx: &mut Vec<Effect>) {
        match self.status {
            SessionStatus::Running => {}
            SessionStatus::Paused => return self.reject(t, RejectReason::Paused, fx),
            // The last phase can end the session while the decision of its
            // last shot is open: the shot time counts (Q-SES-3).
            SessionStatus::Ended if self.ended_us.is_some_and(|end| t < end) => {}
            _ => return self.reject(t, RejectReason::NoSession, fx),
        }
        let in_pause = self
            .pauses
            .iter()
            .any(|p| p.start_us <= t && p.end_us.is_none_or(|e| t < e));
        if in_pause {
            return self.reject(t, RejectReason::Paused, fx);
        }
        if self.preview_changes.at(self.preview, t) {
            return self.reject(t, RejectReason::Preview, fx);
        }
        let Some(run_index) = self.run_at(t) else {
            let reason = if self.started_us.is_some_and(|s| t >= s) {
                RejectReason::PhaseClosed
            } else {
                RejectReason::NoSession
            };
            return self.reject(t, reason, fx);
        };
        let run = &self.runs[run_index];
        let step = run.step;
        let (phase_index, phase, target_id) = match &self.plan[step] {
            PlanStep::Phase {
                phase_index,
                target_id,
            } => (
                *phase_index,
                &self.preset.phases[*phase_index],
                target_id.clone(),
            ),
            PlanStep::TargetSwap { .. } => return self.reject(t, RejectReason::PhaseClosed, fx),
        };
        let Some(phase_kind) = phase.shot_kind.filter(|_| phase.accept_shots) else {
            return self.reject(t, RejectReason::PhaseClosed, fx);
        };
        let kind = if phase.kind == PhaseKind::Free && self.sighter_changes.at(self.sighter, t) {
            ShotKind::Sighter
        } else {
            phase_kind
        };
        let policy = self
            .rules
            .out_of_window_override
            .unwrap_or(phase.out_of_window_policy);
        let elapsed = self.run_elapsed(run, t);
        let (window_index, slot, in_window) = match &run.schedule {
            Some(schedule) => match schedule.open_slot_at(elapsed) {
                Some(k) => {
                    // Occupancy by any non-deleted shot fired in this window;
                    // `renumber` then ranks them in time order.
                    let used = self
                        .shots
                        .iter()
                        .filter(|s| s.run == run_index && s.slot == Some(k))
                        .filter(|s| s.status != ShotStatus::Deleted)
                        .count() as u32;
                    let in_window = used < schedule.slots[k].capacity;
                    (Some(schedule.slots[k].series_index), Some(k), in_window)
                }
                None => (Some(schedule.series_at(elapsed)), None, false),
            },
            // Late decision into a run whose quota is already full: extra shot.
            None => (
                None,
                None,
                phase
                    .quota()
                    .is_none_or(|q| self.quota_count(run_index) < q),
            ),
        };
        let out_of_window = !in_window;
        if out_of_window && policy == OutOfWindowPolicy::Reject {
            return self.reject(t, RejectReason::OutOfWindow, fx);
        }
        let ends_on_shots = phase.ends_on(EndCondition::Shots);
        let quota = phase.quota();
        let markers = match &phase.windows {
            Some(Windows::FinalSeries(w)) => w.elimination_after_shots.clone(),
            _ => Vec::new(),
        };
        let id = ShotId(self.shots.len() as u32);
        self.shots.push(Shot {
            id,
            t_us: t,
            run: run_index,
            phase_index,
            kind,
            status: ShotStatus::scored(input.score),
            out_of_window,
            target_id,
            score: input.score,
            position_mm: input.position_mm,
            number: None,
            series_index: window_index.unwrap_or(1),
            number_in_series: None,
            window_index,
            slot,
            counted_int: 0,
            counted_tenths: 0,
        });
        let changed = self.renumber();
        fx.push(Effect::ShotCreated {
            shot: self.shots[id.0 as usize].clone(),
        });
        self.emit_updates(&changed, Some(id), fx);
        if kind == ShotKind::Match && !markers.is_empty() {
            let n = self.valid_count(ShotKind::Match);
            if markers.contains(&n) && self.eliminations.insert(n) {
                fx.push(Effect::EliminationPoint {
                    after_shot: n,
                    t_us: t,
                });
            }
        }
        let is_current = self.current_step == Some(step) && run_index + 1 == self.runs.len();
        if is_current && ends_on_shots && quota.is_some_and(|q| self.quota_count(run_index) >= q) {
            let end = t.max(self.now_us);
            self.finish_step(end, PhaseEndReason::Shots, fx);
        }
    }

    fn valid_count(&self, kind: ShotKind) -> u32 {
        self.shots
            .iter()
            .filter(|s| s.kind == kind && s.status != ShotStatus::Deleted)
            .count() as u32
    }

    /// The shot that an undo deletes. An excluded shot is not a valid shot
    /// (docs/12 §4).
    pub(crate) fn last_valid_shot(&self) -> Option<&Shot> {
        self.shots
            .iter()
            .filter(|s| !matches!(s.status, ShotStatus::Deleted | ShotStatus::Excluded))
            .max_by_key(|s| (s.t_us, s.id))
    }

    pub(crate) fn edit_shot(
        &mut self,
        t: i64,
        command: &Command,
        fx: &mut Vec<Effect>,
    ) -> Result<(), SessionError> {
        let (id, action) = match command {
            Command::Undo => {
                let last = self.last_valid_shot().ok_or(SessionError::NothingToUndo)?;
                (last.id, AuditAction::Undo)
            }
            Command::Delete { shot_id } => (*shot_id, AuditAction::Delete),
            Command::Restore { shot_id } => (*shot_id, AuditAction::Restore),
            Command::ChangeKind { shot_id, .. } => (*shot_id, AuditAction::ChangeKind),
            Command::Exclude { shot_id } => (*shot_id, AuditAction::Exclude),
            Command::Include { shot_id } => (*shot_id, AuditAction::Include),
            Command::Rescore { shot_id, .. } => (*shot_id, AuditAction::Rescore),
            _ => return Ok(()),
        };
        let shot = self
            .shots
            .get_mut(id.0 as usize)
            .ok_or(SessionError::UnknownShot(id))?;
        match command {
            Command::Undo | Command::Delete { .. } => {
                if shot.status == ShotStatus::Deleted {
                    return Err(SessionError::ShotAlreadyDeleted(id));
                }
                shot.status = ShotStatus::Deleted;
            }
            Command::Restore { .. } => {
                if shot.status != ShotStatus::Deleted {
                    return Err(SessionError::ShotNotDeleted(id));
                }
                shot.status = ShotStatus::scored(shot.score);
            }
            Command::Exclude { .. } => {
                shot.set_excluded(true)?;
            }
            Command::Include { .. } => {
                shot.set_excluded(false)?;
            }
            Command::ChangeKind { kind, .. } => shot.kind = *kind,
            Command::Rescore { input, .. } => {
                shot.score = input.score;
                shot.position_mm = input.position_mm;
                if shot.status != ShotStatus::Deleted && shot.status != ShotStatus::Excluded {
                    shot.status = ShotStatus::scored(input.score);
                }
            }
            _ => {}
        }
        let mut changed = self.renumber();
        let extra_under_reject = self.shots.iter().any(|s| {
            s.status != ShotStatus::Deleted
                && (s.slot.is_some() || s.window_index.is_none())
                && s.out_of_window
                && self.policy_for(s.phase_index) == OutOfWindowPolicy::Reject
        });
        if extra_under_reject {
            // A restore would create an extra shot the reject policy forbids.
            return Err(SessionError::WindowFull(id));
        }
        if !changed.contains(&id) {
            changed.push(id);
        }
        changed.sort_unstable();
        fx.push(Effect::Audit {
            action,
            shot_id: id,
            t_us: t,
        });
        self.emit_updates(&changed, None, fx);
        self.end_phase_if_quota_reached(t, fx);
        Ok(())
    }

    fn policy_for(&self, phase_index: usize) -> OutOfWindowPolicy {
        self.rules
            .out_of_window_override
            .unwrap_or(self.preset.phases[phase_index].out_of_window_policy)
    }

    /// Ends the active phase when an edit (e.g. a restore) completes its quota.
    fn end_phase_if_quota_reached(&mut self, t: i64, fx: &mut Vec<Effect>) {
        let Some((run_index, step)) = self.current_run().map(|r| (self.runs.len() - 1, r.step))
        else {
            return;
        };
        let Some((_, phase)) = self.step_phase(step) else {
            return;
        };
        let reached = phase.ends_on(EndCondition::Shots)
            && phase
                .quota()
                .is_some_and(|q| self.quota_count(run_index) >= q);
        if reached {
            self.finish_step(t, PhaseEndReason::Shots, fx);
        }
    }

    fn emit_updates(&self, changed: &[ShotId], skip: Option<ShotId>, fx: &mut Vec<Effect>) {
        for id in changed {
            if Some(*id) != skip {
                fx.push(Effect::ShotUpdated {
                    shot: self.shots[id.0 as usize].clone(),
                });
            }
        }
    }

    /// Recomputes numbers, series and counted values of every shot
    /// (docs/12 §4); returns the ids whose derived fields changed.
    fn renumber(&mut self) -> Vec<ShotId> {
        let rules: Vec<NumberingRule> = self
            .shots
            .iter()
            .map(|shot| NumberingRule {
                capacity: shot.slot.and_then(|k| {
                    let schedule = self.runs[shot.run].schedule.as_ref()?;
                    schedule.slots.get(k).map(|slot| slot.capacity)
                }),
                quota: self.preset.phases[shot.phase_index].quota(),
                series_size: self.preset.phases[shot.phase_index]
                    .series_size
                    .unwrap_or(0),
                policy: self.policy_for(shot.phase_index),
            })
            .collect();
        renumber_shots(&mut self.shots, &rules)
    }
}

/// The numbering inputs of one shot (docs/12 §3.2, §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberingRule {
    /// The shot count of the window slot of the shot; `None` outside a
    /// window slot. The shot keeps its `out_of_window` flag without it.
    pub capacity: Option<u32>,
    /// The shot quota of a phase without windows. The shots above it are
    /// extra shots. `None` for a phase without a quota, and for a stored
    /// session: its shots keep the `out_of_window` flag.
    pub quota: Option<u32>,
    /// The series size of the phase of the shot; 0 gives one series.
    pub series_size: u32,
    /// The out-of-window policy of the phase of the shot.
    pub policy: OutOfWindowPolicy,
}

/// Recomputes the numbers, series and counted values of `shots` (docs/12
/// §4) with the rule of the same index in `rules`. Returns the ids whose
/// derived fields changed, in order. The session engine uses it after each
/// shot edit, and the station uses it for a stored session (FR-SES-006,
/// FR-SES-011).
///
/// # Panics
/// When `rules` is shorter than `shots`.
pub fn renumber_shots(shots: &mut [Shot], rules: &[NumberingRule]) -> Vec<ShotId> {
    let mut order: Vec<usize> = (0..shots.len()).collect();
    order.sort_by_key(|&i| (shots[i].t_us, shots[i].id));
    let mut per_kind: BTreeMap<ShotKind, u32> = BTreeMap::new();
    let mut per_run_kind: BTreeMap<(usize, ShotKind), u32> = BTreeMap::new();
    let mut per_series: BTreeMap<(usize, ShotKind, u32), u32> = BTreeMap::new();
    let mut per_slot: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    let mut per_run: BTreeMap<usize, u32> = BTreeMap::new();
    let mut changed = Vec::new();
    for i in order {
        let NumberingRule {
            capacity,
            quota,
            series_size,
            policy,
        } = rules[i];
        let shot = &mut shots[i];
        let before = (
            shot.out_of_window,
            shot.number,
            shot.series_index,
            shot.number_in_series,
            shot.counted_int,
            shot.counted_tenths,
        );
        if shot.status == ShotStatus::Deleted {
            shot.number = None;
            shot.number_in_series = None;
        } else {
            let n = per_kind.entry(shot.kind).or_insert(0);
            *n += 1;
            shot.number = Some(*n);
            if shot.window_index.is_none() {
                let m = per_run_kind.entry((shot.run, shot.kind)).or_insert(0);
                *m += 1;
                shot.series_index = (*m - 1).checked_div(series_size).map_or(1, |q| q + 1);
            }
            let k = per_series
                .entry((shot.run, shot.kind, shot.series_index))
                .or_insert(0);
            *k += 1;
            shot.number_in_series = Some(*k);
            // Shots beyond a window's count are extras (docs/12 §3.2),
            // ranked in time order so deletes and restores re-derive them.
            if let (Some(slot), Some(capacity)) = (shot.slot, capacity) {
                let rank = per_slot.entry((shot.run, slot)).or_insert(0);
                shot.out_of_window = *rank >= capacity;
                *rank += 1;
            }
            // The same rule for the quota of a phase without windows: a
            // restore can bring back a shot of a full phase (Q-MOD-4).
            if let (None, Some(quota)) = (shot.window_index, quota) {
                let rank = per_run.entry(shot.run).or_insert(0);
                shot.out_of_window = *rank >= quota;
                *rank += 1;
            }
        }
        (shot.counted_int, shot.counted_tenths) = shot.counted_values(policy);
        let after = (
            shot.out_of_window,
            shot.number,
            shot.series_index,
            shot.number_in_series,
            shot.counted_int,
            shot.counted_tenths,
        );
        if before != after {
            changed.push(shot.id);
        }
    }
    changed.sort_unstable();
    changed
}
