## Why

Each read of the camera controls wrote all stored values to a real camera first. The Camera page reads the controls, and the device list `GET /api/v1/devices/sources` reads them for each client every few seconds, also for a client with the role `viewer`. During a session, these writes can disturb the exposure of the running capture, and they are USB requests without a use.

## What Changes

- During a capture, a read of the controls does not write to the camera. The capture applied the stored values at its open.
- The device list never writes to the camera.
- Without a capture, `GET /api/v1/devices/cameras/{id}/controls` still applies the stored values first, because the camera can lose them while no program uses it. The calibration wizard needs the real exposure mode.
- The station keeps the errors of the last re-apply, so a read without a write shows them. A new value of a control removes its error.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-007, the reads of the control list.

## Impact

- `oosst-station`: `camera.rs`, `camera/devices.rs`, `camera/v4l2.rs`, `camera/media_foundation/mod.rs`, `sources.rs`.
- `docs/design/17-api-and-protocol.md` §4.1.
