//! Correlation statistics between two metrics (FR-MET-006, docs/11 §5).

use serde::Serialize;

/// Steps and tolerance of the incomplete beta continued fraction.
const BETA_MAX_STEPS: u32 = 300;
const BETA_EPS: f64 = 1e-14;
const BETA_TINY: f64 = 1e-300;

/// The correlation of two paired lists (docs/11 §5). Every field except
/// `n` is `None` below the minimum n or without variance.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Correlation {
    /// Pairs with two finite values.
    pub n: usize,
    pub r: Option<f64>,
    pub slope: Option<f64>,
    pub intercept: Option<f64>,
    /// Two-sided p-value of r (t-test, df = n − 2).
    pub p_value: Option<f64>,
}

/// Pearson r, the least-squares line y = slope · x + intercept and the
/// p-value of r for the pairs of `xs` and `ys` with two finite values.
pub fn correlation(xs: &[Option<f64>], ys: &[Option<f64>], min_n: u32) -> Correlation {
    let pairs: Vec<(f64, f64)> = xs
        .iter()
        .zip(ys)
        .filter_map(|(x, y)| x.zip(*y))
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    let n = pairs.len();
    let empty = Correlation {
        n,
        r: None,
        slope: None,
        intercept: None,
        p_value: None,
    };
    if n < (min_n as usize).max(3) {
        return empty;
    }
    // The rounding error of the mean gives a small sum of squares also for
    // equal values, so the test for a variance compares the values.
    let (x0, y0) = pairs[0];
    if pairs.iter().all(|p| p.0 == x0) || pairs.iter().all(|p| p.1 == y0) {
        return empty;
    }
    let nf = n as f64;
    let mean_x = pairs.iter().map(|p| p.0).sum::<f64>() / nf;
    let mean_y = pairs.iter().map(|p| p.1).sum::<f64>() / nf;
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for (x, y) in &pairs {
        let (dx, dy) = (x - mean_x, y - mean_y);
        sxx += dx * dx;
        syy += dy * dy;
        sxy += dx * dy;
    }
    if sxx <= 0.0 || syy <= 0.0 {
        return empty;
    }
    let r = (sxy / libm::sqrt(sxx * syy)).clamp(-1.0, 1.0);
    let slope = sxy / sxx;
    let df = nf - 2.0;
    let one_minus = 1.0 - r * r;
    // |r| = 1: t is infinite and p = 0.
    let p_value = if one_minus <= 0.0 {
        0.0
    } else {
        let t2 = r * r * df / one_minus;
        incomplete_beta(df / 2.0, 0.5, df / (df + t2))
    };
    Correlation {
        n,
        r: Some(r),
        slope: Some(slope),
        intercept: Some(mean_y - slope * mean_x),
        p_value: Some(p_value.clamp(0.0, 1.0)),
    }
}

/// One histogram bin [from, to) (the last bin includes `to`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HistogramBin {
    pub from: f64,
    pub to: f64,
    pub count: usize,
}

/// Equal-width bins from the minimum to the maximum of the finite values
/// (FR-REP-006, docs/11 §5). Equal values give one bin of width 1.
pub fn histogram(values: &[f64], bins: usize) -> Vec<HistogramBin> {
    let finite: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let (Some(low), Some(high)) = (
        finite.iter().copied().reduce(f64::min),
        finite.iter().copied().reduce(f64::max),
    ) else {
        return Vec::new();
    };
    if high <= low || bins == 0 {
        return vec![HistogramBin {
            from: low,
            to: low + 1.0,
            count: finite.len(),
        }];
    }
    let width = (high - low) / bins as f64;
    let mut out: Vec<HistogramBin> = (0..bins)
        .map(|i| HistogramBin {
            from: low + width * i as f64,
            to: if i + 1 == bins {
                high
            } else {
                low + width * (i + 1) as f64
            },
            count: 0,
        })
        .collect();
    for value in finite {
        let index = (((value - low) / width) as usize).min(bins - 1);
        out[index].count += 1;
    }
    out
}

/// One bucket [from, to) of the x value with the mean y.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BucketMean {
    pub from: f64,
    pub to: f64,
    pub n: usize,
    pub mean: f64,
}

/// The mean y per bucket [k·width, (k+1)·width) of x, non-empty buckets
/// only, in x order (FR-REP-006 score by aiming time).
pub fn bucket_means(pairs: &[(f64, f64)], width: f64) -> Vec<BucketMean> {
    if !(width > 0.0 && width.is_finite()) {
        return Vec::new();
    }
    let mut buckets: std::collections::BTreeMap<i64, (usize, f64)> = Default::default();
    for (x, y) in pairs.iter().filter(|(x, y)| x.is_finite() && y.is_finite()) {
        let key = libm::floor(x / width) as i64;
        let entry = buckets.entry(key).or_insert((0, 0.0));
        entry.0 += 1;
        entry.1 += y;
    }
    buckets
        .into_iter()
        .map(|(key, (n, sum))| BucketMean {
            from: key as f64 * width,
            to: (key + 1) as f64 * width,
            n,
            mean: sum / n as f64,
        })
        .collect()
}

/// The regularized incomplete beta function I_x(a, b).
fn incomplete_beta(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let front = libm::exp(
        libm::lgamma(a + b) - libm::lgamma(a) - libm::lgamma(b)
            + a * libm::log(x)
            + b * libm::log(1.0 - x),
    );
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_fraction(a, b, x) / a
    } else {
        1.0 - front * beta_fraction(b, a, 1.0 - x) / b
    }
}

