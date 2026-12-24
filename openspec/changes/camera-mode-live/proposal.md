# Proposal: camera-mode-live

## Why

A mode change did not reach a camera that runs. While a preview or a session was open, the simulated camera and the Windows adapter stored the new mode, and the Camera page showed it as active, but the camera delivered the former frame rate. On Linux, the driver refuses a new format while the camera streams, so the change failed. This was found with a browser test: the page showed 50 fps, and the camera delivered 100 fps.

## What Changes

- A mode change stops a running capture of the camera, sets the mode, and the capture starts again.
- The preview streams of all clients stay open over the change. A session opens its camera again.
- The mode that the camera already uses does not stop it. When this is a fallback mode, the selection saves it.
- During a session, a mode with another image size is refused, because the scale of the session belongs to one image size.
- The change continues when the client leaves early, so the equipment profile always gets the new mode.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-002.

## Impact

- `crates/oosst-station/src/camera/live_mode.rs` (new), the capture loop of `platform.rs`, the handler of `PUT /api/v1/devices/cameras/{id}/mode`.
- Docs: `docs/design/17` (the mode endpoint).
- Not changed: the camera mode of another equipment profile applies at the next open of the camera (FR-CAP-007).
- Not tested with a real camera: the simulated camera has the tests. The order (close the device, then set the format) is the order of a change without a preview.
