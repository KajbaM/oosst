## ADDED Requirements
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
