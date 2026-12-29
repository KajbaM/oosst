//! Vision pipeline (docs/08). `types` is the shared detector contract,
//! `synth` the deterministic synthetic image generator; `d1`, `d2`, `d3`
//! the threshold-moments, radial-edge and Hough detectors; `fusion`
//! combines detectors (single/cascade/consensus); `tracker` is the
//! per-frame temporal pipeline (gates, spikes, Kalman ROI) built on
//! `kalman`, `aiming` (state machine, episodes) and `gaps` (metric
//! interpolation). Raw image coordinates follow docs/10 §2: the centre of
//! pixel (x, y) is (x, y). `detect_dark_circle` is the pre-M2 setup
//! prototype still used by the station's setup probes; it is superseded
//! by the D1–D3 detectors.

#[cfg(test)]
mod accuracy_tests;
pub mod aiming;
pub mod binary;
mod circle;
pub mod d1;
pub mod d2;
pub mod d3;
pub mod debug;
#[cfg(test)]
mod debug_tests;
pub mod denoise;
#[cfg(test)]
mod dim_light_tests;
pub mod flicker;
pub mod fusion;
pub mod gaps;
pub mod hole;
#[cfg(test)]
mod hole_tests;
pub mod kalman;
pub mod live_d1;
pub mod luma;
#[cfg(test)]
mod pipeline_tests;
pub mod prototype;
pub mod quality;
mod reduced;
#[cfg(test)]
mod robustness_tests;
pub mod search;
pub mod select;
#[cfg(test)]
mod soft_edge_tests;
pub mod synth;
#[cfg(test)]
mod testutil;
#[cfg(test)]
mod timing_tests;
pub mod tracker;
mod tracker_io;
pub mod types;

#[cfg(test)]
mod tracker_tests;

pub use aiming::{AimingConfig, AimingMachine, AimingState, EpisodeEndReason, EpisodeEvent};
pub use tracker::{
    fill_mm, FrameReport, Released, ScaleHints, SearchMode, TrackedSample, Tracker, TrackerConfig,
    TrackerCounters,
};
pub use tracker_io::FAINT_CONFIDENCE;
pub use types::*;

use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircleDetection {
    pub center_x_px: f64,
    pub center_y_px: f64,
    pub radius_px: f64,
    pub confidence: f64,
    pub area_px: u32,
}

