# Check of recorded camera images

## Why

A user can record the camera images when the station does not find the target (FR-DATA-011). `replay` does not explain a miss: it writes only shots and sound decisions, it uses the default settings, and it assumes a scale when the recording has no calibration.

## What Changes

- New command `oosst-station check-images <dir> [--out <dir>]`. It runs the detection of the station on each frame, with the settings and the scale of the recording. It tells how many frames have the target, and when and why the others do not.

No setting, no default and no data format changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: new requirement FR-DATA-012.

## Impact

`crates/oosst-station/src/camera/check_images.rs` (new), `cli.rs`, `main.rs`, `locations.rs`, docs/19 §3.2.
