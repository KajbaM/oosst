# Proposal: damaged-frames

## Why

A USB camera can lose packets. The kernel then marks the frame as damaged, or the JPEG data ends early. The station did not read the mark. The JPEG decoder filled the missing rows with grey and gave no error. The tracker then measured a wrong disc in a frame that counted as good.

## What Changes

- The station refuses a frame that the driver marks as damaged (V4L2 and Media Foundation).
- The station refuses an MJPEG frame whose image data ends before the last row.
- The single frame of the setup view and of the scale lock has the same check.
- Both frames count as decode errors, so the diagnostics and the dropped frames of the `perf` channel show them.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-004.

## Impact

- `crates/oosst-station/src/camera/source.rs`: `RawFrame.damaged`.
- `crates/oosst-station/src/camera/v4l2.rs`, `media_foundation/capture.rs`, `luma.rs`, `platform.rs`.
- `docs/design/08` §2. No change to the protocol or the database.
