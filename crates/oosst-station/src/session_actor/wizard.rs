//! The calibration wizard in the session actor (FR-CAL-007, docs/10 §6,
//! docs/12 §3.5). The actor owns the wizard (A5). The wizard runs inside a
//! camera session in a calibration phase, and the actor gives it the valid
//! camera samples, the audio onsets of the taps and the calibration shots
//! of the session. The REST handler stores an accepted result as a
//! calibration version (`crate::calibration_sync`).
//!
//! In a target-swap break only the single step `scale_lock` runs. The
//! break stays, and the step ends with the break (FR-MOD-008, docs/12
//! §3.4).

use super::view::PhaseInfo;
use super::Actor;
use crate::calibration_sync::WizardStorage;
use oosst_core::geometry::CalibrationParams;
use oosst_core::session::{Command as EngineCommand, PhaseKind, SessionStatus, ShotKind};
use oosst_core::wizard::{
    DeviceInput, OrientationPhase, TaughtShots, TriggerOutcome, Wizard, WizardSample, WizardStep,
    WizardView,
};
use serde::Serialize;
use serde_json::json;

/// The start of the wizard.
#[derive(Clone, Debug)]
pub struct WizardStart {
    /// One step alone; `None` = the chained wizard.
    pub step: Option<WizardStep>,
    pub target_id: String,
    /// The parameters that the camera path applies now.
    pub params: CalibrationParams,
    /// The raw frame size.
    pub width: u32,
    pub height: u32,
    /// Diameter of the black area of the target, mm.
    pub black_diameter_mm: f64,
    /// Calibration shots of the zeroing step (`calibration.mpi_shots`).
    pub mpi_shots: u32,
    /// Ring-8 scoring radius of the target, mm (FR-PAR-012).
    pub large_limit_mm: f64,
    pub storage: WizardStorage,
    /// The camera has no scale for the target yet (FR-CAL-007).
    pub scale_missing: bool,
}

/// A wizard request to the actor.
#[derive(Clone, Debug)]
pub enum WizardRequest {
    Start(Box<WizardStart>),
    Accept,
    /// Accepts `step` after a trigger (FR-CAL-017). Refused when another
    /// step is active, for example after a click at the same time.
    AcceptStep(WizardStep),
    /// The station stored the result that the trigger accepted.
    Triggered {
        step: WizardStep,
        /// The reason of the stored version; `None` without a new version.
        version: Option<String>,
    },
    Retry,
    Skip,
    /// Ends the wizard and its calibration phase.
    Stop,
    Get,
    /// Refuses when the zeroing step is active or comes later.
    ExpectNoZeroing,
    /// Gives a measured value to the active step.
    Measured(Box<WizardMeasured>),
}

/// A value that the station measured for the active step.
#[derive(Clone, Debug)]
pub enum WizardMeasured {
    /// The state of the camera, for the device check.
    Device(DeviceInput),
    /// The taught shots, for the teach step.
    Taught(TaughtShots),
}

/// The last shot sound that a wizard step used (FR-CAL-017).
#[derive(Clone, Debug, Serialize)]
pub struct WizardTrigger {
    pub step: WizardStep,
    /// `accept` is sent when the result is stored.
    pub outcome: TriggerOutcome,
    /// The reason of the stored version (`calibration_versions.reason`).
    pub version: Option<String>,
    /// Number of the used shot sounds in this wizard run.
    pub count: u32,
}

/// What the wizard does with a sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundUse {
    /// The sound is a shot candidate.
    Shot,
    /// The wizard used the sound: a tap, or a trigger.
    Used,
    /// The trigger accepts the result of this step.
    Accept(WizardStep),
}

/// The wizard state for clients (`GET /api/v1/calibration/wizard`, the
/// `calibration.wizard` message on the `state` channel).
#[derive(Clone, Debug, Serialize)]
pub struct WizardState {
    pub active: bool,
    pub session_id: Option<String>,
    pub target_id: Option<String>,
    pub storage: Option<WizardStorage>,
    pub wizard: Option<WizardView>,
    /// The last trigger, `null` before the first one (FR-CAL-017).
    pub trigger: Option<WizardTrigger>,
}

