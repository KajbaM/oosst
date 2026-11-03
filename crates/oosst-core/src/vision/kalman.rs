//! Constant-velocity Kalman predictor in pixel space (FR-DET-007,
//! FR-DET-008, docs/08 §6.4).
//!
//! State [u, v, du, dv] with white-acceleration process noise of spectral
//! density `kf.q` (px²/s³). The two axes are independent (isotropic noise,
//! no cross terms), so the 4×4 filter is two exact 2×2 filters. It only
//! places the ROI and feeds the jump gate; it never smooths the output.

/// Measurement noise variance at confidence 1, px² (docs/08 §6.4).
const MEASUREMENT_VAR_PX2: f64 = 0.05;
/// Lower bound on the confidence used to scale the measurement noise, so a
/// zero-confidence measurement cannot produce an infinite variance.
const MIN_MEASUREMENT_CONFIDENCE: f64 = 0.05;
/// Initial velocity variance, (px/s)²: σ = 1000 px/s, i.e. "unknown" for
/// any realistic aiming motion. The first update then sets the velocity
/// from the two positions.
const INITIAL_VELOCITY_VAR: f64 = 1.0e6;

/// One axis: position, velocity and their 2×2 covariance.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Axis {
    pos: f64,
    vel: f64,
    /// [[P_pp, P_pv], [P_pv, P_vv]] (symmetric).
    p: [[f64; 2]; 2],
}

impl Axis {
    fn new(pos: f64, r: f64) -> Self {
        Self {
            pos,
            vel: 0.0,
            p: [[r, 0.0], [0.0, INITIAL_VELOCITY_VAR]],
        }
    }

    /// Time update over `dt` seconds with spectral density `q`.
    fn predicted(&self, dt: f64, q: f64) -> Self {
        let [[a, b], [_, d]] = self.p;
        // F P Fᵀ with F = [[1, dt], [0, 1]], plus Q = q·[[dt³/3, dt²/2], [dt²/2, dt]].
        let dt2 = dt * dt;
        let pp = a + 2.0 * dt * b + dt2 * d + q * dt2 * dt / 3.0;
        let pv = b + dt * d + q * dt2 / 2.0;
        let vv = d + q * dt;
        Self {
            pos: self.pos + self.vel * dt,
            vel: self.vel,
            p: [[pp, pv], [pv, vv]],
        }
    }

    /// Measurement update with position `z` and variance `r`.
    fn corrected(&self, z: f64, r: f64) -> Self {
        let [[a, b], [_, d]] = self.p;
        let s = a + r;
        let (k0, k1) = (a / s, b / s);
        let innovation = z - self.pos;
        Self {
            pos: self.pos + k0 * innovation,
            vel: self.vel + k1 * innovation,
            p: [
                [(1.0 - k0) * a, (1.0 - k0) * b],
                [(1.0 - k0) * b, d - k1 * b],
            ],
        }
    }
}

/// 2-D constant-velocity Kalman filter (FR-DET-007, docs/08 §6.4). Time is
/// each frame's own timestamp in µs (A7), never an assumed frame period.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConstantVelocityKalman {
    t_us: i64,
    axes: [Axis; 2],
}

fn measurement_var(confidence: f64) -> f64 {
    let c = if confidence.is_finite() {
        confidence.clamp(MIN_MEASUREMENT_CONFIDENCE, 1.0)
    } else {
        MIN_MEASUREMENT_CONFIDENCE
    };
    MEASUREMENT_VAR_PX2 / c
}

fn seconds_between(from_us: i64, to_us: i64) -> f64 {
    // Clamp at 0: the filter never runs backwards (timestamps are repaired
    // to be strictly monotonic before they reach it, docs/08 §1).
    to_us.saturating_sub(from_us).max(0) as f64 * 1e-6
}

impl ConstantVelocityKalman {
    /// Starts a filter at a first measurement with zero velocity.
    pub fn new(t_us: i64, u: f64, v: f64, confidence: f64) -> Self {
        let r = measurement_var(confidence);
        Self {
            t_us,
            axes: [Axis::new(u, r), Axis::new(v, r)],
        }
    }

    /// Time of the last measurement.
    pub fn t_us(&self) -> i64 {
        self.t_us
    }

