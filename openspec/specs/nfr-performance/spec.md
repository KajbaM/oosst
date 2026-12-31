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
Vision processing per frame in track mode with the cascade, including the MJPEG luma decode, SHALL take p50 ≤ 1.5 ms and p95 ≤ 2.5 ms on the reference laptop. `cargo xtask bench` SHALL check each `08` §9 stage against its budget scaled by the calibration factor, with a margin of 15 % on the p50 budget and no margin on the p95 budget. A faster form of a stage SHALL give bit-identical results.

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

#### Scenario: Fast loops give the same bits
- **WHEN** the unit tests compare the loops of D1, D2 and D3 with the definition for each pixel or sample (`crates/oosst-core/src/vision/binary.rs`, `d1/threshold.rs`, `d2_tests.rs`, `d3_tests.rs`), and `cargo xtask ci` replays the golden datasets
- **THEN** the histogram, the masks, the votes, the edges, the derivatives, the samples and the selected circle are equal in each bit, and no golden result changes

### Requirement: NFR-PERF-003 Station CPU load at 100 fps
The station process SHALL use at most 35 % of one core at 100 fps (MJPEG 640×480, audio on, 2 connected clients, preview off). The input loop SHALL read only the samples that it did not read before, and SHALL count each sample that it lost.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the nightly release run replays a 20 s MJPEG 640×480 dataset at 100 fps with audio through the live pipeline (`crates/oosst-station/tests/cpu.rs`)
- **THEN** the user and system CPU time of the station process over 10 s is at most 35 % of the wall time