/// The reply to a wizard request.
#[derive(Debug)]
pub struct WizardReply {
    pub state: WizardState,
    /// The accepted parameters, when the request changed them.
    pub changed: Option<CalibrationParams>,
    /// The step that the request accepted.
    pub accepted: Option<WizardStep>,
}

/// The running wizard.
pub(crate) struct WizardRun {
    wizard: Wizard,
    target_id: String,
    storage: WizardStorage,
    /// The step runs in a target-swap break.
    swap: bool,
    trigger: Option<WizardTrigger>,
    /// Number of the used shot sounds.
    triggers: u32,
}

impl WizardRun {
    fn note_trigger(&mut self, step: WizardStep, outcome: TriggerOutcome, version: Option<String>) {
        self.triggers += 1;
        self.trigger = Some(WizardTrigger {
            step,
            outcome,
            version,
            count: self.triggers,
        });
    }
}

impl Actor {
    /// Runs one wizard request (FR-CAL-007).
    pub(crate) fn wizard_request(&mut self, request: WizardRequest) -> Result<WizardReply, String> {
        let mut changed = None;
        let mut accepted = None;
        match request {
            WizardRequest::Get => {}
            WizardRequest::ExpectNoZeroing => self.expect_no_zeroing()?,
            WizardRequest::Start(start) => self.start_wizard(*start)?,
            WizardRequest::Stop => {
                if self.wizard.take().is_none() {
                    return Err("The calibration wizard does not run".to_owned());
                }
                self.end_calibration_phase();
                self.publish_wizard();
            }
            WizardRequest::Measured(measured) => {
                let changed = self.wizard.as_mut().is_some_and(|run| match *measured {
                    WizardMeasured::Device(input) => run.wizard.set_device(input),
                    WizardMeasured::Taught(taught) => run.wizard.set_taught(taught),
                });
                if changed {
                    self.publish_wizard();
                }
            }
            WizardRequest::Triggered { step, version } => {
                if let Some(run) = self.wizard.as_mut() {
                    run.note_trigger(step, TriggerOutcome::Accept, version);
                    self.publish_wizard();
                }
            }
            action => {
                let run = self
                    .wizard
                    .as_mut()
                    .ok_or("The calibration wizard does not run")?;
                let before = run.wizard.params().clone();
                let step = run.wizard.current_step();
                if let WizardRequest::AcceptStep(expected) = action {
                    if step != Some(expected) {
                        return Err("Another wizard step is active".to_owned());
                    }
                }
                match action {
                    WizardRequest::Accept | WizardRequest::AcceptStep(_) => {
                        accepted = step;
                        run.wizard.accept()
                    }
                    WizardRequest::Retry => run.wizard.retry(),
                    _ => run.wizard.skip(),
                }
                .map_err(|error| error.to_string())?;
                // The reason of an earlier trigger is not correct any more.
                run.trigger = None;
                let after = run.wizard.params();
                changed = (*after != before).then(|| after.clone());
                self.publish_wizard();
            }
        }
        Ok(WizardReply {
            state: self.wizard_state(),
            changed,
            accepted,
        })
    }

    fn start_wizard(&mut self, start: WizardStart) -> Result<(), String> {
        let WizardStart {
            step,
            target_id,
            params,
            width,
            height,
            black_diameter_mm,
            mpi_shots,
            large_limit_mm,
            storage,
            scale_missing,
        } = start;
        if self.wizard.is_some() {
            return Err("The calibration wizard runs already".to_owned());
        }
        if self.snapshot.input_mode != "camera" {
            return Err("The calibration wizard needs a camera session".to_owned());
        }
        if self.snapshot.status != "running" {
            return Err("Start or resume the session first".to_owned());
        }
        if self.snapshot.target_id != target_id {
            return Err("The wizard target must be the session target".to_owned());
        }
        self.refresh_clock();
        let swap = self.snapshot.target_swap.is_some();
        if swap {
            // The scale re-lock of a target-swap break (FR-MOD-008).
            if step != Some(WizardStep::ScaleLock) {
                return Err("Only the scale-lock step runs in a target-swap break".to_owned());
            }
        } else {
            self.enter_calibration_phase()?;
        }
        let wizard = match step {
            Some(step) => Wizard::single(step, params, width, height, black_diameter_mm),
            None => Wizard::chain(params, width, height, black_diameter_mm),
        }
        .with_zeroing(mpi_shots, large_limit_mm);
        let wizard = if scale_missing {
            wizard.without_scale()
        } else {
            wizard
        };
        self.wizard_used = true;
        self.wizard = Some(WizardRun {
            wizard,
            target_id,
            storage,
            swap,
            trigger: None,
            triggers: 0,
        });
        self.publish_wizard();
        Ok(())
    }

