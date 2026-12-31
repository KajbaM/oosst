//! Per-client preview limits (`preview.max_fps`, `preview.max_width`,
//! scope client, apply live; docs/08 §8.2, FR-SET-001). Each preview
//! client sends its limits as query parameters of the MJPEG stream. The
//! station sends at most `max_fps` frames per second and reduces a wider
//! frame with an integer box filter to at most `max_width` pixels.

use crate::connections::{Open, Slot};
use oosst_core::settings::{PreviewSettings, Settings};
use serde_json::json;
use std::{
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::Duration,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// The camera previews that can run at the same time (NFR-REL-016). Each
/// one holds a thread of the blocking pool, which has 512 threads.
const MAX_PREVIEWS: usize = 32;

/// The previews of all LAN addresses together. The rest stays free for the
/// browser at the station.
const LAN_PREVIEWS: usize = 24;
/// The previews of one LAN address.
const ADDRESS_PREVIEWS: usize = 8;
/// The longest wait for the first frame. A camera can need some seconds to
/// open. A camera whose frames are all damaged never gives one.
pub const FIRST_FRAME: Duration = Duration::from_secs(30);

/// The places of the previews of a station.
#[derive(Clone)]
pub struct Slots {
    all: Arc<Semaphore>,
    lan: Open,
}

impl Default for Slots {
    fn default() -> Self {
        Self {
            all: Arc::new(Semaphore::new(MAX_PREVIEWS)),
            lan: Open::default(),
        }
    }
}

impl Slots {
    /// The place of a new preview for the client at `peer` (`None`: no
    /// network peer). `None` when a limit is reached.
    pub fn take(&self, peer: Option<IpAddr>) -> Option<(Slot, OwnedSemaphorePermit)> {
        let peer = peer.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
        let lan = Slot::take(&self.lan, peer, ADDRESS_PREVIEWS, LAN_PREVIEWS)?;
        let all = Arc::clone(&self.all).try_acquire_owned().ok()?;
        Some((lan, all))
    }

    /// The number of free places.
    #[cfg(test)]
    pub fn free(&self) -> usize {
        self.all.available_permits()
    }
}

/// The preview limits of one client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewLimits {
    pub max_fps: u32,
    pub max_width: u32,
}

impl Default for PreviewLimits {
    /// The schema defaults (A3).
    fn default() -> Self {
        let defaults = PreviewSettings::default();
        Self {
            max_fps: defaults.max_fps,
            max_width: defaults.max_width,
        }
    }
}

impl PreviewLimits {
    /// The limits of a request. A missing value takes the schema default.
    /// A value outside the schema range gives the validator error (A10).
    pub fn from_query(max_fps: Option<u32>, max_width: Option<u32>) -> Result<Self, String> {
        let defaults = Self::default();
        let checked = |key: &str, value: Option<u32>, default: u32| match value {
            None => Ok(default),
            Some(value) => Settings::validate_leaf(key, &json!(value))
                .map(|()| value)
                .map_err(|error| error.0.join("; ")),
        };
        Ok(Self {
            max_fps: checked("preview.max_fps", max_fps, defaults.max_fps)?,
            max_width: checked("preview.max_width", max_width, defaults.max_width)?,
        })
    }

    /// The shortest time between two preview frames.
    pub fn interval(self) -> Duration {
        Duration::from_micros(1_000_000 / u64::from(self.max_fps.max(1)))
    }

    /// The integer factor that brings `width` to at most `max_width`.
    pub fn factor(self, width: u32) -> u32 {
        width.div_ceil(self.max_width.max(1)).max(1)
    }
}

/// A `factor` × `factor` box mean of an 8-bit frame. The result is
/// `width / factor` × `height / factor` (at least 1 × 1); the columns and
/// rows of an incomplete box at the right and bottom edges are left out.
///
/// It first adds the rows of a box, because the compiler does that for many
/// columns at the same time.
pub fn downscale_luma(luma: &[u8], width: u32, height: u32, factor: u32) -> (Vec<u8>, u32, u32) {
    let factor = factor.max(1);
    if factor == 1 {
        return (luma.to_vec(), width, height);
    }
    let (out_w, out_h) = ((width / factor).max(1), (height / factor).max(1));
    let (k, w) = (factor as usize, (width as usize).max(1));
    let size = out_w as usize * out_h as usize;
    let mut out = Vec::with_capacity(size);
    // 257 rows of the value 255 fit. No camera is wide enough for a larger
    // factor: `preview.max_width` is at least 160.
    let mut columns = vec![0_u16; w];
    for rows in luma.chunks(w * k).take(out_h as usize) {
        columns.fill(0);
        for row in rows.chunks(w) {
            for (sum, value) in columns.iter_mut().zip(row) {
                *sum += u16::from(*value);
            }
        }
        match k {
            2 if w >= 2 => box_means::<2>(&columns, &mut out),
            3 if w >= 3 => box_means::<3>(&columns, &mut out),
            4 if w >= 4 => box_means::<4>(&columns, &mut out),
            _ => {
                let area = factor * factor;
                out.extend(columns.chunks(k).take(out_w as usize).map(|cells| {
                    let sum: u32 = cells.iter().map(|sum| u32::from(*sum)).sum();
                    rounded_mean(sum, area)
                }));
            }
        }
    }
    out.resize(size, 0);
    (out, out_w, out_h)
}

