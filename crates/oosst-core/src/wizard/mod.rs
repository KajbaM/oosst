//! Calibration wizard state machine (FR-CAL-007, docs/13 §7.5, docs/10 §6).
//!
//! The wizard runs the calibration steps in a fixed order, or one step
//! alone. It is a pure function of the inputs: raw detections with their
//! frame times and the user actions (accept, retry, skip). The station
//! feeds the inputs and stores the result as a calibration version with
//! the reason `wizard` (A1, A2).
//!
//! Each step starts from the parameters that the earlier steps accepted.
//! A step that measures something gives a result; `accept` applies the
//! result and goes to the next step. The image-quality step only advises:
//! the station measures the frames (docs/10 §6.2), and `accept` passes the
//! step without a parameter change. The device check and the teach step
//! use the values that the station gives. The tap test also uses the audio
//! onsets of the taps, and the zeroing step uses the calibration shots of
//! the session.

mod device;
mod orientation;
mod roll;
mod scale;
mod tap;
mod trigger;
mod zeroing;

pub use device::{DeviceCheck, DeviceInput, TaughtShots};
pub use orientation::{
    move_min_px, Move, OrientationPhase, OrientationResult, OrientationStep, MOVE_FLOOR_RADII,
    MOVE_MIN_RADII, MOVE_ROOM_FRACTION, START_FOLLOW_US, START_STILL_FRACTION, STILL_FRACTION,
    STILL_US,
};
pub use roll::{
    RollPhase, RollResult, RollStep, REPEAT_ADVICE, SWEEP_HOLD_US, SWEEP_MIN_RADII,
    SWEEP_MIN_RATIO, SWEEP_MIN_US, SWEEP_PAUSE_US, SWEEP_REJECT_US, SWEEP_WINDOW_US,
};
pub use scale::{ScaleLockResult, ScaleLockStep, UNSTABLE_ADVICE};
pub use tap::{
    video_onset_us, Tap, TapProblem, TapTestReport, TapTestStep, TapTestView, TAP_BASELINE_US,
    TAP_LEAD_US, TAP_MAX_GAP_US, TAP_MAX_TAPS, TAP_MIN_SPACING_US, TAP_MIN_THRESHOLD_PX,
    TAP_REPEAT_ADVICE, TAP_SEARCH_US,
};
pub use trigger::{
    TriggerOutcome, TRIGGER_HISTORY_US, TRIGGER_MAX_GAP_US, TRIGGER_PAUSE_US, TRIGGER_VIEW_US,
};
pub use zeroing::{
    ZeroingResult, ZeroingStep, ZeroingView, LARGE_ZERO_ADVICE, MPI_SHOTS_DEFAULT, MPI_SHOTS_RANGE,
};

use crate::geometry::{AimPosition, AimTransform, CalibrationParams, ScaleParams};
use crate::settings::ScaleMode;
use serde::{Deserialize, Serialize};

/// One step of the wizard (FR-CAL-007).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WizardStep {
    /// The camera mode, the frame rate, the exposure mode and the flicker.
    DeviceCheck,
    Orientation,
    /// The sharpness, the contrast and the blur (FR-CAL-003).
    ImageQuality,
    ScaleLock,
    Roll,
    TapTest,
    Zeroing,
    /// Teach the live and the dry shot (FR-SHOT-005).
    TeachShots,
}

impl WizardStep {
    /// True for a step that can run before the camera has a scale for the
    /// target: each step up to the scale lock uses only raw pixels.
    pub fn runs_without_scale(self) -> bool {
        matches!(
            self,
            Self::DeviceCheck | Self::Orientation | Self::ImageQuality | Self::ScaleLock
        )
    }