    /// Refuses a zero change while the wizard still has its zeroing step
    /// (FR-CAL-007, FR-CAL-010). The step adds its result to the zero of the
    /// wizard start, so it would remove the change.
    pub(crate) fn expect_no_zeroing(&self) -> Result<(), String> {
        if self
            .wizard
            .as_ref()
            .is_some_and(|run| run.wizard.zeroing_open())
        {
            return Err(
                "The calibration wizard sets the zero. Finish or stop the wizard first.".to_owned(),
            );
        }
        Ok(())
    }

    /// A free phase changes to a calibration phase (docs/12 §3.5).
    fn enter_calibration_phase(&mut self) -> Result<(), String> {
        self.apply_command(EngineCommand::EnterCalibration)?;
        if let Some(engine) = self.engine.as_ref() {
            self.snapshot.phases = engine
                .preset
                .phases
                .iter()
                .map(|phase| PhaseInfo {
                    label: phase.label.clone(),
                    kind: Some(phase.kind),
                    shot_kind: phase.shot_kind,
                })
                .collect();
        }
        Ok(())
    }

    /// Ends the calibration phase of the session after the wizard, so the
    /// session continues with the next phase.
    fn end_calibration_phase(&mut self) {
        let calibrating = self.engine.as_ref().is_some_and(|engine| {
            matches!(
                engine.status,
                SessionStatus::Running | SessionStatus::Paused
            ) && engine
                .current_step
                .and_then(|step| engine.step_phase(step))
                .is_some_and(|(_, phase)| phase.kind == PhaseKind::Calibration)
        });
        if calibrating {
            self.refresh_clock();
            if let Err(error) = self.apply_command(EngineCommand::NextPhase) {
                tracing::warn!(%error, "calibration phase not ended after the wizard");
            }
        }
    }

    /// The target-swap break ends: its scale-lock step ends too.
    pub(crate) fn drop_swap_wizard(&mut self) {
        if self.wizard.as_ref().is_some_and(|run| run.swap) {
            self.drop_wizard();
        }
    }

    /// The session ends or closes: the wizard ends too.
    pub(crate) fn drop_wizard(&mut self) {
        if self.wizard.take().is_some() {
            self.publish_wizard();
        }
    }

    /// Gives one valid camera sample of the session to the wizard. Sends
    /// the wizard state when the step state changes.
    pub(crate) fn feed_wizard(&mut self, t_us: i64, u_px: f32, v_px: f32, r_px: f32) {
        let Some(run) = self.wizard.as_mut() else {
            return;
        };
        let before = feed_state(&run.wizard);
        run.wizard.feed(WizardSample {
            t_us,
            raw_u_px: f64::from(u_px),
            raw_v_px: f64::from(v_px),
            r_px: f64::from(r_px),
        });
        let after = feed_state(&run.wizard);
        if before != after {
            self.publish_wizard();
        }
    }

    /// Gives one valid sample to the wizard while the camera has no scale
    /// for the target, so the sample has no aim point. The wizard steps up to
    /// the scale lock need only the raw pixels (FR-CAL-007).
    pub(crate) fn feed_wizard_unscaled(
        &mut self,
        (width, height): (u32, u32),
        t_us: i64,
        sample: &oosst_core::vision::AimSample,
    ) {
        let Some(run) = self.wizard.as_mut() else {
            return;
        };
        run.wizard.set_frame(width, height);
        self.feed_wizard(t_us, sample.u_px, sample.v_px, sample.r_px);
    }

    /// A sound during the wizard: a tap of the tap test (FR-CAL-006), a
    /// trigger that accepts the active step (FR-CAL-017), or a shot
    /// candidate. `trigger` is `None` when the sound does not pass the
    /// audio gates of a shot, else it tells if the image quality is good.
    pub(crate) fn wizard_sound(
        &mut self,
        onset_at: std::time::Instant,
        trigger: Option<bool>,
    ) -> SoundUse {
        self.session_time(onset_at)
            .map_or(SoundUse::Shot, |t_us| self.wizard_sound_at(t_us, trigger))
    }

