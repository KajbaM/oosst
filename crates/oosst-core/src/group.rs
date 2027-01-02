//! Group geometry for shot statistics (docs/11 §4, FR-MET-004).

use serde::Serialize;

/// A circle in nominal mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Circle {
    pub x_mm: f64,
    pub y_mm: f64,
    pub r_mm: f64,
}

/// Points this close outside a circle still count as inside (absorbs
/// rounding in the circumcircle construction).
const EPS_MM: f64 = 1e-9;

impl Circle {
    fn contains(&self, p: (f64, f64)) -> bool {
        let dx = p.0 - self.x_mm;
        let dy = p.1 - self.y_mm;
        libm::sqrt(dx * dx + dy * dy) <= self.r_mm + EPS_MM
    }

    fn from_diameter(a: (f64, f64), b: (f64, f64)) -> Self {
        let dx = a.0 - b.0;
        let dy = a.1 - b.1;
        Self {
            x_mm: (a.0 + b.0) * 0.5,
            y_mm: (a.1 + b.1) * 0.5,
            r_mm: libm::sqrt(dx * dx + dy * dy) * 0.5,
        }
    }

    /// Smallest circle through/around three points. Collinear points fall
    /// back to the circle on their farthest pair.
    fn from_three(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Self {
        let (bx, by) = (b.0 - a.0, b.1 - a.1);
        let (cx, cy) = (c.0 - a.0, c.1 - a.1);
        let d = 2.0 * (bx * cy - by * cx);
        if d.abs() < 1e-12 {
            return [
                Self::from_diameter(a, b),
                Self::from_diameter(a, c),
                Self::from_diameter(b, c),
            ]
            .into_iter()
            .fold(Self::from_diameter(a, b), |best, circle| {
                if circle.r_mm > best.r_mm {
                    circle
                } else {
                    best
                }
            });
        }
        let b2 = bx * bx + by * by;
        let c2 = cx * cx + cy * cy;
        let ux = (cy * b2 - by * c2) / d;
        let uy = (bx * c2 - cx * b2) / d;
        Self {
            x_mm: a.0 + ux,
            y_mm: a.1 + uy,
            r_mm: libm::sqrt(ux * ux + uy * uy),
        }
    }
}

/// Minimum enclosing circle of the shot centres (`mec_r`, `mec_x`, `mec_y`).
///
/// Iterative Welzl construction in input order (no shuffling, A15): the
/// result is deterministic, with worst case O(n³) — negligible for shot
/// groups.
pub fn min_enclosing_circle(points: &[(f64, f64)]) -> Option<Circle> {
    let first = *points.first()?;
    let mut circle = Circle {
        x_mm: first.0,
        y_mm: first.1,
        r_mm: 0.0,
    };
    for i in 1..points.len() {
        if circle.contains(points[i]) {
            continue;
        }
        circle = Circle {
            x_mm: points[i].0,
            y_mm: points[i].1,
            r_mm: 0.0,
        };
        for j in 0..i {
            if circle.contains(points[j]) {
                continue;
            }
            circle = Circle::from_diameter(points[i], points[j]);
            for k in 0..j {
                if !circle.contains(points[k]) {
                    circle = Circle::from_three(points[i], points[j], points[k]);
                }
            }
        }
    }
    Some(circle)
}

/// Elliptical factor of the shots: (max x − min x)/(max y − min y)
/// (`ef_shots`). `None` for fewer than two shots or zero vertical extent.
pub fn elliptical_factor(points: &[(f64, f64)]) -> Option<f64> {
    if points.len() < 2 {
        return None;
    }
    let extent = |values: &mut dyn Iterator<Item = f64>| {
        let (min, max) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
        max - min
    };
    let width = extent(&mut points.iter().map(|p| p.0));
    let height = extent(&mut points.iter().map(|p| p.1));
    (height > 0.0).then_some(width / height)
}

/// The indices of the points that can be an end of the longest distance
/// between two points, in the order of the list (NFR-PERF-014).
///
/// The distance B between two selected far points is a lower limit of the
/// longest distance. A point whose distance from the centre, plus the
/// largest distance from the centre, is less than B is not an end of it.
/// The test of all pairs grows with the square of the number of points. In
/// a group of 1000 shots, only a few shots stay for it.
pub(crate) fn spread_ends(points: &[(f64, f64)]) -> Vec<usize> {
    let count = points.len() as f64;
    let center = (
        points.iter().map(|p| p.0).sum::<f64>() / count,
        points.iter().map(|p| p.1).sum::<f64>() / count,
    );
    let distance = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (a.0 - b.0, a.1 - b.1);
        libm::sqrt(dx * dx + dy * dy)
    };
    let farthest = |from: (f64, f64)| {
        points.iter().fold((from, 0.0_f64), |far, &point| {
            let d = distance(from, point);
            if d > far.1 {
                (point, d)
            } else {
                far
            }
        })
    };
    let (first, radius) = farthest(center);
    let (_, limit) = farthest(first);
    // The margin is much larger than the rounding of the distances.
    let limit = limit * (1.0 - 1e-9);
    points
        .iter()
        .enumerate()
        .filter(|(_, &point)| {
            let inside = distance(center, point) + radius < limit;
            !inside
        })
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn fr_met_004_mv7_enclosing_circle_and_elliptical_factor() {
        let shots = [(0.0, 0.0), (4.0, 0.0), (0.0, 3.0)];
        let mec = min_enclosing_circle(&shots).unwrap();
        assert!((mec.r_mm - 2.5).abs() < 1e-9);
        assert!((mec.x_mm - 2.0).abs() < 1e-9 && (mec.y_mm - 1.5).abs() < 1e-9);
        assert!((elliptical_factor(&shots).unwrap() - 4.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn fr_met_004_enclosing_circle_edge_cases() {
        assert_eq!(min_enclosing_circle(&[]), None);
        assert_eq!(
            min_enclosing_circle(&[(1.0, 2.0)]),
            Some(Circle {
                x_mm: 1.0,
                y_mm: 2.0,
                r_mm: 0.0
            })
        );
        // Collinear: the outer pair is the diameter.
        let mec = min_enclosing_circle(&[(0.0, 0.0), (1.0, 0.0), (5.0, 0.0)]).unwrap();
        assert!((mec.r_mm - 2.5).abs() < 1e-12 && (mec.x_mm - 2.5).abs() < 1e-12);
        // Acute triangle uses the circumcircle; interior point ignored.
        let mec = min_enclosing_circle(&[(0.0, 0.0), (2.0, 0.0), (1.0, 1.5), (1.0, 0.5)]).unwrap();
        assert!((mec.x_mm - 1.0).abs() < 1e-9);
        assert!((mec.y_mm - 5.0 / 12.0).abs() < 1e-9);
        assert_eq!(elliptical_factor(&[(0.0, 1.0), (3.0, 1.0)]), None);
    }

    /// Two shots have a factor, and one shot has none.
    #[test]
    fn fr_met_004_elliptical_factor_of_two_shots() {
        assert_eq!(elliptical_factor(&[(0.0, 1.0), (3.0, 7.0)]), Some(0.5));
        assert_eq!(elliptical_factor(&[(0.0, 1.0)]), None);
    }

    /// Three points on one line have no circle through them: the circle of
    /// the farthest two points counts, in each order of the points.
    #[test]
    fn fr_met_004_circle_of_three_points_on_a_line() {
        let (a, b, c) = ((1.0, 1.0), (4.0, 5.0), (7.0, 9.0));
        for (a, b, c) in [(a, b, c), (b, a, c), (c, a, b)] {
            let circle = Circle::from_three(a, b, c);
            assert_eq!((circle.x_mm, circle.y_mm, circle.r_mm), (4.0, 5.0, 5.0));
        }
    }

    /// The rounding of the construction does not put a point outside.
    #[test]
    fn fr_met_004_a_point_on_the_circle_is_inside() {
        let circle = Circle {
            x_mm: 1.0,
            y_mm: 2.0,
            r_mm: 5.0,
        };
        assert!(circle.contains((4.0, 6.0)) && circle.contains((6.0, 2.0)));
        assert!(!circle.contains((4.0, 6.0 + 1e-6)));
    }

    proptest! {
        #[test]
        fn fr_met_004_enclosing_circle_contains_all_and_is_tight(
            points in prop::collection::vec((-100.0..100.0f64, -100.0..100.0f64), 1..40)
        ) {
            let mec = min_enclosing_circle(&points).unwrap();
            for p in &points {
                let d = libm::hypot(p.0 - mec.x_mm, p.1 - mec.y_mm);
                prop_assert!(d <= mec.r_mm + 1e-6);
            }
            // Never larger than the circle around the centroid with the
            // farthest point, and at least half the extreme spread.
            let mut es = 0.0_f64;
            for a in &points { for b in &points { es = es.max(libm::hypot(a.0 - b.0, a.1 - b.1)); } }
            prop_assert!(mec.r_mm + 1e-9 >= es / 2.0);
            prop_assert!(mec.r_mm <= es / libm::sqrt(3.0) + 1e-6);
        }
    }

    /// The longest distance over all pairs, and the first pair that has it.
    fn longest(points: &[(f64, f64)], ends: &[usize]) -> (u64, Option<(usize, usize)>) {
        let mut best = (0.0_f64, None);
        for (n, &i) in ends.iter().enumerate() {
            for &j in &ends[..n] {
                let (dx, dy) = (points[i].0 - points[j].0, points[i].1 - points[j].1);
                let d = dx * dx + dy * dy;
                if d > best.0 {
                    best = (d, Some((j, i)));
                }
            }
        }
        (best.0.to_bits(), best.1)
    }

    proptest! {
        /// The selection gives the same distance, bit for bit, and the same
        /// pair as a test of all pairs. The grid gives many equal distances.
        #[test]
        fn nfr_perf_014_the_spread_ends_keep_the_longest_distance(
            points in prop::collection::vec((-100.0..100.0f64, -100.0..100.0f64), 0..60),
            grid in prop::collection::vec((-4..5_i8, -4..5_i8), 0..60),
        ) {
            let grid: Vec<_> = grid.iter().map(|&(x, y)| (f64::from(x) * 0.1, f64::from(y) * 0.1)).collect();
            for points in [points, grid] {
                let all: Vec<usize> = (0..points.len()).collect();
                prop_assert_eq!(longest(&points, &spread_ends(&points)), longest(&points, &all));
            }
        }
    }

    #[test]
    fn nfr_perf_014_few_shots_of_a_large_group_are_spread_ends() {
        // A sunflower pattern: 1000 shots that become less dense outwards.
        let points: Vec<(f64, f64)> = (0..1000)
            .map(|i| {
                let i = f64::from(i);
                let r = 0.02 * i * libm::sqrt(i) / 30.0;
                (r * libm::cos(2.4 * i), r * libm::sin(2.4 * i))
            })
            .collect();
        assert!(spread_ends(&points).len() < 100);
        // The place of the group does not matter.
        let moved: Vec<(f64, f64)> = points.iter().map(|p| (p.0 + 40.0, p.1 - 30.0)).collect();
        assert!(spread_ends(&moved).len() < 100);
        // Without a finite centre, no point is left out.
        assert_eq!(
            spread_ends(&[(f64::NAN, 0.0), (1.0, 0.0), (2.0, 0.0)]).len(),
            3
        );
        assert_eq!(spread_ends(&[]), Vec::<usize>::new());
    }
}