    /// Copies only the result of this step from `accepted` to `current`
    /// (FR-CAL-007). The other values of `current` can be newer than the
    /// start of the wizard, so they stay.
    pub fn copy_result(self, accepted: &CalibrationParams, current: &mut CalibrationParams) {
        match self {
            Self::Orientation => current.orientation = accepted.orientation.clone(),
            Self::ScaleLock => current.scale = accepted.scale.clone(),
            Self::Roll => current.roll_deg = accepted.roll_deg,
            Self::TapTest => current.av_offset_us = accepted.av_offset_us,
            Self::Zeroing => current.zero_mm = accepted.zero_mm,
            Self::DeviceCheck | Self::ImageQuality | Self::TeachShots => {}
        }
    }
}

/// The order of the chained wizard (FR-CAL-007).
pub const STEP_ORDER: [WizardStep; 8] = [
    WizardStep::DeviceCheck,
    WizardStep::Orientation,
    WizardStep::ImageQuality,
    WizardStep::ScaleLock,
    WizardStep::Roll,
    WizardStep::TapTest,
    WizardStep::Zeroing,
    WizardStep::TeachShots,
];

/// The status of one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Active,
    Passed,
    Skipped,
}

/// One valid detection: the raw centre and radius of the target and the
/// frame time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WizardSample {
    /// Frame time, µs on the session clock (A7).
    pub t_us: i64,
    pub raw_u_px: f64,
    pub raw_v_px: f64,
    /// Radius of the black disk, raw px.
    pub r_px: f64,
}

/// An action that the wizard refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardError {
    NoResult,
    /// The step rejected its result; the user must do the step again.
    Rejected,
    Finished,
    /// The camera has no scale for the target, so the later steps cannot
    /// run without the scale lock.
    ScaleNeeded,
}

impl std::fmt::Display for WizardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoResult => "the step has no result to accept",
            Self::Rejected => "the step rejected the result; do the step again",
            Self::Finished => "the wizard is finished",
            Self::ScaleNeeded => {
                "the camera has no scale for this target; the scale lock is necessary"
            }
        })
    }
}

impl std::error::Error for WizardError {}

/// One step and its status, for the view.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StepView {
    pub step: WizardStep,
    pub status: StepStatus,
}

/// The wizard state that the station sends to clients.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WizardView {
    /// True for one step alone.
    pub single: bool,
    pub steps: Vec<StepView>,
    pub current: Option<WizardStep>,
    /// The camera check of the active device step.
    pub device_check: Option<DeviceCheck>,
    pub orientation_phase: Option<OrientationPhase>,
    pub orientation: Option<OrientationResult>,
    /// The scale lock of the active step (FR-CAL-004).
    pub scale_lock: Option<ScaleLockResult>,
    /// The sweep that the roll step waits for (FR-CAL-005).
    pub roll_phase: Option<RollPhase>,
    pub roll: Option<RollResult>,
    /// The taps of the active tap-test step (FR-CAL-006).
    pub tap_test: Option<TapTestView>,
    /// The calibration shots of the active zeroing step (FR-CAL-010).
    pub zeroing: Option<ZeroingView>,
    /// The taught shots, while the teach step is active.
    pub taught: Option<TaughtShots>,
    /// Valid detections that the current step used.
    pub samples_used: u64,
    /// Valid detections that no step used (A10).
    pub samples_unused: u64,
    /// The camera has no scale for the target yet: the user cannot skip the
    /// scale lock (FR-CAL-007).
    pub scale_missing: bool,
    pub finished: bool,
    /// True when the accepted results differ from the start parameters.
    pub changed: bool,
    /// The parameters at the start of the wizard, for the summary.
    pub base: CalibrationParams,
    pub params: CalibrationParams,
}

