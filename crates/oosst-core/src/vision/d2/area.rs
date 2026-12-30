//! The sampling area of the rays of D2 (docs/08 §4.2 step 2).

use crate::vision::circle::Circle;
use crate::vision::types::{LumaFrame, Roi};

/// Samples of a ray that one step interpolates together.
pub(super) const SAMPLE_BLOCK: usize = 4;

/// The sampling area: ROI ∩ frame, as the continuous range where bilinear
/// interpolation only touches pixels inside it.
pub(super) struct Bounds {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    /// Largest x and y that bilinear sampling may use.
    fx_max: f64,
    fy_max: f64,
}

impl Bounds {
    pub(super) fn new(frame: &LumaFrame<'_>, roi: &Roi) -> Option<Self> {
        let (x0, y0) = (roi.x0.min(frame.width), roi.y0.min(frame.height));
        let (x1, y1) = (roi.x1.min(frame.width), roi.y1.min(frame.height));
        (x1 >= x0 + 2 && y1 >= y0 + 2).then_some(Self {
            x0,
            y0,
            x1,
            y1,
            fx_max: f64::from(x1 - 1),
            fy_max: f64::from(y1 - 1),
        })
    }

    /// Width plus height: more than the distance of any two samples.
    pub(super) fn half_perimeter(&self) -> f64 {
        f64::from(self.x1 - self.x0) + f64::from(self.y1 - self.y0)
    }

    /// The distance from `c` to the farthest position of the area.
    pub(super) fn farthest(&self, c: (f64, f64)) -> f64 {
        let along = |c: f64, from: u32, to: f64| (c - f64::from(from)).abs().max((c - to).abs());
        libm::hypot(
            along(c.0, self.x0, self.fx_max),
            along(c.1, self.y0, self.fy_max),
        )
    }

    /// Bilinear sample at continuous (x, y); `None` outside the bounds.
    #[inline]
    pub(super) fn sample(&self, frame: &LumaFrame<'_>, x: f64, y: f64) -> Option<f64> {
        // Pixel (x, y) is centred on (x, y) (docs/10 §2).
        let (fx, fy) = (x, y);
        if !(fx >= f64::from(self.x0)
            && fy >= f64::from(self.y0)
            && fx <= self.fx_max
            && fy <= self.fy_max)
        {
            return None;
        }
        // fx, fy ≥ 0 here, so truncation is the floor; the last column and
        // row interpolate with weight 1 towards the previous pixel pair.
        let ix = (fx as usize).min(self.x1 as usize - 2);
        let iy = (fy as usize).min(self.y1 as usize - 2);
        let tx = fx - ix as f64;
        let ty = fy - iy as f64;
        let stride = frame.stride as usize;
        let i = iy * stride + ix;
        let d = &frame.data[i..i + stride + 2];
        let (a, b) = (f64::from(d[0]), f64::from(d[1]));
        let (c, e) = (f64::from(d[stride]), f64::from(d[stride + 1]));
        let top = a + (b - a) * tx;
        let bottom = c + (e - c) * tx;
        Some(top + (bottom - top) * ty)
    }

    /// The samples at the positions of a block, equal to [`Self::sample`] of
    /// each position; `None` when a position is outside the bounds.
    #[inline]
    pub(super) fn sample_block(
        &self,
        frame: &LumaFrame<'_>,
        at: &[(f64, f64); SAMPLE_BLOCK],
    ) -> Option<[f64; SAMPLE_BLOCK]> {
        let (x_min, y_min) = (f64::from(self.x0), f64::from(self.y0));
        let inside = at.iter().fold(true, |all, &(x, y)| {
            all & (x >= x_min) & (y >= y_min) & (x <= self.fx_max) & (y <= self.fy_max)
        });
        if !inside {
            return None;
        }
        let (ix_max, iy_max) = (self.x1 - 2, self.y1 - 2);
        let stride = frame.stride as usize;
        // The four pixels around each position, then the interpolation of all
        // positions as vector code.
        let mut pixels = [[0.0; SAMPLE_BLOCK]; 4];
        let mut fractions = [[0.0; SAMPLE_BLOCK]; 2];
        for (k, &(x, y)) in at.iter().enumerate() {
            let (ix, iy) = ((x as u32).min(ix_max), (y as u32).min(iy_max));
            fractions[0][k] = x - f64::from(ix);
            fractions[1][k] = y - f64::from(iy);
            let i = iy as usize * stride + ix as usize;
            let d = &frame.data[i..i + stride + 2];
            pixels[0][k] = f64::from(d[0]);
            pixels[1][k] = f64::from(d[1]);
            pixels[2][k] = f64::from(d[stride]);
            pixels[3][k] = f64::from(d[stride + 1]);
        }
        let ([a, b, c, e], [tx, ty]) = (&pixels, &fractions);
        Some(core::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * tx[k];
            let bottom = c[k] + (e[k] - c[k]) * tx[k];
            top + (bottom - top) * ty[k]
        }))
    }

    /// True if the circle extends beyond the sampling area.
    /// The area covers [x0 − ½, x1 − ½) × [y0 − ½, y1 − ½).
    pub(super) fn cuts(&self, c: &Circle) -> bool {
        c.u - c.r < f64::from(self.x0) - 0.5
            || c.v - c.r < f64::from(self.y0) - 0.5
            || c.u + c.r > f64::from(self.x1) - 0.5
            || c.v + c.r > f64::from(self.y1) - 0.5
    }
}
