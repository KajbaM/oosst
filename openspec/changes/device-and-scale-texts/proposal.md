# Proposal: device-and-scale-texts

## Why

Two texts of the settings were wrong:

- The Calibration page showed "Scale not locked" for a saved camera that is not connected, although its scale lock is stored. It showed the same text when no camera was selected.
- The device card of a camera that is not connected showed the same fact two or three times.

## What Changes

- The Calibration page shows the stored scale lock of a saved camera that is not connected. Without a camera, it shows no scale state.
- The station gives one message for an absent device, and a device card shows each message one time.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-004.
- `extensibility`: FR-EXT-006.

## Impact

- `web/src/CameraSettings.tsx`, `web/src/DeviceManager.tsx`, `crates/oosst-station/src/sources.rs`.
- Tests: `web/e2e/calibrationProfiles.spec.ts`, `web/e2e/deviceManager.spec.ts`.
