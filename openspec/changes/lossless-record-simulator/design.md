## Context

`record-raw --simulate <scenario>` (FR-DATA-009, docs/19 §3.2) starts a camera session with the simulated devices and copies the data into a dataset folder:

- The simulated camera (`sim/camera.rs`) has a sensor thread that delivers the frame of each index at its scenario time on the wall clock. Render workers make the frames ahead of time (`render_ahead`). When the sensor is more than 3 frames late (`LATE_FRAMES`), it skips to the current frame and counts the skipped frames in `frames_late`.
- The capture loop (`camera/platform.rs`, `hand_over`) drops the oldest frame when the hand-off queue to the vision thread is full. Only a lossless source (`FrameSource::lossless`, the dataset camera of `replay`) waits.
- The vision worker and the audio DSP worker push copies into the `RecorderTap` (`recording.rs`). The tap queues drop the oldest entry when the writer is late and count it. A recording with a drop has `complete: false`.
- The simulated microphone (`sim/microphone.rs`) makes each period at its scenario time and delivers it with `force_push`, as a real audio callback does. The dataset microphone of `replay` waits for ring space.
- The writer (`write_dataset`) stops after the duration on the wall clock.

Under CPU load each of these steps can lose data. `replay-determinism` made the replay lossless with the same means (its design D1 to D4). This change uses them for a simulated recording.

## Goals / Non-Goals

**Goals:**

- A simulated recording has each frame and each audio sample of the scenario, also under CPU load.
- The frame times and the audio times of the dataset are the scenario times, also when the pipeline is late.
- The FR-DATA-009 tests that record and then replay pass under the load of `replay-determinism` task 1.1.

**Non-Goals:**

- Live sessions with the simulator keep the real-time behaviour (A4): `fr_cap_011`, `fr_cal_010` and the soak do not change.
- `record-raw` with a real camera does not change.
- No change of the dataset format (`oosst.dataset.v1`).

## Decisions

### D1 Record mode of the simulated devices

`SimDevices` gets a record mode. Only `record-raw --simulate` sets it, before the camera opens. A live session and `replay` do not set it. The other decisions apply only in record mode.

Alternative: a separate simulator type for recording. Rejected: the scenario, the render workers and the ground truth must be the same as in a live session.

### D2 The sensor delivers each frame

In record mode the sensor does not skip a late frame. It renders and delivers each index in order. The arrival time of a late frame is its scenario time on the wall clock (`instant_at(t_us + jitter_us)`), not `now`, so the 1 s rule of `frame_time` does not replace the driver time (the same fix as for the dataset camera of `replay`). The scenario faults (`drop_probability`, jitter, disconnects) stay: they come from the seed, not from the CPU.

### D3 Lossless hand-off and taps

`SimCamera::lossless()` returns true in record mode, so the capture loop waits for space (`hand_over`). The `RecorderTap` gets a lossless flag: in a lossless recording a push waits in steps of 1 ms for space instead of dropping the oldest entry, and counts the waits. The writer drains the queues each 20 ms, so a wait is short. A stop of the session ends each wait, so a stop cannot hang.

The simulated microphone waits for ring space in record mode, as the dataset microphone does (`replay-determinism` D2).

### D4 End on the data

The writer of a lossless recording stops when the newest frame in the tap has a time at or after the end of the duration and the audio count covers the same time. The tap keeps the newest frame time and the sample count; the writer reads them. A safety limit of 10 × the duration plus 30 s ends the recording with `complete: false` and the reason `safety_limit` in the manifest, and `record-raw` exits with an error.

Implementation note (2026-12-11): the writer keeps the audio only up to the time of the last frame. The simulated microphone runs in real time, so with a slow pipeline it delivered about 3 times more audio than the frames covered. A replay then heard the next scenario shot without frames and gave a `not_aiming` sound event that `truth.json` does not have (1 of 2 runs of the task 1.1 test). The project owner must confirm this addition.

Alternative: end on the wall clock and accept a shorter dataset. Rejected: the end of the dataset would depend on the CPU load, and the last shot of a scenario could be missing.

### D5 The vision delay hook

The test hook `OOSST_REPLAY_VISION_DELAY_US` (docs/19 §3.2) applies to each lossless source. A record test can then make the vision thread slow without CPU load, and the result does not depend on the machine. The name stays, because the hook already exists and is not a setting.

### D6 Documentation

docs/14 principle 3: a simulated recording is not a real-time path, as a replay is not. docs/19 §3.2: the record mode, the end on the data and the safety limit. No new ADR: the rule for lossless sources exists already (docs/14 principle 3, `replay-determinism` D7); this change adds one more lossless source.

## Risks / Trade-offs

- [The live decider and the session actor run during a recording on the wall clock, so their decisions in the recorded session can differ under load] → The dataset does not store these decisions as truth. `truth.json` comes from the scenario, and a replay recomputes the decisions on the data clock.
- [A long wait in the vision worker delays the real-time path of the station] → Record mode is a test tool. `record-raw` runs no live session at the same time.
- [The microphone runs ahead of the camera when the camera waits] → Both use the scenario time. The recorder maps the frame times and the audio start to the session clock separately (A7), so the offset does not change the dataset times. The tests check the shot times against `truth.json`.
- [A wait in the tap hides a writer that is too slow] → The tap counts the waits. `record-raw` writes the count in its summary line.
