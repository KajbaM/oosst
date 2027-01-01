//! A camera with synthetic samples for unit tests.

use super::{
    calibration_key, CameraCalibration, CameraSettings, CameraSettingsStore, EquipmentCamera,
    FrameSource, TimedDetection,
};
use std::{sync::atomic::Ordering, time::Instant};

impl CameraSettingsStore {
    pub fn with_audio_test_history(at: Instant) -> Self {
        let started = at - std::time::Duration::from_millis(505);
        let frames: Vec<_> = (0..81)
            .map(|index| {
                (
                    started + std::time::Duration::from_millis(index as u64 * 10),
                    47.5 + index as f64 - 50.0,
                    47.5,
                    true,
                )
            })
            .collect();
        Self::with_test_frames(&frames)
    }

    /// Stores a control value as a write of the control does (FR-CAP-007).
    pub fn set_test_control(&self, device_id: &str, control_id: &str, value: serde_json::Value) {
        self.save_control(device_id, control_id, value)
            .expect("control");
    }

    /// The next capture opens `source` and not a device.
    pub fn set_test_source(&self, source: Box<dyn FrameSource>) {
        *self
            .test_source
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(source);
    }

    /// Marks the capture that [`Self::with_test_frames`] simulates as ended.
    pub fn finish_test_capture(&self, id: &str) {
        if let Some(counters) = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
        {
            counters.elapsed_us.store(1, Ordering::Release);
        }
    }

    pub(super) fn take_test_source(&self) -> Option<Box<dyn FrameSource>> {
        self.test_source
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    /// A store with a calibrated synthetic camera (`synthetic-audio-camera`,
    /// 96×96 px, 1 px/mm, target `issf_10m_air_pistol`) and the frames
    /// `(arrival, u, v, valid)`. NaN coordinates mean no detection.
    /// Nothing is saved to disk.
    pub fn with_test_frames(frames: &[(Instant, f64, f64, bool)]) -> Self {
        let id = "synthetic-audio-camera";
        let target_id = "issf_10m_air_pistol";
        let mut settings = CameraSettings {
            selected_device_id: Some(id.to_owned()),
            ..Default::default()
        };
        settings.calibrations.insert(
            format!("{id}|{target_id}"),
            CameraCalibration {
                target_id: target_id.to_owned(),
                px_per_nominal_mm: 1.0,
                image_width: 96,
                image_height: 96,
                zero_x_mm: 0.0,
                zero_y_mm: 0.0,
                quality_warning: None,
                radius_px: None,
                saved_unix_ms: None,
            },
        );
        let store = Self::with_settings(settings);
        let counters = store.start_performance(id);
        for (index, &(at, u, v, valid)) in frames.iter().enumerate() {
            let mut sample = valid_test_sample(index as u64, u, v, 20.0);
            if !valid {
                sample.flags = oosst_core::vision::flags::REJECTED;
            }
            counters.keep_released(TimedDetection {
                at,
                vision_end: at,
                interpolated_join: false,
                width: 96,
                height: 96,
                sample,
            });
        }
        store
    }

    /// Notes a frame read of the test camera `id` at `at`.
    pub fn note_test_read(&self, id: &str, at: Instant) {
        self.performance.read().expect("performance")[id].note_read(at);
    }

    /// Stores one tracker call's output of the test camera `id` as the
    /// vision thread does. Sample times count from `started`.
    pub fn record_test_output(
        &self,
        id: &str,
        released: &oosst_core::vision::Released,
        started: Instant,
        size: (u32, u32),
    ) {
        let counters = self.performance.read().expect("performance")[id].clone();
        let at = |t_us: i64| started + std::time::Duration::from_micros(t_us.max(0) as u64);
        counters.record_released(released, at, size);
    }

    /// Selects a camera that is not connected, without a check. Adds its
    /// calibration of `target_id` when the store has none.
    pub fn select_test_camera(&self, device_id: &str, target_id: &str, px_per_nominal_mm: f64) {
        self.save_device(device_id, None).expect("selection");
        self.update(|settings| {
            settings
                .calibrations
                .entry(calibration_key(device_id, target_id))
                .or_insert_with(|| CameraCalibration {
                    target_id: target_id.to_owned(),
                    px_per_nominal_mm,
                    image_width: 96,
                    image_height: 96,
                    zero_x_mm: 0.0,
                    zero_y_mm: 0.0,
                    quality_warning: None,
                    radius_px: None,
                    saved_unix_ms: None,
                });
        })
        .expect("calibration");
    }

    /// Makes `id` the current equipment profile without a camera part and
    /// without a save.
    pub fn set_test_equipment(&self, id: &str) {
        *self
            .equipment
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some((id.to_owned(), EquipmentCamera::default()));
    }
}

/// A valid tracker sample for tests that inject camera history.
pub(crate) fn valid_test_sample(seq: u64, u: f64, v: f64, r: f64) -> oosst_core::vision::AimSample {
    oosst_core::vision::AimSample {
        t_us: 0,
        seq,
        x_mm: f32::NAN,
        y_mm: f32::NAN,
        u_px: u as f32,
        v_px: v as f32,
        r_px: r as f32,
        conf: 230,
        methods: oosst_core::vision::Method::D1.bit(),
        flags: oosst_core::vision::flags::VALID,
    }
}
