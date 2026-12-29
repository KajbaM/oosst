//! Image-quality assistant metrics (FR-CAL-003, docs/10 §6.2): sharpness
//! as the 10–90 % edge width along radial profiles of the detected circle,
//! contrast as (median background − median black) / 255, and the motion
//! blur of an exposure time. [`QualityMeter`] decides when a live camera
//! measures them (docs/10 §6.2).

use super::LumaFrame;
use libm::{cos, floor, sin};
use serde::Serialize;

/// The smallest limit of the edge width, px (docs/10 §6.2).
pub const EDGE_WIDTH_MAX_PX: f64 = 2.0;
/// The limit of the edge width as a part of the disc radius. The same lens
/// at the same focus gives a wider edge in px on a camera with more pixels.
pub const EDGE_WIDTH_MAX_RADII: f64 = 0.04;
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
/// Half length of the shortest profile around the edge, px.
const HALF_PX: f64 = 6.0;
/// Steps along a profile. The step is 0.25 px for the shortest profile.
const STEPS: usize = 48;
/// Steps at each end of a profile that give the dark and the bright level.
const END_STEPS: usize = STEPS / 6;
/// A width above this part of the half length does not fit the profile:
/// its ends are still on the edge. The next profile is two times as long.
const WIDEN_ABOVE: f64 = 0.75;
/// The longest half length, as a part of the radius.
const HALF_MAX_RADII: f64 = 0.9;

/// The 10–90 % width of a perfect edge, px: the pixel area and the bilinear
/// samples give this floor (docs/10 §6.2).
pub const PERFECT_EDGE_PX: f64 = 1.28;

/// The focus value of an edge width, 0 to 100 %: 100 % is a perfect edge.
/// The value rises while the user turns the lens to the focus, so a bar has
/// its peak at the best focus.
pub fn focus_pct(edge_width_px: f64) -> f64 {
    (100.0 * PERFECT_EDGE_PX / edge_width_px.max(PERFECT_EDGE_PX)).clamp(0.0, 100.0)
}

/// The edge width of a sharp image is below this value, px, for a disc of
/// the radius `r_px`.
pub fn edge_width_limit_px(r_px: f64) -> f64 {
    (EDGE_WIDTH_MAX_RADII * r_px).max(EDGE_WIDTH_MAX_PX)
}

/// The metrics of one frame and one detected circle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ImageQuality {
    /// Mean 10–90 % edge width, px. `None` when no profile is usable.
    pub edge_width_px: Option<f64>,
    /// [`edge_width_limit_px`] of the circle.
    pub edge_width_limit_px: f64,
    /// [`focus_pct`] of the edge width. `None` without an edge width.
    pub focus_pct: Option<f64>,
    /// [`focus_pct`] at the limit: the mark of a bar.
    pub focus_target_pct: f64,
    pub contrast: Option<f64>,
    /// Blur at 50 mm/s for the exposure, nominal mm. `None` without an
    /// exposure time.
    pub blur_mm: Option<f64>,
    pub sharp: bool,
    pub contrast_ok: bool,
    pub exposure_ok: bool,
}

