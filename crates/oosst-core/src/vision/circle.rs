//! Circle-fitting primitives shared by D2 and D3 (docs/08 §4.2 step 4,
//! §4.3): exact 3-point and fixed-radius 2-point circles, the algebraic
//! Taubin fit and Gauss–Newton geometric least squares. Pure, deterministic
//! arithmetic only (A15).

use core::cmp::Ordering;

/// A circle in pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Circle {
    pub u: f64,
    pub v: f64,
    pub r: f64,
}

impl Circle {
    /// Signed geometric residual ‖p − c‖ − r.
    #[inline]
    pub fn residual(&self, p: (f64, f64)) -> f64 {
        libm::hypot(p.0 - self.u, p.1 - self.v) - self.r
    }
}

/// How the distance `libm::hypot(dx, dy)` compares with a `limit` ≥ 0. The
/// square decides almost always; only a distance within 1 part in 10⁹ of
/// the limit needs the exact and slower `hypot`.
#[inline]
pub(crate) fn compare_distance(dx: f64, dy: f64, limit: f64) -> Ordering {
    const MARGIN: f64 = 1e-9;
    let (d2, limit2) = (dx * dx + dy * dy, limit * limit);
    if d2 < limit2 * (1.0 - MARGIN) {
        Ordering::Less
    } else if d2 > limit2 * (1.0 + MARGIN) {
        Ordering::Greater
    } else {
        libm::hypot(dx, dy).total_cmp(&limit)
    }
}

/// The circle through three points; `None` if they are (nearly) collinear.
pub(crate) fn through_3(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Option<Circle> {
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let (cx, cy) = (c.0 - a.0, c.1 - a.1);
    let d = 2.0 * (bx * cy - by * cx);
    let scale = (bx * bx + by * by).max(cx * cx + cy * cy);
    if d.abs() <= 1e-9 * scale || scale == 0.0 {
        return None;
    }
    let b2 = bx * bx + by * by;
    let c2 = cx * cx + cy * cy;
    let ux = (cy * b2 - by * c2) / d;
    let uy = (bx * c2 - cx * b2) / d;
    Some(Circle {
        u: a.0 + ux,
        v: a.1 + uy,
        r: libm::hypot(ux, uy),
    })
}

/// The centre of the radius-`r` circle through `a` and `b` that lies
/// nearer to `near`; `None` if the points are farther apart than 2r.
pub(crate) fn through_2_fixed(
    a: (f64, f64),
    b: (f64, f64),
    r: f64,
    near: (f64, f64),
) -> Option<Circle> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let chord = libm::hypot(dx, dy);
    if chord <= 1e-9 || chord > 2.0 * r {
        return None;
    }
    let (mx, my) = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
    let h = libm::sqrt((r * r - chord * chord * 0.25).max(0.0));
    let (nx, ny) = (-dy / chord, dx / chord);
    let c1 = (mx + h * nx, my + h * ny);
    let c2 = (mx - h * nx, my - h * ny);
    let d1 = libm::hypot(c1.0 - near.0, c1.1 - near.1);
    let d2 = libm::hypot(c2.0 - near.0, c2.1 - near.1);
    let (u, v) = if d1 <= d2 { c1 } else { c2 };
    Some(Circle { u, v, r })
}

/// Weighted algebraic Taubin fit (Chernov's Newton formulation).
/// `weights`, when given, has one non-negative weight per point.
pub(crate) fn taubin(points: &[(f64, f64)], weights: Option<&[f64]>) -> Option<Circle> {
    if points.len() < 3 {
        return None;
    }
    let weight = |i: usize| weights.map_or(1.0, |w| w[i]);
    let total: f64 = (0..points.len()).map(weight).sum();
    if total <= 0.0 {
        return None;
    }
    let (mut mx, mut my) = (0.0, 0.0);
    for (i, p) in points.iter().enumerate() {
        mx += weight(i) * p.0;
        my += weight(i) * p.1;
    }
    mx /= total;
    my /= total;
    let (mut mxx, mut myy, mut mxy, mut mxz, mut myz, mut mzz) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, p) in points.iter().enumerate() {
        let w = weight(i);
        let (x, y) = (p.0 - mx, p.1 - my);
        let z = x * x + y * y;
        mxx += w * x * x;
        myy += w * y * y;
        mxy += w * x * y;
        mxz += w * x * z;
        myz += w * y * z;
        mzz += w * z * z;
    }
    mxx /= total;
    myy /= total;
    mxy /= total;
    mxz /= total;
    myz /= total;
    mzz /= total;
    let mz = mxx + myy;
    let cov_xy = mxx * myy - mxy * mxy;
    let var_z = mzz - mz * mz;
    let a3 = 4.0 * mz;
    let a2 = -3.0 * mz * mz - mzz;
    let a1 = var_z * mz + 4.0 * cov_xy * mz - mxz * mxz - myz * myz;
    let a0 = mxz * (mxz * myy - myz * mxy) + myz * (myz * mxx - mxz * mxy) - var_z * cov_xy;
    let (a22, a33) = (a2 + a2, a3 + a3 + a3);
    let (mut x, mut y) = (0.0f64, a0);
    for _ in 0..99 {
        let dy = a1 + x * (a22 + a33 * x);
        if dy == 0.0 {
            break;
        }
        let x_new = x - y / dy;
        if x_new == x || !x_new.is_finite() {
            break;
        }
        let y_new = a0 + x_new * (a1 + x_new * (a2 + x_new * a3));
        if y_new.abs() >= y.abs() {
            break;
        }
        x = x_new;
        y = y_new;
    }
    let det = x * x - x * mz + cov_xy;
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    let xc = (mxz * (myy - x) - myz * mxy) / det / 2.0;
    let yc = (myz * (mxx - x) - mxz * mxy) / det / 2.0;
    let circle = Circle {
        u: xc + mx,
        v: yc + my,
        r: libm::sqrt(xc * xc + yc * yc + mz),
    };
    (circle.u.is_finite() && circle.v.is_finite() && circle.r.is_finite()).then_some(circle)
}

