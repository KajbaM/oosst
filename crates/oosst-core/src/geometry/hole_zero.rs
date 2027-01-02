//! The zero from the holes of live shots (FR-CAL-013, docs/10 §6.6a).

use crate::AimPosition;
use std::collections::VecDeque;

/// The smallest automatic change of the zero on one axis, nominal mm. A
/// smaller change is below the error of a hole and makes no version.
pub const MIN_HOLE_STEP_MM: f64 = 0.1;

/// Collects the holes of the last shots and gives the next zero:
/// `Z_new = Z_old + λ·median(Δ over the last K shots)` with
/// `Δ = hole − recorded shot`.
///
/// Each hole gives the zero that puts its shot on the hole. The history
/// keeps this zero, not Δ, so a change of the zero between two shots does
/// not count twice.
#[derive(Clone, Debug, Default)]
pub struct HoleZero {
    wanted: VecDeque<AimPosition>,
}

impl HoleZero {
    /// Adds the hole of a shot that was recorded at `shot` with the zero
    /// `shot_zero`. Returns the new zero after `current`, or `None` before
    /// `k` holes and for a step below [`MIN_HOLE_STEP_MM`] on both axes.
    pub fn add(
        &mut self,
        hole: AimPosition,
        shot: AimPosition,
        shot_zero: AimPosition,
        current: AimPosition,
        lambda: f64,
        k: usize,
    ) -> Option<AimPosition> {
        self.wanted.push_back(AimPosition {
            x_mm: shot_zero.x_mm + hole.x_mm - shot.x_mm,
            y_mm: shot_zero.y_mm + hole.y_mm - shot.y_mm,
        });
        let k = k.max(1);
        while self.wanted.len() > k {
            self.wanted.pop_front();
        }
        if self.wanted.len() < k {
            return None;
        }
        let step_x = lambda * (median(self.wanted.iter().map(|zero| zero.x_mm)) - current.x_mm);
        let step_y = lambda * (median(self.wanted.iter().map(|zero| zero.y_mm)) - current.y_mm);
        let large = |step: f64| step.is_finite() && step.abs() >= MIN_HOLE_STEP_MM;
        (large(step_x) || large(step_y)).then_some(AimPosition {
            x_mm: current.x_mm + step_x,
            y_mm: current.y_mm + step_y,
        })
    }

    /// The number of holes in the median.
    pub fn holes(&self) -> usize {
        self.wanted.len()
    }

    /// Starts again, for example with another target or camera.
    pub fn clear(&mut self) {
        self.wanted.clear();
    }
}

fn median(values: impl Iterator<Item = f64>) -> f64 {
    let mut sorted: Vec<f64> = values.collect();
    sorted.sort_unstable_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x_mm: f64, y_mm: f64) -> AimPosition {
        AimPosition { x_mm, y_mm }
    }

    /// docs/10 §6.6: λ = 0.5 and K = 3. The third hole moves the zero by
    /// half of the median, and one wrong hole has no effect.
    #[test]
    fn fr_cal_013_zero_moves_by_lambda_times_the_median_of_k_holes() {
        let mut zero = HoleZero::default();
        let z = at(1.0, -1.0);
        assert_eq!(zero.add(at(4.0, 2.0), at(2.0, 6.0), z, z, 0.5, 3), None);
        assert_eq!(zero.add(at(33.0, 60.0), at(3.0, 1.0), z, z, 0.5, 3), None);
        // Δ = (2, −4), (30, 59), (3, −5): the median is (3, −4).
        let new = zero.add(at(3.0, -5.0), at(0.0, 0.0), z, z, 0.5, 3);
        assert_eq!(new, Some(at(2.5, -3.0)));
        assert_eq!(zero.holes(), 3);
    }

    /// With an even number of holes, the median is the middle of the two
    /// central values.
    #[test]
    fn fr_cal_013_four_holes_have_the_middle_of_two_values() {
        let mut zero = HoleZero::default();
        let z = at(0.0, 0.0);
        for hole in [at(7.0, 0.0), at(1.0, 0.0), at(40.0, 0.0)] {
            assert_eq!(zero.add(hole, z, z, z, 1.0, 4), None);
        }
        assert_eq!(zero.add(at(4.0, 0.0), z, z, z, 1.0, 4), Some(at(5.5, 0.0)));
    }

    /// A step of 0.1 mm on one axis is sufficient. A hole without a
    /// position changes nothing.
    #[test]
    fn fr_cal_013_the_smallest_step_is_a_tenth_of_a_millimetre() {
        let z = at(0.0, 0.0);
        let step = |hole| HoleZero::default().add(hole, z, z, z, 1.0, 1);
        assert_eq!(step(at(0.1, 0.0)), Some(at(0.1, 0.0)));
        assert_eq!(step(at(0.0, -0.1)), Some(at(0.0, -0.1)));
        assert_eq!(step(at(0.09, -0.09)), None);
        assert_eq!(step(at(f64::INFINITY, 0.0)), None);
    }

    /// The shots before a change of the zero keep the zero that they want,
    /// so the zero goes to the correct value and does not go past it.
    #[test]
    fn fr_cal_013_zero_goes_to_the_correct_value_without_overshoot() {
        let correct = at(6.0, -2.0);
        let mut current = at(0.0, 0.0);
        let mut zero = HoleZero::default();
        for shot in 0..12 {
            let aim = at(f64::from(shot % 5) - 2.0, f64::from(shot % 3) - 1.0);
            let recorded = at(aim.x_mm + current.x_mm, aim.y_mm + current.y_mm);
            let hole = at(aim.x_mm + correct.x_mm, aim.y_mm + correct.y_mm);
            if let Some(new) = zero.add(hole, recorded, current, current, 0.5, 3) {
                assert!(new.x_mm <= correct.x_mm + 1e-9 && new.y_mm >= correct.y_mm - 1e-9);
                assert!(new.x_mm > current.x_mm);
                current = new;
            }
        }
        // The last step was below 0.1 mm on both axes.
        assert!((current.x_mm - correct.x_mm).abs() < 0.2, "{current:?}");
        assert!((current.y_mm - correct.y_mm).abs() < 0.2, "{current:?}");
        zero.clear();
        assert_eq!(zero.holes(), 0);
    }
}
