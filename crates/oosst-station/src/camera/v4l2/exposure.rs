//! The exposure read-back of the Linux camera adapter (FR-CAP-003).

use std::time::Duration;
use v4l::{
    control::{Control, Value as ControlValue},
    prelude::*,
};

/// `V4L2_CID_EXPOSURE_ABSOLUTE`, in units of 100 µs.
const EXPOSURE_ABSOLUTE: u32 = 0x009a_0902;

/// The interval between two exposure read-backs. Auto exposure changes the
/// exposure slowly.
const EXPOSURE_READ_INTERVAL: Duration = Duration::from_secs(1);

/// The value of [`ExposurePoller`] when the exposure is not known.
const EXPOSURE_UNKNOWN: u32 = u32::MAX;

/// The exposure read-back, µs, of the device with `EXPOSURE_ABSOLUTE` in
/// units of 100 µs. `None` means that the device has no absolute exposure
/// control or that the read failed.
fn read_exposure_us(device: &Device) -> Option<u32> {
    match device.control(EXPOSURE_ABSOLUTE) {
        Ok(Control {
            value: ControlValue::Integer(value),
            ..
        }) => u32::try_from(value.saturating_mul(100))
            .ok()
            .filter(|&exposure_us| exposure_us != EXPOSURE_UNKNOWN),
        _ => None,
    }
}

/// Reads the exposure control on its own thread (FR-CAP-003). A control
/// read is a USB control transfer, so the capture thread must not do it
/// (A4). The capture thread only loads the last value.
pub(super) struct ExposurePoller {
    exposure_us: std::sync::Arc<std::sync::atomic::AtomicU32>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ExposurePoller {
    /// Reads the exposure once, then starts the poller on a second handle
    /// of the device node at `path`. Without a second handle, the value
    /// stays at the first read.
    pub(super) fn start(device: &Device, path: &std::path::Path) -> Self {
        let first = read_exposure_us(device);
        let control_device = Device::with_path(path)
            .map_err(|error| {
                tracing::warn!(%error, "Could not open the camera for exposure read-back");
            })
            .ok();
        let read = control_device.map(|device| move || read_exposure_us(&device));
        Self::poll(first, EXPOSURE_READ_INTERVAL, read)
    }

    /// Calls `read` on its own thread, one time in each `interval`. The
    /// value is `first` until the first call.
    fn poll(
        first: Option<u32>,
        interval: Duration,
        read: Option<impl FnMut() -> Option<u32> + Send + 'static>,
    ) -> Self {
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        use std::sync::Arc;
        let exposure_us = Arc::new(AtomicU32::new(first.unwrap_or(EXPOSURE_UNKNOWN)));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = read.and_then(|mut read| {
            let (value, stop) = (Arc::clone(&exposure_us), Arc::clone(&stop));
            std::thread::Builder::new()
                .name("camera-exposure".to_owned())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        std::thread::park_timeout(interval);
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        value.store(read().unwrap_or(EXPOSURE_UNKNOWN), Ordering::Relaxed);
                    }
                })
                .map_err(|error| {
                    tracing::warn!(%error, "Could not start the exposure poller");
                })
                .ok()
        });
        Self {
            exposure_us,
            stop,
            thread,
        }
    }

    /// The last exposure read-back, µs. It never waits.
    pub(super) fn exposure_us(&self) -> Option<u32> {
        let value = self.exposure_us.load(std::sync::atomic::Ordering::Relaxed);
        (value != EXPOSURE_UNKNOWN).then_some(value)
    }
}

impl Drop for ExposurePoller {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            if thread.join().is_err() {
                tracing::warn!("The exposure poller stopped with a panic");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    use std::time::Instant;

    /// FR-CAP-003 "Exposure read rate": the exposure is read one time in
    /// each interval, and not for each frame.
    #[test]
    fn fr_cap_003_the_exposure_is_read_once_per_interval() {
        assert_eq!(EXPOSURE_READ_INTERVAL, Duration::from_secs(1));
        let reads = Arc::new(AtomicU32::new(0));
        let counter = Arc::clone(&reads);
        let interval = Duration::from_millis(40);
        let started = Instant::now();
        let poller = ExposurePoller::poll(
            Some(2_000),
            interval,
            Some(move || match counter.fetch_add(1, Ordering::Relaxed) {
                0 => Some(3_000),
                _ => None,
            }),
        );
        // The capture thread asks for each frame; it never waits for a read.
        assert_eq!(poller.exposure_us(), Some(2_000));
        while reads.load(Ordering::Relaxed) == 0 {
            poller.exposure_us();
        }
        assert!(started.elapsed() >= interval);
        while reads.load(Ordering::Relaxed) < 3 {
            poller.exposure_us();
        }
        let elapsed = started.elapsed();
        let most = elapsed.as_millis() / interval.as_millis();
        assert!(
            u128::from(reads.load(Ordering::Relaxed)) <= most,
            "{elapsed:?}"
        );
        // A failed read gives an unknown exposure and not the old value.
        assert_eq!(poller.exposure_us(), None);
        // The stop does not wait for the end of the interval.
        let long = ExposurePoller::poll(None, Duration::from_secs(60), Some(|| None));
        let stopping = Instant::now();
        drop(long);
        assert!(stopping.elapsed() < Duration::from_secs(5));
    }
}
