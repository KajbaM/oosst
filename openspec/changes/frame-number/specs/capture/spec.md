## MODIFIED Requirements

### Requirement: FR-CAP-003 Mid-exposure frame timestamps and drop detection
The station SHALL time each frame at mid-exposure on the session clock from the driver timestamp and the exposure time. It SHALL use the arrival time without a usable driver timestamp, and the uncorrected driver time without the exposure time, and SHALL flag and count both. It SHALL count sequence gaps as drops, repair non-monotonic times, and never block the driver queue.

Priority: M (Must) · Milestone: M6 · Ref: 08 §1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the tracker gets frames with the times and sequence numbers (0, 0), (10 000, 1), (5 000, 2), (20 000, 5), (40 000, 5) and (50 000, 6) µs (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** the sample times are 0, 10 000, 20 000, 30 000, 40 000 and 50 000 µs, the third and fourth samples have the flag `TS_REPAIRED`, and the counters are 2 repaired times, 2 dropped frames and 1 sequence anomaly

#### Scenario: Frame time is the mid-exposure driver time
- **WHEN** a camera buffer carries a driver timestamp with an end-of-exposure source flag and the exposure time is 2 ms
- **THEN** the frame time on the session clock is the driver timestamp minus 1 ms

#### Scenario: Missing driver timestamp is visible
- **WHEN** a camera buffer has no usable driver timestamp
- **THEN** the station uses the arrival time, sets a timestamp-fallback flag on the frame and counts the fallback in diagnostics

#### Scenario: Timestamp sources and limits
- **WHEN** the station times buffers that arrive at 104 000 µs (`crates/oosst-station/src/camera/frame_time.rs`)
- **THEN** an end stamp at 100 000 µs with 2 ms exposure gives 99 000 µs, a start stamp gives 101 000 µs, a mid-exposure stamp gives 100 000 µs, a start stamp with 20 ms exposure gives 104 000 µs, an unknown or zero exposure gives 100 000 µs with the flag, a stamp absent, unmapped, older than 1 s, later than the arrival or zero gives 104 000 µs, and the counters `timestamp_fallbacks` and `exposure_unknown` are 1 each

#### Scenario: V4L2 timestamp flags
- **WHEN** the station reads the V4L2 buffer flags (`crates/oosst-station/src/camera/frame_time.rs`)
- **THEN** a monotonic stamp with the start-of-exposure source is a start stamp, a monotonic stamp without a source flag is an end stamp, and an unknown clock, a copied stamp, a zero stamp or an unknown source gives no driver stamp

#### Scenario: Full queue drops the oldest frame
- **WHEN** the capture thread pushes 100 frames into a queue of 3 that nobody reads (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** each push after the third reports a drop without a wait, and the queue holds the frames 97, 98 and 99

#### Scenario: Frame arrival latency
- **WHEN** frames with a driver timestamp arrive 4 ms and 5 ms after their frame time, and a frame without a driver timestamp arrives (`crates/oosst-station/src/camera/frame_time.rs`, `crates/oosst-station/src/perf.rs`)
- **THEN** the arrival histogram counts the two timed frames in the 0.5 ms bins 8 and 10 and not the third, and the `perf` channel sends `lat_arrival_ms` with p50 and p95 over the last 5 s

#### Scenario: Burst of the driver and a full queue
- **WHEN** the driver delivers all its buffers at once and then the next frame, before the vision thread takes a frame, for each `camera.buffer_count` from 2 to 8 (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the queue between the capture and the vision thread holds `camera.buffer_count` + 2 frames and drops no frame, and a full queue drops and counts the oldest frame

#### Scenario: Gaps of the driver
- **WHEN** a source gives frames with the sequence numbers 7, 8, 10, 11, 15, 15, 2 and 3, and another source gives 4294967294, 4294967295, 0, 1 and 3 (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** `driver_gaps` is 4 for the first source and 1 for the second, because a repeated number, a step back and the wrap of the counter are no gaps

#### Scenario: A vision thread that is too slow
- **WHEN** a source gives 400 frames of 1280×960 without a pause (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the capture thread reads all 400 frames, `pipeline_drops` is above 0, and the processed frames plus `pipeline_drops` are 400

#### Scenario: Exposure read rate
- **WHEN** a V4L2 camera runs (`crates/oosst-station/src/camera/v4l2.rs`)
- **THEN** a separate thread reads the exposure time at most one time per second, a frame gets the last value without a wait, and a failed read gives an unknown exposure

#### Scenario: Frame numbers of the station
- **WHEN** a source gives frames with the driver numbers 500, 501, 501, 0, 1, 2 and 3 (`crates/oosst-station/src/camera/capture_tests.rs`), and a new capture run starts with numbers near the last number of the former run (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the history has 7 samples with the numbers 500 to 506, `driver_gaps` is 0, `driver_sequence_anomalies` is 2, and the reader gets each sample of the new run once
