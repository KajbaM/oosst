# Proposal: frame-number

## Why

The history of the camera samples used the sequence number of the driver. A driver can repeat a number, or start again at 0 without an error of the stream. The station then wrote the new samples over old ones, or it did not forward the samples until the number was above the last one. These samples were lost without a counter.

A new start of the capture, or another camera, could have a first number near the last number of the former capture. The station then did not forward the first samples of the new capture.

## What Changes

- The station gives each frame a number that always increases in a capture run. The driver number only shows the missing frames.
- A driver number that does not increase counts in the new performance counter `driver_sequence_anomalies`.
- The input loop compares the capture run and the frame number, so it starts again at each new capture and at another camera.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-003.

## Impact

- `crates/oosst-station/src/camera/platform.rs`: `FrameNumbers`.
- `crates/oosst-station/src/camera.rs`: `LivePosition`, `live_aims_since`.
- `crates/oosst-station/src/main.rs`: `CameraCursor`.
- The camera performance document has one more counter. No change to the database.
