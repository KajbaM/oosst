//! The zero of a recorded shot (FR-CAL-010, FR-CAL-011, docs/10 §6.6).
//!
//! A zero change moves only the shots in its scope. The other shots keep
//! their positions, which come from an older zero. A new zero from such a
//! shot must start from the zero of the shot. If it starts from the current
//! zero, the earlier change counts twice.

use super::CorrectionScope;
use crate::AimPosition;

/// A smaller distance is a rounding error (mm).
const NO_LAG_MM: f64 = 1e-9;

/// A zero change that the session already has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppliedCorrection {
    /// Δ of the change (mm).
    pub delta: AimPosition,
    /// Samples at or after this time moved; `None` = the whole session.
    pub from_us: Option<i64>,
    /// The first moved shot, and the session time of the change.
    pub first_shot: usize,
    pub applied_us: i64,
}

impl AppliedCorrection {
    /// True when the shot `number` at `t_us` has the zero of this change: it
    /// moved, or it came later. `time_of` gives the time of a shot number.
    fn reached(&self, t_us: i64, number: usize, time_of: impl Fn(usize) -> Option<i64>) -> bool {
        let Some(from) = self.from_us else {
            return true;
        };
        // A change from now on moved no recorded shot. In another scope, two
        // shots can be in one episode, so the time of the first shot decides.
        let first = if from >= self.applied_us {
            from
        } else {
            time_of(self.first_shot).unwrap_or(from)
        };
        // The number orders the shots of one time, as in the plan.
        (t_us, number) >= (first, self.first_shot)
    }
}

/// The sum of the zero changes in `applied` that the shot `number` at `t_us`
/// does not have: `Z_shot = Z_now − lag`.
pub fn zero_lag(
    t_us: i64,
    number: usize,
    applied: &[AppliedCorrection],
    time_of: impl Fn(usize) -> Option<i64>,
) -> AimPosition {
    let mut lag = AimPosition {
        x_mm: 0.0,
        y_mm: 0.0,
    };
    for change in applied {
        if !change.reached(t_us, number, &time_of) {
            lag = add(lag, change.delta);
        }
    }
    if lag.x_mm.abs() < NO_LAG_MM && lag.y_mm.abs() < NO_LAG_MM {
        lag = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
    }
    lag
}

/// The positions and the start of a group zero (FR-CAL-010).
#[derive(Clone, Debug, PartialEq)]
pub struct GroupZero {
    /// The shots as one zero shows them.
    pub positions: Vec<AimPosition>,
    /// `Z_now − lag` is the zero of `positions`.
    pub lag: AimPosition,
}

/// Gives the shots of a group zero with one zero. `shots` are the recorded
/// positions with their lag, in shot order. For `from_now`, this is the
/// current zero, because no shot moves. For another scope, it is the zero of
/// the last shot, so the moved group is at the aim point.
pub fn group_zero(shots: &[(AimPosition, AimPosition)], scope: CorrectionScope) -> GroupZero {
    let none = AimPosition {
        x_mm: 0.0,
        y_mm: 0.0,
    };
    let from_now = matches!(scope, CorrectionScope::FromNow | CorrectionScope::FromShot);
    let lag = match shots.last() {
        Some((_, lag)) if !from_now => *lag,
        _ => none,
    };
    let positions = shots
        .iter()
        .map(|(position, own)| subtract(add(*position, *own), lag))
        .collect();
    GroupZero { positions, lag }
}

/// `a + b`.
pub fn add(a: AimPosition, b: AimPosition) -> AimPosition {
    AimPosition {
        x_mm: a.x_mm + b.x_mm,
        y_mm: a.y_mm + b.y_mm,
    }
}

/// `a − b`.
pub fn subtract(a: AimPosition, b: AimPosition) -> AimPosition {
    AimPosition {
        x_mm: a.x_mm - b.x_mm,
        y_mm: a.y_mm - b.y_mm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x_mm: f64) -> AimPosition {
        AimPosition { x_mm, y_mm: 0.0 }
    }

    fn change(x_mm: f64, from_us: Option<i64>, first_shot: usize) -> AppliedCorrection {
        AppliedCorrection {
            delta: at(x_mm),
            from_us,
            first_shot,
            applied_us: 100,
        }
    }

    /// The shots 1 to 5 at 10, 20, 30, 110 and 120 µs. Shot 6 is a promoted
    /// sound at 25 µs.
    fn lag(number: usize, applied: &[AppliedCorrection]) -> f64 {
        let times = [10, 20, 30, 110, 120, 25];
        let time_of = |number: usize| times.get(number - 1).copied();
        zero_lag(times[number - 1], number, applied, time_of).x_mm
    }

    #[test]
    fn fr_cal_010_a_shot_lags_by_the_zero_changes_that_did_not_move_it() {
        let from_now = change(2.0, Some(100), 4);
        let from_shot = change(0.5, Some(5), 3);
        let session = change(7.0, None, 1);
        let all = [from_now, from_shot, session];
        let lags: Vec<f64> = (1..=6).map(|number| lag(number, &all)).collect();
        // Shot 3 is in the episode of shot 2, and only shot 3 moved.
        assert_eq!(lags, [2.5, 2.5, 2.0, 0.0, 0.0, 2.5]);
        // A change and its opposite give no lag.
        assert_eq!(lag(1, &[from_now, change(-2.0, Some(100), 4)]), 0.0);
        assert_eq!(lag(1, &[]), 0.0);
    }

    #[test]
    fn fr_cal_010_the_shots_of_a_group_zero_have_one_zero() {
        let shots = [
            (at(3.0), at(-3.0)),
            (at(1.0), at(-1.0)),
            (at(1.0), at(-1.0)),
        ];
        let group = group_zero(&shots, CorrectionScope::FromNow);
        assert_eq!(group.positions, [at(0.0), at(0.0), at(0.0)]);
        assert_eq!(group.lag, at(0.0));
        let group = group_zero(&shots, CorrectionScope::Session);
        assert_eq!(group.positions, [at(1.0), at(1.0), at(1.0)]);
        assert_eq!(group.lag, at(-1.0));
    }
}