/// The wizard (FR-CAL-007).
#[derive(Clone, Debug)]
pub struct Wizard {
    single: bool,
    base: CalibrationParams,
    params: CalibrationParams,
    frame: (u32, u32),
    /// Diameter of the black area of the target, mm (R_ref = half).
    black_diameter_mm: f64,
    steps: Vec<StepView>,
    current: usize,
    device: Option<DeviceCheck>,
    taught: TaughtShots,
    orientation: OrientationStep,
    scale_lock: ScaleLockStep,
    roll: RollStep,
    tap_test: TapTestStep,
    zeroing: ZeroingStep,
    /// Calibration shots of the zeroing step.
    mpi_shots: usize,
    /// Ring-8 scoring radius of the target, mm (FR-PAR-012).
    large_limit_mm: f64,
    samples_used: u64,
    samples_unused: u64,
    /// The camera has no scale for the target yet (FR-CAL-007).
    scale_missing: bool,
    /// The target in view, for the trigger (FR-CAL-017).
    in_view: trigger::TargetView,
    /// The last trigger that accepted a step, µs.
    last_trigger_us: Option<i64>,
}

impl Wizard {
    /// The chained wizard: every step in [`STEP_ORDER`]. `width`/`height`
    /// are the raw frame size. `black_diameter_mm` is the diameter of the
    /// black area of the target.
    pub fn chain(
        params: CalibrationParams,
        width: u32,
        height: u32,
        black_diameter_mm: f64,
    ) -> Self {
        Self::with_steps(
            &STEP_ORDER,
            false,
            params,
            (width, height),
            black_diameter_mm,
        )
    }

    /// One step alone.
    pub fn single(
        step: WizardStep,
        params: CalibrationParams,
        width: u32,
        height: u32,
        black_diameter_mm: f64,
    ) -> Self {
        Self::with_steps(&[step], true, params, (width, height), black_diameter_mm)
    }

    fn with_steps(
        steps: &[WizardStep],
        single: bool,
        params: CalibrationParams,
        frame: (u32, u32),
        black_diameter_mm: f64,
    ) -> Self {
        let mut wizard = Self {
            single,
            base: params.clone(),
            params,
            frame,
            black_diameter_mm,
            steps: steps
                .iter()
                .map(|&step| StepView {
                    step,
                    status: StepStatus::Pending,
                })
                .collect(),
            current: 0,
            device: None,
            taught: TaughtShots::default(),
            orientation: OrientationStep::default(),
            scale_lock: ScaleLockStep::default(),
            roll: RollStep::default(),
            tap_test: TapTestStep::default(),
            zeroing: ZeroingStep::default(),
            mpi_shots: MPI_SHOTS_DEFAULT,
            large_limit_mm: f64::INFINITY,
            samples_used: 0,
            samples_unused: 0,
            scale_missing: false,
            in_view: trigger::TargetView::default(),
            last_trigger_us: None,
        };
        wizard.steps[0].status = StepStatus::Active;
        wizard
    }

    /// Sets the zeroing step: `shots` calibration shots (clamped to 3–20)
    /// and the ring-8 scoring radius of the target for the large-change
    /// warning (FR-CAL-010, FR-PAR-012).
    pub fn with_zeroing(mut self, shots: u32, large_limit_mm: f64) -> Self {
        let shots = usize::try_from(shots).unwrap_or(usize::MAX);
        self.mpi_shots = shots.clamp(*MPI_SHOTS_RANGE.start(), *MPI_SHOTS_RANGE.end());
        self.large_limit_mm = large_limit_mm;
        self
    }

    /// Starts without a scale of the camera for the target, as on a new
    /// station. The scale lock is then necessary (FR-CAL-007).
    pub fn without_scale(mut self) -> Self {
        self.scale_missing = true;
        self
    }

    /// Sets the raw frame size of the samples. A wizard without a scale
    /// starts before the station knows it. The other values of the step
    /// stay.
    pub fn set_frame(&mut self, width: u32, height: u32) {
        self.frame = (width, height);
    }

    /// The active step; `None` when the wizard is finished.
    pub fn current_step(&self) -> Option<WizardStep> {
        self.steps.get(self.current).map(|view| view.step)
    }