    /// [`Self::wizard_sound`] with the onset on the session clock, µs.
    pub(crate) fn wizard_sound_at(&mut self, t_us: i64, trigger: Option<bool>) -> SoundUse {
        let pause = |run: &WizardRun| run.wizard.trigger_pause(t_us);
        if self.wizard.as_ref().is_some_and(pause) || self.wizard_tap_at(t_us) {
            return SoundUse::Used;
        }
        trigger.map_or(SoundUse::Shot, |image_ok| {
            self.wizard_trigger_at(t_us, image_ok)
        })
    }

    /// A shot sound with the onset on the session clock, µs (FR-CAL-017).
    pub(crate) fn wizard_trigger_at(&mut self, t_us: i64, image_ok: bool) -> SoundUse {
        let Some(run) = self.wizard.as_mut() else {
            return SoundUse::Shot;
        };
        let (Some(step), Some(outcome)) = (
            run.wizard.current_step(),
            run.wizard.trigger(t_us, image_ok),
        ) else {
            return SoundUse::Shot;
        };
        tracing::info!(?step, ?outcome, t_us, "shot sound in a wizard step");
        match outcome {
            TriggerOutcome::Accept => return SoundUse::Accept(step),
            TriggerOutcome::Repeated => {}
            _ => {
                run.note_trigger(step, outcome, None);
                self.publish_wizard();
            }
        }
        SoundUse::Used
    }

    /// The audio onset of a sound, µs on the session clock: the tap-test
    /// step takes it as a tap (FR-CAL-006). Returns true when the wizard
    /// waits for taps, so the sound is not a shot candidate.
    pub(crate) fn wizard_tap_at(&mut self, t_us: i64) -> bool {
        let Some(run) = self.wizard.as_mut().filter(|run| run.wizard.wants_taps()) else {
            return false;
        };
        run.wizard.tap(t_us);
        self.publish_wizard();
        true
    }

    /// A shot of the session: a calibration shot goes to the zeroing step
    /// (FR-CAL-010).
    pub(crate) fn wizard_shot(&mut self, kind: ShotKind, x_mm: f64, y_mm: f64) {
        if kind != ShotKind::Calibration {
            return;
        }
        let used = self
            .wizard
            .as_mut()
            .is_some_and(|run| run.wizard.wants_shots() && run.wizard.shot(x_mm, y_mm));
        if used {
            self.publish_wizard();
        }
    }

    pub(crate) fn wizard_state(&self) -> WizardState {
        match self.wizard.as_ref() {
            Some(run) => WizardState {
                active: true,
                session_id: self.snapshot.session_id.clone(),
                target_id: Some(run.target_id.clone()),
                storage: Some(run.storage.clone()),
                wizard: Some(run.wizard.view()),
                trigger: run.trigger.clone(),
            },
            None => WizardState {
                active: false,
                session_id: self.snapshot.session_id.clone(),
                target_id: None,
                storage: None,
                wizard: None,
                trigger: None,
            },
        }
    }

    /// Sends the wizard state on the `state` channel (docs/17 §3.5). The
    /// tracker measures the radius while the scale-lock step runs.
    pub(crate) fn publish_wizard(&mut self) {
        if let Some(flag) = &self.measure_radius {
            let scale_lock = self
                .wizard
                .as_ref()
                .is_some_and(|run| run.wizard.current_step() == Some(WizardStep::ScaleLock));
            flag.store(scale_lock, std::sync::atomic::Ordering::Release);
        }
        let data = json!(self.wizard_state());
        let t_us = self.clock_us;
        self.emit("calibration.wizard", "state", t_us, data);
    }
}

/// The wizard state that a camera sample can change: the step, the
/// orientation phase and the number of evaluated taps.
fn feed_state(wizard: &Wizard) -> (Option<WizardStep>, Option<OrientationPhase>, usize) {
    let view = wizard.view();
    let taps = view.tap_test.map_or(0, |taps| taps.taps.len());
    (view.current, view.orientation_phase, taps)
}
