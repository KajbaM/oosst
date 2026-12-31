//! Priorities of the real-time threads (NFR-PERF-011, docs/14 §3, A4).
//!
//! Other programs of the computer (a virus scan, an update) use CPU time at
//! the normal priority. A vision thread that waits for them loses frames,
//! because the frame queue is short. So the camera, vision and audio threads
//! run before the normal threads.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

/// The class of a real-time thread (docs/14 §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// It takes each frame or audio period in time: camera and audio DSP.
    Critical,
    /// It does the work for each frame: vision.
    High,
}

/// Raises the priority of the current thread until the thread ends. A
/// refusal is a warning, not an error (docs/14 §3): the thread then runs at
/// the normal priority. Returns whether the priority is raised.
///
/// Call it only on a thread that the station started for this work.
pub fn raise(class: Class) -> bool {
    raise_and_tell(class, || ())
}

/// As [`raise`]. On a Linux desktop the priority can come after the return,
/// from RealtimeKit (`realtime_kit.rs`): the answer is then false, and
/// `later` runs when the thread has its priority.
pub fn raise_and_tell(class: Class, later: impl FnOnce() + Send + 'static) -> bool {
    let current = std::thread::current();
    let thread = current.name().unwrap_or("");
    match platform::raise(class) {
        Ok(policy) => {
            tracing::debug!(thread, ?class, policy, "Raised the thread priority");
            true
        }
        Err(error) => {
            if !platform::ask_desktop(later) {
                refused(thread, &error);
            }
            false
        }
    }
}

/// As [`raise`], for a thread of a library: `id` is its thread id. The
/// thread must live during the call, because the system can give its id to a
/// new thread after its end. `name` is for the log.
#[cfg(target_os = "linux")]
pub fn raise_other(id: libc::pid_t, name: &str, class: Class) {
    match platform::raise_thread(id, class) {
        Ok(policy) => {
            tracing::debug!(thread = name, ?class, policy, "Raised the thread priority");
        }
        Err(error) => {
            if !crate::realtime_kit::ask_for(id, name, || ()) {
                refused(name, &error);
            }
        }
    }
}

/// Logs that `thread` stays at the normal priority. The camera thread starts
/// again each second while the camera is lost, so only the first refusal of
/// each thread name warns.
pub fn refused(thread: &str, error: &str) {
    if first_refusal(thread) {
        tracing::warn!(thread, error, "Could not raise the thread priority");
    } else {
        tracing::debug!(thread, error, "Could not raise the thread priority");
    }
}

/// The nice value of a raised thread on Linux without `SCHED_FIFO`.
#[cfg(target_os = "linux")]
pub const NICE: i32 = -10;

/// True for the first call with this thread name.
fn first_refusal(thread: &str) -> bool {
    static REFUSED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    REFUSED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(thread.to_owned())
}

/// Raises the priority of a thread that this thread has just started, so
/// that the new thread does not wait at the normal priority for its first
/// time slice (NFR-PERF-011, `thread-start-priority`). The new thread must
/// still call [`raise`]: that call gives the result and the log.
///
/// On Windows a new thread starts at the normal priority. When other
/// threads use all processors, it waits up to one time slice of each of
/// them, about 100 ms on the Windows Server runner, before it can raise
/// its own priority. On Linux the new thread raises its own priority: the
/// scheduler gives a new thread processor time soon.
#[cfg(windows)]
pub fn raise_started(thread: &impl std::os::windows::io::AsRawHandle, class: Class) {
    if let Err(error) = platform::raise_thread(thread.as_raw_handle(), class) {
        tracing::debug!(?class, %error, "Could not raise the priority of the new thread");
    }
}

/// See the Windows variant: on other systems the new thread raises its own
/// priority.
#[cfg(not(windows))]
pub fn raise_started<T>(_thread: &T, _class: Class) {}

