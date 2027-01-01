//! Averages of metrics that are directions (FR-MET-005, docs/11 §4).
//!
//! A direction starts again after its period, so the sum of the values says
//! nothing: shots at 359° and 1° are both at 12 o'clock, but the sum gives
//! 180°, 6 o'clock. The mean is the direction of the sum of the unit
//! vectors, and a deviation is the shortest turn from the mean.

/// The metrics that are directions, with their period. The axis of an
/// ellipse is the same after half a turn.
pub const DIRECTIONS: &[(&str, f64)] = &[
    ("dir_deg", 360.0),
    ("rel_dir_deg", 360.0),
    ("hold_ellipse_angle_deg", 180.0),
];

/// The period of a metric that is a direction, or `None` for a metric with
/// ordinary numbers.
#[must_use]
pub fn period_deg(key: &str) -> Option<f64> {
    DIRECTIONS
        .iter()
        .find(|(direction, _)| *direction == key)
        .map(|(_, period)| *period)
}

/// The sum of directions as unit vectors, on the full circle.
#[derive(Clone, Copy, Debug, Default)]
pub struct AngleSum {
    sin: f64,
    cos: f64,
    n: f64,
}

impl AngleSum {
    /// Adds the direction `value` with the weight `count`.
    pub fn add(&mut self, value: f64, count: f64, period: f64) {
        let turn = (value / period * 360.0).to_radians();
        self.sin += libm::sin(turn) * count;
        self.cos += libm::cos(turn) * count;
        self.n += count;
    }

    /// The mean direction in `[0, period)`, or `None` when the directions
    /// cancel out, for example 0° and 180°.
    #[must_use]
    pub fn mean(&self, period: f64) -> Option<f64> {
        if libm::hypot(self.sin, self.cos) <= 1e-9 * self.n {
            return None;
        }
        let mean = libm::atan2(self.sin, self.cos).to_degrees() / 360.0 * period;
        Some(wrap(mean, period))
    }
}

/// `value` in `[0, period)`.
fn wrap(value: f64, period: f64) -> f64 {
    let wrapped = value.rem_euclid(period);
    // A negative value near zero gives the period itself.
    if wrapped >= period {
        0.0
    } else {
        wrapped
    }
}

/// The shortest turn from `from` to `to`, in `(-period / 2, period / 2]`.
#[must_use]
pub fn turn(from: f64, to: f64, period: f64) -> f64 {
    let turn = wrap(to - from, period);
    if turn > period / 2.0 {
        turn - period
    } else {
        turn
    }
}

/// The mean of `values`: the mean direction when `period` is set.
#[must_use]
pub fn mean(values: &[f64], period: Option<f64>) -> Option<f64> {
    let Some(period) = period else {
        return (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64);
    };
    let mut sum = AngleSum::default();
    for value in values {
        sum.add(*value, 1.0, period);
    }
    sum.mean(period)
}

/// `a - b` of a metric: the shortest turn from `b` to `a` for a direction.
#[must_use]
pub fn difference(key: &str, a: f64, b: f64) -> f64 {
    period_deg(key).map_or(a - b, |period| turn(b, a, period))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_met_005_each_metric_in_degrees_has_a_period() {
        for metric in super::super::definitions() {
            assert_eq!(
                metric.unit == "deg",
                period_deg(metric.key).is_some(),
                "{}",
                metric.key
            );
        }
    }

    #[test]
    fn fr_met_005_mean_of_directions() {
        let near = |values: &[f64], period: f64, expected: f64| {
            let mean = mean(values, Some(period)).expect("mean");
            assert!(turn(expected, mean, period).abs() < 1e-9, "{mean}");
            assert!((0.0..period).contains(&mean), "{mean}");
        };
        near(&[359.0, 1.0], 360.0, 0.0);
        near(&[350.0, 20.0, 5.0], 360.0, 5.0);
        near(&[80.0, 100.0], 360.0, 90.0);
        // The axis at 178° is 4° away from the axis at 2°.
        near(&[178.0, 2.0], 180.0, 0.0);
        near(&[85.0, 95.0], 180.0, 90.0);
        assert_eq!(mean(&[0.0, 180.0], Some(360.0)), None);
        assert_eq!(mean(&[0.0, 90.0], Some(180.0)), None);
        assert_eq!(mean(&[], Some(360.0)), None);
        assert_eq!(mean(&[1.0, 2.0], None), Some(1.5));
    }

    #[test]
    fn fr_hist_005_difference_of_directions_is_the_shortest_turn() {
        assert_eq!(difference("dir_deg", 10.0, 350.0), 20.0);
        assert_eq!(difference("dir_deg", 350.0, 10.0), -20.0);
        assert_eq!(difference("dir_deg", 190.0, 10.0), 180.0);
        assert_eq!(difference("hold_ellipse_angle_deg", 5.0, 175.0), 10.0);
        assert_eq!(difference("da_mm", 5.0, 175.0), -170.0);
    }
}
