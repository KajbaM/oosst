//! The proposal of an MPI zero after a calibration phase without the wizard
//! (FR-CAL-018, docs/12 §5 `quick_zero_then_free`). The actor only proposes
//! the change. The user applies it with `calib.mpi_zero` and the shot ids of
//! the proposal, or keeps the zero.

use super::view::ShotView;
use super::Actor;
use oosst_core::correction::{group_zero, large_correction_limit_mm, CorrectionScope};
use oosst_core::geometry::mpi_zero_delta;
use oosst_core::session::{PhaseKind, SessionStatus, ShotKind};
use oosst_core::wizard::MPI_SHOTS_RANGE;
use oosst_core::AimPosition;
use serde::{Deserialize, Serialize};

/// The zero change that moves the MPI of the calibration shots to the centre.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ZeroProposal {
    /// The shots of the MPI, in shot order.
    pub shot_ids: Vec<u32>,
    pub dx_mm: f64,
    pub dy_mm: f64,
    /// The change is above the limit of a usual correction (FR-PAR-012).
    pub large: bool,
}

impl Actor {
    /// The proposal for the calibration shots before the current phase.
    /// `None` after the next shot or a zero change, and in a session that
    /// used the wizard: it has its own zeroing step, and its other steps
    /// take shots without an aim at the centre.
    pub(super) fn zero_proposal(&self) -> Option<ZeroProposal> {
        let engine = self.engine.as_ref()?;
        let runs = matches!(
            engine.status,
            SessionStatus::Running | SessionStatus::Paused
        );
        let (_, phase) = engine.step_phase(engine.current_step?)?;
        if !runs || self.wizard_used || phase.kind == PhaseKind::Calibration {
            return None;
        }
        let counted = self.snapshot.shots.iter().rev();
        let counted = counted.filter(|shot| shot.counts_in_statistics());
        let mut shots: Vec<&ShotView> = Vec::new();
        for shot in counted {
            if shot.kind != ShotKind::Calibration
                || shots.len() == *MPI_SHOTS_RANGE.end()
                || shots.last().is_some_and(|last| last.run != shot.run)
            {
                break;
            }
            shots.push(shot);
        }
        shots.reverse();
        let last_us = shots.last()?.t_us;
        let changed = |applied_us: i64| applied_us >= last_us;
        if shots.len() < *MPI_SHOTS_RANGE.start()
            || (self.snapshot.corrections.iter()).any(|change| changed(change.applied_us))
        {
            return None;
        }
        let places: Vec<_> = shots
            .iter()
            .map(|shot| {
                let position = AimPosition {
                    x_mm: shot.x_mm,
                    y_mm: shot.y_mm,
                };
                (position, self.zero_lag(&shot.correction_shot()))
            })
            .collect();
        let group = group_zero(&places, CorrectionScope::FromNow);
        let centre = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let delta = mpi_zero_delta(&group.positions, centre).ok()?;
        let limit = large_correction_limit_mm(self.target.as_ref()?);
        Some(ZeroProposal {
            shot_ids: shots.iter().map(|shot| shot.id).collect(),
            dx_mm: delta.x_mm,
            dy_mm: delta.y_mm,
            large: libm::hypot(delta.x_mm, delta.y_mm) > limit,
        })
    }
}
