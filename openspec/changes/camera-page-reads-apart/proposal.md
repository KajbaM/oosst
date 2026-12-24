# Proposal: camera-page-reads-apart

## Why

The Camera and Calibration pages waited for the slowest answer. A test with a simulated camera that needs 3 s for each answer shows this:

- The target list and the stored scale stayed empty until the camera list arrived.
- The page read the stored settings together with the camera modes, but showed them only after the modes. A scale lock in that time went from the page.
- The camera field said that no camera exists while the list loaded.
- An empty version list showed "1. No calibration versions yet.", with a number.

## What Changes

- Each answer shows when it arrives.
- The camera field shows "Loading cameras..." during the read.
- The text of an empty version list has no number.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-001.
- `calibration`: FR-CAL-004.

## Impact

- `web/src/CameraSettings.tsx`, `CalibrationSettings.tsx`, `i18n.ts`, `styles.css`. No change of the API.
