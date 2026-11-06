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
            _ => return self.reject(t, RejectReason::NoSession, fx),
        }
        let in_pause = self
            .pauses
            .iter()
            .any(|p| p.start_us <= t && p.end_us.is_none_or(|e| t < e));
        if in_pause {
            return self.reject(t, RejectReason::Paused, fx);
        }
        if self.preview {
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
        let kind = if phase.kind == PhaseKind::Free && self.sighter {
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
            status: if input.score.is_some() {
                ShotStatus::Valid
            } else {
                ShotStatus::Unscored
            },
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

    pub(crate) fn edit_shot(
        &mut self,
        t: i64,
        command: &Command,
        fx: &mut Vec<Effect>,
    ) -> Result<(), SessionError> {
        let (id, action) = match command {
            Command::Undo => {
                let last = self
                    .shots
                    .iter()
                    .filter(|s| s.status != ShotStatus::Deleted)
                    .max_by_key(|s| (s.t_us, s.id))
                    .ok_or(SessionError::NothingToUndo)?;
                (last.id, AuditAction::Undo)
            }
            Command::Delete { shot_id } => (*shot_id, AuditAction::Delete),
            Command::Restore { shot_id } => (*shot_id, AuditAction::Restore),
            Command::ChangeKind { shot_id, .. } => (*shot_id, AuditAction::ChangeKind),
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
                shot.status = if shot.score.is_some() {
                    ShotStatus::Valid
                } else {
                    ShotStatus::Unscored
                };
            }
            Command::ChangeKind { kind, .. } => shot.kind = *kind,
            Command::Rescore { input, .. } => {
                shot.score = input.score;
                shot.position_mm = input.position_mm;
                if shot.status != ShotStatus::Deleted && shot.status != ShotStatus::Excluded {
                    shot.status = if input.score.is_some() {
                        ShotStatus::Valid
                    } else {
                        ShotStatus::Unscored
                    };
                }
            }
            _ => {}
        }
        let mut changed = self.renumber();
        let extra_under_reject = self.shots.iter().any(|s| {
            s.status != ShotStatus::Deleted
                && s.slot.is_some()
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
        let mut order: Vec<usize> = (0..self.shots.len()).collect();
        order.sort_by_key(|&i| (self.shots[i].t_us, self.shots[i].id));
        let mut per_kind: BTreeMap<ShotKind, u32> = BTreeMap::new();
        let mut per_run_kind: BTreeMap<(usize, ShotKind), u32> = BTreeMap::new();
        let mut per_series: BTreeMap<(usize, ShotKind, u32), u32> = BTreeMap::new();
        let mut per_slot: BTreeMap<(usize, usize), u32> = BTreeMap::new();
        let mut changed = Vec::new();
        for i in order {
            let capacity = self.shots[i].slot.and_then(|k| {
                let schedule = self.runs[self.shots[i].run].schedule.as_ref()?;
                schedule.slots.get(k).map(|slot| slot.capacity)
            });
            let series_size = self.preset.phases[self.shots[i].phase_index]
                .series_size
                .unwrap_or(0);
            let policy = self.policy_for(self.shots[i].phase_index);
            let shot = &mut self.shots[i];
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
            }
            let counts = shot.status == ShotStatus::Valid
                && !(shot.out_of_window && policy == OutOfWindowPolicy::Zero);
            let (int, tenths) = match (counts, shot.score) {
                (true, Some(s)) => (u32::from(s.score_int), u32::from(s.score_tenths)),
                _ => (0, 0),
            };
            shot.counted_int = int;
            shot.counted_tenths = tenths;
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
}
