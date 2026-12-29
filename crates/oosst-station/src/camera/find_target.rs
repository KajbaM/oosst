//! The search of the target in one camera frame, and what the station
//! measures from it: the scale, the zero and the aim position (docs/10 §6).

use super::vision_loop::build_detector;
use super::{CameraCalibration, CameraCircleObservation, CameraSettingsStore, LatestLumaFrame};

/// One JPEG frame: the simulator frame in simulator mode, else a frame of
/// the platform adapter.
fn preview_frame(id: &str, settings: &CameraSettingsStore) -> Result<Vec<u8>, String> {
    if let Some(simulator) = super::simulator_for(settings, id)? {
        simulator.wait_for_answer();
        return crate::sim::camera::preview_jpeg(simulator);
    }
    super::native::preview_frame(id, settings)
}

/// Full-frame search with the configured detector cascade (the same
/// detectors and settings as live tracking, so the radius recorded at
/// scale lock matches what the tracker measures).
pub fn detect_target(
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<Option<CameraCircleObservation>, String> {
    let frame = match settings.active_frame_for(id)? {
        Some(frame) => frame,
        None => {
            let jpeg = preview_frame(id, settings)?;
            let luma = image::load_from_memory(&jpeg)
                .map_err(|error| format!("Could not decode camera frame: {error}"))?
                .into_luma8();
            std::sync::Arc::new(LatestLumaFrame {
                width: luma.width(),
                height: luma.height(),
                luma: luma.into_raw(),
                mjpeg: None,
                arrived_at: std::time::Instant::now(),
                at: std::time::Instant::now(),
                disc: None,
            })
        }
    };
    let luma = oosst_core::vision::LumaFrame::packed(frame.width, frame.height, &frame.luma)
        .ok_or("Camera frame has an unexpected size")?;
    let app = settings.tracking.app.load_full();
    let search = oosst_core::vision::search::FrameSearch::from_settings(&app);
    let found = oosst_core::vision::Detector::detect(
        &search.with(&build_detector(&app)),
        &luma,
        &luma.full_roi(),
        &oosst_core::vision::Hints::default(),
    );
    Ok(found.first().map(|circle| CameraCircleObservation {
        image_width: frame.width,
        image_height: frame.height,
        center_x_px: circle.u,
        center_y_px: circle.v,
        radius_px: circle.r,
        confidence: circle.confidence,
    }))
}

/// Measures the scale from one frame and stores it. A disc below the
/// tracking gate gives an error, and the stored scale does not change: the
/// tracker would reject the correct disc with a wrong scale (FR-CAL-004).
pub fn lock_scale(
    id: &str,
    target_id: &str,
    black_diameter_mm: f64,
    settings: &CameraSettingsStore,
) -> Result<CameraCalibration, String> {
    if !black_diameter_mm.is_finite() || black_diameter_mm <= 0.0 {
        return Err("Target black diameter must be positive".to_owned());
    }
    let observation = detect_target(id, settings)?.ok_or_else(|| {
        "No dark circular target found; adjust lighting, focus or the detection threshold"
            .to_owned()
    })?;
    let min_confidence = settings.tracking.app.load().gate.min_confidence;
    let calibration = measured_scale(&observation, target_id, black_diameter_mm, min_confidence)?;
    settings.save_calibration(id, calibration.clone())?;
    Ok(calibration)
}

/// The calibration that a found disc gives.
pub(super) fn measured_scale(
    observation: &CameraCircleObservation,
    target_id: &str,
    black_diameter_mm: f64,
    min_confidence: f64,
) -> Result<CameraCalibration, String> {
    if observation.confidence < min_confidence {
        return Err(format!(
            "The scale did not change: the station is not sure that it sees the black disc \
             (confidence {:.2}, the limit is {min_confidence:.2}). Aim at the target, correct the \
             focus or the light, then lock the scale again",
            observation.confidence
        ));
    }
    let px_per_nominal_mm =
        oosst_core::scale_from_black_diameter(observation.radius_px, black_diameter_mm)
            .map_err(|error| format!("Scale lock failed: {error:?}"))?;
    Ok(CameraCalibration {
        target_id: target_id.to_owned(),
        px_per_nominal_mm,
        image_width: observation.image_width,
        image_height: observation.image_height,
        zero_x_mm: 0.0,
        zero_y_mm: 0.0,
        quality_warning: scale_quality_warning(observation, min_confidence),
        radius_px: Some(observation.radius_px),
        saved_unix_ms: Some(super::unix_ms_now()),
    })
}

pub fn set_zero(
    id: &str,
    target_id: &str,
    zero_x_mm: f64,
    zero_y_mm: f64,
    settings: &CameraSettingsStore,
) -> Result<CameraCalibration, String> {
    settings.save_zero(id, target_id, zero_x_mm, zero_y_mm)
}

pub fn capture_aim(
    id: &str,
    target_id: &str,
    settings: &CameraSettingsStore,
) -> Result<oosst_core::AimPosition, String> {
    let calibration = settings.aim_calibration(id, target_id).map_err(|error| {
        match settings.calibration_for(id, target_id) {
            Some(_) => error,
            None => "Lock the camera scale for this target first".to_owned(),
        }
    })?;
    let observation =
        detect_target(id, settings)?.ok_or_else(|| "No dark target circle detected".to_owned())?;
    let min_confidence = settings.tracking.app.load().gate.min_confidence;
    if observation.image_width != calibration.camera.image_width
        || observation.image_height != calibration.camera.image_height
    {
        return Err("Camera mode changed; lock the scale again".to_owned());
    }
    if observation.confidence < min_confidence {
        return Err(format!(
            "Target confidence {:.2} is below the {min_confidence:.2} tracking gate",
            observation.confidence
        ));
    }
    calibration
        .transform
        .raw_to_aim(observation.center_x_px, observation.center_y_px)
        .map_err(|error| format!("Camera calibration failed: {error:?}"))
}

/// The quality of a target detection: `low_confidence` (below
/// `gate.min_confidence`), `too_small` (NFR-ACC-003) or `ok`.
pub fn detection_quality(
    observation: &CameraCircleObservation,
    min_confidence: f64,
) -> &'static str {
    if observation.confidence < min_confidence {
        "low_confidence"
    } else if !oosst_core::vision::quality::in_setup_range(observation.radius_px * 2.0) {
        "too_small"
    } else {
        "ok"
    }
}

pub(super) fn scale_quality_warning(
    observation: &CameraCircleObservation,
    min_confidence: f64,
) -> Option<String> {
    match detection_quality(observation, min_confidence) {
        "low_confidence" => Some(format!(
            "Detection confidence {:.2} is below the {min_confidence:.2} tracking gate",
            observation.confidence
        )),
        "too_small" => Some(format!(
            "Detected black disc is {:.0} px; at least {:.0} px is recommended",
            observation.radius_px * 2.0,
            oosst_core::vision::quality::MIN_DIAMETER_PX
        )),
        _ => None,
    }
}
