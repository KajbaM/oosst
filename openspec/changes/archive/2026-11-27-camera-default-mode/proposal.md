# Proposal

## Why

A camera without a saved mode opened in MJPG 640×480 at 30 fps, a literal in the station code (A3). A camera without a 30 fps mode, for example the reference VGA module with MJPEG at 100 fps only, failed to open (`openspec/GAPS.md`, FR-CAP-002).

## What Changes

- New `camera/mode_choice.rs` chooses the start mode from the modes that the device reports, with the `camera.*` schema keys: `camera.format` (`null`: GREY > MJPEG > YUYV, then the others), the nearest size to `camera.width` × `camera.height`, and `camera.fps` (`null`: the highest rate at that size, else the nearest rate).
- The preview frame and the capture pipeline use this mode when no mode is saved. The gap is removed from `openspec/GAPS.md`.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-002.

## Impact

Station `camera/mode_choice.rs` (new), `camera/platform.rs`, `camera.rs`; `openspec/GAPS.md`.
