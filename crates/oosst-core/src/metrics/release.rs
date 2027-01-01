//! Release analysis at the shot (FR-MET-003, docs/11 §3.2): the analyzer
//! `core.release`.

use super::analyzers::{AnalysisWindow, ShotAnalyzer, ShotContext};
use super::registry::{analyzer_ids, MetricValues};
use super::window::{smoothed_within, weighted_mean_distance, Samples};
use super::{shift_curve_of, MetricParams};
use crate::{display::ring_width, geometry::direction_deg, AimPosition};

/// The release speed uses the last 3 segments before the shot.
const RELEASE_SEGMENTS: usize = 3;
/// `coord_slope` fits R(t) over W[−200, 0].
const COORDINATION_US: i64 = 200_000;
/// The shift curve reads up to +100 ms.
const SHIFT_AFTER_MS: i64 = 100;

/// One segment between two consecutive valid samples, with smoothed
/// positions.
struct Segment {
    t0: i64,
    t1: i64,
    p0: AimPosition,
    p1: AimPosition,
    velocity: (f64, f64),
}

impl Segment {
    fn dt_s(&self) -> f64 {
        (self.t1 - self.t0) as f64 / 1_000_000.0
    }
    fn speed(&self) -> f64 {
        libm::hypot(self.velocity.0, self.velocity.1)
    }
}

/// The segments of W[start, end] that do not cross a break or a gap. The
/// velocity is the difference of the smoothed positions divided by the
/// difference of the mean times of their samples (docs/11 §3.2). When the two
/// averages have the same samples, the velocity uses the two samples.
fn segments(samples: &Samples<'_>, start: i64, end: i64, smoothing_ms: u32) -> Vec<Segment> {
    let (within, smoothed, mean_times) = smoothed_within(samples, start, end, smoothing_ms);
    within
        .windows(2)
        .zip(smoothed.windows(2).zip(mean_times.windows(2)))
        .filter(|(pair, _)| {
            let dt = pair[1].t_us - pair[0].t_us;
            !pair[1].break_before && dt > 0 && dt <= samples.gap
        })
        .map(|(pair, (p, mean))| {
            let (dx, dy, dt_us) = if mean[1] > mean[0] {
                (
                    p[1].x_mm - p[0].x_mm,
                    p[1].y_mm - p[0].y_mm,
                    mean[1] - mean[0],
                )
            } else {
                (
                    pair[1].x_mm - pair[0].x_mm,
                    pair[1].y_mm - pair[0].y_mm,
                    (pair[1].t_us - pair[0].t_us) as f64,
                )
            };
            Segment {
                t0: pair[0].t_us,
                t1: pair[1].t_us,
                p0: p[0],
                p1: p[1],
                velocity: (dx / dt_us * 1_000_000.0, dy / dt_us * 1_000_000.0),
            }
        })
        .collect()
}

/// The time of the latest sign change of one velocity component. A zero
/// component has no sign.
fn last_reversal(segments: &[Segment], component: impl Fn(&Segment) -> f64) -> Option<i64> {
    let mut previous: Option<bool> = None;
    let mut latest = None;
    for segment in segments {
        let value = component(segment);
        if value == 0.0 {
            continue;
        }
        let sign = value > 0.0;
        if previous.is_some_and(|p| p != sign) {
            latest = Some(segment.t0);
        }
        previous = Some(sign);
    }
    latest
}

/// Least-squares slope of R(t) = ‖p(t)‖ over the samples of W[start, end]
/// (mm/s).
fn coordination_slope(samples: &Samples<'_>, start: i64, end: i64) -> Option<f64> {
    let samples: Vec<(f64, f64)> = samples
        .around(start, end)
        .iter()
        .filter(|p| p.t_us >= start && p.t_us <= end)
        .map(|p| {
            (
                (p.t_us - end) as f64 / 1_000_000.0,
                libm::hypot(p.x_mm, p.y_mm),
            )
        })
        .collect();
    if samples.len() < 3 {
        return None;
    }
    let n = samples.len() as f64;
    let mean_t = samples.iter().map(|s| s.0).sum::<f64>() / n;
    let mean_r = samples.iter().map(|s| s.1).sum::<f64>() / n;
    let (mut stt, mut str_) = (0.0, 0.0);
    for (t, r) in &samples {
        stt += (t - mean_t) * (t - mean_t);
        str_ += (t - mean_t) * (r - mean_r);
    }
    (stt > 0.0).then_some(str_ / stt)
}

