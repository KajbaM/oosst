//! Zeroing step of the calibration wizard: the group (MPI) zero
//! (FR-CAL-010, docs/10 §6.6).
//!
//! The user aims at the centre and fires N calibration shots (default 5,
//! range 3–20). The shots are in a calibration phase, so they have the
//! kind `calibration` and are not in the results. After N shots the step
//! proposes `Z_new = Z_old + (P_aim − MPI)` with P_aim = (0, 0). A change
//! of more than the ring-8 scoring radius gives a warning (FR-PAR-012).

use crate::geometry::{mean_point_of_impact, mpi_zero_delta, AimPosition};
use serde::Serialize;

/// Default number of calibration shots (`calibration.mpi_shots`).
pub const MPI_SHOTS_DEFAULT: usize = 5;
/// Range of the number of calibration shots.
pub const MPI_SHOTS_RANGE: std::ops::RangeInclusive<usize> = 3..=20;

/// The warning of a large zero change (FR-PAR-012).
pub const LARGE_ZERO_ADVICE: &str = "The zero changes by more than the ring-8 radius. The \
camera mount can have moved. Do the calibration wizard again before you apply a large change.";

/// The result of the step.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ZeroingResult {
    pub mpi_mm: [f64; 2],
    /// ΔZ = P_aim − MPI.
    pub delta_mm: [f64; 2],
    /// Z_new = Z_old + ΔZ.
    pub zero_mm: [f64; 2],
    /// |ΔZ| is more than the ring-8 scoring radius (FR-PAR-012).
    pub large: bool,
    pub warning: Option<&'static str>,
}

/// The state of the step for clients.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ZeroingView {
    /// The number of calibration shots of the step.
    pub required: usize,
    /// The positions of the calibration shots, nominal mm.
    pub shots: Vec<[f64; 2]>,
    pub result: Option<ZeroingResult>,
}

/// The state of the zeroing step.
#[derive(Clone, Debug, Default)]
pub struct ZeroingStep {
    shots: Vec<AimPosition>,
    result: Option<ZeroingResult>,
}

impl ZeroingStep {
    pub fn result(&self) -> Option<&ZeroingResult> {
        self.result.as_ref()
    }

    pub fn view(&self, required: usize) -> ZeroingView {
        ZeroingView {
            required,
            shots: self.shots.iter().map(|s| [s.x_mm, s.y_mm]).collect(),
            result: self.result.clone(),
        }
    }

    /// Adds one calibration shot. Returns true when the step used it.
    /// `large_limit_mm` is the ring-8 scoring radius of the target.
    pub fn shot(
        &mut self,
        position: AimPosition,
        required: usize,
        zero_old_mm: [f64; 2],
        large_limit_mm: f64,
    ) -> bool {
        if self.shots.len() >= required || mean_point_of_impact(&[position]).is_err() {
            return false;
        }
        self.shots.push(position);
        if self.shots.len() < required {
            return true;
        }
        let centre = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let (Ok(mpi), Ok(delta)) = (
            mean_point_of_impact(&self.shots),
            mpi_zero_delta(&self.shots, centre),
        ) else {
            return true;
        };
        let large = libm::hypot(delta.x_mm, delta.y_mm) > large_limit_mm;
        self.result = Some(ZeroingResult {
            mpi_mm: [mpi.x_mm, mpi.y_mm],
            delta_mm: [delta.x_mm, delta.y_mm],
            zero_mm: [zero_old_mm[0] + delta.x_mm, zero_old_mm[1] + delta.y_mm],
            large,
            warning: large.then_some(LARGE_ZERO_ADVICE),
        });
        true
    }
}
