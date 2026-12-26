//! The time that the computer slept (NFR-REL-020, docs/14 §10).
//!
//! Each operating system has one clock that counts the sleep and one that
//! does not. The difference between them is the time of all sleeps since
//! the start of the computer. A slow or busy station does not change it.

use std::time::Duration;

/// A shorter time is the jitter between the two reads.
const LEAST: Duration = Duration::from_secs(1);

/// Finds the sleeps of the computer.
pub struct SleepClock {
    /// The time of all sleeps, or `None` when the system does not tell it.
    read: Box<dyn Fn() -> Option<Duration> + Send>,
    seen: Option<Duration>,
}

impl Default for SleepClock {
    fn default() -> Self {
        Self::new(platform::total)
    }
}

impl SleepClock {
    pub fn new(read: impl Fn() -> Option<Duration> + Send + 'static) -> Self {
        let seen = read();
        Self {
            read: Box::new(read),
            seen,
        }
    }

    /// The time that the computer slept since the last answer that was not
    /// `None`.
    pub fn slept(&mut self) -> Option<Duration> {
        let now = (self.read)()?;
        let slept = now.saturating_sub(self.seen.unwrap_or(now));
        if self.seen.is_some() && slept < LEAST {
            return None;
        }
        self.seen = Some(now);
        (slept >= LEAST).then_some(slept)
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::time::Duration;

    fn clock(id: libc::clockid_t) -> Option<Duration> {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `time` is a valid `timespec` for the call.
        if unsafe { libc::clock_gettime(id, &mut time) } != 0 {
            return None;
        }
        Some(Duration::new(
            u64::try_from(time.tv_sec).ok()?,
            u32::try_from(time.tv_nsec).ok()?,
        ))
    }

    pub fn total() -> Option<Duration> {
        let awake = clock(libc::CLOCK_MONOTONIC)?;
        Some(clock(libc::CLOCK_BOOTTIME)?.saturating_sub(awake))
    }
}

#[cfg(windows)]
mod platform {
    use std::time::Duration;
    use windows_sys::Win32::System::WindowsProgramming::{
        QueryInterruptTime, QueryUnbiasedInterruptTime,
    };

    pub fn total() -> Option<Duration> {
        let (mut all, mut awake) = (0_u64, 0_u64);
        // SAFETY: both functions write one `u64`.
        let known = unsafe {
            let known = QueryUnbiasedInterruptTime(&mut awake) != 0;
            QueryInterruptTime(&mut all);
            known
        };
        // The unit is 100 ns.
        known.then(|| Duration::from_nanos(all.saturating_sub(awake).saturating_mul(100)))
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod platform {
    pub fn total() -> Option<std::time::Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    };

    /// NFR-REL-020: each sleep gives one answer with its time. The jitter
    /// between the two clocks gives none, also when it adds up.
    #[test]
    fn nfr_rel_020_each_sleep_gives_one_answer() {
        let total = Arc::new(AtomicU64::new(7_000));
        let read = Arc::clone(&total);
        let mut clock =
            SleepClock::new(move || Some(Duration::from_millis(read.load(Ordering::Relaxed))));
        assert_eq!(clock.slept(), None, "a sleep before the start");
        total.store(7_002, Ordering::Relaxed);
        assert_eq!(clock.slept(), None);
        total.store(6_999, Ordering::Relaxed);
        assert_eq!(clock.slept(), None);
        total.store(3_607_000, Ordering::Relaxed);
        assert_eq!(clock.slept(), Some(Duration::from_secs(3_600)));
        assert_eq!(clock.slept(), None);
    }

    #[test]
    fn nfr_rel_020_a_system_without_the_clocks_gives_no_answer() {
        assert_eq!(SleepClock::new(|| None).slept(), None);
    }

    /// The clocks of this computer: no sleep during the test.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn nfr_rel_020_the_system_tells_the_time_of_the_sleeps() {
        assert!(platform::total().is_some());
        let mut clock = SleepClock::default();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(clock.slept(), None);
    }
}
