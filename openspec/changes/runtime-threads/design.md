# Design: runtime-threads

## Context

See proposal.md, "Why", for the problem. The current code:

- `main.rs` uses `#[tokio::main]`. Tokio then starts one worker thread for each processor core, plus a blocking pool of up to 512 threads that stop after 10 s without work. All runtime threads have the name `tokio-rt-worker`.
- The station starts these threads with `std::thread::spawn`, without a name:
  - the camera pipeline (`camera/platform.rs`; capture, T1 of docs/14 §3); its vision (T2) and preview (T7) threads are scoped threads of it and get its name;
  - the audio worker (`audio.rs`; T4);
  - the History writer (`history/mod.rs`; T6);
  - the simulated microphone (`sim/microphone.rs`, two threads).
- These threads already have a name: `camera-exposure` (`camera/v4l2.rs`), `mdns-events` (`mdns.rs`), `sim-camera` (`sim/camera.rs`) and `sim-render-N` (`sim/render_ahead.rs`).
- On Linux, a new thread gets the name of the thread that starts it. So the unnamed threads show as `tokio-rt-worker`.
- `tests/cpu.rs` reads the CPU time of the process from `/proc/<pid>/stat`. `tests/soak.rs` reads only `VmRSS`.

Measured on 2026-12-08 (A soak, `main`, 2200 s, 22 cores):

| Threads | Name today | CPU | Share of one core |
|---|---|---|---|
| 4 | `sim-render-0` to `sim-render-3` | 2288 s | 1.06 |
| 1 | `tokio-rt-worker` (camera pipeline) | 726 s | 0.34 |
| about 7 | `tokio-rt-worker` (runtime workers in use) | about 300 s | 0.14 |
| 14 | `tokio-rt-worker` (idle runtime workers) | 0 s | 0 |

## Goals / Non-Goals

**Goals:**

- The same thread structure on each host.
- Fewer allocating threads, so fewer glibc arenas.
- A name for each thread, so a tool and a test can find the CPU time of each part.
- CPU time for each thread name in the soak and the CPU test.

**Non-Goals:**

- Less work in the threads. Change `state-bounded-lists` and `actor-flush-load` do that.
- Thread priorities, the blocking pool size, the allocator (proposal, "Out of scope").

## Decisions

### D1. A fixed runtime with 4 worker threads

`main` builds the runtime with `tokio::runtime::Builder::new_multi_thread()`, `worker_threads(RUNTIME_WORKERS)`, `thread_name("oosst-rt")` and `enable_all()`, then runs the current `main` body in `block_on`. `RUNTIME_WORKERS` is a constant with the value 4.

Why 4:

- The runtime work is about 0.14 of one core at 250 fps with two clients.
- The session actor is one task, so it uses one worker at a time (A5).
- The other tasks are the input loop, the hub pump, one sender task for each client, and HTTP. 4 workers let the actor, the input loop and two client senders run at the same time.
- The value does not depend on the cores. On a host with 2 cores, 4 workers are still correct; the OS shares the cores.

The constant is not a setting. A user cannot select a correct value, and A3 keeps settings for behaviour that a user controls. docs/21 gets the question if 2 workers are enough (task 3.1 measures 2 and 4).

Alternatives:

- A current-thread runtime (one thread). Rejected: a slow handler, for example a large JSON reply, then delays the actor and the aim latency.
- `min(cores, 4)`. Rejected: the result then again depends on the host. 4 threads on 2 cores cost nothing when they wait.
- `MALLOC_ARENA_MAX`. Rejected here: it changes the allocator on Linux only, and it does not change the thread count or the names. The allocator ADR is a separate change.

### D2. A name for each thread, enforced by clippy

Each thread that the station starts uses `std::thread::Builder::new().name(...)`. A name has at most 15 bytes, because Linux keeps only 15 bytes (`pthread_setname_np`); on Windows, Rust sets the same name as the thread description.

| Name | Thread | docs/14 §3 |
|---|---|---|
| `oosst-station` | main thread (`block_on`) | - |
| `oosst-rt` | runtime workers and blocking pool | Tokio pool |
| `cam-capture` | camera capture of a session (a preview without a session captures on the blocking pool) | T1 |
| `cam-vision` | vision | T2 |
| `cam-preview` | preview and debug output | T7 |
| `camera-exposure` | V4L2 exposure control (exists) | - |
| `audio-worker` | audio DSP | T4 |
| `history-writer` | SQLite writer | T6 |
| `mdns-events` | mDNS events (exists) | - |
| `sim-camera`, `sim-render-N` | simulated camera (exist) | - |
| `sim-mic`, `sim-mic-play` | simulated microphone | - |

The audio callback thread (T3) belongs to the audio backend, not to the station. The thread name test accepts the names of backend threads from a short list in docs/14 §3, or it runs with the simulated microphone only.

`clippy.toml` gets `std::thread::spawn` in `disallowed-methods`, with the reason "use std::thread::Builder with a name (NFR-PERF-009)". Test code that starts threads gets `#[allow(clippy::disallowed_methods)]` on its test module. Task 2.3 counts these places first. If there are many, the rule goes into a `cargo xtask` check for `crates/oosst-station/src` outside `#[cfg(test)]` instead.

### D3. The worker count in the diagnostics

`GET /api/v1/diagnostics` gets `station.runtime_workers` from `tokio::runtime::Handle::current().metrics().num_workers()`. It shows the value that the runtime really uses. docs/17 lists the field.

### D4. CPU time for each thread name in the tests

`tests/common` gets `thread_cpu(pid) -> BTreeMap<String, (f64, usize)>`. It reads `/proc/<pid>/task/*/comm` and the fields `utime` and `stime` of `/proc/<pid>/task/*/stat` (after the closing `)` of the name). It removes a trailing `-N` or `N` from the name, and it adds the CPU seconds and the thread count of each name. Linux only (`#[cfg(target_os = "linux")]`).

The soak prints the table at the end. `tests/cpu.rs` prints it for its 10 s window, as the difference of two readings. Both only print; the limits of NFR-PERF-003 and NFR-REL-002 do not change.

## Risks / Trade-offs

- [A blocking call on a runtime worker stalls more of the station with 4 workers than with 22] → A4 and A5 already forbid such calls. Task 3.1 compares the aim latency p95 of the soak before and after. The e2e test E2E-02 (multi-client identical streams) runs in task 3.3.
- [A burst of REST requests uses the blocking pool, not the workers] → No change: the pool keeps its default size.
- [The clippy rule hits many test helpers] → D2 has the fallback to a `cargo xtask` check.
- [The arena count does not go down enough] → The thread count is only one factor. Task 3.1 records the resident memory. The allocator ADR stays open.

## Migration Plan

No data change. To roll back, revert the pull request.

## Open Questions

- Are 2 runtime workers enough? Default: 4. Task 3.1 measures both. docs/21 gets the question.
