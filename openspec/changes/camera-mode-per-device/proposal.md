# Proposal: camera-mode-per-device

## Why

The current equipment profile holds one camera mode and one set of control values. When the user selected another camera, the profile kept the mode and the controls of the former camera. A mode that the new camera does not have made each open fail with "Invalid argument (os error 22)". A mode or control change on a camera that is not in the profile also overwrote the values of the profile camera.

The e2e test `FR-CAP-005 opens dynamic camera settings` found this on a computer with two cameras (a colour and an infrared camera).

## What Changes

- The selection of another camera brings the last mode and control values of that camera into the profile (FR-PRO-002).
- A change on a camera that is not in the profile does not change the profile (FR-PRO-002).
- A camera opens in the saved mode only when it has this mode. Else it opens in its own last mode or in the start mode, and the station log has a warning (FR-CAP-002, A10).
- On Linux, the error for an unknown pixel format names the format.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-002 has a scenario for a saved mode that the camera does not have.
- `profiles`: FR-PRO-002 has a scenario for the selection of another camera.

## Impact

- `crates/oosst-station/src/camera.rs`, `camera/mode_choice.rs`, `camera/platform.rs`, `camera/v4l2.rs`, `camera/media_foundation/mod.rs`
- The API and the stored formats do not change.