/// Writes the mean of each box of `K` columns, whose `K` rows are added. The
/// constant size makes it several times faster for the usual cameras.
fn box_means<const K: usize>(columns: &[u16], out: &mut Vec<u8>) {
    let area = (K * K) as u16;
    let (boxes, _) = columns.as_chunks::<K>();
    out.extend(boxes.iter().map(|cells| {
        let sum: u16 = cells.iter().sum();
        // The mean of u8 values fits a u8.
        ((sum + area / 2) / area) as u8
    }));
}

/// `sum / area`, rounded to the nearest value. The mean of u8 values fits a
/// u8.
fn rounded_mean(sum: u32, area: u32) -> u8 {
    u8::try_from((sum + area / 2) / area).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_set_001_preview_limits_take_the_schema_defaults() {
        let limits = PreviewLimits::from_query(None, None).expect("defaults");
        assert_eq!(limits, PreviewLimits::default());
        assert_eq!(
            (limits.max_fps, limits.max_width),
            (
                PreviewSettings::default().max_fps,
                PreviewSettings::default().max_width
            )
        );
        assert_eq!(limits.interval(), Duration::from_millis(40));
    }

    #[test]
    fn fr_set_001_preview_limits_refuse_values_outside_the_schema() {
        let limits = PreviewLimits::from_query(Some(10), Some(320)).expect("valid");
        assert_eq!(limits.interval(), Duration::from_millis(100));
        let error = PreviewLimits::from_query(Some(0), None).expect_err("fps 0");
        assert!(error.contains("preview.max_fps"), "{error}");
        let error = PreviewLimits::from_query(None, Some(5000)).expect_err("width 5000");
        assert!(error.contains("preview.max_width"), "{error}");
    }

    #[test]
    fn fr_set_001_preview_width_factor_keeps_the_width_in_the_limit() {
        let limits = PreviewLimits {
            max_fps: 25,
            max_width: 640,
        };
        assert_eq!(limits.factor(640), 1);
        assert_eq!(limits.factor(320), 1);
        assert_eq!(limits.factor(1280), 2);
        assert_eq!(limits.factor(1920), 3);
        assert_eq!(limits.factor(1000), 2);
        for width in [161, 640, 641, 1280, 1920, 2592] {
            assert!(width / limits.factor(width) <= 640, "{width}");
        }
    }

    #[test]
    fn fr_set_001_preview_box_filter_averages_each_box() {
        // 4 × 2 frame, factor 2: two boxes.
        let luma = [0, 10, 100, 101, 20, 30, 102, 103];
        let (out, w, h) = downscale_luma(&luma, 4, 2, 2);
        assert_eq!((w, h), (2, 1));
        assert_eq!(out, vec![15, 102]);
        // Factor 1 keeps the frame; an incomplete edge box is left out.
        assert_eq!(downscale_luma(&luma, 4, 2, 1).0, luma.to_vec());
        let (out, w, h) = downscale_luma(&[1, 2, 3, 4, 5, 6], 3, 2, 2);
        assert_eq!((out, w, h), (vec![3], 1, 1));
    }

    /// The fast code gives the same image as the plain formula, for each
    /// factor and for sizes that are not a multiple of it.
    #[test]
    fn fr_set_001_preview_box_filter_equals_the_plain_formula() {
        for factor in 1..=9_u32 {
            for (width, height) in [(1, 1), (2, 9), (7, 3), (16, 12), (37, 23), (64, 40)] {
                let luma: Vec<u8> = (0..width * height)
                    .map(|i: u32| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
                    .collect();
                let (out, out_w, out_h) = downscale_luma(&luma, width, height, factor);
                assert_eq!(out_w, (width / factor).max(1));
                assert_eq!(out_h, (height / factor).max(1));
                let expected: Vec<u8> = (0..out_w * out_h)
                    .map(|i| {
                        let (left, top) = (i % out_w * factor, i / out_w * factor);
                        let sum: u32 = (top..(top + factor).min(height))
                            .flat_map(|y| (left..(left + factor).min(width)).map(move |x| (x, y)))
                            .map(|(x, y)| u32::from(luma[(y * width + x) as usize]))
                            .sum();
                        rounded_mean(sum, factor * factor)
                    })
                    .collect();
                assert_eq!(out, expected, "{width}x{height} / {factor}");
            }
        }
        // The brightest image does not overflow.
        let (out, ..) = downscale_luma(&[255; 64 * 64], 64, 64, 32);
        assert_eq!(out, vec![255; 4]);
    }
}