/// `rel_*`, `coord_slope_mm_s`, `shift_best_*` and `release_quality`
/// (docs/11 §3.2).
pub struct Release;

impl ShotAnalyzer for Release {
    fn id(&self) -> &'static str {
        analyzer_ids::RELEASE
    }

    fn window(&self, params: &MetricParams) -> AnalysisWindow {
        AnalysisWindow {
            from_ms: Some(-i64::from(params.control_ms)),
            to_ms: SHIFT_AFTER_MS,
        }
    }

    fn compute(&self, ctx: &ShotContext<'_>, out: &mut MetricValues) {
        let params = ctx.params;
        if !params.extended {
            return;
        }
        let start = ctx.shot_us - i64::from(params.control_ms) * 1000;
        let all = segments(&ctx.samples, start, ctx.shot_us, params.speed_smoothing_ms);
        // The contiguous segments that end at the shot.
        let mut first = all.len().saturating_sub(1);
        while first > 0 && all[first - 1].t1 == all[first].t0 {
            first -= 1;
        }
        let tail = &all[first.min(all.len())..];
        let last = |k: usize| tail.len().checked_sub(k).map(|i| &tail[i..]);

        let rel_v = last(RELEASE_SEGMENTS).map(|s| {
            let path: f64 = s.iter().map(|g| g.speed() * g.dt_s()).sum();
            path / s.iter().map(Segment::dt_s).sum::<f64>()
        });
        let rel_a =
            last(2).map(|s| (s[1].speed() - s[0].speed()) / ((s[0].dt_s() + s[1].dt_s()) / 2.0));
        let final_segment = tail.last();
        let aap = ctx.aap();
        let rel_inward = final_segment.zip(aap).map(|(s, c)| {
            let d0 = libm::hypot(s.p0.x_mm - c.0, s.p0.y_mm - c.1);
            let d1 = libm::hypot(s.p1.x_mm - c.0, s.p1.y_mm - c.1);
            if d1 < d0 {
                1.0
            } else {
                0.0
            }
        });
        out.number("rel_v_mm_s", rel_v);
        out.number("rel_a_mm_s2", rel_a);
        out.number(
            "rel_dir_deg",
            final_segment
                .map(|segment| segment.velocity)
                .filter(|(vx, vy)| *vx != 0.0 || *vy != 0.0)
                .map(|(vx, vy)| direction_deg(vx, vy)),
        );
        out.number("rel_inward", rel_inward);
        let reversal = [
            last_reversal(&all, |s| s.velocity.0),
            last_reversal(&all, |s| s.velocity.1),
        ]
        .into_iter()
        .flatten()
        .max();
        out.number(
            "rel_since_reversal_ms",
            reversal.map(|t| (ctx.shot_us - t) as f64 / 1000.0),
        );
        out.number(
            "coord_slope_mm_s",
            coordination_slope(&ctx.samples, ctx.shot_us - COORDINATION_US, ctx.shot_us),
        );

        // The best score of the shift curve; a tie goes to the Δ nearest 0.
        let best = shift_curve_of(&ctx.samples, ctx.target, ctx.shot_us)
            .into_iter()
            .filter_map(|p| p.score_tenths.map(|s| (p.offset_ms, s)))
            .max_by_key(|(offset, score)| (*score, -offset.abs()));
        out.number("shift_best_ms", best.map(|b| b.0 as f64));
        out.number("shift_best_tenths", best.map(|b| f64::from(b.1)));

        // release_quality (experimental) with the weights of the settings.
        let w = ring_width(ctx.target);
        let mr = aap.and_then(|c| weighted_mean_distance(&ctx.samples, start, ctx.shot_us, c));
        let aap_dev = aap.map(|c| libm::hypot(ctx.shot.x_mm - c.0, ctx.shot.y_mm - c.1));
        let k = &params.release_weights;
        let quality = match (rel_v, rel_a, aap_dev, rel_inward, mr) {
            (Some(v), Some(a), Some(dev), Some(inward), Some(mr)) => Some(
                (100.0
                    - (k.v * v / w).min(k.v_cap)
                    - (k.a * a.abs() / w).min(k.a_cap)
                    - (k.aapdev * dev / w).min(k.aapdev_cap)
                    + k.inward * inward
                    - (k.mr * mr / w).min(k.mr_cap))
                .clamp(0.0, 100.0),
            ),
            _ => None,
        };
        out.number("release_quality", quality);
    }
}
