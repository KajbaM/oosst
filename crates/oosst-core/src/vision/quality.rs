//! Image-quality assistant metrics (FR-CAL-003, docs/10 §6.2): sharpness
//! as the 10–90 % edge width along radial profiles of the detected circle,
//! contrast as (median background − median black) / 255, and the motion
//! blur of an exposure time.

use super::LumaFrame;
use libm::{cos, floor, sin};
use serde::Serialize;

/// Targets of docs/10 §6.2.
pub const EDGE_WIDTH_MAX_PX: f64 = 2.0;
pub const CONTRAST_MIN: f64 = 0.35;
/// Blur limit at the reference aim speed: exposure ≤ 2 ms.
pub const BLUR_LIMIT_MM: f64 = 0.1;
pub const REFERENCE_SPEED_MM_S: f64 = 50.0;

/// The smallest black-disk diameter in the image for a good setup, px
/// (NFR-ACC-003, docs/06 §3). There is no upper limit: more pixels give more
/// precision.
pub const MIN_DIAMETER_PX: f64 = 60.0;

/// True when a black-disk diameter is at least [`MIN_DIAMETER_PX`].
pub fn in_setup_range(diameter_px: f64) -> bool {
    diameter_px >= MIN_DIAMETER_PX
}

/// Radial profiles per circle.
const RAYS: usize = 32;
/// Half length of a profile around the edge, px.
const HALF_PX: f64 = 6.0;
/// Sample step along a profile, px.
const STEP_PX: f64 = 0.25;

/// The metrics of one frame and one detected circle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ImageQuality {
    /// Mean 10–90 % edge width, px. `None` when no profile is usable.
    pub edge_width_px: Option<f64>,
    pub contrast: Option<f64>,
    /// Blur at 50 mm/s for the exposure, nominal mm. `None` without an
    /// exposure time.
    pub blur_mm: Option<f64>,
    pub sharp: bool,
    pub contrast_ok: bool,
    pub exposure_ok: bool,
}

/// Bilinear luma at (x, y); `None` outside the frame.
fn sample(frame: &LumaFrame, x: f64, y: f64) -> Option<f64> {
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let (x0, y0) = (floor(x), floor(y));
    let (ix, iy) = (x0 as u32, y0 as u32);
    if ix + 1 >= frame.width || iy + 1 >= frame.height {
        return None;
    }
    let (fx, fy) = (x - x0, y - y0);
    let at = |dx: u32, dy: u32| f64::from(frame.at(ix + dx, iy + dy));
    Some(
        at(0, 0) * (1.0 - fx) * (1.0 - fy)
            + at(1, 0) * fx * (1.0 - fy)
            + at(0, 1) * (1.0 - fx) * fy
            + at(1, 1) * fx * fy,
    )
}

/// The 10–90 % rise distance of one profile from inside (dark) to outside
/// (bright), px. The levels are the means of the first and the last 2 px.
fn rise_px(profile: &[f64]) -> Option<f64> {
    let ends = (2.0 / STEP_PX) as usize;
    if profile.len() < 4 * ends {
        return None;
    }
    let low = profile[..ends].iter().sum::<f64>() / ends as f64;
    let high = profile[profile.len() - ends..].iter().sum::<f64>() / ends as f64;
    if high - low < 10.0 {
        return None;
    }
    let crossing = |fraction: f64| {
        let level = low + fraction * (high - low);
        profile.windows(2).enumerate().find_map(|(index, pair)| {
            (pair[0] < level && pair[1] >= level)
                .then(|| index as f64 + (level - pair[0]) / (pair[1] - pair[0]))
        })
    };
    let (a, b) = (crossing(0.1)?, crossing(0.9)?);
    (b > a).then_some((b - a) * STEP_PX)
}

/// Mean 10–90 % edge width over [`RAYS`] radial profiles of the circle.
pub fn edge_width_px(frame: &LumaFrame, u: f64, v: f64, r: f64) -> Option<f64> {
    let count = (2.0 * HALF_PX / STEP_PX) as usize + 1;
    let widths: Vec<f64> = (0..RAYS)
        .filter_map(|ray| {
            let angle = 2.0 * core::f64::consts::PI * ray as f64 / RAYS as f64;
            let (dx, dy) = (cos(angle), sin(angle));
            let profile: Option<Vec<f64>> = (0..count)
                .map(|k| {
                    let distance = r - HALF_PX + k as f64 * STEP_PX;
                    sample(frame, u + dx * distance, v + dy * distance)
                })
                .collect();
            rise_px(&profile?)
        })
        .collect();
    (widths.len() >= RAYS / 4).then(|| widths.iter().sum::<f64>() / widths.len() as f64)
}

fn median(values: &mut [u8]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    Some(f64::from(values[values.len() / 2]))
}

