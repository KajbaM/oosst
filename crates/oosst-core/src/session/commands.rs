//! Command handling of the session engine: lifecycle transitions (docs/12
//! §2, FR-SES-002/003), preview (FR-PAR-008), sighter toggle (FR-SES-005),
//! manual phase end, `timer.skip` / `timer.extend` (docs/17 §3.5) and the
//! ISSF-conformity markers they cause (FR-MOD-007).

use super::engine::{PauseInterval, PlanStep, SessionState, TimeSkip};
use super::events::{
    Command, Effect, NonConformity, PhaseEndReason, SessionError, SessionEvent, SessionStatus,
};
use super::preset::{EndCondition, Phase, PhaseKind, ShotKind};
use crate::settings::OutOfWindowPolicy;

impl SessionState {
    pub(crate) fn handle(
        &mut self,
        event: &SessionEvent,
        fx: &mut Vec<Effect>,
    ) -> Result<(), SessionError> {
        let t = event.t_us;
        if let Command::Shot(input) = &event.command {
            if t > self.now_us {
                self.advance(t, fx);
            }
            self.handle_shot(t, input, fx);
            let now = self.now_us;
            self.advance(now, fx);
            return Ok(());
        }
        if t < self.now_us {
            return Err(SessionError::TimeWentBackwards {
                now_us: self.now_us,
                t_us: t,
            });
        }
        self.advance(t, fx);
        self.handle_command(t, &event.command, fx)?;
        self.advance(t, fx);
        Ok(())
    }

    fn handle_command(
        &mut self,
        t: i64,
        command: &Command,
        fx: &mut Vec<Effect>,
    ) -> Result<(), SessionError> {
        use SessionStatus::{Discarded, Ended, Paused, Recovered, Running};
        // One check for each command: `allows` uses it too (`checks.rs`).
        self.check(t, command)?;
        match command {
            Command::Start => self.start_session(t, fx),
            Command::Cancel => self.set_status(SessionStatus::Cancelled, t, fx),
            Command::Pause => {
                self.pauses.push(PauseInterval {
                    start_us: t,
                    end_us: None,
                });
                if let Some(run) = self.current_run() {
                    let step = run.step;
                    if self
                        .step_phase(step)
                        .is_some_and(|(_, p)| is_timed_match(p))
                    {
                        self.nonconformities
                            .insert(NonConformity::PausedTimedMatch { step });
                    }
                }
                self.set_status(Paused, t, fx);
            }
            Command::Resume => {
                self.close_pause(t);
                self.set_status(Running, t, fx);
            }
            Command::SetPreview { on } => {
                self.preview_changes.set(&mut self.preview, *on, t);
                fx.push(Effect::PreviewChanged { on: *on, t_us: t });
            }
            Command::SetSighter { on } => {
                self.sighter_changes.set(&mut self.sighter, *on, t);
                fx.push(Effect::SighterChanged { on: *on, t_us: t });
            }
            Command::NextPhase => {
                self.finish_step(t, PhaseEndReason::Manual, fx);
            }
            Command::EnterCalibration => self.enter_calibration(t, fx)?,
            Command::ConfirmTargetSwap => {
                self.finish_step(t, PhaseEndReason::TargetConfirmed, fx);
            }
            Command::Skip => self.skip(t, fx)?,
            Command::Extend { added_us } => {
                let step = self.current_step.ok_or(SessionError::NoActivePhase)?;
                if let Some(run) = self.runs.last_mut() {
                    run.extended_us += added_us;
                }
                self.nonconformities
                    .insert(NonConformity::TimeExtended { step });
                fx.push(Effect::TimeExtended {
                    step,
                    added_us: *added_us,
                    t_us: t,
                });
            }
            Command::End => self.end_session(t, Ended, fx),
            Command::MarkRecovered => self.end_session(t, Recovered, fx),
            Command::Discard { .. } => {
                let delete_at_us = t + self.rules.discard_undo_us;
                self.discard_at_us = Some(delete_at_us);
                self.set_status(Discarded, t, fx);
                fx.push(Effect::DiscardScheduled { delete_at_us });
            }
            Command::UndoDiscard => {
                self.discard_at_us = None;
                self.set_status(Ended, t, fx);
                fx.push(Effect::DiscardUndone { t_us: t });
            }
            Command::Undo
            | Command::Restore { .. }
            | Command::Delete { .. }
            | Command::Exclude { .. }
            | Command::Include { .. }
            | Command::ChangeKind { .. }
            | Command::Rescore { .. } => self.edit_shot(t, command, fx)?,
            Command::Shot(_) => {}
        }
        Ok(())
    }