/// Gauss–Newton geometric least squares minimising Σ(‖p − c‖ − r)²
/// (docs/08 §4.2 step 4). With `fixed_r` only the centre moves.
pub(crate) fn gauss_newton(
    points: &[(f64, f64)],
    start: Circle,
    fixed_r: Option<f64>,
    iterations: u32,
) -> Circle {
    let mut c = Circle {
        r: fixed_r.unwrap_or(start.r),
        ..start
    };
    for _ in 0..iterations {
        // Normal equations JᵀJ δ = −Jᵀe with J rows (−dx/d, −dy/d, −1).
        let mut jtj = [[0.0f64; 3]; 3];
        let mut jte = [0.0f64; 3];
        for p in points {
            let (dx, dy) = (p.0 - c.u, p.1 - c.v);
            let d = libm::hypot(dx, dy);
            if d <= 1e-12 {
                continue;
            }
            let row = [-dx / d, -dy / d, -1.0];
            let e = d - c.r;
            for i in 0..3 {
                jte[i] += row[i] * e;
                for j in 0..3 {
                    jtj[i][j] += row[i] * row[j];
                }
            }
        }
        let step = if fixed_r.is_some() {
            solve2(
                [[jtj[0][0], jtj[0][1]], [jtj[1][0], jtj[1][1]]],
                [-jte[0], -jte[1]],
            )
            .map(|s| [s[0], s[1], 0.0])
        } else {
            solve3(jtj, [-jte[0], -jte[1], -jte[2]])
        };
        let Some(step) = step else { break };
        c.u += step[0];
        c.v += step[1];
        c.r += step[2];
    }
    c
}

fn solve2(a: [[f64; 2]; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    let det = a[0][0] * a[1][1] - a[0][1] * a[1][0];
    if det.abs() <= 1e-12 {
        return None;
    }
    Some([
        (b[0] * a[1][1] - a[0][1] * b[1]) / det,
        (a[0][0] * b[1] - b[0] * a[1][0]) / det,
    ])
}

fn solve3(a: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det3 = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let det = det3(a);
    if det.abs() <= 1e-12 {
        return None;
    }
    let mut out = [0.0; 3];
    for (col, slot) in out.iter_mut().enumerate() {
        let mut m = a;
        for row in 0..3 {
            m[row][col] = b[row];
        }
        *slot = det3(m) / det;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_circle(c: Circle, n: usize, from: f64, to: f64) -> Vec<(f64, f64)> {
        (0..n)
            .map(|k| {
                let t = from + (to - from) * k as f64 / n as f64;
                (c.u + c.r * libm::cos(t), c.v + c.r * libm::sin(t))
            })
            .collect()
    }

    #[test]
    fn fr_det_002_exact_constructions_recover_the_circle() {
        let truth = Circle {
            u: 12.3,
            v: -4.5,
            r: 7.25,
        };
        let p = on_circle(truth, 3, 0.2, 5.0);
        let c = through_3(p[0], p[1], p[2]).unwrap();
        assert!((c.u - truth.u).abs() < 1e-9 && (c.v - truth.v).abs() < 1e-9);
        assert!((c.r - truth.r).abs() < 1e-9);
        assert!(through_3((0.0, 0.0), (1.0, 1.0), (2.0, 2.0)).is_none());
        let c = through_2_fixed(p[0], p[1], truth.r, (12.0, -4.0)).unwrap();
        assert!((c.u - truth.u).abs() < 1e-9 && (c.v - truth.v).abs() < 1e-9);
        assert!(through_2_fixed((0.0, 0.0), (20.0, 0.0), 5.0, (0.0, 0.0)).is_none());
    }

    #[test]
    fn fr_det_002_taubin_and_gauss_newton_fit_partial_arcs() {
        let truth = Circle {
            u: 100.4,
            v: 80.7,
            r: 50.0,
        };
        let points = on_circle(truth, 40, 0.0, 3.5);
        let t = taubin(&points, None).unwrap();
        assert!((t.u - truth.u).abs() < 1e-6 && (t.r - truth.r).abs() < 1e-6);
        let start = Circle {
            u: 98.0,
            v: 83.0,
            r: 47.0,
        };
        let g = gauss_newton(&points, start, None, 6);
        assert!((g.u - truth.u).abs() < 1e-6 && (g.v - truth.v).abs() < 1e-6);
        let f = gauss_newton(&points, start, Some(50.0), 6);
        assert!((f.u - truth.u).abs() < 1e-6 && f.r == 50.0);
        assert!(taubin(&points[..2], None).is_none());
    }
}
