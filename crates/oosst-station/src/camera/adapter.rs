//! What the platform adapters have in common: the settings that they read,
//! their time limits and the mode to open (docs/14 §8.1).

use super::CameraSettingsStore;
use std::time::Duration;

/// The driver buffers of the capture stream (`camera.buffer_count`, applied
/// at the next open).
// Only the V4L2 adapter opens driver buffers.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) fn buffer_count(settings: &CameraSettingsStore) -> u32 {
    settings.tracking.app.load().camera.buffer_count
}

/// `camera.reapply_on_open` (FR-CAP-007): write the stored control values
/// when the device opens.
pub(super) fn reapply_on_open(settings: &CameraSettingsStore) -> bool {
    settings.tracking.app.load().camera.reapply_on_open
}

/// The longest wait for the first frame after the stream starts.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(2);

/// The longest wait for a frame after the first frame: four frame
/// periods, from 300 ms to 800 ms. A stall longer than this is a lost
/// camera, so the station detects a disconnect within 1 s (NFR-REL-003,
/// docs/21 Q-CAP-3).
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) fn lost_timeout(period_us: i64) -> Duration {
    Duration::from_micros((period_us.max(1) as u64).saturating_mul(4))
        .clamp(Duration::from_millis(300), Duration::from_millis(800))
}

/// Nominal frame period of a camera mode, µs (1/30 s when the driver
/// reports a degenerate interval).
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) fn nominal_period_us(mode: &super::CameraModeSetting) -> i64 {
    let period = 1_000_000.0 * f64::from(mode.interval_numerator)
        / f64::from(mode.interval_denominator.max(1));
    if period.is_finite() && period >= 1.0 {
        period.round() as i64
    } else {
        33_333
    }
}

/// The mode to open the camera in: the saved mode when the camera has it,
/// else the start mode of the `camera.*` keys (FR-CAP-002). A profile can
/// hold a mode that the camera does not have, for example of another camera.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) fn start_mode(
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<super::CameraModeSetting, String> {
    let saved = settings.saved_modes(id);
    let report = super::native::modes(id, settings)?;
    let mode = super::mode_choice::start(&report, &saved, &settings.tracking.app.load().camera)
        .ok_or_else(|| "The camera reports no capture mode".to_owned())?;
    if let Some(wanted) = saved.first().filter(|wanted| **wanted != mode) {
        tracing::warn!(
            camera = id,
            saved = super::bandwidth::describe(wanted),
            used = super::bandwidth::describe(&mode),
            "The camera does not have the saved mode"
        );
    }
    Ok(mode)
}
