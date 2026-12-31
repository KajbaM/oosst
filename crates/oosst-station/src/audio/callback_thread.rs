//! The priority of the audio callback thread (NFR-PERF-011, docs/14 §3).
//!
//! The audio library starts this thread. On Windows it gives the thread the
//! audio class of the system. On Linux it gives no priority, and the device
//! buffer holds only 16 ms: the camera and vision threads have a raised
//! priority and can delay the callback for longer, and then sound is lost.
//!
//! The callback must not wait (A4). So it only tells its thread id, and the
//! audio worker raises the priority.

#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicI32, Ordering};

/// No callback told its thread yet.
#[cfg(target_os = "linux")]
const UNKNOWN: i32 = 0;
/// The worker took the thread id.
#[cfg(target_os = "linux")]
const TAKEN: i32 = -1;

/// The way of the thread id from the callback to the worker. One capture
/// run has one callback thread.
#[derive(Default)]
pub(super) struct CallbackThread {
    #[cfg(target_os = "linux")]
    id: AtomicI32,
}

#[cfg(target_os = "linux")]
impl CallbackThread {
    /// The audio callback calls it for each period: one read of an atomic,
    /// and one system call without a wait for the first period.
    pub(super) fn tell(&self) {
        if self.id.load(Ordering::Relaxed) == UNKNOWN {
            // SAFETY: the call has no parameter and always succeeds.
            self.id.store(unsafe { libc::gettid() }, Ordering::Release);
        }
    }

    /// The audio worker calls it in its loop, while the input is open: so
    /// the thread lives during the call.
    pub(super) fn raise_new(&self) {
        let id = self.id.load(Ordering::Acquire);
        if id > UNKNOWN {
            self.id.store(TAKEN, Ordering::Relaxed);
            crate::thread_priority::raise_other(
                id,
                "audio-callback",
                crate::thread_priority::Class::Critical,
            );
        }
    }
}

/// The audio library of the other systems raises the thread.
#[cfg(not(target_os = "linux"))]
impl CallbackThread {
    #[allow(clippy::unused_self)]
    pub(super) fn tell(&self) {}

    #[allow(clippy::unused_self)]
    pub(super) fn raise_new(&self) {}
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{CallbackThread, Ordering, TAKEN, UNKNOWN};
    use miniaudio::{Backend, Context, Device, DeviceConfig, DeviceType, Format};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// The policy without its flag, and the nice value, of a thread.
    fn state(id: i32) -> (i32, i32) {
        // SAFETY: both calls only read the state of the thread.
        unsafe {
            (
                libc::sched_getscheduler(id) & !libc::SCHED_RESET_ON_FORK,
                libc::getpriority(libc::PRIO_PROCESS, id.unsigned_abs()),
            )
        }
    }

    /// NFR-PERF-011: the callback runs on a thread of the audio library. It
    /// tells its id one time, and the worker raises that thread and not its
    /// own. The test uses the input without a device ("null") of the
    /// library.
    #[test]
    fn nfr_perf_011_worker_raises_the_callback_thread() {
        let thread = Arc::new(CallbackThread::default());
        let context = Context::new(&[Backend::Null], None).expect("context");
        let mut config = DeviceConfig::new(DeviceType::Capture);
        config.capture_mut().set_format(Format::F32);
        config.capture_mut().set_channels(1);
        config.set_sample_rate(48_000);
        let told = Arc::clone(&thread);
        config.set_data_callback(move |_device, _output, _input| told.tell());
        let device = Device::new(Some(context), &config).expect("device");
        device.start().expect("start");
        let start = Instant::now();
        while thread.id.load(Ordering::Acquire) == UNKNOWN {
            assert!(start.elapsed() < Duration::from_secs(10), "no callback");
            std::thread::sleep(Duration::from_millis(1));
        }
        let id = thread.id.load(Ordering::Acquire);
        // SAFETY: the call has no parameter and always succeeds.
        assert_ne!(id, unsafe { libc::gettid() });
        let own = state(0);
        // The same right as the thread gets: this process can raise a
        // thread, or it cannot.
        let permitted = std::thread::Builder::new()
            .name("test-permitted".to_owned())
            .spawn(|| crate::thread_priority::raise(crate::thread_priority::Class::Critical))
            .expect("thread")
            .join()
            .expect("join");
        thread.raise_new();
        let raised = state(id);
        assert_eq!(
            raised.0 == libc::SCHED_FIFO || raised.1 == crate::thread_priority::NICE,
            permitted,
            "{raised:?}"
        );
        assert_eq!(state(0), own);
        // The next callbacks do not tell again.
        thread.tell();
        assert_eq!(thread.id.load(Ordering::Acquire), TAKEN);
        drop(device);
    }
}