/// The continued fraction of I_x(a, b), by the modified Lentz method.
fn beta_fraction(a: f64, b: f64, x: f64) -> f64 {
    let tiny = |v: f64| if v.abs() < BETA_TINY { BETA_TINY } else { v };
    let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
    let mut c = 1.0;
    let mut d = 1.0 / tiny(1.0 - qab * x / qap);
    let mut h = d;
    for m in 1..=BETA_MAX_STEPS {
        let m = f64::from(m);
        let m2 = 2.0 * m;
        let even = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 / tiny(1.0 + even * d);
        c = tiny(1.0 + even / c);
        h *= d * c;
        let odd = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 / tiny(1.0 + odd * d);
        c = tiny(1.0 + odd / c);
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() < BETA_EPS {
            break;
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_rep_006_histogram_bins() {
        let bins = histogram(&[1.0, 2.0, 2.0, 3.0, 9.0, f64::NAN], 4);
        let bounds: Vec<(f64, f64, usize)> = bins.iter().map(|b| (b.from, b.to, b.count)).collect();
        assert_eq!(
            bounds,
            vec![(1.0, 3.0, 3), (3.0, 5.0, 1), (5.0, 7.0, 0), (7.0, 9.0, 1)]
        );
    }

    #[test]
    fn fr_rep_006_histogram_equal_values() {
        let bins = histogram(&[4.0, 4.0, 4.0], 10);
        assert_eq!(bins.len(), 1);
        assert_eq!((bins[0].from, bins[0].to, bins[0].count), (4.0, 5.0, 3));
        assert!(histogram(&[], 10).is_empty());
    }

    #[test]
    fn fr_rep_006_bucket_means() {
        let buckets = bucket_means(&[(3.0, 100.0), (3.5, 90.0), (5.0, 105.0), (9.0, 80.0)], 2.0);
        let rows: Vec<(f64, f64, usize, f64)> = buckets
            .iter()
            .map(|b| (b.from, b.to, b.n, b.mean))
            .collect();
        assert_eq!(
            rows,
            vec![
                (2.0, 4.0, 2, 95.0),
                (4.0, 6.0, 1, 105.0),
                (8.0, 10.0, 1, 80.0)
            ]
        );
        assert!(bucket_means(&[(1.0, 2.0)], 0.0).is_empty());
    }

    fn some(values: &[f64]) -> Vec<Option<f64>> {
        values.iter().copied().map(Some).collect()
    }

    #[test]
    fn fr_met_006_mv8_reference_vector() {
        let c = correlation(
            &some(&[1.0, 2.0, 3.0, 4.0, 5.0]),
            &some(&[2.0, 4.0, 5.0, 4.0, 5.0]),
            5,
        );
        assert_eq!(c.n, 5);
        assert!((c.r.expect("r") - 0.7746).abs() < 1e-4);
        assert!((c.slope.expect("slope") - 0.6).abs() < 1e-12);
        assert!((c.intercept.expect("intercept") - 2.2).abs() < 1e-12);
        assert!((c.p_value.expect("p") - 0.124).abs() < 1e-3);
    }

    #[test]
    fn fr_met_006_too_few_pairs() {
        let c = correlation(
            &some(&[1.0, 2.0, 3.0, 4.0]),
            &some(&[2.0, 4.0, 5.0, 4.0]),
            5,
        );
        assert_eq!(c.n, 4);
        assert_eq!(
            (c.r, c.slope, c.intercept, c.p_value),
            (None, None, None, None)
        );
    }

    #[test]
    fn fr_met_006_no_variance() {
        let c = correlation(&some(&[3.0; 6]), &some(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]), 5);
        assert_eq!(c.n, 6);
        assert_eq!(
            (c.r, c.slope, c.intercept, c.p_value),
            (None, None, None, None)
        );
    }

    /// The mean of six times 0.1 is not exactly 0.1. The rounding error is
    /// not a variance.
    #[test]
    fn fr_met_006_equal_values_have_no_variance_with_a_rounded_mean() {
        let rising = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        for (xs, ys) in [([0.1; 6], rising), (rising, [0.1; 6]), ([0.1; 6], [0.3; 6])] {
            let c = correlation(&some(&xs), &some(&ys), 5);
            assert_eq!(c.n, 6);
            assert_eq!(
                (c.r, c.slope, c.intercept, c.p_value),
                (None, None, None, None)
            );
        }
    }

    #[test]
    fn fr_met_006_skips_incomplete_pairs() {
        let xs = [
            Some(1.0),
            Some(2.0),
            None,
            Some(3.0),
            Some(4.0),
            Some(5.0),
            Some(f64::NAN),
        ];
        let ys = [
            Some(2.0),
            Some(4.0),
            Some(9.0),
            Some(5.0),
            Some(4.0),
            Some(5.0),
            Some(1.0),
        ];
        let c = correlation(&xs, &ys, 5);
        assert_eq!(c.n, 5);
        assert!((c.r.expect("r") - 0.7746).abs() < 1e-4);
    }

    #[test]
    fn fr_met_006_perfect_correlation_p_zero() {
        let c = correlation(
            &some(&[1.0, 2.0, 3.0, 4.0, 5.0]),
            &some(&[3.0, 5.0, 7.0, 9.0, 11.0]),
            5,
        );
        assert!((c.r.expect("r") - 1.0).abs() < 1e-12);
        assert_eq!(c.p_value, Some(0.0));
        assert!((c.slope.expect("slope") - 2.0).abs() < 1e-12);
    }
}
