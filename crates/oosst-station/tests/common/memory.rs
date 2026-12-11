//! The memory of a process for the soak test (NFR-REL-002, NFR-PERF-004,
//! docs/19 §2.7): the resident memory on Linux (`VmRSS`) and on Windows
//! (the working set), and on Windows also the private bytes (the commit
//! charge). The soak includes this file with `#[path]`, so the other
//! integration tests do not compile it.
//!
//! A failed measurement stops the test (A10). Before the change
//! `windows-soak`, the soak read `/proc` only and used 0 kB when the read
//! failed, so on Windows the memory checks passed without data.
#![allow(dead_code)]

/// The memory of one process in kB (1024 bytes).
#[derive(Debug, Clone, Copy)]
pub struct Memory {
    /// The resident memory: `VmRSS` on Linux, the working set on Windows.
    /// The soak checks this value.
    pub resident_kb: u64,
    /// The private bytes on Windows (`PrivateUsage`). Only for the log:
    /// the memory that the allocator keeps can leave the working set.
    pub private_kb: Option<u64>,
}

/// The memory of the process `pid`. Panics when the measurement fails or
/// gives 0 kB, so that a memory check never passes without data (A10).
pub fn memory(pid: u32) -> Memory {
    let memory = measure(pid).unwrap_or_else(|error| panic!("memory of process {pid}: {error}"));
    assert!(
        memory.resident_kb > 0,
        "memory of process {pid}: the resident memory is 0 kB"
    );
    memory
}

/// The value of the `VmRSS:` line of a `/proc/<pid>/status` text, in kB.
pub fn vm_rss_kb(status: &str) -> Option<u64> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|rest| rest.split_whitespace().next()?.parse().ok())
}

#[cfg(target_os = "linux")]
fn measure(pid: u32) -> Result<Memory, String> {
    let path = format!("/proc/{pid}/status");
    let status = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let resident_kb = vm_rss_kb(&status).ok_or_else(|| format!("{path} has no VmRSS line"))?;
    Ok(Memory {
        resident_kb,
        private_kb: None,
    })
}

#[cfg(windows)]
fn measure(pid: u32) -> Result<Memory, String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    // SAFETY: OpenProcess has no pointer arguments. The handle is closed
    // below on each path.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return Err(format!("OpenProcess: {}", std::io::Error::last_os_error()));
    }
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        // The size of the struct is a small constant (80 bytes on x64).
        cb: u32::try_from(std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: `counters` is a valid, writable PROCESS_MEMORY_COUNTERS_EX of
    // `cb` bytes. Its first fields are those of PROCESS_MEMORY_COUNTERS, so
    // the cast is the documented way to get the extended counters.
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            handle,
            std::ptr::addr_of_mut!(counters).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        )
    };
    let error = std::io::Error::last_os_error();
    // SAFETY: `handle` is the open process handle from above.
    unsafe { CloseHandle(handle) };
    if ok == 0 {
        return Err(format!("GetProcessMemoryInfo: {error}"));
    }
    Ok(Memory {
        resident_kb: (counters.WorkingSetSize / 1024) as u64,
        private_kb: Some((counters.PrivateUsage / 1024) as u64),
    })
}

#[cfg(not(any(target_os = "linux", windows)))]
fn measure(_pid: u32) -> Result<Memory, String> {
    Err("the soak has no memory measurement for this operating system".to_owned())
}

#[test]
fn nfr_rel_002_soak_memory_of_own_process_is_not_zero() {
    let memory = memory(std::process::id());
    assert!(memory.resident_kb > 0);
    if cfg!(windows) {
        assert!(memory.private_kb.is_some_and(|kb| kb > 0), "{memory:?}");
    }
}

#[test]
fn nfr_rel_002_soak_memory_reads_vm_rss_line() {
    let status = "Name:\toosst-station\nVmPeak:\t  300000 kB\nVmRSS:\t   96240 kB\nThreads:\t40\n";
    assert_eq!(vm_rss_kb(status), Some(96240));
    assert_eq!(vm_rss_kb("Name:\tx\n"), None);
}

#[test]
fn nfr_rel_002_soak_memory_of_missing_process_fails() {
    // PID 0 is not a user process on Linux or Windows (Windows: the System
    // Idle Process, which OpenProcess refuses).
    assert!(measure(0).is_err());
}
