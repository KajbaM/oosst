//! A mode change of a camera that runs now (FR-CAP-002, docs/14 §7).
//!
//! A driver refuses a new format while the camera streams, and a running
//! capture keeps its format. So the station stops the capture, sets the
//! mode, and the capture starts again: a preview client opens it again for
//! its stream, and the input loop opens it again for a session.

use super::{CameraModeSetting, CameraSettingsStore, SourceFormat};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// The longest wait for the end of the running capture. A source without
/// frames gives an error earlier.
const STOP_LIMIT: Duration = Duration::from_secs(5);

const SIZE_IN_SESSION: &str =
    "The image size cannot change during a session. End the session first";

/// The running capture already has this mode. The driver gives the period
/// in whole microseconds.
fn runs_in(format: &SourceFormat, mode: &CameraModeSetting) -> bool {
    let period_us =
        1e6 * f64::from(mode.interval_numerator) / f64::from(mode.interval_denominator.max(1));
    format.fourcc == mode.fourcc
        && (format.width, format.height) == (mode.width, mode.height)
        && (format.period_us as f64 - period_us).abs() <= 1.0
}

/// Selects a camera mode. A running capture of the camera stops first and
/// then starts in the new mode. Blocks until the mode is set, so call it on
/// a thread that can wait (A4).
pub fn change_mode(
    id: &str,
    mode: &CameraModeSetting,
    settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    // No capture of this camera starts while the mode changes.
    let start = settings.capture_start(id);
    let _starting = start
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = settings
        .performance
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(id)
        .filter(|counters| counters.elapsed_us.load(Ordering::Acquire) == 0)
        .cloned();
    if let Some(counters) = running {
        if let Some(format) = counters.format.get() {
            if runs_in(format, mode) {
                // The selection also replaces the fallback mode of a camera
                // that lost its saved mode.
                settings.save_mode(id, mode.clone())?;
                return Ok(mode.clone());
            }
            // The scale of a session belongs to one image size, so each
            // later sample of another size has no position (docs/10 §4).
            if counters.session_capture.load(Ordering::Acquire)
                && (format.width, format.height) != (mode.width, mode.height)
            {
                return Err(SIZE_IN_SESSION.to_owned());
            }
        }
        counters.reopen.store(true, Ordering::Release);
        let deadline = Instant::now() + STOP_LIMIT;
        while counters.elapsed_us.load(Ordering::Acquire) == 0 {
            if Instant::now() >= deadline {
                return Err("The camera did not stop, so the mode did not change".to_owned());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    super::devices::set_mode(id, mode, settings)
}