    /// Inserts a calibration phase after the active free phase and a new
    /// run of the free phase after it (docs/12 §3.5). The calibration phase
    /// ends manually. In a calibration phase, the command changes nothing.
    fn enter_calibration(&mut self, t: i64, fx: &mut Vec<Effect>) -> Result<(), SessionError> {
        let step = self.current_step.ok_or(SessionError::NoActivePhase)?;
        let (phase_index, kind) = self
            .step_phase(step)
            .map(|(index, phase)| (index, phase.kind))
            .ok_or(SessionError::CalibrationNotAllowed)?;
        match kind {
            PhaseKind::Calibration => return Ok(()),
            PhaseKind::Free => {}
            _ => return Err(SessionError::CalibrationNotAllowed),
        }
        let calibration = Phase {
            kind: PhaseKind::Calibration,
            label: "Calibration".into(),
            shot_kind: Some(ShotKind::Calibration),
            duration_s: None,
            max_shots: None,
            series_size: None,
            accept_shots: true,
            windows: None,
            end_when: vec![EndCondition::Manual],
            out_of_window_policy: OutOfWindowPolicy::default(),
            signals: Vec::new(),
            target_id: None,
        };
        let calibration_index = match self.preset.phases.iter().position(|p| *p == calibration) {
            Some(index) => index,
            None => {
                self.preset.phases.push(calibration);
                self.preset.phases.len() - 1
            }
        };
        let target_id = self.current_target_id.clone();
        self.plan.splice(
            step + 1..step + 1,
            [
                PlanStep::Phase {
                    phase_index: calibration_index,
                    target_id: target_id.clone(),
                },
                PlanStep::Phase {
                    phase_index,
                    target_id,
                },
            ],
        );
        self.finish_step(t, PhaseEndReason::Manual, fx);
        Ok(())
    }

    /// What `timer.skip` at `t` does: `None` ends the step (a target swap
    /// or a wait phase), `Some(amount_us)` jumps to the next series start.
    pub(crate) fn skip_target(&self, t: i64) -> Result<Option<i64>, SessionError> {
        let step = self.current_step.ok_or(SessionError::NothingToSkip)?;
        let Some((_, phase)) = self.step_phase(step) else {
            return Ok(None);
        };
        if !phase.accept_shots && phase.windows.is_none() {
            return Ok(None);
        }
        let run = self.runs.last().ok_or(SessionError::NothingToSkip)?;
        let elapsed = self.run_elapsed(run, t);
        let next = run
            .schedule
            .as_ref()
            .and_then(|s| s.next_series_start_in_gap(elapsed))
            .ok_or(SessionError::NothingToSkip)?;
        Ok(Some(next - elapsed))
    }

    fn skip(&mut self, t: i64, fx: &mut Vec<Effect>) -> Result<(), SessionError> {
        let step = self.current_step.ok_or(SessionError::NothingToSkip)?;
        let Some(amount_us) = self.skip_target(t)? else {
            // A target swap: timer.skip continues like a confirmation. A
            // wait phase: the skip is a non-conformity (FR-MOD-007).
            if self.step_phase(step).is_some() {
                self.nonconformities
                    .insert(NonConformity::WaitSkipped { step });
            }
            self.finish_step(t, PhaseEndReason::Skipped, fx);
            return Ok(());
        };
        if let Some(run) = self.runs.last_mut() {
            run.skips.push(TimeSkip { t_us: t, amount_us });
        }
        self.nonconformities
            .insert(NonConformity::WaitSkipped { step });
        fx.push(Effect::WaitSkipped {
            step,
            skipped_us: amount_us,
            t_us: t,
        });
        Ok(())
    }
}

/// A match phase with a time limit or windows (docs/12 §2 conformity note).
fn is_timed_match(phase: &Phase) -> bool {
    phase.shot_kind == Some(ShotKind::Match)
        && (phase.duration_s.is_some() || phase.windows.is_some())
}