impl ImageQuality {
    /// True when no check failed. An exposure time that the camera does not
    /// tell is not a failed check. The trigger accepts the image-quality
    /// step of the wizard only then (FR-CAL-017).
    pub fn no_check_failed(&self) -> bool {
        self.sharp && self.contrast_ok && (self.exposure_ok || self.blur_mm.is_none())
    }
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
/// (bright), in steps. The levels are the means of the first and the last
/// [`END_STEPS`] samples. A ring line can lie in these samples, for example
/// for a small disc of an air rifle target. The median of the half profile
/// does not see the line, so it corrects the level. The search starts at
/// the edge in the middle and does not reach a line that has its own dark
/// or bright gap to the edge.
fn rise_steps(profile: &[f64; STEPS + 1]) -> Option<f64> {
    const MIDDLE: usize = STEPS / 2;
    let mean = |part: &[f64]| part.iter().sum::<f64>() / part.len() as f64;
    let median = |part: &[f64]| {
        let mut half = [0.0; MIDDLE];
        half.copy_from_slice(part);
        half.sort_unstable_by(f64::total_cmp);
        half[MIDDLE / 2]
    };
    let low = mean(&profile[..END_STEPS]).min(median(&profile[..MIDDLE]));
    let high = mean(&profile[STEPS + 1 - END_STEPS..]).max(median(&profile[MIDDLE + 1..]));
    if high - low < 10.0 {
        return None;
    }
    // Where the level lies between the samples k and k + 1.
    let crossing = |fraction: f64, k: usize| {
        let level = low + fraction * (high - low);
        (profile[k] < level && profile[k + 1] >= level)
            .then(|| k as f64 + (level - profile[k]) / (profile[k + 1] - profile[k]))
    };
    let edge = (0..STEPS)
        .filter(|&k| crossing(0.5, k).is_some())
        .min_by_key(|&k| k.abs_diff(MIDDLE))?;
    let a = (0..=edge).rev().find_map(|k| crossing(0.1, k))?;
    let b = (edge..STEPS).find_map(|k| crossing(0.9, k))?;
    (b > a).then_some(b - a)
}

/// Mean 10–90 % edge width over the radial profiles of ±`half` px.
fn edge_width_at(frame: &LumaFrame, u: f64, v: f64, r: f64, half: f64) -> Option<f64> {
    let step = 2.0 * half / STEPS as f64;
    let (mut sum, mut count) = (0.0, 0_usize);
    for ray in 0..RAYS {
        let angle = 2.0 * core::f64::consts::PI * ray as f64 / RAYS as f64;
        let (dx, dy) = (cos(angle), sin(angle));
        let mut profile = [0.0; STEPS + 1];
        let inside = profile.iter_mut().enumerate().all(|(k, value)| {
            let distance = r - half + k as f64 * step;
            sample(frame, u + dx * distance, v + dy * distance)
                .map(|luma| *value = luma)
                .is_some()
        });
        if let Some(steps) = inside.then(|| rise_steps(&profile)).flatten() {
            sum += steps * step;
            count += 1;
        }
    }
    (count >= RAYS / 4).then_some(sum / count as f64)
}

/// Mean 10–90 % edge width over [`RAYS`] radial profiles of the circle. A
/// soft edge does not fit a profile of ±6 px, so the profile gets two times
/// as long until the edge fits or the profile is as long as 0.9 r. The ring
/// lines change the focus value by less than 20 % (`rise_steps`).
pub fn edge_width_px(frame: &LumaFrame, u: f64, v: f64, r: f64) -> Option<f64> {
    let longest = (HALF_MAX_RADII * r).max(HALF_PX);
    let mut half = HALF_PX;
    let mut width = edge_width_at(frame, u, v, r, half);
    while half < longest && width.is_none_or(|value| value > WIDEN_ABOVE * half) {
        half = (2.0 * half).min(longest);
        // A longer profile that leaves the frame keeps the last width.
        match edge_width_at(frame, u, v, r, half) {
            Some(wider) => width = Some(wider),
            None => break,
        }
    }
    width
}

fn median(values: &mut [u8]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    Some(f64::from(values[values.len() / 2]))
}

/// Contrast samples along one radius of a large disc.
const CONTRAST_SAMPLES_PER_RADIUS: f64 = 40.0;

/// (median background − median black) / 255. The black is inside 0.8 r,
/// the background in the ring from 1.2 r to 1.5 r. It uses every 2nd pixel
/// of a small disc and fewer pixels of a large disc, so the cost does not
/// grow with the resolution (A4).
pub fn contrast(frame: &LumaFrame, u: f64, v: f64, r: f64) -> Option<f64> {
    let (mut black, mut background) = (Vec::new(), Vec::new());
    let reach = 1.5 * r;
    let step = ((r / CONTRAST_SAMPLES_PER_RADIUS) as usize).max(2);
    let y0 = (v - reach).max(0.0) as u32;
    let y1 = ((v + reach) as u32).min(frame.height.saturating_sub(1));
    let x0 = (u - reach).max(0.0) as u32;
    let x1 = ((u + reach) as u32).min(frame.width.saturating_sub(1));
    for y in (y0..=y1).step_by(step) {
        for x in (x0..=x1).step_by(step) {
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
    assess(
        r,
        edge_width_px(frame, u, v, r),
        contrast(frame, u, v, r),
        exposure_us,
    )
}

fn assess(
    r_px: f64,
    edge_width_px: Option<f64>,
    contrast: Option<f64>,
    exposure_us: Option<f64>,
) -> ImageQuality {
    let blur_mm = exposure_us.filter(|value| *value > 0.0).map(blur_mm);
    let edge_width_limit_px = edge_width_limit_px(r_px);
    ImageQuality {
        edge_width_px,
        edge_width_limit_px,
        focus_pct: edge_width_px.map(focus_pct),
        focus_target_pct: focus_pct(edge_width_limit_px),
        contrast,
        blur_mm,
        sharp: edge_width_px.is_some_and(|width| width < edge_width_limit_px),
        contrast_ok: contrast.is_some_and(|value| value > CONTRAST_MIN),
        exposure_ok: blur_mm.is_some_and(|value| value <= BLUR_LIMIT_MM),
    }
}

/// What a [`QualityMeter`] tells the live camera after a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum QualityUpdate {
    /// No new measurement: the last value stays.
    Keep,
    /// The circle is lost: the last value is out of date.
    Lost,
    New(ImageQuality),
}

/// The measurement times of a live camera. The edge width is new at least
/// each [`Self::EDGE_US`], so a focus bar follows the hand of the user at
/// each frame rate. The contrast costs more and is new each
/// [`Self::CONTRAST_US`].
#[derive(Clone, Copy, Debug, Default)]
pub struct QualityMeter {
    measured_us: Option<i64>,
    contrast_us: Option<i64>,
    contrast: Option<f64>,
}

impl QualityMeter {
    pub const EDGE_US: i64 = 100_000;
    pub const CONTRAST_US: i64 = 500_000;
    /// Time without a circle until the last value is out of date.
    pub const LOST_US: i64 = 500_000;

    /// Measures the circle (u, v, r) of the frame at `t_us`, when it is due.
    pub fn update(
        &mut self,
        frame: &LumaFrame,
        t_us: i64,
        circle: Option<(f64, f64, f64)>,
        exposure_us: Option<f64>,
    ) -> QualityUpdate {
        let due = |last: Option<i64>, period: i64| last.is_none_or(|last| t_us - last >= period);
        let Some((u, v, r)) = circle else {
            if self.measured_us.is_some() && due(self.measured_us, Self::LOST_US) {
                *self = Self::default();
                return QualityUpdate::Lost;
            }
            return QualityUpdate::Keep;
        };
        if !due(self.measured_us, Self::EDGE_US) {
            return QualityUpdate::Keep;
        }
        self.measured_us = Some(t_us);
        if due(self.contrast_us, Self::CONTRAST_US) {
            self.contrast_us = Some(t_us);
            self.contrast = contrast(frame, u, v, r);
        }
        QualityUpdate::New(assess(
            r,
            edge_width_px(frame, u, v, r),
            self.contrast,
            exposure_us,
        ))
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

    /// One lens at one focus, seen by cameras with more and more pixels.
    #[test]
    fn fr_cal_003_the_sharpness_does_not_depend_on_the_resolution() {
        let quality = |r: f64, blur: f64| {
            let (width, height) = (4 * r as u32, 4 * r as u32);
            let (u, v) = (2.0 * r, 2.0 * r);
            let data = render(&SynthParams {
                width,
                height,
                u,
                v,
                r,
                blur_sigma: blur * r,
                noise_sigma: 1.0,
                ..SynthParams::default()
            });
            let luma = LumaFrame::packed(width, height, &data).expect("frame");
            image_quality(&luma, u, v, r, None)
        };
        for r in [50.0, 100.0, 170.0] {
            let good = quality(r, 0.012);
            assert!(good.sharp, "r {r}: {good:?}");
            assert!(good.focus_pct > Some(good.focus_target_pct), "{good:?}");
            let soft = quality(r, 0.025);
            assert!(!soft.sharp, "r {r}: {soft:?}");
            assert!(soft.focus_pct < Some(soft.focus_target_pct), "{soft:?}");
        }
        assert_eq!(edge_width_limit_px(30.0), EDGE_WIDTH_MAX_PX);
        assert_eq!(edge_width_limit_px(50.0), EDGE_WIDTH_MAX_PX);
        assert!((edge_width_limit_px(170.0) - 6.8).abs() < 1e-9);
    }

    #[test]
    fn fr_cal_003_circle_outside_the_frame_gives_no_width() {
        let data = frame(0.5, 200.0, 25.0);
        let luma = LumaFrame::packed(640, 480, &data).expect("frame");
        assert_eq!(edge_width_px(&luma, -200.0, -200.0, 50.0), None);
        // 2 ms is the longest exposure within 0.1 mm at 50 mm/s.
        assert!((blur_mm(2000.0) - BLUR_LIMIT_MM).abs() < 1e-12);
    }

    #[test]
    fn fr_cal_003_focus_value_rises_until_the_best_focus() {
        // From far out of focus to sharp: the width of a soft edge must not
        // stop at the length of the short profile, else the bar stands still.
        for (r, soft) in [(35.0, 8.0), (50.0, 12.0)] {
            let widths: Vec<f64> = [soft, 5.0, 3.0, 2.0, 1.0, 0.3]
                .iter()
                .map(|&sigma| {
                    let data = render(&SynthParams {
                        r,
                        blur_sigma: sigma,
                        ..SynthParams::default()
                    });
                    let luma = LumaFrame::packed(640, 480, &data).expect("frame");
                    let width = edge_width_px(&luma, 320.0, 240.0, r).expect("width");
                    let expected = libm::hypot(2.563 * sigma, PERFECT_EDGE_PX);
                    assert!(
                        (width / expected - 1.0).abs() < 0.2,
                        "r {r} σ {sigma}: {width} vs {expected}"
                    );
                    width
                })
                .collect();
            assert!(
                widths
                    .windows(2)
                    .all(|pair| focus_pct(pair[1]) > 1.2 * focus_pct(pair[0])),
                "{widths:?}"
            );
        }
        assert_eq!(focus_pct(PERFECT_EDGE_PX), 100.0);
        assert_eq!(focus_pct(0.5), 100.0);
        assert!((focus_pct(EDGE_WIDTH_MAX_PX) - 64.0).abs() < 1e-9);
    }

    #[test]
    fn fr_cal_003_sharp_ring_lines_do_not_change_the_edge_width() {
        // The first ring line of an air rifle target is 0.16 r from the edge.
        let params = SynthParams {
            r: 60.0,
            blur_sigma: 0.5,
            ring_lines: vec![super::super::synth::RingLine {
                radius_px: 50.0,
                width_px: 1.0,
            }],
            ..SynthParams::default()
        };
        let plain = render(&SynthParams {
            ring_lines: Vec::new(),
            ..params.clone()
        });
        let lines = render(&params);
        let width = |data: &[u8]| {
            let luma = LumaFrame::packed(640, 480, data).expect("frame");
            edge_width_px(&luma, 320.0, 240.0, 60.0).expect("width")
        };
        assert!((width(&lines) - width(&plain)).abs() < 0.05);
    }

    /// All ring lines in the black of the air rifle and the air pistol
    /// target, from the smallest disc of a good setup (r 30 px).
    #[test]
    fn fr_cal_003_all_ring_lines_keep_the_focus_value() {
        use super::super::synth::RingLine;
        let targets: [(f64, &[f64]); 2] = [
            (15.25, &[12.75, 10.25, 7.75, 5.25, 2.75]),
            (29.75, &[21.75, 13.75, 5.75]),
        ];
        for (black_mm, lines_mm) in targets {
            for r in [30.0, 60.0, 120.0] {
                let scale = r / black_mm;
                let ring_lines: Vec<RingLine> = lines_mm
                    .iter()
                    .map(|line| RingLine {
                        radius_px: line * scale,
                        width_px: 0.15 * scale,
                    })
                    .collect();
                let focus = |blur_sigma: f64, ring_lines: Vec<RingLine>| {
                    let data = render(&SynthParams {
                        r,
                        blur_sigma,
                        ring_lines,
                        ..SynthParams::default()
                    });
                    let luma = LumaFrame::packed(640, 480, &data).expect("frame");
                    focus_pct(edge_width_px(&luma, 320.0, 240.0, r).expect("width"))
                };
                let mut last = 0.0;
                for sigma in [9.0, 6.0, 4.0, 3.0, 2.0, 1.5, 1.0, 0.7, 0.3] {
                    let (lines, plain) = (focus(sigma, ring_lines.clone()), focus(sigma, vec![]));
                    let name =
                        format!("black {black_mm} mm, r {r}, σ {sigma}: {lines:.1} {plain:.1}");
                    assert!(lines > last, "{name}, before {last:.1}");
                    assert!((lines / plain - 1.0).abs() < 0.2, "{name}");
                    last = lines;
                }
            }
        }
    }

    #[test]
    fn fr_cal_003_contrast_of_a_large_disc_uses_fewer_pixels() {
        let data = render(&SynthParams {
            width: 1280,
            height: 960,
            u: 640.0,
            v: 480.0,
            r: 170.0,
            ..SynthParams::default()
        });
        let luma = LumaFrame::packed(1280, 960, &data).expect("frame");
        let value = contrast(&luma, 640.0, 480.0, 170.0).expect("contrast");
        assert!((value - 175.0 / 255.0).abs() < 0.01, "{value}");
    }

    #[test]
    fn fr_cal_003_meter_measures_each_100_ms_and_drops_a_lost_circle() {
        let data = frame(0.5, 200.0, 25.0);
        let luma = LumaFrame::packed(640, 480, &data).expect("frame");
        let circle = Some((320.3, 240.6, 50.0));
        for fps in [30, 100, 250] {
            let mut meter = QualityMeter::default();
            let times: Vec<i64> = (0..=2 * fps).map(|n| n * 1_000_000 / fps).collect();
            let new: Vec<i64> = times
                .iter()
                .copied()
                .filter(|&t| {
                    matches!(
                        meter.update(&luma, t, circle, None),
                        QualityUpdate::New(quality) if quality.sharp && quality.contrast_ok
                    )
                })
                .collect();
            assert!(
                new.windows(2)
                    .all(|pair| (100_000..=134_000).contains(&(pair[1] - pair[0]))),
                "{fps} fps: {new:?}"
            );
            // One lost frame keeps the value; 0.5 s without a circle drops it one time.
            let end = *new.last().expect("a measurement");
            let mut lost = |after: i64| meter.update(&luma, end + after, None, None);
            assert_eq!(lost(QualityMeter::EDGE_US), QualityUpdate::Keep);
            assert_eq!(lost(QualityMeter::LOST_US), QualityUpdate::Lost);
            assert_eq!(lost(QualityMeter::LOST_US + 1), QualityUpdate::Keep);
        }
    }
}
