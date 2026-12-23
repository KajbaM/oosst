# Proposal: camera-mode-fallback

## Why

A camera can lose its saved mode for a time. For example, a USB 3 camera at a USB 2 port has only slower modes. The station then opened another mode and stored it in place of the saved mode. The camera kept the slower mode also when the user connected it to the first port again. The calibration of the saved image size then gave no aim points, and only the log told the reason.

## What Changes

- The station keeps the saved mode when it opens the camera in another mode.
- The mode of an equipment profile without a camera also stays.
- The station forgets the fallback mode when the camera is unplugged or the user selects another profile.
- The readiness list shows the saved mode, the mode in use and the next step.
- The Camera setup page shows the mode in use.
- A mode that the user selects replaces the saved mode, as before. A camera without a saved mode saves the mode of its first start, as before.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-002.

## Impact

- `crates/oosst-station/src/camera.rs`: `note_open_mode`, `fallback_mode`.
- `crates/oosst-station/src/camera/v4l2.rs`, `media_foundation/mod.rs`: the open does not save the mode.
- `GET /api/v1/readiness` has `camera.mode_fallback`, and `GET /api/v1/devices/cameras/{id}/modes` has `fallback_mode`.
- `web/src/readiness.ts`, `web/src/CameraSettings.tsx`.
