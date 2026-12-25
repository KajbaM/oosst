//! The line of the sensor clock model (FR-SEN-003, docs/18 §3).
//!
//! A frame arrives after the device sent it, and a request arrives after
//! the station sent it. So each time pair gives a limit for the offset
//! `session time − device time`: an arrival gives an upper limit, a request
//! gives a lower limit. The result is the weighted mean of all lines that
//! keep the limits and have a drift of ±[`MAX_DRIFT_PPM`] or less. The mean
//! of such lines also keeps the limits. A late frame has a high upper limit,
//! so it does not change the result.

/// Largest drift of a device clock, ppm.
pub(super) const MAX_DRIFT_PPM: f64 = 500.0;
/// Timer resolution and noise of a time pair, µs.
const NOISE_US: f64 = 50.0;
/// Typical drift of a device clock, ppm. It has an effect only when the
/// arrivals do not show the drift yet.
const TYPICAL_DRIFT_PPM: f64 = 100.0;
/// Slopes in one pass of the search.
const SLOPES: usize = 33;
const PASSES: usize = 6;
/// Lines below this part of the largest weight do not count.
const SMALL_WEIGHT: f64 = 1e-3;

/// One limit: device time in s, offset in µs. Both are relative to the
/// newest pair, so a long session does not lose precision.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limit {
    pub x_s: f64,
    pub y_us: f64,
}

/// `offset(x) = offset_us + slope · x`; the slope is in µs/s.
#[derive(Clone, Copy, Debug)]
pub(super) struct Line {
    pub offset_us: f64,
    pub slope: f64,
}

/// The line between the requests (lower limits) and the arrivals of the
/// answers (upper limits). Each line that keeps all limits has the same
/// probability when the two directions have similar delays, so the weight of
/// a slope is the width of its band. `None` when no line keeps the limits.
pub(super) fn between(requests: &[Limit], answers: &[Limit]) -> Option<Line> {
    mean_line(
        |slope| {
            let low = requests
                .iter()
                .map(|p| p.y_us - slope * p.x_s)
                .fold(f64::NEG_INFINITY, f64::max);
            let high = lowest(answers, slope);
            ((low + high) / 2.0, high - low)
        },
        |width, _| (width + NOISE_US).max(0.0),
    )
}

/// The line below the arrivals. The delay of a frame above the smallest
/// delay is a random value with an unknown scale, so the weight of a slope
/// falls with the mean distance of the arrivals from its line.
pub(super) fn below(arrivals: &[Limit]) -> Option<Line> {
    let n = arrivals.len() as f64;
    mean_line(
        |slope| {
            let low = lowest(arrivals, slope);
            let mean = arrivals.iter().map(|p| p.y_us - slope * p.x_s).sum::<f64>() / n;
            let drift = slope / TYPICAL_DRIFT_PPM;
            let rank = -(n - 1.0) * libm::log(mean - low + NOISE_US) - drift * drift / 2.0;
            (low, rank)
        },
        |rank, best| libm::exp(rank - best),
    )
}

fn lowest(limits: &[Limit], slope: f64) -> f64 {
    limits
        .iter()
        .map(|p| p.y_us - slope * p.x_s)
        .fold(f64::INFINITY, f64::min)
}

/// The weighted mean of the lines. `line` gives the offset and the rank of a
/// slope, `weight` the weight of a rank against the best rank. Each pass
/// looks closer at the slopes that have a weight.
fn mean_line(line: impl Fn(f64) -> (f64, f64), weight: impl Fn(f64, f64) -> f64) -> Option<Line> {
    let (mut from, mut to) = (-MAX_DRIFT_PPM, MAX_DRIFT_PPM);
    let mut result = None;
    for _ in 0..PASSES {
        let step = (to - from) / (SLOPES - 1) as f64;
        let slope_at = |k: usize| from + step * k as f64;
        let lines: [(f64, f64); SLOPES] = std::array::from_fn(|k| line(slope_at(k)));
        let best = (0..SLOPES).fold(
            0,
            |best, k| if lines[k].1 > lines[best].1 { k } else { best },
        );
        let weights = lines.map(|(_, rank)| weight(rank, lines[best].1));
        let sum: f64 = weights.iter().sum();
        // Not `sum <= 0.0`: a value that is not a number has no result.
        if sum > 0.0 && sum.is_finite() {
            let mean = |value: &dyn Fn(usize) -> f64| {
                (0..SLOPES).map(|k| weights[k] * value(k)).sum::<f64>() / sum
            };
            result = Some(Line {
                offset_us: mean(&|k| lines[k].0),
                slope: mean(&slope_at),
            });
        }
        let counts = |k: &usize| weights[*k] > SMALL_WEIGHT * weights[best];
        let first = (0..SLOPES).find(counts).unwrap_or(best).saturating_sub(1);
        let last = (0..SLOPES).rfind(counts).unwrap_or(best).min(SLOPES - 2) + 1;
        if (last - first) * 2 >= SLOPES {
            break;
        }
        (from, to) = (slope_at(first), slope_at(last));
    }
    result
}
