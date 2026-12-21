//! Priorities of the real-time threads (NFR-PERF-011, docs/14 §3, A4).
//!
//! Other programs of the computer (a virus scan, an update) use CPU time at
//! the normal priority. A vision thread that waits for them loses frames,
//! because the frame queue is short. So the camera, vision and audio threads
//! run before the normal threads.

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
    let current = std::thread::current();
    let thread = current.name().unwrap_or("");
    match platform::raise(class) {
        Ok(policy) => {
            tracing::debug!(thread, ?class, policy, "Raised the thread priority");
            true
        }
        Err(error) => {
            tracing::warn!(thread, ?class, %error, "Could not raise the thread priority");
            false
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::Class;
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_TIME_CRITICAL,
    };

    pub fn raise(class: Class) -> Result<&'static str, String> {
        let (priority, name) = match class {
            Class::Critical => (THREAD_PRIORITY_TIME_CRITICAL, "time critical"),
            Class::High => (THREAD_PRIORITY_HIGHEST, "highest"),
        };
        // SAFETY: the pseudo handle of the current thread needs no close,
        // and the priority is a valid constant.
        unsafe { SetThreadPriority(GetCurrentThread(), priority) }
            .map(|()| name)
            .map_err(|error| error.to_string())
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::Class;

    /// `SCHED_FIFO` if permitted, else nice −10 (docs/14 §3). With
    /// `SCHED_RESET_ON_FORK`, a thread that this thread starts gets the
    /// normal priority.
    pub fn raise(class: Class) -> Result<&'static str, String> {
        let priority = match class {
            Class::Critical => 20,
            Class::High => 10,
        };
        if set_scheduler(libc::SCHED_FIFO, priority).is_ok() {
            return Ok("SCHED_FIFO");
        }
        set_scheduler(libc::SCHED_OTHER, 0).map_err(|error| error.to_string())?;
        // SAFETY: on Linux, `PRIO_PROCESS` with id 0 is the calling thread.
        if unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, -10) } == 0 {
            return Ok("nice -10");
        }
        Err(std::io::Error::last_os_error().to_string())
    }

    fn set_scheduler(policy: libc::c_int, priority: libc::c_int) -> std::io::Result<()> {
        let parameter = libc::sched_param {
            sched_priority: priority,
        };
        // SAFETY: id 0 is the calling thread, and the parameter lives until
        // the call returns.
        let result = unsafe {
            libc::sched_setscheduler(0, policy | libc::SCHED_RESET_ON_FORK, &raw const parameter)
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
}