    /// True while the zeroing step is active or comes later. The step adds
    /// its result to the zero of the wizard start, so the zero must not
    /// change before the end of the step (FR-CAL-010).
    pub fn zeroing_open(&self) -> bool {
        self.steps
            .iter()
            .skip(self.current)
            .any(|view| view.step == WizardStep::Zeroing)
    }

    pub fn is_finished(&self) -> bool {
        self.current >= self.steps.len()
    }

    /// The accepted parameters.
    pub fn params(&self) -> &CalibrationParams {
        &self.params
    }

    /// True when the accepted results differ from the start parameters.
    pub fn changed(&self) -> bool {
        self.params != self.base
    }

    pub fn orientation_result(&self) -> Option<&OrientationResult> {
        self.orientation.result()
    }

    /// Gives the measured state of the camera to the device check. Returns
    /// true when the check changed.
    pub fn set_device(&mut self, input: DeviceInput) -> bool {
        if self.current_step() != Some(WizardStep::DeviceCheck) {
            return false;
        }
        let check = Some(DeviceCheck::new(input, self.frame));
        let changed = self.device != check;
        self.device = check;
        changed
    }

    /// Gives the taught shots of the equipment profile. Returns true when
    /// they changed during the teach step.
    pub fn set_taught(&mut self, taught: TaughtShots) -> bool {
        let changed = self.taught != taught;
        self.taught = taught;
        changed && self.current_step() == Some(WizardStep::TeachShots)
    }

    /// Gives one valid detection to the active step. Returns true when the
    /// step used it.
    pub fn feed(&mut self, sample: WizardSample) -> bool {
        self.in_view.feed(sample.t_us);
        let used = match self.current_step() {
            Some(WizardStep::Orientation) => {
                self.orientation.phase() != OrientationPhase::Done && {
                    let roll_deg = self.params.roll_deg;
                    self.orientation
                        .feed(sample, &self.params.orientation, roll_deg, self.frame);
                    true
                }
            }
            Some(WizardStep::ScaleLock) => self.scale_lock.feed(sample, self.black_diameter_mm),
            Some(WizardStep::Roll) => self
                .camera_transform()
                .is_some_and(|camera| self.roll.feed(sample, &camera)),
            Some(WizardStep::TapTest) => self.tap_test.feed(sample),
            _ => false,
        };
        if used {
            self.samples_used += 1;
        } else {
            self.samples_unused += 1;
        }
        used
    }

    /// True for a sound at `t_us` in the pause after an accepted trigger.
    /// It is the noise of the action: no tap of the next step, and no shot
    /// after the last step.
    pub fn trigger_pause(&self, t_us: i64) -> bool {
        self.last_trigger_us
            .is_some_and(|last| t_us - last < TRIGGER_PAUSE_US)
    }

    /// Gives a shot sound at `t_us` (session clock) to the active step
    /// (FR-CAL-017). `None`: the step does not use the trigger. The scale
    /// lock measures the samples before the trigger. `image_ok` tells that
    /// the station has no advice about the image quality.
    pub fn trigger(&mut self, t_us: i64, image_ok: bool) -> Option<TriggerOutcome> {
        if self.trigger_pause(t_us) {
            return Some(TriggerOutcome::Repeated);
        }
        let step = self.current_step()?;
        if !matches!(
            step,
            WizardStep::Orientation
                | WizardStep::ImageQuality
                | WizardStep::ScaleLock
                | WizardStep::Roll
        ) {
            return None;
        }
        let outcome = if self.in_view.covers(t_us) {
            self.trigger_result(step, t_us, image_ok)
        } else {
            TriggerOutcome::NoTarget
        };
        if outcome == TriggerOutcome::Accept {
            self.last_trigger_us = Some(t_us);
        }
        Some(outcome)
    }

