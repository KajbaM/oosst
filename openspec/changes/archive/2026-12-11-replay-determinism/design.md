# Design: replay-determinism

## Context

See proposal.md (Why). The current replay path (2026-12-03):

- `replay` starts the station with `SimDevices::from_dataset`. The simulated camera gives each recorded frame at its dataset time (`SimSensor::next_dataset_frame` sleeps until the frame is due). The dataset microphone gives each audio period at its time (`sim/microphone.rs`, `play_dataset`).
- The capture thread hands a frame to the vision thread through an `ArrayQueue` of 3 with `force_push` (`camera/platform.rs`, `push_latest`). When the vision thread is late, the oldest frame is lost, and `pipeline_drops` counts it.
- The audio service puts each sample into a ring with `force_push` (`audio.rs`, `push`). When the DSP thread is late, a sample is lost, and `dropped` counts it.
- The vision thread stores each released sample in a history ring of 512 slots, with the frame time on the session clock (`record_released`). The input loop forwards the new samples to the session actor (`forward_camera_samples`).
- The shot decider waits for an aim sample at or after `t_shot`, or for the timeout of `DecisionTiming`. It calls `DecisionTiming::due(latest_us, now_us)` with `now_us` from the wall clock (`shot_decision.rs`).
- `replay` stops when the wall clock is 2.5 s after the end of the dataset (`recording.rs`, `replay`).

Under CPU load, frames are lost between capture and vision. The gap breaks the G4 tracking window (`shot.min_tracking_before_ms` without a gap longer than `trace.gap_break_ms`), or the actor's re-arm latch, and the shot becomes `not_aiming`.

## Goals / Non-Goals

**Goals:**

- A replay gives the same decisions with a fast and with a slow pipeline, within the docs/19 §3.3 tolerances.
- A replay that still loses data fails, with the counts (A10).
- Live capture does not change. The simulated camera renders ahead on worker threads (D8, added 2026-12-03); its frames and its skip rule do not change.

**Non-Goals:**

- No virtual clock for the station. The replay keeps the real-time pacing of the dataset. When the pipeline is late, the replay takes longer than the dataset.
- No change to `oosst-core` (A1, A2). `DecisionTiming::due` already takes the time as an argument.

## Decisions

### D1: The dataset camera is a lossless source

The `FrameSource` of the dataset camera reports that it is lossless. For a lossless source, the capture loop waits until the hand-off queue has space, in steps of 1 ms, while the camera runs. For every other source, the capture loop keeps `force_push`.

- The wait is in the capture thread of the simulated camera, which reads a file. No driver queue fills (A4 is about the real-time path).
- The dataset camera gives each frame its dataset time as the arrival time, also when it waited. Otherwise a lag of more than 1 s makes `frame_time` use the late arrival time instead of the driver stamp.
- Alternative: a larger queue. Rejected: it moves the limit, and a longer stall still drops frames.
- Alternative: a separate replay pipeline that calls the core directly. Rejected: FR-DATA-009 requires the live pipeline, and the golden gate must test the station.

### D2: The dataset microphone waits for space in the sample ring

Before it gives a period to the audio service, the dataset microphone waits until the sample ring has space for the whole period. The audio service gives the free space as a number. The real audio callback does not change, and it never waits (A4).

### D3: The decision timeout runs on the data clock in a replay

In a replay, the decider passes `now_us` = the session time of the newest processed frame, not the wall clock. So a decision is forced by the timeout only when frames after the timeout were processed and none of them was at or after `t_shot`. When the dataset camera has given its last frame and the vision thread has processed it, the decider uses the wall clock again, so a candidate after the last frame still gets a decision.

- One rule gives the data clock: `Playback::clock_us` (`sim/dataset.rs`). Before the arm and after the last frame, it is the wall clock. Before the first frame, it is the playback base. Else it is the newest processed frame time, and never after the wall clock.
- The same data clock is used by two other timeouts that the implementation found (2026-12-03):
  - the session actor clock (`refresh_clock`). It runs the episode stall check (`trace_gap_us`), the post-shot end and the trace gate. The actor uses the newest camera sample that reached it.
  - the stall check of the input loop (`forward_and_watch`, `trace.gap_break_ms`).
  Without them, a lag longer than the trace gap ends an episode or reports a tracking loss, and the re-arm rule can then reject a shot.
