//! The checks of the lifecycle commands (docs/12 §2, FR-SES-002/003/005,
//! FR-PAR-008). `handle_command` runs the check of a command before it
//! changes the state, and `SessionState::allows` runs only the check. So
//! one implementation gives both the result of a command and the actions
//! that the UI offers (A2; NFR-REL-002, OpenSpec change `shot-work-flat`
//! design D3).

use super::engine::{PlanStep, SessionState};
use super::events::{Command, SessionError, SessionEvent, SessionStatus};
use super::preset::{secs_to_us, EndCondition, PhaseKind, MAX_DURATION_S};

impl SessionState {
    fn require(&self, ok: &[SessionStatus], command: &'static str) -> Result<(), SessionError> {
        if ok.contains(&self.status) {
            Ok(())
        } else {
            Err(SessionError::InvalidTransition {
                status: self.status,
                command,
            })
        }
    }

    /// The error of `command` at `t` for the state after `advance(t)`, or
    /// `Ok` when the command is allowed. The commands with a shot id get
    /// only the status check here; `edit_shot` checks the shot.
    pub(crate) fn check(&self, t: i64, command: &Command) -> Result<(), SessionError> {
        use SessionStatus::{Created, Discarded, Ended, Paused, Running};
        match command {
            Command::Start => self.require(&[Created], "start"),
            Command::Cancel => self.require(&[Created], "cancel"),
            Command::Pause => self.require(&[Running], "pause"),
            Command::Resume => self.require(&[Paused], "resume"),
            Command::SetPreview { .. } => self.require(&[Created, Running], "preview"),
            Command::SetSighter { .. } => {
                self.require(&[Created, Running, Paused], "sighter")?;
                let free = self
                    .current_step
                    .and_then(|s| self.step_phase(s))
                    .is_some_and(|(_, p)| p.kind == PhaseKind::Free);
                if free {
                    Ok(())
                } else {
                    Err(SessionError::SighterToggleOutsideFree)
                }
            }
            Command::NextPhase => {
                self.require(&[Running, Paused], "phase.next")?;
                let step = self.current_step.ok_or(SessionError::NoActivePhase)?;
                let (_, phase) = self.step_phase(step).ok_or(SessionError::NoActivePhase)?;
                if phase.ends_on(EndCondition::Manual) {
                    Ok(())
                } else {
                    Err(SessionError::ManualEndNotAllowed)
                }
            }
            Command::EnterCalibration => {
                self.require(&[Running], "calibration.enter")?;
                let step = self.current_step.ok_or(SessionError::NoActivePhase)?;
                match self.step_phase(step).map(|(_, phase)| phase.kind) {
                    Some(PhaseKind::Calibration | PhaseKind::Free) => Ok(()),
                    _ => Err(SessionError::CalibrationNotAllowed),
                }
            }
            Command::ConfirmTargetSwap => {
                self.require(&[Running, Paused], "target.confirm")?;
                let step = self.current_step.ok_or(SessionError::NotATargetSwap)?;
                if matches!(self.plan[step], PlanStep::TargetSwap { .. }) {
                    Ok(())
                } else {
                    Err(SessionError::NotATargetSwap)
                }
            }
            Command::Skip => {
                self.require(&[Running, Paused], "timer.skip")?;
                self.skip_target(t).map(|_| ())
            }
            Command::Extend { added_us } => {
                self.require(&[Running, Paused], "timer.extend")?;
                // The end time of the phase must not overflow, so all
                // extensions of a phase together have a limit.
                let used_us = self.runs.last().map_or(0, |run| run.extended_us);
                let free_us = secs_to_us(MAX_DURATION_S).saturating_sub(used_us);
                if !(1..=free_us).contains(added_us) {
                    return Err(SessionError::InvalidExtension);
                }
                let step = self.current_step.ok_or(SessionError::NoActivePhase)?;
                let extendable = self.step_phase(step).is_some_and(|(_, p)| {
                    p.windows.is_none() && p.duration_s.is_some() && p.ends_on(EndCondition::Time)
                });
                if extendable {
                    Ok(())
                } else {
                    Err(SessionError::NotExtendable)
                }
            }
            Command::End => self.require(&[Running, Paused], "end"),
            Command::MarkRecovered => self.require(&[Created, Running, Paused], "recover"),
            Command::Discard { confirm } => {
                self.require(&[Ended], "discard")?;
                if *confirm {
                    Ok(())
                } else {
                    Err(SessionError::DiscardNotConfirmed)
                }
            }
            Command::UndoDiscard => {
                self.require(&[Discarded], "discard.undo")?;
                if self.discard_at_us.is_some_and(|at| t >= at) {
                    Err(SessionError::DiscardWindowExpired)
                } else {
                    Ok(())
                }
            }
            Command::Undo => {
                self.check_shot_edit()?;
                self.last_valid_shot()
                    .map(|_| ())
                    .ok_or(SessionError::NothingToUndo)
            }
            Command::Restore { .. }
            | Command::Delete { .. }
            | Command::Exclude { .. }
            | Command::Include { .. }
            | Command::ChangeKind { .. }
            | Command::Rescore { .. } => self.check_shot_edit(),
            Command::Shot(_) => Ok(()),
        }
    }

    /// The states in which a shot can change: delete, restore, exclude,
    /// include, change of the kind and a new score (FR-SES-006, FR-CAL-011).
    pub fn check_shot_edit(&self) -> Result<(), SessionError> {
        use SessionStatus::{Ended, Paused, Recovered, Running};
        self.require(&[Running, Paused, Ended, Recovered], "shot edit")
    }

    /// True when `command` at `now_us` would succeed: the same result as
    /// `apply_mut` on a copy, without the copy (NFR-REL-002, design D3).
    /// A shot, a command with a shot id, and a state with due timer work
    /// still use a copy, because their result needs more than the check.
    pub fn allows(&self, command: &Command) -> bool {
        let t = self.now_us;
        let simple = !matches!(
            command,
            Command::Shot(_)
                | Command::Restore { .. }
                | Command::Delete { .. }
                | Command::Exclude { .. }
                | Command::Include { .. }
                | Command::ChangeKind { .. }
                | Command::Rescore { .. }
        );
        let discard_due =
            self.status == SessionStatus::Discarded && self.discard_at_us.is_some_and(|at| at <= t);
        let due = self.next_due().is_some_and(|at| at <= t) || discard_due;
        if simple && !due {
            return self.check(t, command).is_ok();
        }
        self.clone()
            .apply_mut(&SessionEvent::new(t, command.clone()))
            .is_ok()
    }
}