/// Finds the most circular dark connected component in an 8-bit luma frame.
pub fn detect_dark_circle(
    luma: &[u8],
    width: u32,
    height: u32,
    threshold: u8,
) -> Option<CircleDetection> {
    let width = usize::try_from(width).ok()?;
    let height = usize::try_from(height).ok()?;
    let pixel_count = width.checked_mul(height)?;
    if width < 3 || height < 3 || luma.len() != pixel_count {
        return None;
    }

    let mut visited = vec![false; pixel_count];
    let mut stack = Vec::new();
    let min_dimension = width.min(height) as f64;
    let min_area = (PI * 64.0) as usize;
    let max_area = pixel_count * 3 / 4;
    let mut best: Option<CircleDetection> = None;

    for (start, intensity) in luma.iter().enumerate() {
        if *intensity >= threshold || visited[start] {
            continue;
        }

        stack.clear();
        stack.push(start);
        visited[start] = true;
        let mut area = 0_usize;
        let mut sum_x = 0_u64;
        let mut sum_y = 0_u64;
        let mut min_x = width;
        let mut max_x = 0_usize;
        let mut min_y = height;
        let mut max_y = 0_usize;

        while let Some(index) = stack.pop() {
            let x = index % width;
            let y = index / width;
            area += 1;
            sum_x += x as u64;
            sum_y += y as u64;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);

            for dy in -1_isize..=1 {
                for dx in -1_isize..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let neighbor_x = x as isize + dx;
                    let neighbor_y = y as isize + dy;
                    if neighbor_x < 0
                        || neighbor_y < 0
                        || neighbor_x >= width as isize
                        || neighbor_y >= height as isize
                    {
                        continue;
                    }
                    let neighbor = neighbor_y as usize * width + neighbor_x as usize;
                    if !visited[neighbor] && luma[neighbor] < threshold {
                        visited[neighbor] = true;
                        stack.push(neighbor);
                    }
                }
            }
        }

        if area < min_area || area > max_area {
            continue;
        }
        let bounds_width = max_x - min_x + 1;
        let bounds_height = max_y - min_y + 1;
        let aspect_ratio = bounds_width as f64 / bounds_height as f64;
        if !(0.7..=1.43).contains(&aspect_ratio) {
            continue;
        }

        let fill_ratio = area as f64 / (bounds_width * bounds_height) as f64;
        let circularity = (1.0 - ((fill_ratio - PI / 4.0).abs() / 0.25)).clamp(0.0, 1.0);
        let radius_px = libm::sqrt(area as f64 / PI);
        if radius_px > min_dimension * 0.45 {
            continue;
        }
        let center_x_px = sum_x as f64 / area as f64;
        let center_y_px = sum_y as f64 / area as f64;
        let dx = center_x_px - (width - 1) as f64 / 2.0;
        let dy = center_y_px - (height - 1) as f64 / 2.0;
        let center_distance = libm::sqrt(dx * dx + dy * dy);
        let proximity = 1.0 - (center_distance / min_dimension).min(1.0);
        let confidence = (circularity.clamp(0.0, 1.0) * (fill_ratio / 0.78).clamp(0.0, 1.0))
            * (0.75 + 0.25 * proximity);
        if confidence < 0.25 {
            continue;
        }

        if best.is_none_or(|current| confidence > current.confidence) {
            best = Some(CircleDetection {
                center_x_px,
                center_y_px,
                radius_px,
                confidence,
                area_px: area.min(u32::MAX as usize) as u32,
            });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::detect_dark_circle;

    fn disk_frame(
        width: usize,
        height: usize,
        center_x: f64,
        center_y: f64,
        radius: f64,
    ) -> Vec<u8> {
        let mut frame = vec![220; width * height];
        for y in 0..height {
            for x in 0..width {
                let dx = x as f64 - center_x;
                let dy = y as f64 - center_y;
                if dx * dx + dy * dy <= radius * radius {
                    frame[y * width + x] = 24;
                }
            }
        }
        frame
    }

    #[test]
    fn fr_det_001_finds_dark_disk_and_subpixel_centroid() {
        let frame = disk_frame(128, 96, 62.4, 45.7, 19.0);
        let circle = detect_dark_circle(&frame, 128, 96, 90).expect("disk detected");
        assert!((circle.center_x_px - 62.4).abs() < 0.6);
        assert!((circle.center_y_px - 45.7).abs() < 0.6);
        assert!((circle.radius_px - 19.0).abs() < 1.0);
        assert!(circle.confidence >= 0.8);
    }

    #[test]
    fn fr_det_001_tolerates_internal_target_markings() {
        let mut frame = disk_frame(128, 128, 64.0, 64.0, 28.0);
        for row in 0..128 {
            for column in 0..128 {
                if (60..=68).contains(&column) {
                    continue;
                }
                let dx = column as f64 - 64.0;
                let dy = row as f64 - 64.0;
                let distance = libm::sqrt(dx * dx + dy * dy);
                if [8.0, 15.0, 22.0]
                    .iter()
                    .any(|radius| (distance - radius).abs() < 0.5)
                {
                    frame[row * 128 + column] = 220;
                }
            }
        }
        let circle = detect_dark_circle(&frame, 128, 128, 80).expect("marked disk detected");
        assert!(circle.confidence >= 0.5);
        assert!((circle.center_x_px - 64.0).abs() < 1.0);
        assert!((circle.center_y_px - 64.0).abs() < 1.0);
        assert!((circle.radius_px - 28.0).abs() < 3.0);
    }

    #[test]
    fn fr_det_001_rejects_solid_square() {
        let mut frame = vec![220; 96 * 96];
        for row in 28..68 {
            frame[row * 96 + 28..row * 96 + 68].fill(24);
        }
        assert!(detect_dark_circle(&frame, 96, 96, 80).is_none());
    }

    #[test]
    fn fr_det_001_rejects_uniform_and_malformed_frames() {
        assert!(detect_dark_circle(&vec![220; 64 * 64], 64, 64, 80).is_none());
        assert!(detect_dark_circle(&[0; 8], 4, 4, 80).is_none());
    }
}
