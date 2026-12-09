# Proposal: runtime-threads

## Why

A 1 h soak on 2026-12-08 (22-core Linux host, release build, simulated camera at 250 fps, two clients) showed 37 threads in the station process:

- `#[tokio::main]` starts one async worker thread for each processor core: 22 on this host. About 7 of them do the work (actor, hub, WebSocket, HTTP), together about 0.14 of one core. 14 threads had 0 s of CPU time after 36 minutes.
- Each thread that allocates gets its own glibc arena. The arena heaps had 91.5 MB of resident memory in 36 mappings. The live heap (jemalloc profile) was about 66 MB. More arenas keep more free memory, and the resident memory grows in steps (`openspec/GAPS.md`, "Soak").
- The camera pipeline, audio worker and History writer threads have no name. A thread that the station starts from an async worker gets the name of that worker (`tokio-rt-worker`) on Linux. So `top -H`, a debugger and `/proc` cannot show which thread uses the CPU. The camera pipeline thread used 0.34 of one core, and we found it only from its CPU time.
- The soak and the CPU test (NFR-PERF-003) print the total CPU only. A change that moves work between threads is not visible.

The number of threads must depend on the work, not on the host. The reference laptop has fewer cores than the development host, so the problem is smaller there, but the station behaves differently on each host.

## What Changes

- The station starts its async runtime with a fixed number of worker threads (4, design D1), not one for each core.
- The station gives each thread that it starts a name of at most 15 bytes (the Linux limit). A clippy rule refuses `std::thread::spawn` in `oosst-station` outside tests, so a new thread cannot be without a name.
- The diagnostics (`GET /api/v1/diagnostics`, `station`) show the number of runtime worker threads.
- The soak (`tests/soak.rs`) and the CPU test (`tests/cpu.rs`) print the CPU time of each thread name and the number of threads (Linux).
- ADR-020 in docs/15 records the fixed worker count. docs/14 §3 gets the thread names.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: new requirement NFR-PERF-009 (station threads: a fixed runtime worker count, a name for each thread, and CPU time for each thread name in the soak and the CPU test). NFR-PERF-003 and NFR-PERF-004 do not change; this change makes their results easier to explain.

## Impact

- Station: `main.rs` (runtime builder in place of `#[tokio::main]`), the thread spawn sites in `audio.rs`, `camera/platform.rs`, `history/mod.rs`, `sim/microphone.rs`, the Windows camera adapter, `diagnostics`.
- Lint: `clippy.toml` (`disallowed_methods`: `std::thread::spawn`).
- Tests: `tests/soak.rs`, `tests/cpu.rs`, a new test for the diagnostics field and the thread names.
- Docs: docs/14 §3, docs/15 (ADR-020), docs/17 (diagnostics field), docs/19 §2.7, docs/21 (worker count question).

## Out of scope

- A smaller blocking pool (`max_blocking_threads`). REST queries and archive jobs use it; a bound can make a slow export block other requests. A later change can do this with a measurement.
- Thread priorities (docs/14 §3 rules). They do not change.
- The `state` message and its allocations (change `state-bounded-lists`).
- A change of the global allocator (ADR, separate change).
- CPU time in the diagnostics bundle (FR-DATA-008).
