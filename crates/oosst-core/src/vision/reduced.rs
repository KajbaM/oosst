//! A smaller image for the second fit of D2 (FR-DET-021, docs/08 §4.2).
//!
//! An edge that is not sharp is as wide as a part of the disc radius. On a
//! large disc it goes over many pixels, so its gradient per pixel is small,
//! and D2 does not see it. The mean of `factor` × `factor` pixels makes the
//! edge steeper by `factor` and the noise smaller by `factor`.

use super::d2::D2Fit;
use super::types::{Candidate, Hints, LumaFrame, Roi};

/// The disc radius in the smaller image is at least this number of pixels.
const RADIUS_PX: f64 = 28.0;

pub(super) struct Reduced {
    factor: u32,
    width: u32,
    height: u32,
    data: Vec<u8>,
    /// The complete pixels of the area.
    pub roi: Roi,
}

impl Reduced {
    /// `roi` of the frame for a disc of the radius `r`. `None` when the disc
    /// is too small for a smaller image.
    pub fn new(frame: &LumaFrame<'_>, roi: &Roi, r: f64) -> Option<Self> {
        let factor = (r / RADIUS_PX).min(16.0) as u32;
        if factor < 2 {
            return None;
        }
        let (width, height) = (frame.width / factor, frame.height / factor);
        let roi = Roi {
            x0: roi.x0.div_ceil(factor),
            y0: roi.y0.div_ceil(factor),
            x1: (roi.x1 / factor).min(width),
            y1: (roi.y1 / factor).min(height),
        };
        if roi.is_empty() {
            return None;
        }
        let mut data = vec![0u8; width as usize * height as usize];
        let (step, pixels) = (factor as usize, factor * factor);
        let mut sums = vec![0u32; roi.width() as usize];
        for y in roi.y0..roi.y1 {
            sums.fill(pixels / 2);
            for row in y * factor..(y + 1) * factor {
                let from = row as usize * frame.stride as usize + roi.x0 as usize * step;
                let line = &frame.data[from..from + sums.len() * step];
                for (sum, block) in sums.iter_mut().zip(line.chunks_exact(step)) {
                    *sum += block.iter().map(|&v| u32::from(v)).sum::<u32>();
                }
            }
            let from = y as usize * width as usize + roi.x0 as usize;
            for (out, sum) in data[from..].iter_mut().zip(&sums) {
                *out = (sum / pixels) as u8;
            }
        }
        Some(Self {
            factor,
            width,
            height,
            data,
            roi,
        })
    }

    pub fn frame(&self) -> Option<LumaFrame<'_>> {
        LumaFrame::packed(self.width, self.height, &self.data)
    }

    /// The hints in the pixels of the smaller image.
    pub fn hints(&self, hints: &Hints) -> Hints {
        let f = f64::from(self.factor);
        // The centre of the pixel (x, y) is (x, y) in both images.
        let at = |c: f64| (c - (f - 1.0) / 2.0) / f;
        Hints {
            r_expected: hints.r_expected.map(|r| r / f),
            predicted: hints.predicted.map(|(u, v)| (at(u), at(v))),
            initial: hints.initial.map(|c| Candidate {
                u: at(c.u),
                v: at(c.v),
                r: c.r / f,
                ..c
            }),
            ..*hints
        }
    }

    /// The fit in the pixels of the camera image.
    pub fn restore(&self, mut fit: D2Fit) -> D2Fit {
        let f = f64::from(self.factor);
        let at = |c: f64| c * f + (f - 1.0) / 2.0;
        let candidate = &mut fit.candidate;
        candidate.u = at(candidate.u);
        candidate.v = at(candidate.v);
        candidate.r *= f;
        candidate.quality.residual_px = candidate.quality.residual_px.map(|r| r * f);
        for edge in &mut fit.edges {
            edge.u = at(edge.u);
            edge.v = at(edge.v);
            edge.gradient /= f;
        }
        fit
    }
}
