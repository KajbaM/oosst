//! Extended hold stability metrics over a window, relative to a centre
//! (FR-MET-003, docs/11 §3.1). The shot analyzer `core.hold` and the
//! episode metrics (FR-MET-008, docs/11 §3.4) share these functions.

use super::window::Samples;
use super::MetricValues;
use crate::{score_shot, trace::TracePoint, Target};

/// Valid samples that the frequency estimate needs (docs/11 §3.1).
const MIN_FREQ_SAMPLES: usize = 10;
/// The longest uniform grid of the frequency estimate: more than one hour at
/// 250 fps. An imported trace can have two samples with years between them.
/// Its grid would not fit in the memory.
const MAX_GRID_POINTS: usize = 1_000_000;
/// The sway spectrum covers 1 Hz to 20 Hz in 0.1 Hz steps.
const FREQ_MIN_DECI_HZ: u32 = 10;
const FREQ_MAX_DECI_HZ: u32 = 200;
/// Control intervals of at least this length use the spectrum; shorter
/// ones use the zero-crossing estimate.
const SPECTRUM_MIN_US: i64 = 1_000_000;

/// The time-weighted mean distance from `center` over W[start, end].
fn mean_radius(samples: &Samples<'_>, start: i64, end: i64, center: (f64, f64)) -> Option<f64> {
    let mut sum = 0.0;
    let covered = samples.for_each_weighted(start, end, |p, d| {
        sum += libm::hypot(p.x_mm - center.0, p.y_mm - center.1) * d as f64;
    });
    (covered > 0).then_some(sum / covered as f64)
}

/// Adds `hold_sd_mm`, `hold_ellipse_area_mm2`, `hold_ellipse_angle_deg`,
/// `hold_ratio_pct`, `hold_freq_hz` and `settling` for the window
/// W[start, end] about `center` (the AAP). `settling` reads
/// W[end − 3000 ms, end].
pub(super) fn extended_hold(
    samples: &Samples<'_>,
    target: &Target,
    start: i64,
    end: i64,
    center: Option<(f64, f64)>,
    out: &mut MetricValues,
) {
    let Some(c) = center else {
        for key in [
            "hold_sd_mm",
            "hold_ellipse_area_mm2",
            "hold_ellipse_angle_deg",
            "hold_ratio_pct",
            "settling",
        ] {
            out.number(key, None);
        }
        out.number("hold_freq_hz", frequency(samples, start, end));
        return;
    };
    let (mut sr, mut srr, mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut inside = 0_i64;
    let covered = samples.for_each_weighted(start, end, |p, d| {
        let (dx, dy, w) = (p.x_mm - c.0, p.y_mm - c.1, d as f64);
        let r = libm::hypot(dx, dy);
        sr += r * w;
        srr += r * r * w;
        sxx += dx * dx * w;
        syy += dy * dy * w;
        sxy += dx * dy * w;
        // Inside the 10.0 radius S10 of the AAP (the p10a0 zone rule).
        let score = score_shot(target, dx, dy, target.default_projectile_diameter_mm)
            .map_or(0, |s| s.score_tenths);
        if score >= 100 {
            inside += d;
        }
    });
    if covered > 0 {
        let w = covered as f64;
        let mean = sr / w;
        out.number(
            "hold_sd_mm",
            Some(libm::sqrt((srr / w - mean * mean).max(0.0))),
        );
        let (cxx, cyy, cxy) = (sxx / w, syy / w, sxy / w);
        let half = (cxx + cyy) / 2.0;
        let root = libm::hypot((cxx - cyy) / 2.0, cxy);
        let (l1, l2) = ((half + root).max(0.0), (half - root).max(0.0));
        // The 2σ ellipse: semi-axes 2√λ₁ and 2√λ₂.
        out.number(
            "hold_ellipse_area_mm2",
            Some(4.0 * core::f64::consts::PI * libm::sqrt(l1 * l2)),
        );
        // Major axis from +x, counter-clockwise; report clockwise from up.
        let from_x = libm::atan2(2.0 * cxy, cxx - cyy).to_degrees() / 2.0;
        out.number(
            "hold_ellipse_angle_deg",
            Some((90.0 - from_x).rem_euclid(180.0)),
        );
        out.number("hold_ratio_pct", Some(100.0 * inside as f64 / w));
    } else {
        for key in [
            "hold_sd_mm",
            "hold_ellipse_area_mm2",
            "hold_ellipse_angle_deg",
            "hold_ratio_pct",
        ] {
            out.number(key, None);
        }
    }
    out.number("hold_freq_hz", frequency(samples, start, end));
    let early = mean_radius(samples, end - 3_000_000, end - 1_500_000, c);
    let late = mean_radius(samples, end - 1_500_000, end, c);
    out.number(
        "settling",
        early
            .zip(late)
            .filter(|(_, l)| *l > 0.0)
            .map(|(e, l)| e / l),
    );
}

/// Subtracts the least-squares line over the index from `values`.
fn detrend(values: &mut [f64]) {
    let n = values.len() as f64;
    let mean_i = (n - 1.0) / 2.0;
    let mean_v = values.iter().sum::<f64>() / n;
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (i, v) in values.iter().enumerate() {
        let di = i as f64 - mean_i;
        sxy += di * (v - mean_v);
        sxx += di * di;
    }
    let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };
    for (i, v) in values.iter_mut().enumerate() {
        *v -= mean_v + slope * (i as f64 - mean_i);
    }
}