#[cfg(windows)]
mod platform {
    use super::Class;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY, THREAD_PRIORITY_HIGHEST,
        THREAD_PRIORITY_TIME_CRITICAL,
    };

    fn priority(class: Class) -> (THREAD_PRIORITY, &'static str) {
        match class {
            Class::Critical => (THREAD_PRIORITY_TIME_CRITICAL, "time critical"),
            Class::High => (THREAD_PRIORITY_HIGHEST, "highest"),
        }
    }

    /// Windows gives each program the right.
    pub fn ask_desktop(_later: impl FnOnce() + Send + 'static) -> bool {
        false
    }

    pub fn raise(class: Class) -> Result<&'static str, String> {
        let (priority, name) = priority(class);
        // SAFETY: the pseudo handle of the current thread needs no close,
        // and the priority is a valid constant.
        unsafe { SetThreadPriority(GetCurrentThread(), priority) }
            .map(|()| name)
            .map_err(|error| error.to_string())
    }

    /// `thread` is the handle of a thread of this process that is not
    /// closed yet (the caller holds its join handle).
    pub fn raise_thread(
        thread: std::os::windows::io::RawHandle,
        class: Class,
    ) -> Result<&'static str, String> {
        let (priority, name) = priority(class);
        // SAFETY: the caller holds the join handle, so the thread handle
        // is open during the call, and the priority is a valid constant.
        unsafe { SetThreadPriority(HANDLE(thread), priority) }
            .map(|()| name)
            .map_err(|error| error.to_string())
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{Class, NICE};

    pub use crate::realtime_kit::ask as ask_desktop;

    /// The id 0 is the calling thread, for each call of this module.
    pub fn raise(class: Class) -> Result<&'static str, String> {
        raise_thread(0, class)
    }

    /// `SCHED_FIFO` if permitted, else nice −10 (docs/14 §3). With
    /// `SCHED_RESET_ON_FORK`, a thread that the raised thread starts gets
    /// the normal priority.
    pub fn raise_thread(id: libc::pid_t, class: Class) -> Result<&'static str, String> {
        let priority = match class {
            Class::Critical => 20,
            Class::High => 10,
        };
        if set_scheduler(id, libc::SCHED_FIFO, priority).is_ok() {
            return Ok("SCHED_FIFO");
        }
        set_scheduler(id, libc::SCHED_OTHER, 0).map_err(|error| error.to_string())?;
        // SAFETY: on Linux, `PRIO_PROCESS` with a thread id is that thread.
        // The call changes no memory of this process.
        if unsafe { libc::setpriority(libc::PRIO_PROCESS, id.unsigned_abs(), NICE) } == 0 {
            return Ok("nice -10");
        }
        Err(std::io::Error::last_os_error().to_string())
    }

    fn set_scheduler(
        id: libc::pid_t,
        policy: libc::c_int,
        priority: libc::c_int,
    ) -> std::io::Result<()> {
        let parameter = libc::sched_param {
            sched_priority: priority,
        };
        // SAFETY: the parameter lives until the call returns.
        let result = unsafe {
            libc::sched_setscheduler(id, policy | libc::SCHED_RESET_ON_FORK, &raw const parameter)
        };
        if result == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{raise, Class};

    /// NFR-PERF-011: Windows gives each process the right to raise its
    /// threads, and the new priority is active on the thread.
    #[cfg(windows)]
    #[test]
    fn nfr_perf_011_windows_threads_get_the_raised_priority() {
        use windows::Win32::System::Threading::{GetCurrentThread, GetThreadPriority};
        for (class, expected) in [(Class::Critical, 15), (Class::High, 2)] {
            let (raised, priority) = std::thread::Builder::new()
                .name("test-priority".to_owned())
                .spawn(move || {
                    let raised = raise(class);
                    // SAFETY: the pseudo handle of this thread.
                    (raised, unsafe { GetThreadPriority(GetCurrentThread()) })
                })
                .expect("thread")
                .join()
                .expect("join");
            assert!(raised, "{class:?}");
            assert_eq!(priority, expected, "{class:?}");
        }
    }

    /// NFR-PERF-011 (`thread-start-priority`): the thread that starts a
    /// real-time thread raises its priority before the new thread runs
    /// its own code.
    #[cfg(windows)]
    #[test]
    fn nfr_perf_011_windows_new_thread_is_raised_by_its_starter() {
        use super::raise_started;
        use windows::Win32::System::Threading::{GetCurrentThread, GetThreadPriority};
        for (class, expected) in [(Class::Critical, 15), (Class::High, 2)] {
            let (go, wait) = std::sync::mpsc::channel::<()>();
            let thread = std::thread::Builder::new()
                .name("test-priority".to_owned())
                .spawn(move || {
                    // The starter raised the priority while this thread
                    // waited here.
                    wait.recv().expect("go");
                    // SAFETY: the pseudo handle of this thread.
                    unsafe { GetThreadPriority(GetCurrentThread()) }
                })
                .expect("thread");
            raise_started(&thread, class);
            go.send(()).expect("send");
            assert_eq!(thread.join().expect("join"), expected, "{class:?}");
        }
    }

    /// NFR-PERF-011: the answer agrees with the scheduler of the thread,
    /// with and without the right, and a thread that a raised thread starts
    /// has the normal priority.
    #[cfg(target_os = "linux")]
    #[test]
    fn nfr_perf_011_linux_answer_agrees_with_the_scheduler() {
        // The policy without its flag, and the nice value, of this thread.
        fn state() -> (i32, i32) {
            // SAFETY: id 0 is the calling thread in both calls.
            unsafe {
                (
                    libc::sched_getscheduler(0) & !libc::SCHED_RESET_ON_FORK,
                    libc::getpriority(libc::PRIO_PROCESS, 0),
                )
            }
        }
        let spawn = |class| {
            std::thread::Builder::new()
                .name("test-priority".to_owned())
                .spawn(move || {
                    let before = state();
                    let raised = raise(class);
                    let child = std::thread::Builder::new()
                        .name("test-child".to_owned())
                        .spawn(state)
                        .expect("child")
                        .join()
                        .expect("join child");
                    (before, raised, state(), child)
                })
                .expect("thread")
                .join()
                .expect("join")
        };
        for class in [Class::Critical, Class::High] {
            let (before, raised, after, child) = spawn(class);
            let active = after.0 == libc::SCHED_FIFO || after.1 == -10;
            assert_eq!(raised, active, "{class:?}: {after:?}");
            assert_ne!(child.0, libc::SCHED_FIFO, "{class:?}: {child:?}");
            if before.1 >= 0 {
                assert!(child.1 >= 0, "{class:?}: {child:?}");
            }
        }
    }

    #[test]
    fn nfr_perf_011_only_the_first_refusal_of_a_thread_name_warns() {
        assert!(super::first_refusal("test-refused"));
        assert!(!super::first_refusal("test-refused"));
        assert!(super::first_refusal("test-refused-2"));
    }
}
