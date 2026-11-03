//! Short-gap interpolation for metric computations (FR-DET-010,
//! docs/08 §6.3, docs/11 §1).
//!
//! The tracker never invents samples: it emits exactly one sample per
//! frame. Metrics may bridge short gaps; this pure helper derives the
//! metric sample set from a stored stream. Polyline breaks are the
//! tracker's `segment_start` (docs/08 §6.3).

use super::types::{flags, AimSample};
use crate::geometry::InterpolationLimits;

/// Valid samples plus `INTERPOLATED` fills, for metrics only (FR-DET-010,
/// docs/08 §6.3). A run of non-valid samples (rejected, spike) between two
/// valid samples a and b is replaced by linear interpolation at the run's
/// own timestamps when `t_b − t_a ≤ interp_max` (inclusive, docs/21
/// Q-SHOT-3); longer gaps and the stream edges are left out. Frames that
/// were dropped before processing have no sample and are not synthesised.
/// The input must be in stream order; fills keep their `seq` and carry
/// only `INTERPOLATED` (plus `TS_REPAIRED`/`SCALE_UNLOCKED` if set).
pub fn metric_samples(samples: &[AimSample], limits: &InterpolationLimits) -> Vec<AimSample> {
    let mut out = Vec::with_capacity(samples.len());
    let mut last_valid: Option<usize> = None;
    for (index, sample) in samples.iter().enumerate() {
        if !sample.is_valid() {
            continue;
        }
        if let Some(a_index) = last_valid {
            let a = &samples[a_index];
            let span = sample.t_us.saturating_sub(a.t_us);
            if index > a_index + 1 && span > 0 && span <= limits.interp_max_us {
                for missing in &samples[a_index + 1..index] {
                    out.push(interpolated(a, sample, missing));
                }
            }
        }
        out.push(*sample);
        last_valid = Some(index);
    }
    out
}

fn interpolated(a: &AimSample, b: &AimSample, at: &AimSample) -> AimSample {
    let w = (at.t_us.saturating_sub(a.t_us)) as f64 / (b.t_us.saturating_sub(a.t_us)) as f64;
    let lerp = |p: f32, q: f32| (f64::from(p) + (f64::from(q) - f64::from(p)) * w) as f32;
    AimSample {
        t_us: at.t_us,
        seq: at.seq,
        x_mm: lerp(a.x_mm, b.x_mm),
        y_mm: lerp(a.y_mm, b.y_mm),
        u_px: lerp(a.u_px, b.u_px),
        v_px: lerp(a.v_px, b.v_px),
        r_px: lerp(a.r_px, b.r_px),
        conf: 0,
        methods: 0,
        flags: flags::INTERPOLATED | (at.flags & (flags::TS_REPAIRED | flags::SCALE_UNLOCKED)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::TraceSettings;

    const PERIOD: i64 = 10_000;

    fn s(k: i64, valid: bool, x: f32) -> AimSample {
        AimSample {
            t_us: k * PERIOD,
            seq: k as u64,
            x_mm: if valid { x } else { f32::NAN },
            y_mm: if valid { -x } else { f32::NAN },
            u_px: x,
            v_px: x,
            r_px: 10.0,
            conf: 200,
            methods: 1,
            flags: if valid {
                flags::VALID
            } else {
                flags::REJECTED | flags::REJ_JUMP
            },
        }
    }

    #[test]
    fn fr_det_010_short_gaps_are_interpolated_for_metrics_only() {
        let limits = InterpolationLimits::resolve(&TraceSettings::default(), PERIOD).unwrap();
        // 100 fps: interp max 25 ms bridges one missing frame (20 ms span),
        // not two (30 ms).
        let stream = [
            s(0, true, 0.0),
            s(1, false, 0.0),
            s(2, true, 2.0),
            s(3, false, 0.0),
            s(4, false, 0.0),
            s(5, true, 5.0),
            s(6, false, 0.0),
        ];
        let out = metric_samples(&stream, &limits);
        let seqs: Vec<u64> = out.iter().map(|x| x.seq).collect();
        assert_eq!(seqs, [0, 1, 2, 5]);
        let fill = out[1];
        assert_eq!(fill.flags, flags::INTERPOLATED);
        assert!(!fill.is_valid());
        assert_eq!((fill.x_mm, fill.y_mm, fill.u_px), (1.0, -1.0, 1.0));
        assert!(out.iter().all(|x| x.x_mm.is_finite()));
        assert!(metric_samples(&[], &limits).is_empty());
    }
}