/// The dominant sway frequency over W[start, end] (docs/11 §3.1).
fn frequency(samples: &Samples<'_>, start: i64, end: i64) -> Option<f64> {
    let within: Vec<&TracePoint> = samples
        .around(start, end)
        .iter()
        .filter(|p| p.t_us >= start && p.t_us <= end)
        .collect();
    if within.len() < MIN_FREQ_SAMPLES {
        return None;
    }
    let mut periods: Vec<i64> = within
        .windows(2)
        .map(|w| w[1].t_us - w[0].t_us)
        .filter(|d| *d > 0)
        .collect();
    periods.sort_unstable();
    let step = *periods.get(periods.len() / 2)?;
    let (first, last) = (within[0].t_us, within[within.len() - 1].t_us);
    // Resample on a uniform grid with linear interpolation.
    let count = usize::try_from((last - first) / step).ok()? + 1;
    if count > MAX_GRID_POINTS {
        return None;
    }
    let (mut xs, mut ys) = (Vec::with_capacity(count), Vec::with_capacity(count));
    let mut right = 1;
    for k in 0..count {
        let t = first + step * k as i64;
        while right < within.len() - 1 && within[right].t_us < t {
            right += 1;
        }
        let (a, b) = (within[right - 1], within[right]);
        let span = (b.t_us - a.t_us).max(1) as f64;
        let f = ((t - a.t_us) as f64 / span).clamp(0.0, 1.0);
        xs.push(a.x_mm + (b.x_mm - a.x_mm) * f);
        ys.push(a.y_mm + (b.y_mm - a.y_mm) * f);
    }
    detrend(&mut xs);
    detrend(&mut ys);
    let step_s = step as f64 / 1_000_000.0;
    if end - start < SPECTRUM_MIN_US {
        let duration = step_s * (count - 1) as f64;
        let changes = |values: &[f64]| {
            let signs: Vec<bool> = values
                .iter()
                .filter(|v| **v != 0.0)
                .map(|v| *v > 0.0)
                .collect();
            signs.windows(2).filter(|w| w[0] != w[1]).count() as f64
        };
        return (duration > 0.0).then(|| (changes(&xs) + changes(&ys)) / 2.0 / (2.0 * duration));
    }
    let power = |deci_hz: u32| {
        let hz = f64::from(deci_hz) / 10.0;
        let (sin, cos) = libm::sincos(-core::f64::consts::TAU * hz * step_s);
        [&xs, &ys]
            .iter()
            .map(|values| {
                // Rotate a unit phasor by one grid step per sample.
                let (mut re, mut im, mut pr, mut pi) = (0.0, 0.0, 1.0, 0.0);
                for v in values.iter() {
                    re += v * pr;
                    im += v * pi;
                    (pr, pi) = (pr * cos - pi * sin, pr * sin + pi * cos);
                }
                re * re + im * im
            })
            .sum::<f64>()
    };
    // The highest power; a tie keeps the lower frequency.
    let peak = |range: &mut dyn Iterator<Item = u32>| {
        range.map(|deci_hz| (deci_hz, power(deci_hz))).fold(
            None,
            |best: Option<(u32, f64)>, (f, p)| {
                if best.is_none_or(|(_, b)| p > b) {
                    Some((f, p))
                } else {
                    best
                }
            },
        )
    };
    // A 1 Hz search, then 0.1 Hz steps within ±1 Hz of its peak.
    // Above half of the sample rate, the power is only the image of a lower
    // frequency.
    let highest = u32::try_from(5_000_000 / step)
        .unwrap_or(FREQ_MAX_DECI_HZ)
        .min(FREQ_MAX_DECI_HZ);
    let (coarse, _) = peak(&mut (FREQ_MIN_DECI_HZ..=highest).step_by(10))?;
    let low = coarse.saturating_sub(10).max(FREQ_MIN_DECI_HZ);
    let high = (coarse + 10).min(highest);
    peak(&mut (low..=high))
        .filter(|(_, p)| *p > 0.0)
        .map(|(deci_hz, _)| f64::from(deci_hz) / 10.0)
}

