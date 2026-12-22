# Proposal

## Why

The Windows load step of the Nightly (`thread-priority`, NFR-PERF-011: 120 s at 100 fps, two busy threads for each logical processor) had 1 to 4 pipeline drops and 22 to 24 late camera frames in each of three runs on 2026-12-22. The soak did not see the drops because of the reconnect at 120 s (`drop-count-restart`).

A diagnostic run of the load step (run 50963711451, six load steps with timing logs) found the cause:

- All late frames come in the first 150 ms after a camera open: at the session start and at the reconnect of the scenario. The simulated camera was 110 to 216 ms late at its first frame, and 31 to 56 ms late at the next frames.
- A probe thread at the time-critical priority, which runs all the time, was never 10 ms or more late. So the machine did not stall.
- One vision wait of 51 ms with 3 queued frames, and one slow send of 47 ms from the simulated camera to the capture thread, also came just after an open.

On Windows a new thread starts at the normal priority. It raises its own priority only when it runs for the first time. The runner is Windows Server, which has long time slices. With 8 busy threads on 4 logical processors, a new thread waits about 100 ms for its first time slice. Each camera open starts the simulated camera, capture and vision threads again, so each open loses frames.

The same fault occurs with a real camera: the driver delivers its frames while the new threads wait.

## What Changes

- The thread that starts a real-time thread raises the priority of the new thread through its handle at once (Windows). The new thread still raises its own priority, for the result and the log.
- The vision thread and the preview thread run in a `crossbeam_utils` scope instead of `std::thread::scope`. Reason: the scoped thread handle of `std` does not give the Windows handle.
- The simulated camera starts its frame clock at the first read of the pipeline, and the capture loop waits for the vision thread before its first read (at most 1 s). Reason: a second diagnostic run showed that a new thread still starts 34 to 96 ms late under the load, also at the raised priority.
- Linux does not change: the new thread raises its own priority, and the Linux scheduler gives a new thread processor time soon.

No limit of a test changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The change implements the scenario "CPU load of other programs on Windows" of NFR-PERF-011 (change `thread-priority`), which requires 0 pipeline drops.

## Impact

- `crates/oosst-station/src/thread_priority.rs`: `raise_started`.
- `crates/oosst-station/src/camera/platform.rs`, `sim/camera.rs`, `audio.rs`: the calls.
- `crates/oosst-station/Cargo.toml`: `crossbeam-utils` (already in the dependency tree through `crossbeam-queue`).
- `docs/design/14-system-architecture.md` §3: the thread priorities.
