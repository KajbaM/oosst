# Tasks

One pull request, at or below about 800 changed lines.

## 1. CPU time for each thread name (design D4)

- [x] 1.1 Write a unit test for the `/proc` parse of `thread_cpu` with fixed `comm` and `stat` texts (a name with a space and a `)`, a trailing `-N`). Then add `thread_cpu` to `tests/common` and print its table at the end of `tests/soak.rs` and for the window of `tests/cpu.rs`. Verify: the unit test passes; `OOSST_SOAK_SECONDS=120 cargo test --release -p oosst-station --test soak -- --ignored --nocapture` prints the table.
- [x] 1.2 Run `tests/cpu.rs` and a 1 h soak on `main` with 1.1 on an idle host. Write the table, the thread count, the aim latency p95 and the resident memory in `openspec/GAPS.md` ("Soak"). Verify: the entry names the commit and the host.

## 2. Fixed runtime and thread names (design D1 to D3)

- [x] 2.1 Write the tests first: `nfr_perf_009_runtime_has_a_fixed_worker_count` (`station.runtime_workers` is 4 in `GET /api/v1/diagnostics`) and `nfr_perf_009_each_station_thread_has_a_name` (Linux: a station with `--simulate` for 10 s; each name of `/proc/<pid>/task/*/comm` is in the docs/14 §3 list, and no name is `tokio-rt-worker`). Verify: both fail on `main`.
- [x] 2.2 Replace `#[tokio::main]` with the runtime builder (`RUNTIME_WORKERS` = 4, `thread_name("oosst-rt")`), and add `station.runtime_workers` to the diagnostics. Verify: the first test of 2.1 passes.
- [x] 2.3 Count the `std::thread::spawn` calls in `oosst-station` tests. Give each station thread its name of design D2 (camera pipeline, audio worker, History writer, simulated microphone, the Windows camera adapter). Add the clippy rule, or the `cargo xtask` check if the count is high (design D2). Verify: the second test of 2.1 passes; a `std::thread::spawn` in `src/main.rs` fails `cargo clippy -p oosst-station -- -D warnings` (try it, then remove it); Windows clippy (`x86_64-pc-windows-gnu`) passes.
- [x] 2.4 Update docs/14 §3 (a table of the thread names, the runtime workers, the backend thread names), docs/15 (ADR-020), docs/17 (`station.runtime_workers`), docs/19 §2.7 (the soak prints CPU for each thread name) and docs/21 (the worker count question). Add the `CHANGELOG.md` line. Verify: `cargo xtask links`; `openspec validate --all --strict`.

## 3. Verification

- [x] 3.1 Run `tests/cpu.rs` and a 1 h soak with 4 workers, and with 2 workers (a local build only). Write the three runs next to 1.2 in `openspec/GAPS.md`: CPU for each thread name, thread count, aim latency p95, resident memory. Keep 4 unless 2 gives the same p95 and CPU; else update ADR-020 and the constant. Verify: the GAPS entry has the runs.
  - Result (2026-12-08): the three runs are in `openspec/GAPS.md` ("Soak", "Runtime threads"). 2 workers gave the same p95 and CPU as 4 workers, with less memory growth (29.6 MB against 42.1 MB, one run each). The project owner keeps 4 workers (2026-12-08). ADR-020 is Accepted, and docs/21 Q-PERF-2 is Decided. The constant does not change.
- [x] 3.2 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e` (E2E-02 included). Verify: all pass.
  - Result (2026-12-09, `main` at `ac70f89` with the merged changes, idle 22-core Linux host): `cargo xtask ci` passed, `cargo xtask web` passed (81 files, 314 tests), the e2e suite gave 177 passed and 1 skipped (E2E-02 included), and the clippy for `x86_64-pc-windows-gnu` passed.

## Workflow follow-up

- The project owner approves this change before the implementation starts.
- Archive this change after the merge.
