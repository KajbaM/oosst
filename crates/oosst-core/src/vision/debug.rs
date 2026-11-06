//! On-demand debug outputs of the detectors (FR-DET-012, docs/08 §8.2).
//!
//! The overlay is vector data: the search ROI, the prediction, every
//! method's candidates, the fused circle, the D2 edge points with their
//! inlier state, and a small thumbnail of the D1 threshold mask. The
//! station draws nothing into the image.
//!
//! The outputs cost nothing when no client asks for them. The caller arms
//! the fused detector for one frame with
//! [`FusedDetector::request_debug`](super::fusion::FusedDetector::request_debug)
//! and reads the result with
//! [`FusedDetector::take_debug`](super::fusion::FusedDetector::take_debug).
//! When the detector is not armed, the per-frame path reads one flag.

use super::binary::BitMask;
use super::d2::EdgePoint;
use super::types::{Candidate, Method, Roi};
use serde::Serialize;

/// Largest thumbnail side when the request gives 0.
pub const DEFAULT_MASK_MAX_SIDE: u32 = 160;

/// What to collect in addition to the always-present vectors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct DebugRequest {
    /// D2 edge points with inlier state (`edges+fit` view).
    pub edges: bool,
    /// The D1 threshold mask as a thumbnail (`mask` view).
    pub mask: bool,
    /// Largest side of the mask thumbnail in pixels (0 = default).
    pub mask_max_side: u32,
}

impl DebugRequest {
    /// Every output (`all` view).
    pub const ALL: Self = Self {
        edges: true,
        mask: true,
        mask_max_side: DEFAULT_MASK_MAX_SIDE,
    };
}

/// A downscaled binary mask: `data` holds `width × height` bytes, row by
/// row, 255 where any source pixel of the block is set, else 0. The
/// thumbnail pixel (x, y) covers the source pixels from
/// `(roi.x0 + x·scale, roi.y0 + y·scale)`, `scale` pixels on each side.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct MaskThumbnail {
    pub roi: Roi,
    pub scale: u32,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl MaskThumbnail {
    /// Downscales `mask` (which covers `roi`) so that no side is longer
    /// than `max_side`.
    pub fn from_mask(mask: &BitMask, roi: Roi, max_side: u32) -> Self {
        let max_side = if max_side == 0 {
            DEFAULT_MASK_MAX_SIDE
        } else {
            max_side
        } as usize;
        let (w, h) = (mask.width(), mask.height());
        if w == 0 || h == 0 {
            return Self {
                roi,
                scale: 1,
                ..Self::default()
            };
        }
        let scale = w.max(h).div_ceil(max_side).max(1);
        let (tw, th) = (w.div_ceil(scale), h.div_ceil(scale));
        let mut data = vec![0u8; tw * th];
        for y in 0..h {
            for x in 0..w {
                if mask.get(x, y) {
                    data[(y / scale) * tw + x / scale] = 255;
                }
            }
        }
        Self {
            roi,
            scale: scale as u32,
            width: tw as u32,
            height: th as u32,
            data,
        }
    }
}

/// Extra debug data of one detector call (see `Detector::debug_detail`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct DetectorDebug {
    pub edges: Vec<EdgePoint>,
    pub mask: Option<MaskThumbnail>,
}

/// One method's part of a fused detection.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MethodDebug {
    pub method: Method,
    pub candidates: Vec<Candidate>,
    #[serde(flatten)]
    pub detail: DetectorDebug,
}

/// One fused detection call: the overlay vectors plus each method's data.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DetectionDebug {
    pub roi: Roi,
    pub predicted: Option<(f64, f64)>,
    pub fused: Option<Candidate>,
    /// Method bitmask of the fused result.
    pub methods: u8,
    pub per_method: Vec<MethodDebug>,
}

/// The debug data of all detector calls since the request (the tracker
/// can search a frame two times: track ROI, then full frame).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct DebugFrame {
    pub request: DebugRequest,
    pub calls: Vec<DetectionDebug>,
}
