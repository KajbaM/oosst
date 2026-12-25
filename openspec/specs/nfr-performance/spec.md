# NFR Performance Specification

## Purpose
Performance limits of the station and the UI: frame rate, vision time, CPU, memory, rendering, start time, replay open time and bundle size. Budgets: `docs/design/08-vision-pipeline.md` §9; measurement: `docs/design/19-testing-and-quality.md`.

## Requirements

### Requirement: NFR-PERF-001 250 fps without pipeline drops
The station SHALL sustain the camera frame rate up to 250 fps at 640×480 in track mode with 0 pipeline drops over 10 minutes on the reference laptop. A simulated MJPEG camera at 250 fps SHALL run with 0 pipeline drops for the soak duration.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the ignored test `nfr_rel_002_soak_memory_drops_and_latency_stay_bounded` runs in release mode on the idle development host with `OOSST_SOAK_SECONDS` 7200, on `basic_ap10.json` (MJPEG 640×480) at 250 fps with 2 WebSocket clients (the release reference, `RELEASING.md`)
- **THEN** `camera.performance.pipeline_drops_since_station_start` of `GET /api/v1/diagnostics` is 0 at the end

#### Scenario: A reconnect does not hide drops
- **WHEN** the camera pipeline loses 4 frames, and the camera then disconnects and connects again
- **THEN** `camera.performance.pipeline_drops` is 0 after the new start, and `camera.performance.pipeline_drops_since_station_start` is 4

