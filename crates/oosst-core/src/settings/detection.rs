//! Detection, gating, tracking and Kalman settings (appendix A, docs/08).

use super::AutoOr;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Fusion {
    Single,
    #[default]
    Cascade,
    Consensus,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub enum DetectorId {
    #[default]
    D1,
    D2,
    D3,
    D4,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct DetectorSettings {
    pub fusion: Fusion,
    /// The only method run in `single` fusion.
    pub primary: DetectorId,
    /// Methods run and combined in `consensus` fusion; at least one.
    #[schemars(length(min = 1))]
    pub consensus_set: BTreeSet<DetectorId>,
    /// `cascade`: refine the initial estimate with D2 (docs/08 §5).
    /// Off saves D2's cost at the price of sub-pixel precision.
    pub cascade_refine: bool,
    /// `cascade`: run D3 when D1 finds nothing (docs/08 §4.3 item 1).
    /// Off saves D3's cost on frames without a D1 candidate.
    pub cascade_fallback: bool,
}

impl Default for DetectorSettings {
    fn default() -> Self {
        Self {
            fusion: Fusion::Cascade,
            primary: DetectorId::D1,
            consensus_set: [DetectorId::D1, DetectorId::D2, DetectorId::D3].into(),
            cascade_refine: true,
            cascade_fallback: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThresholdMode {
    Fixed,
    #[default]
    Otsu,
    Adaptive,
}

/// D1 threshold + morphology + moments (docs/08 §4.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct D1Settings {
    pub threshold_mode: ThresholdMode,
    pub threshold: u8,
    #[schemars(range(min = 0, max = 50))]
    pub adaptive_c: u32,
    /// Closing kernel size (odd); `auto` derives it from the expected radius.
    #[schemars(extend("x-odd" = true))]
    pub k_close: AutoOr<1, 31>,
    #[schemars(range(min = 1, max = 15), extend("x-odd" = true))]
    pub k_open: u32,
    #[schemars(range(min = 0.3, max = 1.0))]
    pub min_circularity: f64,
    #[schemars(range(min = 0.0, max = 0.95))]
    pub max_eccentricity: f64,
    /// Minimum radius; auto ±25 % around the locked scale when locked.
    #[schemars(range(min = 2, max = 1000))]
    pub r_min_px: u32,
    #[schemars(range(min = 2, max = 1000))]
    pub r_max_px: u32,
}

impl Default for D1Settings {
    fn default() -> Self {
        Self {
            threshold_mode: ThresholdMode::Otsu,
            threshold: 80,
            adaptive_c: 7,
            k_close: AutoOr::Auto,
            k_open: 3,
            min_circularity: 0.75,
            max_eccentricity: 0.6,
            r_min_px: 10,
            r_max_px: 300,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FixedRadius {
    #[default]
    Auto,
    On,
    Off,
}

/// D2 radial edge fit (docs/08 §4.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct D2Settings {
    #[schemars(range(min = 24, max = 360))]
    pub rays: u32,
    #[schemars(range(min = 0.1, max = 0.6))]
    pub search_band: f64,
    #[schemars(range(min = 1.0, max = 100.0))]
    pub min_gradient: f64,
    #[schemars(range(min = 0, max = 200))]
    pub ransac_iters: u32,
    #[schemars(range(min = 0.2, max = 5.0))]
    pub inlier_tol_px: f64,
    pub fixed_radius: FixedRadius,
}

impl Default for D2Settings {
    fn default() -> Self {
        Self {
            rays: 90,
            search_band: 0.35,
            min_gradient: 8.0,
            ransac_iters: 40,
            inlier_tol_px: 1.0,
            fixed_radius: FixedRadius::Auto,
        }
    }
}

/// D3 gradient Hough (docs/08 §4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct D3Settings {
    #[schemars(range(min = 1.0, max = 255.0))]
    pub min_gradient: f64,
    #[schemars(range(min = 1, max = 20))]
    pub max_peaks: u32,
    pub min_contrast: u8,
}

impl Default for D3Settings {
    fn default() -> Self {
        Self {
            min_gradient: 20.0,
            max_peaks: 5,
            min_contrast: 25,
        }
    }
}

/// D4 template NCC (docs/08 §4.4), optional.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct D4Settings {
    pub enabled: bool,
}

/// Outlier gating (docs/08 §6.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct GateSettings {
    #[schemars(range(min = 0.0, max = 1.0))]
    pub min_confidence: f64,
    #[schemars(range(min = 1.0, max = 50.0))]
    pub radius_pct: f64,
    #[schemars(range(min = 1.0, max = 100.0))]
    pub jump_px: f64,
    #[schemars(range(min = 100.0, max = 20000.0))]
    pub v_max_mm_s: f64,
    pub spike_filter: bool,
}

impl Default for GateSettings {
    fn default() -> Self {
        Self {
            min_confidence: 0.5,
            radius_pct: 8.0,
            jump_px: 6.0,
            v_max_mm_s: 2000.0,
            spike_filter: true,
        }
    }
}

/// ROI tracking and acquisition (docs/08 §5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct TrackingSettings {
    #[schemars(range(min = 1.2, max = 5.0))]
    pub roi_factor: f64,
    #[schemars(range(min = 20, max = 2000))]
    pub acquire_after_ms: u32,
    #[schemars(extend("enum" = [1, 2, 4]))]
    pub acquire_downscale: u32,
    #[schemars(range(min = 1, max = 20))]
    pub acq_frames: u32,
}

impl Default for TrackingSettings {
    fn default() -> Self {
        Self {
            roi_factor: 2.0,
            acquire_after_ms: 100,
            acquire_downscale: 2,
            acq_frames: 3,
        }
    }
}

/// Constant-velocity Kalman predictor (docs/08 §5.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "equip", "x-apply" = "live"))]
pub struct KalmanSettings {
    /// Process noise.
    #[schemars(range(min = 0.1, max = 10000.0))]
    pub q: f64,
}

impl Default for KalmanSettings {
    fn default() -> Self {
        Self { q: 50.0 }
    }
}
