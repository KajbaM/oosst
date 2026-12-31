//! One frame of a camera that no pipeline reads (FR-CAL-004, FR-CAP-004).

use super::luma::{decode_luma, FrameGeometry};
use super::{CameraSettingsStore, FrameSource, LatestLumaFrame};

/// The frames that the station reads for one complete frame.
const ATTEMPTS: u32 = 8;

/// Reads the first complete frame of `source`. The luma plane is the plane
/// that the tracker gets, so a scale from this frame agrees with the live
/// tracking.
pub(super) fn read(
    id: &str,
    source: &mut dyn FrameSource,
    settings: &CameraSettingsStore,
) -> Result<LatestLumaFrame, String> {
    let format = source.format().clone();
    let geometry = FrameGeometry {
        width: format.width,
        height: format.height,
        stride: format.stride,
        fourcc: &format.fourcc,
        y16_bits: settings.tracking.app.load().camera.y16_bits,
    };
    let mut reason = "Each frame is empty or damaged".to_owned();
    for attempt in 1..=ATTEMPTS {
        let frame = source.next_frame()?;
        if frame.bytes.is_empty() || frame.damaged {
            tracing::warn!(camera = id, attempt, "Empty or damaged camera frame");
            continue;
        }
        match decode_luma(&frame.bytes, &geometry) {
            Ok(luma) => {
                return Ok(LatestLumaFrame {
                    luma,
                    mjpeg: None,
                    width: format.width,
                    height: format.height,
                    arrived_at: frame.arrived_at,
                    at: frame.arrived_at,
                    disc: None,
                })
            }
            Err(error) => {
                tracing::warn!(camera = id, attempt, %error, "Incomplete camera frame");
                reason = error;
            }
        }
    }
    Err(format!(
        "The camera gave no complete frame in {ATTEMPTS} frames. {reason}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::luma::tests::target_jpeg;
    use crate::camera::{RawFrame, SourceFormat};
    use std::time::Instant;

    /// Gives its frames, then the loss of the camera. The flag marks a frame
    /// that the driver calls damaged.
    struct Script(SourceFormat, std::vec::IntoIter<(Vec<u8>, bool)>);

    impl Script {
        fn new(frames: Vec<(Vec<u8>, bool)>) -> Self {
            let (_, size) = target_jpeg();
            let format = SourceFormat {
                width: size.width,
                height: size.height,
                stride: size.stride,
                fourcc: size.fourcc.to_owned(),
                period_us: 10_000,
            };
            Self(format, frames.into_iter())
        }
    }

    impl FrameSource for Script {
        fn format(&self) -> &SourceFormat {
            &self.0
        }

        fn next_frame(&mut self) -> Result<RawFrame, String> {
            let (bytes, damaged) = self.1.next().ok_or("camera lost")?;
            Ok(RawFrame {
                bytes,
                sequence: 0,
                stamp: None,
                exposure_us: None,
                arrived_at: Instant::now(),
                damaged,
            })
        }

        fn driver_origin_us(&self, _origin: Instant) -> Option<i64> {
            None
        }
    }

    /// FR-CAL-004, A10: without a preview, the first complete frame
    /// gives the luma plane of the tracker.
    #[test]
    fn fr_cal_004_one_frame_gives_the_luma_plane_of_the_tracker() {
        let settings = CameraSettingsStore::with_test_frames(&[]);
        let (jpeg, size) = target_jpeg();
        let cut = jpeg[..jpeg.len() / 2].to_vec();
        let frames = vec![
            (Vec::new(), false),
            (jpeg.clone(), true),
            (cut.clone(), false),
            (jpeg.clone(), false),
        ];
        let frame = read("cam", &mut Script::new(frames), &settings).expect("frame");
        assert_eq!((frame.width, frame.height), (size.width, size.height));
        assert!(frame.luma == decode_luma(&jpeg, &size).expect("luma"));

        // The reason of the last bad frame is in the text.
        let bad = Script::new(vec![(cut, false); 9]);
        let error = |mut script: Script| match read("cam", &mut script, &settings) {
            Ok(_) => panic!("a frame"),
            Err(error) => error,
        };
        let text = error(bad);
        assert!(text.starts_with("The camera gave no complete frame in 8 frames. "));
        assert_eq!(error(Script::new(Vec::new())), "camera lost");
    }
}
