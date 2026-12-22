# Proposal

## Why

The Windows Nightly soak loses frames in almost every run (11 to 949 pipeline drops in 11 of 12 runs from 2026-12-14 to 2026-12-21). The earlier conclusion was that the runner stalls and that the station cannot prevent the drops. That conclusion was not complete. Two defects of the station make these drops possible:

1. **The vision and audio threads run at the normal priority.** `docs/design/14` §3 requires a high priority for the camera, vision and audio threads. Only the Media Foundation capture thread had it. When other programs use all processor cores, the vision thread waits 10 to 27 ms again and again, and the frame queue overflows.
2. **The frame queue is shorter than one burst of the driver.** The queue holds 3 frames, and the station asks the driver for 4 buffers (`camera.buffer_count`). After a delay of the capture, the driver delivers all its buffers at once, so the queue always loses a frame.

Measurement on the Windows 11 VM (8 vCPU, release build, 60 s soak at 100 fps, 16 busy threads at the normal priority):

| Station | Pipeline drops of each run |
|---|---|
| Before this change | 2, 68 |
| After this change | 0, 0, 0, 0 |

The same fault can occur on the computer of a user, for example during a virus scan or an update.

## What Changes

- The camera capture thread of a session, the vision thread and the audio DSP thread run at a raised priority (docs/14 §3). On Linux without the right, the station logs a warning and continues.
- The simulated camera thread also has a raised priority, because it takes the place of the camera hardware.
- The frame queue holds `camera.buffer_count` + 2 frames (default 6, before 3).
- The diagnostics and the soak lines show the longest wait of a frame for the vision thread and whether the priority is raised.
- `OOSST_SOAK_CPU_LOAD` adds a CPU load to the soak. The Windows Nightly job runs a short soak with it, so this fault shows in minutes.
- The systemd unit of the Linux package gives the service the right for `SCHED_FIFO`.

No limit of a test changes. The check "0 pipeline drops" stays.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: new requirement NFR-PERF-011 (priority of the real-time threads).
- `capture`: FR-CAP-003 defines the length of the frame queue.

## Impact

- `crates/oosst-station`: new `thread_priority.rs`; `camera/platform.rs`, `camera.rs`, `sim/camera.rs`, `audio.rs`, `tests/soak.rs`.
- `.github/workflows/nightly.yml`, `packaging/linux/oosst.service`.
- When the vision thread is too slow for the frame rate for a long time, a frame can wait behind 6 frames instead of 3. NFR-LAT-001 still limits the latency.