/// (median background − median black) / 255. The black is inside 0.8 r,
/// the background in the ring from 1.2 r to 1.5 r (every 2nd pixel).
pub fn contrast(frame: &LumaFrame, u: f64, v: f64, r: f64) -> Option<f64> {
    let (mut black, mut background) = (Vec::new(), Vec::new());
    let reach = 1.5 * r;
    let y0 = (v - reach).max(0.0) as u32;
    let y1 = ((v + reach) as u32).min(frame.height.saturating_sub(1));
    let x0 = (u - reach).max(0.0) as u32;
    let x1 = ((u + reach) as u32).min(frame.width.saturating_sub(1));
    for y in (y0..=y1).step_by(2) {
        for x in (x0..=x1).step_by(2) {
            let distance = libm::hypot(f64::from(x) - u, f64::from(y) - v);
            if distance <= 0.8 * r {
                black.push(frame.at(x, y));
            } else if (1.2 * r..=1.5 * r).contains(&distance) {
                background.push(frame.at(x, y));
            }
        }
    }
    Some((median(&mut background)? - median(&mut black)?) / 255.0)
}

/// Blur at the reference aim speed for an exposure, nominal mm.
pub fn blur_mm(exposure_us: f64) -> f64 {
    REFERENCE_SPEED_MM_S * exposure_us / 1e6
}

/// All metrics of a frame and a circle, with the pass flags of docs/10 §6.2.
pub fn image_quality(
    frame: &LumaFrame,
    u: f64,
    v: f64,
    r: f64,
    exposure_us: Option<f64>,
) -> ImageQuality {
    let edge_width_px = edge_width_px(frame, u, v, r);
    let contrast = contrast(frame, u, v, r);
    let blur_mm = exposure_us.filter(|value| *value > 0.0).map(blur_mm);
    ImageQuality {
        edge_width_px,
        contrast,
        blur_mm,
        sharp: edge_width_px.is_some_and(|width| width < EDGE_WIDTH_MAX_PX),
        contrast_ok: contrast.is_some_and(|value| value > CONTRAST_MIN),
        exposure_ok: blur_mm.is_some_and(|value| value <= BLUR_LIMIT_MM),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::synth::{render, SynthParams};

    fn frame(blur: f64, paper: f64, black: f64) -> Vec<u8> {
        render(&SynthParams {
            blur_sigma: blur,
            noise_sigma: 1.0,
            paper,
            black,
            u: 320.3,
            v: 240.6,
            ..SynthParams::default()
        })
    }

    #[test]
    fn fr_cal_003_edge_width_follows_the_blur() {
        // A Gaussian edge rises from 10 % to 90 % over 2.563 σ. The pixel
        // area and the bilinear profile add a floor of about 1.28 px, so a
        // perfect edge reads 1.28 px and the measured width is close to
        // √((2.563 σ)² + 1.28²).
        for sigma in [0.0, 0.5, 0.7, 1.0, 1.5] {
            let data = frame(sigma, 200.0, 25.0);
            let luma = LumaFrame::packed(640, 480, &data).expect("frame");
            let width = edge_width_px(&luma, 320.3, 240.6, 50.0).expect("width");
            let expected = libm::hypot(2.563 * sigma, 1.28);
            assert!(
                (width - expected).abs() < 0.15,
                "σ {sigma}: {width} vs {expected}"
            );
        }
    }

    #[test]
    fn fr_cal_003_contrast_and_pass_flags() {
        let data = frame(0.5, 200.0, 25.0);
        let luma = LumaFrame::packed(640, 480, &data).expect("frame");
        let quality = image_quality(&luma, 320.3, 240.6, 50.0, Some(1500.0));
        let contrast = quality.contrast.expect("contrast");
        assert!((contrast - 175.0 / 255.0).abs() < 0.02, "{quality:?}");
        assert!(
            quality.sharp && quality.contrast_ok && quality.exposure_ok,
            "{quality:?}"
        );
        assert!((quality.blur_mm.expect("blur") - 0.075).abs() < 1e-9);

        let dull = frame(1.5, 120.0, 60.0);
        let luma = LumaFrame::packed(640, 480, &dull).expect("frame");
        let quality = image_quality(&luma, 320.3, 240.6, 50.0, Some(4000.0));
        assert!(
            !quality.sharp && !quality.contrast_ok && !quality.exposure_ok,
            "{quality:?}"
        );
        assert!((quality.blur_mm.expect("blur") - 0.2).abs() < 1e-9);
        assert_eq!(image_quality(&luma, 320.3, 240.6, 50.0, None).blur_mm, None);
    }

    #[test]
    fn fr_cal_003_circle_outside_the_frame_gives_no_width() {
        let data = frame(0.5, 200.0, 25.0);
        let luma = LumaFrame::packed(640, 480, &data).expect("frame");
        assert_eq!(edge_width_px(&luma, -200.0, -200.0, 50.0), None);
        // 2 ms is the longest exposure within 0.1 mm at 50 mm/s.
        assert!((blur_mm(2000.0) - BLUR_LIMIT_MM).abs() < 1e-12);
    }
}
