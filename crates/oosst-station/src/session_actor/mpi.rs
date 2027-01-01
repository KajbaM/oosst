//! The MPI zero of the session that the actor holds (FR-COACH-008,
//! FR-CAL-010, docs/10 §6.6). The command `calib.mpi_zero` selects shots of
//! the session. The core function of the wizard zeroing step
//! (`mpi_zero_delta`) gives ΔZ = P_aim − MPI with P_aim = (0, 0). The actor
//! applies `Z_new = Z_old + ΔZ` through the path of a manual zero change,
//! with the calibration scope of the command (FR-CAL-014).

use super::{Actor, CommandError};
use oosst_core::correction::{
    add, group_zero, subtract, CorrectionPlan, CorrectionScope, GroupZero,
};
use oosst_core::geometry::{mean_point_of_impact, mpi_zero_delta};
use oosst_core::AimPosition;
use serde::Serialize;

/// The shots of an MPI zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MpiSelection {
    /// The last N valid shots on the target in use, in shot order.
    LastN(usize),
    /// The shots with these ids (`shot_id`, docs/17 §3.6).
    ShotIds(Vec<u32>),
}

/// The result of an MPI zero.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct MpiZero {
    pub correction: CorrectionPlan,
    /// The MPI of the selected shots, nominal mm. For `from_now`, the shots
    /// are where the current zero shows them, also a shot from before a
    /// zero change.
    pub mpi_mm: [f64; 2],
    /// The number of selected shots.
    pub shots: usize,
}

impl Actor {
    /// Runs an MPI zero from `zero_old` with `scope`. A deleted shot is not
    /// part of the MPI, because it is not in the statistics. Each target has
    /// its own zero, so after a target swap the shots on the former target
    /// are not part of it either.
    pub(crate) fn mpi_zero(
        &mut self,
        selection: &MpiSelection,
        zero_old: AimPosition,
        scope: CorrectionScope,
    ) -> Result<MpiZero, CommandError> {
        if self.snapshot.session_id.is_none() {
            return Err(CommandError::state("No session is active"));
        }
        let target = &self.snapshot.target_id;
        let valid: Vec<_> = self
            .snapshot
            .shots
            .iter()
            .filter(|shot| shot.counts_in_statistics() && shot.target_id == *target)
            .collect();
        let selected = match selection {
            MpiSelection::LastN(count) => {
                if valid.len() < *count {
                    return Err(CommandError::state(format!(
                        "The MPI zero needs {count} valid shots. The session has {} on this target.",
                        valid.len()
                    )));
                }
                valid[valid.len() - count..].to_vec()
            }
            MpiSelection::ShotIds(ids) => {
                if let Some(id) = ids.iter().find(|id| !valid.iter().any(|s| s.id == **id)) {
                    return Err(CommandError::new(
                        "not_found",
                        format!("The session has no valid shot with the id {id} on this target"),
                    ));
                }
                let mut shots = valid.clone();
                shots.retain(|shot| ids.contains(&shot.id));
                shots
            }
        };
        // A shot from before a zero change shows the old zero.
        let shots: Vec<_> = selected
            .iter()
            .map(|shot| {
                let position = AimPosition {
                    x_mm: shot.x_mm,
                    y_mm: shot.y_mm,
                };
                (position, self.zero_lag(&shot.correction_shot()))
            })
            .collect();
        let GroupZero { positions, lag } = group_zero(&shots, scope);
        let centre = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let (mpi, delta) = mean_point_of_impact(&positions)
            .and_then(|mpi| Ok((mpi, mpi_zero_delta(&positions, centre)?)))
            .map_err(|error| CommandError::args(format!("No MPI zero: {error:?}")))?;
        let zero_old = subtract(zero_old, lag);
        let correction = self
            .plan_zero(zero_old, add(zero_old, delta), scope)
            .and_then(|plan| self.apply_with_lag(&plan, lag).map(|()| plan))
            .map_err(CommandError::state)?;
        Ok(MpiZero {
            correction,
            mpi_mm: [mpi.x_mm, mpi.y_mm],
            shots: positions.len(),
        })
    }
}
