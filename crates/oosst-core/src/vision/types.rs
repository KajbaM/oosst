//! The shared vision contract (docs/08 §1, §4, §8.1). Every detector, the
//! fusion stage and the temporal pipeline exchange these types.

use serde::{Deserialize, Serialize};

/// A borrowed 8-bit luma plane (docs/08 §1–§2). Row `y` starts at
/// `y * stride`; only the first `width` bytes of each row are pixels.
#[derive(Clone, Copy, Debug)]
pub struct LumaFrame<'a> {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub data: &'a [u8],
}

impl<'a> LumaFrame<'a> {
    /// A tightly packed frame (`stride == width`). `None` if `data` is too
    /// short for the geometry.
    pub fn packed(width: u32, height: u32, data: &'a [u8]) -> Option<Self> {
        Self::new(width, height, width, data)
    }

    /// A frame with an explicit row stride. `None` if the geometry is
    /// inconsistent with `data`.
    pub fn new(width: u32, height: u32, stride: u32, data: &'a [u8]) -> Option<Self> {
        if width == 0 || height == 0 || stride < width {
            return None;
        }
        let needed = (stride as usize)
            .checked_mul(height as usize - 1)?
            .checked_add(width as usize)?;
        (data.len() >= needed).then_some(Self {
            width,
            height,
            stride,
            data,
        })
    }

    /// The pixel at (x, y); callers keep coordinates inside the frame.
    #[inline]
    pub fn at(&self, x: u32, y: u32) -> u8 {
        self.data[y as usize * self.stride as usize + x as usize]
    }

    /// The full-frame region.
    pub fn full_roi(&self) -> Roi {
        Roi {
            x0: 0,
            y0: 0,
            x1: self.width,
            y1: self.height,
        }
    }
}

/// A half-open pixel rectangle [x0, x1) × [y0, y1) (docs/08 §3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roi {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

impl Roi {
    /// A square of side `2·half` centred on (u, v), clipped to the frame.
    pub fn around(u: f64, v: f64, half: f64, width: u32, height: u32) -> Self {
        let clip = |value: f64, max: u32| value.floor().clamp(0.0, f64::from(max)) as u32;
        Self {
            x0: clip(u - half, width),
            y0: clip(v - half, height),
            x1: clip(u + half + 1.0, width),
            y1: clip(v + half + 1.0, height),
        }
    }

    pub fn width(&self) -> u32 {
        self.x1.saturating_sub(self.x0)
    }

    pub fn height(&self) -> u32 {
        self.y1.saturating_sub(self.y0)
    }

    pub fn is_empty(&self) -> bool {
        self.width() == 0 || self.height() == 0
    }
}

/// Detector identity; the discriminant is the `methods` bitmask bit
/// (docs/08 §8.1: D1=1, D2=2, D3=4). Bit 8 is reserved: the removed D4
/// detector (FR-DET-004) had it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Method {
    D1 = 1,
    D2 = 2,
    D3 = 4,
}

impl Method {
    pub const fn bit(self) -> u8 {
        self as u8
    }
}

/// Per-candidate quality measures (docs/08 §4); each detector fills the
/// ones it computes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Quality {
    pub circularity: Option<f64>,
    /// Shortest / longest axis of the blob from its second moments (D1):
    /// 1 for a circle.
    #[serde(default)]
    pub axis_ratio: Option<f64>,
    pub residual_px: Option<f64>,
    /// Fraction of the expected edge that supported the fit (D2) or of the
    /// disk area that was visible.
    pub coverage: Option<f64>,
    /// Paper − black level difference in grey levels.
    pub contrast: Option<f64>,
    /// How much the blob looks like the black disc
    /// ([`super::select::disc_look`]). Only the full-frame search sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<f64>,
    /// The grey level in the middle between the paper and the black (D1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub middle: Option<u8>,
    /// The candidate touched the ROI or frame border.
    pub border_touch: bool,
    /// D2 inlier count, used for its fusion variance.
    pub inliers: Option<u32>,
    /// Method bitmask behind a fused candidate (D1=1, D2=2, D3=4;
    /// docs/08 §5, §8.1). Set by `fusion::FusedDetector`; 0 on a single
    /// detector's own candidates.
    #[serde(default)]
    pub methods: u8,
}

/// One circle hypothesis in raw image pixels (docs/08 §4).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub u: f64,
    pub v: f64,
    pub r: f64,
    /// In [0, 1].
    pub confidence: f64,
    pub method: Method,
    pub quality: Quality,
}

/// Threshold state carried between frames (D1 fixed/otsu/adaptive).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThresholdState {
    /// Last threshold used (grey level), if any.
    pub level: Option<u8>,
}

/// Why a detector runs (FR-DET-019, docs/08 §3). D1 smooths its threshold
/// from call to call. This is correct only for calls that see the same disc.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    /// The disc of the last frame. D1 continues its threshold, or starts
    /// with the one in the hints.
    #[default]
    Follow,
    /// The disc is not known. The full-frame search stops at the first disc
    /// that the gates accept. D1 does not store its threshold.
    Find,
    /// All discs of the frame, while the tracker follows one of them. D1
    /// does not store its threshold.
    Survey,
}

