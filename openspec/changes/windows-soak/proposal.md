## Why

NFR-REL-002 asks for a long session without degradation, and OOSST also runs on Windows (`windows-support`). The Nightly workflow runs the soak on `ubuntu-22.04` only, so nothing checks the memory, the drops and the latency of a long session on Windows before a release.

The soak test also could not measure memory on Windows. It read `VmRSS` from `/proc/<pid>/status` and used 0 kB when the read failed. On Windows each memory value was 0 kB, so the memory checks passed without data (A10).

The allocator on Windows is the system allocator: jemalloc does not build with MSVC (openspec/GAPS.md, "Soak"). The memory growth on Windows can be different from Linux, so it needs its own measurement.

## What Changes

- The soak measures the memory of the station on Linux (`VmRSS`) and on Windows (the working set, with `K32GetProcessMemoryInfo`). On Windows the log also shows the private bytes. A failed measurement or a resident memory of 0 kB stops the test.
- The Nightly workflow gets the job `soak-windows`: the same 2 h soak at 100 fps on `windows-latest`, with the same limits as the Linux soak.
- A shortened soak in the Windows 11 VM gives the first Windows numbers (memory growth after the warm-up; the VM timing is not valid for the latency limits).
- docs/19 §2.7, openspec/GAPS.md ("Soak") and `RELEASING.md` tell about the Windows soak.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The scenario "Nightly soak at a lower frame rate" of NFR-REL-002 (open change `ci-release-process`) names no platform, so it applies to the Linux and the Windows job. The resident memory on Windows is the working set; docs/19 §2.7 says this. Two open changes (`shot-work-flat`, `ci-release-process`) already modify NFR-REL-002, so this change adds no third delta.

## Impact

- `crates/oosst-station/tests/common/memory.rs` (new): the memory of a process on Linux and Windows, with tests.
- `crates/oosst-station/tests/soak.rs`: uses `memory.rs`.
- `crates/oosst-station/Cargo.toml`: `windows-sys` as a Windows dev-dependency (`Win32_Foundation`, `Win32_System_ProcessStatus`, `Win32_System_Threading`). The product build does not change.
- `.github/workflows/nightly.yml`: the job `soak-windows`.
- docs/19 §2.7, openspec/GAPS.md, `RELEASING.md`, `CHANGELOG.md`.
