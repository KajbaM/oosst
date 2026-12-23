# Proposal: capture-end

## Why

A panic of a thread of the camera pipeline left the capture without an end mark. The station then saw a running capture and did not open the camera again until its next start. A panic of the capture thread also left the other threads in an endless loop.

The tracker holds the last sample until the next frame. At the end of a capture no frame comes, so the station did not store the sample of the last frame.

## What Changes

- A panic of a pipeline thread ends the capture. The camera counts as lost with the reason "The camera pipeline stopped after an internal error", and a session opens it again.
- The frames that the fault loses count as pipeline drops (A10).
- At the end of a capture, the station classifies the held sample without the look-ahead.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-008.
- `detection`: FR-DET-009.

## Impact

- `crates/oosst-station/src/camera/platform.rs`: `caught_scope`, `EndOnDrop`, `FaultOnPanic`.
- No change to the protocol or the database.