### Requirement: NFR-PERF-002 Vision processing per frame (track mode, cascade)
Vision processing per frame in track mode with the cascade, including the MJPEG luma decode, SHALL take p50 ≤ 1.5 ms and p95 ≤ 2.5 ms on the reference laptop. `cargo xtask bench` SHALL check each `08` §9 stage against its budget scaled by the calibration factor, with a margin of 15 % on the p50 budget and no margin on the p95 budget.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask bench` runs `crates/oosst-core/benches/budgets.rs` in release (on demand and in the nightly workflow)
- **THEN** the stage `end_to_end_track` (MJPEG decode + tracker with the cascade) is checked against p50 1.5 ms × 1.15 and p95 2.5 ms, each multiplied by f = t_calib / `T_REF_CALIB_US`, and the command fails and names each stage over its budget

#### Scenario: Other stages
- **WHEN** `cargo xtask bench` runs
- **THEN** it also checks the luma extraction (0.8 ms / 1.5 ms), the track-mode detection (0.5 ms / 1.0 ms), the acquire-mode detection with and without the D3 fallback (2.5 ms / 6 ms) and the gating, prediction and transform (0.05 ms / 0.1 ms), with the same margin on the p50 budget

#### Scenario: Calibration factor
- **WHEN** the calibration kernel takes half of `T_REF_CALIB_US`
- **THEN** each budget is halved, and a p50 above 1.15 × the halved p50 budget or a p95 above the halved p95 budget fails the check with the stage name

#### Scenario: Margin on the p50 budget
- **WHEN** the calibration factor is 1 and the p50 of a stage is 14.9 % above its budget
- **THEN** the check passes, and a p50 15.1 % above its budget or a p95 above its budget fails the check with the stage name

### Requirement: NFR-PERF-003 Station CPU load at 100 fps
The station process SHALL use at most 35 % of one core at 100 fps (MJPEG 640×480, audio on, 2 connected clients, preview off).

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the nightly release run replays a 20 s MJPEG 640×480 dataset at 100 fps with audio through the live pipeline (`crates/oosst-station/tests/cpu.rs`)
- **THEN** the user and system CPU time of the station process over 10 s is at most 35 % of the wall time

### Requirement: NFR-PERF-004 Station resident memory ≤ 300 MB in steady state
The station SHALL keep its resident memory at or below 300 MB in steady state. The resident memory SHALL grow by 50 MB or less over a 2-hour session.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the soak (`crates/oosst-station/tests/soak.rs`) runs a simulated camera session at 250 fps with two clients, after a warm-up
- **THEN** the resident memory (`VmRSS`) at the start and at the end of the soak is at most 307 200 kB, and it grows by less than 51 200 kB

#### Scenario: Nightly 2-hour soak
- **WHEN** the nightly workflow runs the soak with `OOSST_SOAK_SECONDS=7200` and `OOSST_SOAK_FPS=100` in release mode
- **THEN** the same limits apply over the 2 hours

### Requirement: NFR-PERF-005 Live-target rendering time
UI live-target rendering SHALL take ≤ 4 ms per frame at 60 Hz on the reference laptop, and SHALL give ≥ 30 fps on a 2019-class tablet. The trace layer SHALL append new points without a redraw of the whole trace in most frames.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the browser test streams 4 s of 100 Hz aim samples in real time to the live view (`web/e2e/ui.spec.ts`)
- **THEN** the canvas has 400 trace points, more than 50 frames are drawn, the p95 draw time is at most 4 ms, and more frames are incremental than full

#### Scenario: Check of the display settings for each frame
- **WHEN** the core checks the display settings 2000 times (`crates/oosst-core/src/display.rs`)
- **THEN** all checks together take less than 2 s in a debug build, because they use one settings schema

### Requirement: NFR-PERF-006 Station start time
The station SHALL be ready within 5 s of its start, excluding slow camera firmware initialisation. Ready means that the UI answers, and that the camera and the microphone of a camera session started at once are connected.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station binary starts with `--simulate testdata/scenarios/basic_ap10.json`, and a camera session starts as soon as `GET /` answers (`crates/oosst-station/tests/startup.rs`)
- **THEN** `GET /` answers 200, and `GET /api/v1/diagnostics` shows the camera link and the audio link as `connected` at most 5 s after the start

### Requirement: NFR-PERF-007 Open a 90-minute session in History (summary, shots, first trace) ≤ 2 s
The station SHALL answer the reads that open a 90-minute session in History (session detail, shot rows with metrics, first shot with its trace) in 2 s or less in total.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the library holds a session with 90 minutes of 100 Hz samples and 60 shots, one per 90 s episode (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the session detail with 60 shots, the 60 shot rows with metrics, and the first shot with more than 6000 trace points take 2 s or less together

### Requirement: NFR-PERF-008 WASM core bundle ≤ 1.5 MB (gzip)
The WASM core bundle SHALL be at most 1.5 MB with gzip. The UI SHALL load in 2 s or less from the station on localhost.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `web/src/bundleSize.test.ts` compresses `web/pkg/oosst_wasm_bg.wasm` with gzip
- **THEN** the compressed size is at most 1 572 864 bytes

#### Scenario: UI load time
- **WHEN** a browser opens `/` of the local station (`web/e2e/performance.spec.ts`)
- **THEN** the tabs of the main view show at most 2000 ms after the start of the navigation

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

### Requirement: NFR-PERF-011 Priority of the real-time threads
The camera capture thread of a session, the vision thread and the audio DSP thread SHALL run at a raised thread priority, so that other programs at the normal priority do not delay them. When the operating system refuses the priority, the station SHALL log a warning, SHALL continue at the normal priority, and SHALL show the refusal of the vision thread in the diagnostics.

Priority: M (Must) · Milestone: M9 · Ref: 14 §3 · Origin: OpenSpec change thread-priority

#### Scenario: CPU load of other programs on Windows
- **WHEN** a simulated camera session runs at 100 fps for 120 s on Windows, and two busy threads for each logical processor run at the normal priority in the test process (`crates/oosst-station/tests/soak.rs`, `OOSST_SOAK_CPU_LOAD`, release build)
- **THEN** `pipeline_drops` is 0 and `vision_priority_raised` is true

#### Scenario: The priority is active on Windows
- **WHEN** a station thread raises its priority on Windows (`crates/oosst-station/src/thread_priority.rs`)
- **THEN** the thread priority is 15 (time critical) for the class of the camera and audio threads, and 2 (highest) for the class of the vision thread

#### Scenario: Linux refuses the priority
- **WHEN** a station thread raises its priority on Linux without the right for `SCHED_FIFO` and for a negative nice value (`crates/oosst-station/src/thread_priority.rs`)
- **THEN** the thread continues at the normal priority, the station logs "Could not raise the thread priority", and the answer is false

#### Scenario: A new thread does not get the raised priority
- **WHEN** a raised thread starts another thread on Linux
- **THEN** the new thread has the normal priority

### Requirement: NFR-PERF-012 Size of a UI load
The station SHALL send the scripts, the styles and the WASM core with gzip to a client that reads gzip. The first load of the UI SHALL move at most 1.2 MB, and a reload at most 100 kB. After an update of the station, the next load SHALL show the new UI.

Priority: S (Should) · Milestone: M9 · Ref: 14 §13, 17 §1

#### Scenario: First load and reload
- **WHEN** a browser with an empty cache opens `/`, and then loads the page again (`web/e2e/performance.spec.ts`)
- **THEN** the UI files of the first load are at most 1 200 000 bytes on the network, and the UI files of the reload are at most 100 000 bytes

#### Scenario: Client without gzip
- **WHEN** a client sends `Accept-Encoding: gzip;q=0` or no such header (`crates/oosst-station/src/web_assets.rs`)
- **THEN** it gets the file without compression

#### Scenario: New version of the station
- **WHEN** the browser has the `index.html` of an older station in its cache (`crates/oosst-station/src/web_assets.rs`)
- **THEN** the browser asks the station with the old tag, and the station sends the new `index.html` with the status 200