#### Scenario: Read position of the input loop
- **WHEN** the ring of 512 samples gets the samples 0, 1, 4 and 5, then 6 to 599, and a reader has the position 0, then 5 (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the reader gets 1, 4 and 5 without a loss, then the 512 samples 88 to 599 and a loss of 82, and a sample that the vision thread overwrites during the read counts as lost

#### Scenario: Order of the audio clock
- **WHEN** the audio clock gets periods with jitter, clock steps and a full window (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the order that it keeps between two periods gives the same bits for the rate and the offset as a full sort of the window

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
Each camera capture thread, the vision thread, the audio callback thread and the audio DSP thread SHALL run at a raised priority, so that other programs do not delay them. On a Linux desktop, the station SHALL ask RealtimeKit when the user has no right. After a refusal, the station SHALL log a warning, continue at the normal priority, and show the refusal of the vision thread in the diagnostics.

Priority: M (Must) · Milestone: M9 · Ref: 14 §3 · Origin: OpenSpec change thread-priority

#### Scenario: CPU load of other programs on Windows
- **WHEN** a simulated camera session runs at 100 fps for 120 s on Windows, and two busy threads for each logical processor run at the normal priority in the test process (`crates/oosst-station/tests/soak.rs`, `OOSST_SOAK_CPU_LOAD`, release build)
- **THEN** `pipeline_drops` is 0 and `vision_priority_raised` is true

#### Scenario: The priority is active on Windows
- **WHEN** a station thread raises its priority on Windows (`crates/oosst-station/src/thread_priority.rs`)
- **THEN** the thread priority is 15 (time critical) for the class of the camera and audio threads, and 2 (highest) for the class of the vision thread

#### Scenario: Linux refuses the priority
- **WHEN** a station thread raises its priority on Linux without the right for `SCHED_FIFO` and for a negative nice value, and without RealtimeKit (`crates/oosst-station/src/thread_priority.rs`)
- **THEN** the thread continues at the normal priority, the station logs "Could not raise the thread priority", and the answer is false

#### Scenario: A new thread does not get the raised priority
- **WHEN** a raised thread starts another thread on Linux
- **THEN** the new thread has the normal priority

#### Scenario: New preview client during a mode change
- **WHEN** a preview client comes while a mode change stops the capture of a session (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the client does not open the camera; it waits at most 3 s for the capture thread of the session, which has the raised priority

#### Scenario: A session joins a preview
- **WHEN** a preview client opens the camera, and then a session uses the same capture (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the capture runs on the thread `cam-capture` with the raised priority from its start, and the thread of the client keeps its priority

#### Scenario: Linux desktop
- **WHEN** the user has no right for a raised priority, and RealtimeKit is present (`crates/oosst-station/src/realtime_kit.rs`)
- **THEN** RealtimeKit gives each real-time thread the nice value −10, the thread does not wait for the answer, and `vision_priority_raised` becomes true

#### Scenario: Requests for other programs
- **WHEN** the camera is lost, and its threads start again each second (`crates/oosst-station/src/realtime_kit.rs`)
- **THEN** the station sends at most 10 requests in 20 s to RealtimeKit, and none for a thread that ended

#### Scenario: The audio callback on Linux
- **WHEN** the audio library calls the station on its own thread for the first time (`crates/oosst-station/src/audio/callback_thread.rs`)
- **THEN** the callback only tells its thread id, and the audio worker raises the priority of that thread and not of another thread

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

### Requirement: NFR-PERF-014 Metric time for long traces and long sessions
The core SHALL compute a metric window from the samples of the window and at most one sample on each side. The core SHALL compute the median sample period of a trace one time for each shot. The session statistics SHALL make the table of the metric rows one time for each call. The extreme spread SHALL compare only the points that can be an end of it.

Priority: S (Should) · Milestone: - · Ref: 11 §1, 19 §2.7

#### Scenario: A window reads only its own samples
- **WHEN** the core computes the window sums, the mean distance and the spread of random windows on random traces with breaks and equal times (`crates/oosst-core/src/metrics/window.rs`)
- **THEN** the values are equal, bit for bit, to the values of a walk over all samples, and the window reads at most two samples more than it contains

#### Scenario: Samples that are not in time order
- **WHEN** the samples of a trace are not in time order
- **THEN** each window reads all samples

#### Scenario: Extreme spread of a large group
- **WHEN** the core selects the points for the extreme spread of random groups and of groups with many equal distances (`crates/oosst-core/src/group.rs`)
- **THEN** the distance is equal, bit for bit, and the pair is the same as in a test of all pairs, and fewer than 100 points of a group of 1000 shots stay for the test

#### Scenario: Benchmark of long inputs
- **WHEN** a developer runs `cargo bench -p oosst-core --bench metrics`
- **THEN** it reports the time of the live metrics and of all metrics for a trace of 60 s at 100 Hz, and the time of the statistics of 1000 shots

### Requirement: NFR-PERF-013 History stays fast with a large library
With 500 stored sessions and 30 000 shots, the station SHALL give the session list and the progress data of History in 1 s or less on the reference computer. The time to open or delete one session SHALL NOT grow with the number of the other stored sessions: each table with rows of a session SHALL have an index for them.

Priority: S (Should) · Milestone: - · Ref: 16 §4.7a, 16 §5

#### Scenario: Session list and progress data
- **WHEN** the library has 500 sessions with 60 shots, 90 sounds and 15 minutes of samples each, and the release build reads the session list and the progress data (`crates/oosst-station/src/history/tests_large.rs`, an ignored test, because its library has 3.8 GB)
- **THEN** the median of three reads is 1 s or less for each of the two

#### Scenario: No read of all rows
- **WHEN** the station deletes a session, and the rows of the other tables go away with it (`crates/oosst-station/src/history/tests_reads.rs`)
- **THEN** each table finds these rows with an index, also in a library that an earlier version made

#### Scenario: Same values
- **WHEN** the station reads only the necessary parts of the stored texts for the session list
- **THEN** the totals and the texts of each entry are equal to the ones of the session, and a session whose text is not JSON is in the list with the status `unreadable`

### Requirement: NFR-PERF-015 Cost of a frame of a long trace
The UI SHALL read the segments of a trace from the core as numbers, without a text and without an object for each segment. A frame of the live trace or of a replay SHALL render only the parts of the page that show the trace. A full trace SHALL NOT cause a new drawing of the complete trace for each new sample.

Priority: S (Should) · Milestone: - · Origin: `live-trace-cost`

#### Scenario: Segments as numbers
- **WHEN** the web reads a trace with gaps from the core (`web/src/traceSegments.test.ts`, `crates/oosst-wasm/src/packed.rs`)
- **THEN** the numbers of each segment equal the times, the positions, the colours and the interpolation mark of the core render

#### Scenario: New frame of the live trace
- **WHEN** the live trace gets a new frame (`web/src/liveView.test.tsx`)
- **THEN** the parts that show the trace render again, and the page around them does not render

#### Scenario: Full trace
- **WHEN** a trace with the maximum of 20 000 samples gets more samples (`crates/oosst-core/src/trace.rs`)
- **THEN** it drops its oldest 1000 samples in one step, and the next 999 samples drop none

#### Scenario: State message with the same shots
- **WHEN** a `state` message has the shots that the client already has (`web/src/liveShots.test.ts`)
- **THEN** the client keeps the same shot list, and the views do not calculate the statistics again

#### Scenario: Frame of a replay
- **WHEN** a replay in History moves its playhead (`web/src/TimelineLanes.test.tsx`, `web/src/TargetView.test.tsx`)
- **THEN** the line of the playhead moves on every lane, and no lane draws again
- **AND** the page around the target does not render, and the shot markers draw again only when the playhead passes the time of a shot

### Requirement: NFR-PERF-017 Reads of the samples of a long session
A read of the stored samples of many shots or episodes of one session SHALL read the times of the sample chunks one time. For each shot or episode, it SHALL then read only the chunks from the first to the last one that overlap its time range. A range SHALL have all its samples for each length and each order of the chunks.

Priority: S (Should) · Milestone: - · Ref: 16 §5.1

#### Scenario: Work of a long session
- **WHEN** the station reads the metrics of all shots, recomputes the session or changes its shot delay, for a session with 20 shots and one with 80 shots, with samples from the start to the end (`crates/oosst-station/src/history/tests_samples.rs`)
- **THEN** the longer session needs at most 5 times the operations of the SQLite machine

#### Scenario: Equal samples
- **WHEN** the station recorded a session with a pause, trace breaks and camera frames with a wrong time stamp, with the default and the largest `storage.chunk_target_ms`
- **THEN** each range that starts or ends at a limit of a chunk, 1 µs before it or 1 µs after it has the samples of the complete stream in its time, in the same order

#### Scenario: Imported session with a long chunk
- **WHEN** an imported session has a chunk that is longer than `storage.chunk_target_ms` permits, and chunk numbers that do not follow the time
- **THEN** each range has the samples of the complete stream in its time

### Requirement: NFR-PERF-016 Limited time of one detection
The time of one detection SHALL have a limit that is the same for each radius of an expected or fitted circle. D2 SHALL cast no rays when each of their samples is outside the search area. D2 SHALL cast no second set of rays for a free radius above the width plus the height of the search area, because such a circle cannot have the coverage of a valid result.

Priority: M (Must) · Milestone: - · Ref: 08 §4.2

#### Scenario: Straight edge in the search area
- **WHEN** D2 refines a predicted disc of 70 px in a 320×240 frame with a straight light edge at x = 255.5, and the edge points fit a circle with a radius above 10⁶ px (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** the refinement ends in less than 1 s in a debug build, and its result is not valid

#### Scenario: Expected radius that does not fit the area
- **WHEN** a wrong scale gives an expected radius of 10⁴ px, 10⁸ px or 10³⁰⁰ px, and D2 refines a predicted disc in a 160×160 frame with a free and with a held radius
- **THEN** D2 has no result, and all refinements together end in less than 1 s in a debug build

### Requirement: NFR-PERF-018 Large MJPEG frames on more than one processor
The station SHALL decode MJPEG frames on helper threads when the mean time for the decode and the tracking of a frame is more than 80 % of the frame period and at least 2 frames wait. It SHALL use at most 3 helper threads. With 3 or more processors, it SHALL keep one processor free. Below 50 %, the vision thread SHALL decode alone. The tracker SHALL get the frames in their order. The diagnostics SHALL show the number of helper threads.

Priority: S (Should) · Milestone: - · Ref: 08 §9, 14 §3

#### Scenario: Same order and same frames
- **WHEN** the station decodes 60 frames with helper threads, and 12 of these frames are damaged (`crates/oosst-station/src/camera/decode_ahead.rs`)
- **THEN** the numbers, the order, the damaged frames and each byte of the luma are equal to the result of the vision thread alone

#### Scenario: Small frames
- **WHEN** a frame needs less than 80 % of the frame period, less than 2 frames wait, the host has one processor, or the frames are not compressed
- **THEN** no helper thread decodes a frame

#### Scenario: Capture with helper threads
- **WHEN** a capture with helper threads gets 40 frames, 3 of them damaged, and then ends (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** each frame is processed or counted, also the last frames

#### Scenario: Fault of a helper thread
- **WHEN** a helper thread stops with a panic
- **THEN** the capture ends with the error of FR-CAP-008, each frame is counted, and the next capture works

#### Scenario: 1920×1080 on a Raspberry Pi 4
- **WHEN** a release build on a Raspberry Pi 4 gets colour MJPEG frames of 1920×1080 at 60 fps for 20 s (`crates/oosst-station/src/camera/capture_tests.rs`, `nfr_perf_018_large_frames_lose_no_frame`, a test that a person starts)
- **THEN** it processes each frame, and `pipeline_drops` is 0
