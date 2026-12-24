# Proposal: scale-lock-needs-disc

## Why

"Lock scale" on the Camera page measures the scale from one frame. It also accepted a disc that the detector was not sure about, and showed only a warning. In a test with the simulated camera beside the target, a spot of 5.9 px with the confidence 0.00 replaced the good scale 1.7 px/mm with 0.198 px/mm. After that, the tracker rejects the correct disc, because its radius does not agree with the scale. The user then sees no trace.

## What Changes

- "Lock scale" refuses a disc whose confidence is below the tracking gate (`gate.min_confidence`). The stored scale does not change.
- The message gives the confidence, the limit and what to do next.
- A small disc with a good confidence locks as before, with its warning.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-004.

## Impact

- `crates/oosst-station/src/camera/platform.rs`. No change of the API or of the wizard: its step already uses valid detections only.
