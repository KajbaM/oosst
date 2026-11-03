//! Test-only helpers for the synthetic accuracy cases (docs/19 §2.3).

use super::synth::{self, SynthParams};
use super::types::{Candidate, Hints, LumaFrame, Method, Quality};
use rand_chacha::ChaCha8Rng;

/// Centre-error statistics over a set of trials (px).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ErrorStats {
    pub n: usize,
    /// sqrt(mean ‖e‖²).
    pub rms: f64,
    /// ‖mean e‖ — the systematic part.
    pub bias: f64,
    pub max: f64,
}

pub(crate) fn stats(errors: &[(f64, f64)]) -> ErrorStats {
    let n = errors.len().max(1) as f64;
    let (mut sx, mut sy, mut sq, mut max) = (0.0, 0.0, 0.0, 0.0f64);
    for &(ex, ey) in errors {
        sx += ex;
        sy += ey;
        let d2 = ex * ex + ey * ey;
        sq += d2;
        max = max.max(libm::sqrt(d2));
    }
    ErrorStats {
        n: errors.len(),
        rms: libm::sqrt(sq / n),
        bias: libm::hypot(sx / n, sy / n),
        max,
    }
}

/// A random point in the disk of radius `max` (uniform angle and radius).
pub(crate) fn offset(rng: &mut ChaCha8Rng, max: f64) -> (f64, f64) {
    let angle = synth::uniform(rng, 0.0, core::f64::consts::TAU);
    let radius = synth::uniform(rng, 0.0, max);
    (radius * libm::cos(angle), radius * libm::sin(angle))
}

/// A rendered frame that owns its pixels.
pub(crate) struct Image {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Image {
    pub fn render(params: &SynthParams) -> Self {
        Self {
            width: params.width,
            height: params.height,
            data: synth::render(params),
        }
    }

    pub fn frame(&self) -> LumaFrame<'_> {
        LumaFrame::packed(self.width, self.height, &self.data).expect("consistent geometry")
    }

    /// Round-trips the luma through a baseline JPEG at `quality` (the MJPEG
    /// case of docs/08 §10).
    pub fn jpeg_roundtrip(&self, quality: u8) -> Self {
        let mut encoded = Vec::new();
        jpeg_encoder::Encoder::new(&mut encoded, quality)
            .encode(
                &self.data,
                self.width as u16,
                self.height as u16,
                jpeg_encoder::ColorType::Luma,
            )
            .expect("jpeg encode");
        let options = zune_core::options::DecoderOptions::default()
            .jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::Luma);
        let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
            zune_core::bytestream::ZCursor::new(&encoded),
            options,
        );
        let data = decoder.decode().expect("jpeg decode");
        assert_eq!(data.len(), self.data.len());
        Self {
            width: self.width,
            height: self.height,
            data,
        }
    }
}

/// An initial estimate as D1/D3 would hand it to D2.
pub(crate) fn initial(u: f64, v: f64, r: f64, method: Method) -> Hints {
    Hints {
        initial: Some(Candidate {
            u,
            v,
            r,
            confidence: 0.8,
            method,
            quality: Quality::default(),
        }),
        ..Hints::default()
    }
}