    /// Filtered position at the last measurement.
    pub fn position(&self) -> (f64, f64) {
        (self.axes[0].pos, self.axes[1].pos)
    }

    /// Estimated velocity, px/s.
    pub fn velocity(&self) -> (f64, f64) {
        (self.axes[0].vel, self.axes[1].vel)
    }

    /// Predicted centre at `t_us` without changing the filter (docs/08 §3).
    pub fn predict(&self, t_us: i64) -> (f64, f64) {
        let dt = seconds_between(self.t_us, t_us);
        (
            self.axes[0].pos + self.axes[0].vel * dt,
            self.axes[1].pos + self.axes[1].vel * dt,
        )
    }

    /// Predicted position standard deviation at `t_us`, px (per axis, the
    /// larger of the two).
    pub fn predicted_sigma(&self, t_us: i64, q: f64) -> f64 {
        let dt = seconds_between(self.t_us, t_us);
        let var = self
            .axes
            .iter()
            .map(|axis| axis.predicted(dt, q).p[0][0])
            .fold(0.0, f64::max);
        libm::sqrt(var)
    }

    /// Advances to `t_us` and fuses the measured centre (u, v); the
    /// measurement noise is 0.05 px² divided by the confidence.
    pub fn update(&mut self, t_us: i64, u: f64, v: f64, confidence: f64, q: f64) {
        let dt = seconds_between(self.t_us, t_us);
        let r = measurement_var(confidence);
        self.axes = [
            self.axes[0].predicted(dt, q).corrected(u, r),
            self.axes[1].predicted(dt, q).corrected(v, r),
        ];
        self.t_us = self.t_us.max(t_us);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::KalmanSettings;

    #[test]
    fn fr_det_007_constant_velocity_motion_is_predicted() {
        let q = KalmanSettings::default().q;
        // 300 px/s right, 120 px/s up, 100 fps with ±1 ms timestamp jitter.
        let (vu, vv) = (300.0, -120.0);
        let at = |t_us: i64| {
            (
                100.0 + vu * t_us as f64 * 1e-6,
                200.0 + vv * t_us as f64 * 1e-6,
            )
        };
        let mut kf = ConstantVelocityKalman::new(0, 100.0, 200.0, 1.0);
        let mut t = 0;
        for k in 1..30_i64 {
            t = k * 10_000 + if k % 2 == 0 { 1_000 } else { -1_000 };
            let (u, v) = at(t);
            kf.update(t, u, v, 1.0, q);
        }
        let next = t + 10_000;
        let (pu, pv) = kf.predict(next);
        let (eu, ev) = at(next);
        assert!(
            (pu - eu).abs() < 0.05 && (pv - ev).abs() < 0.05,
            "{pu},{pv}"
        );
        let (du, dv) = kf.velocity();
        assert!((du - vu).abs() < 2.0 && (dv - vv).abs() < 2.0);
        assert_eq!(kf.t_us(), t);
    }

    #[test]
    fn fr_det_007_prediction_does_not_mutate_and_never_runs_backwards() {
        let mut kf = ConstantVelocityKalman::new(1_000, 10.0, 10.0, 1.0);
        kf.update(11_000, 11.0, 10.0, 1.0, 50.0);
        let before = kf;
        assert_eq!(kf.predict(500), kf.position());
        let _ = kf.predict(50_000);
        assert_eq!(kf, before);
        assert!(kf.predicted_sigma(50_000, 50.0) > kf.predicted_sigma(11_000, 50.0));
    }

    #[test]
    fn fr_det_007_low_confidence_measurements_count_less() {
        let mut sure = ConstantVelocityKalman::new(0, 0.0, 0.0, 1.0);
        let mut unsure = sure;
        sure.update(10_000, 1.0, 0.0, 1.0, 50.0);
        sure.update(20_000, 2.0, 0.0, 1.0, 50.0);
        unsure.update(10_000, 1.0, 0.0, 1.0, 50.0);
        unsure.update(20_000, 2.0, 0.0, 0.0, 50.0);
        assert!(sure.position().0 > unsure.position().0);
        let mut nan = sure;
        nan.update(30_000, 3.0, 0.0, f64::NAN, 50.0);
        assert!(nan.position().0.is_finite());
    }
}