    /// The state of the result of `step` at a trigger.
    fn trigger_result(&mut self, step: WizardStep, t_us: i64, image_ok: bool) -> TriggerOutcome {
        let good = match step {
            WizardStep::Orientation => self
                .orientation
                .result()
                .map(|result| result.proposal.is_some()),
            WizardStep::ScaleLock => {
                if !self.scale_lock.snapshot(t_us, self.black_diameter_mm) {
                    return TriggerOutcome::NoTarget;
                }
                self.scale_lock
                    .result()
                    .map(|result| result.report.stable && result.in_range)
            }
            WizardStep::Roll => self.roll.result().and_then(|result| result.vertical_ok),
            _ => Some(image_ok),
        };
        match good {
            Some(true) => TriggerOutcome::Accept,
            Some(false) => TriggerOutcome::NotGood,
            None => TriggerOutcome::NoResult,
        }
    }

    /// Gives the audio onset of a tap, µs on the session clock, to the
    /// tap-test step (FR-CAL-006). Returns true when the step used it.
    pub fn tap(&mut self, audio_onset_us: i64) -> bool {
        self.current_step() == Some(WizardStep::TapTest) && self.tap_test.tap(audio_onset_us)
    }

    /// True while the tap-test step waits for taps: sounds are taps, not
    /// shots.
    pub fn wants_taps(&self) -> bool {
        self.current_step() == Some(WizardStep::TapTest)
    }

    /// True while the zeroing step waits for calibration shots.
    pub fn wants_shots(&self) -> bool {
        self.current_step() == Some(WizardStep::Zeroing) && self.zeroing.result().is_none()
    }

    /// Gives the position of a calibration shot, nominal mm, to the
    /// zeroing step (FR-CAL-010). Returns true when the step used it.
    pub fn shot(&mut self, x_mm: f64, y_mm: f64) -> bool {
        self.current_step() == Some(WizardStep::Zeroing)
            && self.zeroing.shot(
                AimPosition { x_mm, y_mm },
                self.mpi_shots,
                self.params.zero_mm,
                self.large_limit_mm,
            )
    }

    /// Applies the result of the active step and goes to the next step.
    pub fn accept(&mut self) -> Result<(), WizardError> {
        match self.current_step() {
            None => Err(WizardError::Finished),
            Some(WizardStep::DeviceCheck) => {
                let check = self
                    .device
                    .as_ref()
                    .filter(|check| check.is_measured())
                    .ok_or(WizardError::NoResult)?;
                if !check.passed {
                    return Err(WizardError::Rejected);
                }
                self.advance(StepStatus::Passed);
                Ok(())
            }
            Some(WizardStep::TeachShots) => {
                if !self.taught.any() {
                    return Err(WizardError::NoResult);
                }
                self.advance(StepStatus::Passed);
                Ok(())
            }
            Some(WizardStep::Orientation) => {
                let proposal = self
                    .orientation
                    .result()
                    .and_then(|result| result.proposal.clone())
                    .ok_or(WizardError::NoResult)?;
                self.params.orientation = proposal;
                self.advance(StepStatus::Passed);
                Ok(())
            }
            Some(WizardStep::ScaleLock) => {
                let report = &self
                    .scale_lock
                    .result()
                    .ok_or(WizardError::NoResult)?
                    .report;
                self.params.scale = ScaleParams {
                    mode: ScaleMode::Locked,
                    s_locked: Some(report.s_locked),
                    r_ref_mm: Some(report.r_ref_mm),
                    measured_at: None,
                    frame_px: Some([self.frame.0, self.frame.1]),
                };
                self.scale_missing = false;
                self.advance(StepStatus::Passed);
                Ok(())
            }
            Some(WizardStep::Roll) => {
                let result = self.roll.result().ok_or(WizardError::NoResult)?;
                match result.vertical_ok {
                    None => return Err(WizardError::NoResult),
                    Some(false) => return Err(WizardError::Rejected),
                    Some(true) => self.params.roll_deg = result.roll_deg,
                }
                self.advance(StepStatus::Passed);
                Ok(())
            }
            Some(WizardStep::TapTest) => {
                let result = self.tap_test.result().ok_or(WizardError::NoResult)?;
                let offset = i32::try_from(result.av_offset_us)
                    .ok()
                    .filter(|_| result.accepted)
                    .ok_or(WizardError::Rejected)?;
                self.params.av_offset_us = offset;
                self.advance(StepStatus::Passed);
                Ok(())
            }
            Some(WizardStep::Zeroing) => {
                let result = self.zeroing.result().ok_or(WizardError::NoResult)?;
                self.params.zero_mm = result.zero_mm;
                self.advance(StepStatus::Passed);
                Ok(())
            }
            // The image-quality step only advises (docs/10 §6.2): the
            // station measures the frames, and accept passes the step
            // without a parameter change (FR-CAL-003).
            Some(WizardStep::ImageQuality) => {
                self.advance(StepStatus::Passed);
                Ok(())
            }
        }
    }