/// `hold_mr_mm` and the [`extended_hold`] metrics over W[start, end],
/// about the time-weighted mean position of that window (docs/11 §3.4).
pub(super) fn window_hold(
    samples: &Samples<'_>,
    target: &Target,
    start: i64,
    end: i64,
    out: &mut MetricValues,
) {
    let center = weighted_mean_position(samples, start, end);
    out.number(
        "hold_mr_mm",
        center.and_then(|c| mean_radius(samples, start, end, c)),
    );
    extended_hold(samples, target, start, end, center, out);
}

/// The start of the window of `length_us` in [start, end] with the smallest
/// hold radius (docs/11 §3.4). The windows start at steps of 1/10 of the
/// length. A window with samples for less than 90 % of its time does not
/// count. The first one wins when two are equal. `None` when the time is
/// shorter than the length, or when no window counts.
pub(super) fn steadiest_start(
    samples: &Samples<'_>,
    start: i64,
    end: i64,
    length_us: i64,
) -> Option<i64> {
    let step = (length_us / 10).max(1);
    let mut best: Option<(f64, i64)> = None;
    let mut from = start;
    while from + length_us <= end {
        let to = from + length_us;
        let covered = samples.for_each_weighted(from, to, |_, _| {});
        let radius = (covered * 10 >= length_us * 9)
            .then(|| weighted_mean_position(samples, from, to))
            .flatten()
            .and_then(|center| mean_radius(samples, from, to, center));
        if let Some(radius) = radius {
            if best.is_none_or(|(least, _)| radius < least) {
                best = Some((radius, from));
            }
        }
        // No window counts before the next sample. The time without samples
        // can be very long in an imported session.
        if covered == 0 {
            let Some(next) = samples.next_time(to) else {
                break;
            };
            from += step * ((next - to) / step).max(1);
        } else {
            from += step;
        }
    }
    best.map(|(_, from)| from)
}

/// The time-weighted mean position over W[start, end] (the AAP rule of
/// docs/11 §2.4).
pub(super) fn weighted_mean_position(
    samples: &Samples<'_>,
    start: i64,
    end: i64,
) -> Option<(f64, f64)> {
    let (mut sx, mut sy) = (0.0, 0.0);
    let covered = samples.for_each_weighted(start, end, |p, d| {
        sx += p.x_mm * d as f64;
        sy += p.y_mm * d as f64;
    });
    (covered > 0).then_some((sx / covered as f64, sy / covered as f64))
}