- The decider decides only on camera samples that the input loop has forwarded to the session actor (`shot_decision::Forwarded`), not on the camera history. Before, a sample could reach the history between the forward and the decider poll of one input tick. The decider then sent the shot before the actor had the samples of the re-arm (aim out of the target and back), and the actor rejected the shot as `not_aiming`. The load runs of task 3.1 showed this with sparse recordings (2 of 8 runs, 0 dropped data). The forward and the poll are in the same tick, so live decisions are at most one tick later than before only when a frame arrives inside that tick. The data clock of the decider and the stall check use the newest forwarded sample too.

- Alternative: no timeout in a replay. Rejected: a gap in the recorded frames (a real recording can have one) would then never give a decision.

### D4: The end of a replay follows the data

`replay` waits until the vision thread has processed the last frame of the dataset, the dataset microphone has given the audio up to 2.5 s after the last frame time (the follow-through and the envelope windows, as before), the DSP worker has handled all captured samples, and the shot decider holds no candidate and no envelope window. Two checks 100 ms apart must agree, so the input loop has forwarded the last frame. The wall clock limit stays only as a safety limit: 10 × the dataset duration plus 30 s, then `replay` fails with a timeout message and the counts.

### D5: Counts and exit status

At the end, `replay` reads:

- `pipeline_drops` of the camera,
- the dropped samples and dropped periods of the audio service,
- the samples that the input loop did not forward because the history ring had overwritten them (a cursor jump),
- the decisions forced by the timeout (`DecisionTrigger::Timeout`).

It writes one line with the counts to the console. It exits with an error when one of the first three counts is not 0. Timeout decisions are only reported, because a real recording can have a gap.

### D6: Test hook for a slow pipeline

`OOSST_REPLAY_VISION_DELAY_US` adds a sleep after each frame in the vision thread, only when the source is lossless (D1). The station reads it once when `replay` starts. It is not a setting: it is not in the settings schema and not in the UI, so A3 and A11 do not apply. docs/19 §3.2 documents it.

- Alternative: a CPU load thread in the test. Rejected: the result would depend on the machine, which is the defect that this change removes.

### D7: Documentation

- docs/14, rule A4: "A replay of a recorded dataset is not a real-time path. Its sources wait for the pipeline (FR-DATA-009)."
- docs/19 §3.2: the replay is lossless, its decision timeout runs on the data clock, the counts and the exit status, and the test hook.

### D8: The simulated camera renders ahead (added 2026-12-03)

The project owner chose option 2 of the task notes ("CI run of pull request 26"). One thread needs about 6.7 ms to render and encode a 640×480 frame (render 4.0 ms mean, p95 10.9 ms; JPEG 2.7 ms), so the sensor thread skipped 42 % of the frames at 250 fps, and on a busy CI runner it skipped frames at 100 fps.

- `RenderAhead` (`sim/render_ahead.rs`) has 2 to 4 worker threads (half of `available_parallelism`, at least 2, at most 4). The workers render and encode the frames of the next indices into an ordered buffer: 2 × workers + 2 frames ahead of the sensor.
- The sensor thread keeps its clock and its rules: it waits until the frame is due, skips to the current frame when it is more than `LATE_FRAMES` late, applies the faults, the drop draw and the jitter, and then takes the bytes of its index from the buffer. It waits for the bytes when a worker still renders them.
- A frame is a pure function of the trajectory, the frame time and the index (A15), so a rendered-ahead frame has the same bytes as before. The buffer belongs to one trajectory version (`SimDevices::script_changes`) and one index step. A new script origin, a new step (auto-exposure priority) or a skip clears the buffer, and a result for a cleared index is discarded.
- Faults stay in the sensor thread, at the frame time, so a disconnect window does not change.
- The workers stop and join when the camera closes.
- Alternative: one render thread with a deeper queue. Rejected: it does not reach 250 fps (6.7 ms for each 4 ms period).
- Alternative: a lossless simulator for `record-raw` only (option 1). Rejected by the owner: it fixes only the record step.

## Risks / Trade-offs

- [A replay on a slow machine takes longer than the dataset] → Accepted. The 15 s test dataset with a 30 ms vision delay at 100 fps takes about 45 s. The test runs the delayed replay once.
- [Other wall-clock logic in the actor gives other results when the replay is late, for example the `sound` message wait for its envelope (`ENVELOPE_WAIT_US`)] → The test with the vision delay (D6) shows each such case. A case that changes a shot or a sound decision is fixed in this change. A case that changes only a message time is listed in the task notes.
- [The input loop is more than 512 frames late] → The cursor jump count (D5) makes the replay fail; it does not change a result silently.
- [`record-raw` changes] → No. `record-raw` uses its own bounded taps with drop-oldest and marks the dataset `complete: false` when a tap drops (FR-DATA-009, unchanged).