    /// Clears the measurement of the active step.
    pub fn retry(&mut self) -> Result<(), WizardError> {
        if self.is_finished() {
            return Err(WizardError::Finished);
        }
        self.reset_step();
        Ok(())
    }

    /// Skips the active step without a change.
    pub fn skip(&mut self) -> Result<(), WizardError> {
        if self.is_finished() {
            return Err(WizardError::Finished);
        }
        if self.scale_missing && !self.single && self.current_step() == Some(WizardStep::ScaleLock)
        {
            return Err(WizardError::ScaleNeeded);
        }
        self.advance(StepStatus::Skipped);
        Ok(())
    }

    fn reset_step(&mut self) {
        self.device = None;
        self.orientation = OrientationStep::default();
        self.scale_lock = ScaleLockStep::default();
        self.roll = RollStep::default();
        self.tap_test = TapTestStep::default();
        self.zeroing = ZeroingStep::default();
        self.samples_used = 0;
    }

    fn advance(&mut self, status: StepStatus) {
        self.steps[self.current].status = status;
        self.current += 1;
        if let Some(next) = self.steps.get_mut(self.current) {
            next.status = StepStatus::Active;
        }
        self.reset_step();
    }

    /// The transform from a raw centre to a_cam in oriented px: the
    /// accepted orientation and lens, scale 1, no roll and no zero
    /// (docs/10 §4.3). `None` for invalid parameters.
    fn camera_transform(&self) -> Option<AimTransform> {
        let mut camera = self.params.clone();
        camera.scale.mode = ScaleMode::Auto;
        camera.roll_deg = 0.0;
        camera.zero_mm = [0.0, 0.0];
        camera
            .aim_transform(self.frame.0, self.frame.1, Some(1.0))
            .ok()
    }

    /// The state for clients.
    pub fn view(&self) -> WizardView {
        let orientation_active = self.current_step() == Some(WizardStep::Orientation);
        WizardView {
            single: self.single,
            steps: self.steps.clone(),
            current: self.current_step(),
            device_check: self.device.clone(),
            orientation_phase: orientation_active.then(|| self.orientation.phase()),
            orientation: self.orientation.result().cloned(),
            scale_lock: self.scale_lock.result().cloned(),
            roll_phase: (self.current_step() == Some(WizardStep::Roll)).then(|| self.roll.phase()),
            roll: self.roll.result().cloned(),
            tap_test: (self.current_step() == Some(WizardStep::TapTest))
                .then(|| self.tap_test.view()),
            zeroing: (self.current_step() == Some(WizardStep::Zeroing))
                .then(|| self.zeroing.view(self.mpi_shots)),
            taught: (self.current_step() == Some(WizardStep::TeachShots)).then_some(self.taught),
            samples_used: self.samples_used,
            samples_unused: self.samples_unused,
            scale_missing: self.scale_missing,
            finished: self.is_finished(),
            changed: self.changed(),
            base: self.base.clone(),
            params: self.params.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_tap;
#[cfg(test)]
mod tests_trigger;
