# Proposal: capture-gaps

## Why

`openspec/GAPS.md` lists behaviour of the capture requirements that no test checks. The work on the tests also found one defect: on Linux and with the simulated camera, the station did not report a stored control value that the camera does not keep after a re-apply. On Windows it did (docs/16 §4.7, docs/21 Q-CAP-6, A10).

## What Changes

- A re-applied control value that the camera reads back differently is an error of that control on each platform. The Camera page shows it.
- Tests for the counters `driver_gaps` and `pipeline_drops` with a scripted frame source, the exposure read rate, the MJPEG decode time, the control debounce, the amber mismatch mark, the retry interval, the residual of the audio clock and the colours of the footer rates.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-003, FR-CAP-004, FR-CAP-006, FR-CAP-007, FR-CAP-008, FR-CAP-010, FR-CAP-012.

## Impact

- Code: `camera/controls.rs` (one check for each platform), `camera/devices.rs`, `camera/v4l2.rs`, `camera/media_foundation/ks.rs`. The exposure poller takes its read function and its interval as arguments, for the test.
- Test code: `camera/capture_tests.rs`; `CameraSettingsStore` can give a test source to the pipeline (only in test builds).
- Documents: `openspec/GAPS.md`.