/// What the pipeline knows before detecting (docs/08 §4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hints {
    /// Expected black-disk radius from the locked scale and R_ref.
    pub r_expected: Option<f64>,
    /// When true, detectors that can (D2 `fixed_radius`) hold r at
    /// `r_expected` — needed for partially visible disks.
    pub radius_locked: bool,
    /// Predicted centre (u, v) from the Kalman filter at this frame's time.
    pub predicted: Option<(f64, f64)>,
    /// An initial estimate to refine (cascade: D1/D3 result for D2).
    pub initial: Option<Candidate>,
    /// Why the detector runs.
    #[serde(default)]
    pub purpose: Purpose,
    /// The threshold that D1 starts with. Without a level, D1 uses its own.
    pub threshold: ThresholdState,
}

/// Per-sample flag bits (docs/08 §8.1, normative; persisted in `aim.v1`).
pub mod flags {
    pub const VALID: u16 = 1 << 0;
    pub const REJECTED: u16 = 1 << 1;
    pub const SPIKE: u16 = 1 << 2;
    pub const INTERPOLATED: u16 = 1 << 3;
    pub const BORDER: u16 = 1 << 4;
    pub const ACQUIRE: u16 = 1 << 5;
    pub const TS_REPAIRED: u16 = 1 << 6;
    pub const SCALE_UNLOCKED: u16 = 1 << 7;
    pub const REJ_CONFIDENCE: u16 = 1 << 8;
    pub const REJ_RADIUS: u16 = 1 << 9;
    pub const REJ_JUMP: u16 = 1 << 10;
    pub const REJ_NO_CANDIDATE: u16 = 1 << 11;
    /// Live `aim` channel only (docs/17 §3.5.1): the valid sample joins the
    /// previous valid sample across a short gap (FR-DET-010, docs/08 §6.3).
    /// The tracker output and `aim.v1` keep this bit 0, so it is inside
    /// [`RESERVED`].
    pub const INTERP_JOIN: u16 = 1 << 12;
    /// Live `aim` channel only (docs/17 §3.3): the sample is not yet
    /// spike-classified (docs/08 §6.2). Only clients without
    /// `spike_delay` receive it (FR-DET-009). The tracker output and
    /// `aim.v1` keep this bit 0, so it is inside [`RESERVED`].
    pub const PROVISIONAL: u16 = 1 << 13;
    /// `aim.v1` only (docs/16 §5.3): a valid sample that no trace and no
    /// held run has. The trace readers leave it out. The tracker output
    /// keeps this bit 0, so it is inside [`RESERVED`].
    pub const OFF_TRACE: u16 = 1 << 14;
    /// Bits 12–15 are reserved and must be 0.
    pub const RESERVED: u16 = 0xF000;
}

/// One output sample per processed frame (docs/08 §8.1). `x_mm`/`y_mm`
/// are NaN unless [`flags::VALID`] is set.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AimSample {
    /// Session clock, mid-exposure.
    pub t_us: i64,
    pub seq: u64,
    pub x_mm: f32,
    pub y_mm: f32,
    pub u_px: f32,
    pub v_px: f32,
    pub r_px: f32,
    /// Confidence × 255.
    pub conf: u8,
    /// Method bitmask (D1=1, D2=2, D3=4; bit 8 is reserved).
    pub methods: u8,
    pub flags: u16,
}

impl AimSample {
    pub fn is_valid(&self) -> bool {
        self.flags & flags::VALID != 0
    }
}

/// A circle detector (docs/08 §4). Implementations are pure; any state
/// they need between frames travels in [`Hints`].
pub trait Detector {
    fn method(&self) -> Method;
    /// Candidates inside `roi`, best first.
    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate>;

    /// Debug data of the last [`Detector::detect`] call with the same
    /// arguments (FR-DET-012, docs/08 §8.2). Only a debug request calls
    /// this; the per-frame path never does. The default gives nothing.
    fn debug_detail(
        &self,
        _frame: &LumaFrame<'_>,
        _roi: &Roi,
        _hints: &Hints,
        _request: &super::debug::DebugRequest,
    ) -> super::debug::DetectorDebug {
        super::debug::DetectorDebug::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_det_001_frame_geometry_is_checked() {
        let data = [0u8; 12];
        assert!(LumaFrame::packed(4, 3, &data).is_some());
        assert!(LumaFrame::packed(4, 4, &data).is_none());
        assert!(LumaFrame::new(3, 3, 4, &data[..11]).is_some());
        assert!(LumaFrame::new(5, 2, 4, &data).is_none());
        assert!(LumaFrame::packed(0, 3, &data).is_none());
    }

    #[test]
    fn fr_det_001_roi_is_clipped_to_the_frame() {
        let roi = Roi::around(5.0, 5.0, 10.0, 100, 50);
        assert_eq!((roi.x0, roi.y0, roi.x1, roi.y1), (0, 0, 16, 16));
        let roi = Roi::around(95.5, 45.0, 10.0, 100, 50);
        assert_eq!((roi.x0, roi.x1, roi.y1), (85, 100, 50));
        assert!(Roi::around(-50.0, -50.0, 10.0, 100, 50).is_empty());
    }

    #[test]
    fn fr_det_001_flag_bits_match_the_normative_table() {
        assert_eq!(flags::REJ_NO_CANDIDATE, 0x0800);
        assert_eq!(flags::RESERVED & flags::REJ_NO_CANDIDATE, 0);
        assert_eq!(Method::D3.bit() | Method::D1.bit(), 5);
    }
}
