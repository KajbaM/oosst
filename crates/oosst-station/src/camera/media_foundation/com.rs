//! COM, the Media Foundation start-up, the thread priority, the QPC clock
//! and the error texts of the Media Foundation adapter (windows-support
//! design 3).

use crate::camera::mf_model::qpc_to_us;
use crate::camera::mf_stream::device_error;
use std::sync::{Mutex, PoisonError};
use std::thread::ThreadId;
use windows::core::PWSTR;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::MediaFoundation::{MFShutdown, MFStartup, MFSTARTUP_LITE, MF_VERSION};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED,
};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{
    GetCurrentThread, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY,
    THREAD_PRIORITY_TIME_CRITICAL,
};

/// The error text of a failed Windows call (FR-CAP-008, A10).
pub fn error_text(context: &str, error: &windows::core::Error) -> String {
    device_error(context, error.code().0 as u32, &error.message())
}

/// COM on the current thread, in the multithreaded apartment. The drop
/// leaves the apartment on the same thread. A thread that is in a
/// single-threaded apartment already stays in it: Media Foundation objects
/// work in both apartments.
pub struct Apartment {
    /// The thread that entered the apartment. `None`: the thread was in
    /// a COM apartment before, so the drop does not leave it.
    thread: Option<ThreadId>,
}

impl Apartment {
    pub fn enter() -> Result<Self, String> {
        // SAFETY: the reserved pointer is null and the flags are valid.
        let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE) };
        if result == RPC_E_CHANGED_MODE {
            return Ok(Self { thread: None });
        }
        result
            .ok()
            .map_err(|error| error_text("Could not start COM", &error))?;
        Ok(Self {
            thread: Some(std::thread::current().id()),
        })
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        match self.thread {
            Some(thread) if thread == std::thread::current().id() => {
                // SAFETY: `enter` initialised COM on this thread, and each
                // successful `CoInitializeEx` needs one `CoUninitialize`.
                unsafe { CoUninitialize() };
            }
            Some(_) => tracing::warn!(
                "A COM apartment was dropped on another thread; COM stays initialised on its thread"
            ),
            None => {}
        }
    }
}

/// The number of users of Media Foundation in the process.
static MEDIA_FOUNDATION_USERS: Mutex<usize> = Mutex::new(0);

/// Media Foundation is started while a value of this type exists. The
/// first value calls `MFStartup`, the last drop calls `MFShutdown`.
pub struct MediaFoundation(());

impl MediaFoundation {
    pub fn start() -> Result<Self, String> {
        let mut users = MEDIA_FOUNDATION_USERS
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *users == 0 {
            // SAFETY: plain call with the version of the SDK headers.
            unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }
                .map_err(|error| error_text("Could not start Media Foundation", &error))?;
        }
        *users += 1;
        Ok(Self(()))
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        let mut users = MEDIA_FOUNDATION_USERS
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *users = users.saturating_sub(1);
        if *users == 0 {
            // SAFETY: each `MFStartup` of `start` has this one shutdown.
            if let Err(error) = unsafe { MFShutdown() } {
                tracing::warn!(%error, "Media Foundation did not shut down");
            }
        }
    }
}

/// COM and Media Foundation for one device call. Keep the value while
/// the call uses Media Foundation objects; drop it after them.
pub struct Session {
    // The field order is the drop order: Media Foundation stops before
    // COM.
    _media_foundation: MediaFoundation,
    _apartment: Apartment,
}

impl Session {
    pub fn start() -> Result<Self, String> {
        let apartment = Apartment::enter()?;
        Ok(Self {
            _media_foundation: MediaFoundation::start()?,
            _apartment: apartment,
        })
    }
}

/// `THREAD_PRIORITY_ERROR_RETURN`.
const PRIORITY_ERROR: i32 = 0x7fff_ffff;

/// The time-critical priority of the capture thread (docs/14 §3). The
/// drop sets the earlier priority again, because the pipeline thread can
/// run other work later.
pub struct CapturePriority {
    previous: i32,
    thread: ThreadId,
}

impl CapturePriority {
    /// Sets `THREAD_PRIORITY_TIME_CRITICAL` on the current thread. `None`
    /// when Windows refuses it; the capture then runs at its priority now.
    pub fn raise() -> Option<Self> {
        // SAFETY: `GetCurrentThread` gives a pseudo handle of this thread
        // that needs no close.
        let thread = unsafe { GetCurrentThread() };
        // SAFETY: the handle is the pseudo handle of this thread.
        let previous = unsafe { GetThreadPriority(thread) };
        if previous == PRIORITY_ERROR {
            return None;
        }
        // SAFETY: as above; the priority is a valid constant.
        if let Err(error) = unsafe { SetThreadPriority(thread, THREAD_PRIORITY_TIME_CRITICAL) } {
            tracing::warn!(%error, "Could not raise the priority of the camera capture thread");
            return None;
        }
        Some(Self {
            previous,
            thread: std::thread::current().id(),
        })
    }
}

impl Drop for CapturePriority {
    fn drop(&mut self) {
        if self.thread != std::thread::current().id() {
            return;
        }
        // SAFETY: the pseudo handle of this thread and the priority that
        // `GetThreadPriority` gave for it.
        let result =
            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY(self.previous)) };
        if let Err(error) = result {
            tracing::warn!(%error, "Could not restore the priority of the camera capture thread");
        }
    }
}

/// The QPC clock now, µs. The device timestamps of Media Foundation use
/// this clock (A7, windows-support design 3).
pub fn qpc_now_us() -> Option<i64> {
    let (mut ticks, mut frequency) = (0_i64, 0_i64);
    // SAFETY: both pointers point to writable `i64` values on the stack.
    unsafe { QueryPerformanceCounter(&mut ticks) }.ok()?;
    // SAFETY: as above.
    unsafe { QueryPerformanceFrequency(&mut frequency) }.ok()?;
    qpc_to_us(ticks, frequency)
}

/// The text of a string that COM allocated, then frees the string.
///
/// # Safety
/// `text` is null or a null-terminated UTF-16 string from
/// `CoTaskMemAlloc` that nothing else frees.
pub unsafe fn take_co_string(text: PWSTR) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: the caller gives a valid, null-terminated string.
    let value = String::from_utf16_lossy(unsafe { text.as_wide() });
    // SAFETY: the caller gives the ownership of the allocation.
    unsafe { CoTaskMemFree(Some(text.0 as *const _)) };
    value
}
