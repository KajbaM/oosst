//! Adapter that exposes the pre-M2 setup detector (`detect_dark_circle`)
//! through the [`Detector`] trait, so the station can run the full tracker
//! (gating, spike filter, Kalman ROI) before D1/D2 land. Temporary: it is
//! replaced by the D1+D2 cascade and removed with `detect_dark_circle`.

use super::{detect_dark_circle, Candidate, Detector, Hints, LumaFrame, Method, Quality, Roi};

/// Threshold-blob detector on the ROI crop. Output coordinates are raw
/// image coordinates (pixel centre = integer index, docs/10 §2).
#[derive(Clone, Copy, Debug)]
pub struct PrototypeDetector {
    /// Fixed grey-level threshold (the setup UI's slider).
    pub threshold: u8,
}

impl Detector for PrototypeDetector {
    fn method(&self) -> Method {
        Method::D1
    }

    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, _hints: &Hints) -> Vec<Candidate> {
        if roi.is_empty() {
            return Vec::new();
        }
        let mut crop = Vec::with_capacity((roi.width() * roi.height()) as usize);
        for y in roi.y0..roi.y1 {
            crop.extend((roi.x0..roi.x1).map(|x| frame.at(x, y)));
        }
        detect_dark_circle(&crop, roi.width(), roi.height(), self.threshold)
            .map(|d| {
                let u = d.center_x_px + f64::from(roi.x0);
                let v = d.center_y_px + f64::from(roi.y0);
                let r = d.radius_px;
                let border_touch = u - r < f64::from(roi.x0) + 1.0
                    || v - r < f64::from(roi.y0) + 1.0
                    || u + r > f64::from(roi.x1) - 2.0
                    || v + r > f64::from(roi.y1) - 2.0;
                Candidate {
                    u,
                    v,
                    r,
                    confidence: d.confidence,
                    method: Method::D1,
                    quality: Quality {
                        border_touch,
                        ..Quality::default()
                    },
                }
            })
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::synth::{render, SynthParams};

    #[test]
    fn fr_det_001_prototype_adapter_reports_raw_image_coordinates() {
        let params = SynthParams {
            width: 160,
            height: 120,
            u: 70.3,
            v: 64.8,
            r: 25.0,
            ..SynthParams::default()
        };
        let image = render(&params);
        let frame = LumaFrame::packed(160, 120, &image).unwrap();
        let detector = PrototypeDetector { threshold: 110 };
        let full = detector.detect(&frame, &frame.full_roi(), &Hints::default());
        let roi = Roi::around(70.0, 65.0, 40.0, 160, 120);
        let cropped = detector.detect(&frame, &roi, &Hints::default());
        for c in full.iter().chain(&cropped) {
            assert!(
                (c.u - 70.3).abs() < 0.3 && (c.v - 64.8).abs() < 0.3,
                "{c:?}"
            );
            assert!((c.r - 25.0).abs() < 1.0);
        }
        assert_eq!((full.len(), cropped.len()), (1, 1));
    }
}
