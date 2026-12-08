## ADDED Requirements

### Requirement: NFR-PERF-009 Station threads: fixed runtime workers, a name for each thread
The station SHALL start its async runtime with a fixed number of worker threads that does not depend on the number of processor cores. The station SHALL give each thread that it starts a name of at most 15 bytes. The diagnostics and the Linux soak SHALL make the threads visible.

Priority: S (Should) · Milestone: M9 · Ref: 14 §3, 15 ADR-020 · Origin: OpenSpec change runtime-threads

#### Scenario: The worker count does not depend on the host
- **WHEN** the station starts on a host with 22 processor cores and a client calls `GET /api/v1/diagnostics`
- **THEN** `station.runtime_workers` is 4

#### Scenario: Each station thread has a name
- **WHEN** the station runs a simulated camera session with audio on Linux for 10 s
- **THEN** each thread of the station process (`/proc/<pid>/task/*/comm`) has a name from the docs/14 §3 thread table, and no thread has the name `tokio-rt-worker`

#### Scenario: A thread without a name does not pass the lint
- **WHEN** code outside tests in `oosst-station` calls `std::thread::spawn`
- **THEN** `cargo clippy -D warnings` fails with the `disallowed_methods` lint

#### Scenario: The soak prints the CPU time of each thread name
- **WHEN** the soak (`crates/oosst-station/tests/soak.rs`) ends on Linux
- **THEN** it prints one line for each thread name, with a trailing number removed (`sim-render-0` to `sim-render-3` give `sim-render`), with the CPU seconds and the share of one core, and the number of threads
