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
//! result and goes to the next step. Steps without a measurement in this
//! version (image quality, scale lock, roll, tap test, zeroing) can only be
//! skipped.

mod orientation;

pub use orientation::{
    Move, OrientationPhase, OrientationResult, OrientationStep, MOVE_MIN_PX, STILL_FRACTION,
    STILL_US,
};

use crate::geometry::CalibrationParams;
use serde::{Deserialize, Serialize};

/// One step of the wizard (FR-CAL-007).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WizardStep {
    Orientation,
    /// A placeholder for FR-CAL-003 (a Should requirement).
    ImageQuality,
    ScaleLock,
    Roll,
    TapTest,
    Zeroing,
}

/// The order of the chained wizard (FR-CAL-007).
pub const STEP_ORDER: [WizardStep; 6] = [
    WizardStep::Orientation,
    WizardStep::ImageQuality,
    WizardStep::ScaleLock,
    WizardStep::Roll,
    WizardStep::TapTest,
    WizardStep::Zeroing,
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

/// One valid detection: the raw centre of the target and the frame time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WizardSample {
    /// Frame time, µs on the session clock (A7).
    pub t_us: i64,
    pub raw_u_px: f64,
    pub raw_v_px: f64,
}

/// An action that the wizard refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardError {
    NoResult,
    Finished,
}

impl std::fmt::Display for WizardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoResult => "the step has no result to accept",
            Self::Finished => "the wizard is finished",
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
    pub orientation_phase: Option<OrientationPhase>,
    pub orientation: Option<OrientationResult>,
    /// Valid detections that the current step used.
    pub samples_used: u64,
    /// Valid detections that no step used (A10).
    pub samples_unused: u64,
    pub finished: bool,
    /// True when the accepted results differ from the start parameters.
    pub changed: bool,
    pub params: CalibrationParams,
}

/// The wizard (FR-CAL-007).
#[derive(Clone, Debug)]
pub struct Wizard {
    single: bool,
    base: CalibrationParams,
    params: CalibrationParams,
    frame: (u32, u32),
    steps: Vec<StepView>,
    current: usize,
    orientation: OrientationStep,
    samples_used: u64,
    samples_unused: u64,
}

impl Wizard {
    /// The chained wizard: every step in [`STEP_ORDER`]. `width`/`height`
    /// are the raw frame size.
    pub fn chain(params: CalibrationParams, width: u32, height: u32) -> Self {
        Self::with_steps(&STEP_ORDER, false, params, width, height)
    }

    /// One step alone.
    pub fn single(step: WizardStep, params: CalibrationParams, width: u32, height: u32) -> Self {
        Self::with_steps(&[step], true, params, width, height)
    }

    fn with_steps(
        steps: &[WizardStep],
        single: bool,
        params: CalibrationParams,
        width: u32,
        height: u32,
    ) -> Self {
        let mut wizard = Self {
            single,
            base: params.clone(),
            params,
            frame: (width, height),
            steps: steps
                .iter()
                .map(|&step| StepView {
                    step,
                    status: StepStatus::Pending,
                })
                .collect(),
            current: 0,
            orientation: OrientationStep::default(),
            samples_used: 0,
            samples_unused: 0,
        };
        wizard.steps[0].status = StepStatus::Active;
        wizard
    }

    /// The active step; `None` when the wizard is finished.
    pub fn current_step(&self) -> Option<WizardStep> {
        self.steps.get(self.current).map(|view| view.step)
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

    /// Gives one valid detection to the active step. Returns true when the
    /// step used it.
    pub fn feed(&mut self, sample: WizardSample) -> bool {
        let used = match self.current_step() {
            Some(WizardStep::Orientation) => {
                self.orientation.phase() != OrientationPhase::Done && {
                    let roll_deg = self.params.roll_deg;
                    self.orientation
                        .feed(sample, &self.params.orientation, roll_deg, self.frame);
                    true
                }
            }
            _ => false,
        };
        if used {
            self.samples_used += 1;
        } else {
            self.samples_unused += 1;
        }
        used
    }

    /// Applies the result of the active step and goes to the next step.
    pub fn accept(&mut self) -> Result<(), WizardError> {
        match self.current_step() {
            None => Err(WizardError::Finished),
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
            Some(_) => Err(WizardError::NoResult),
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
        self.advance(StepStatus::Skipped);
        Ok(())
    }

    fn reset_step(&mut self) {
        self.orientation = OrientationStep::default();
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

    /// The state for clients.
    pub fn view(&self) -> WizardView {
        let orientation_active = self.current_step() == Some(WizardStep::Orientation);
        WizardView {
            single: self.single,
            steps: self.steps.clone(),
            current: self.current_step(),
            orientation_phase: orientation_active.then(|| self.orientation.phase()),
            orientation: self.orientation.result().cloned(),
            samples_used: self.samples_used,
            samples_unused: self.samples_unused,
            finished: self.is_finished(),
            changed: self.changed(),
            params: self.params.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
