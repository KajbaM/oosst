# Proposal: refused-camera-choice

## Why

The Camera page kept a choice that the station refused. The page then showed another camera than the station used, and a later change went to the wrong camera. The Calibration page could also show the orientation of the former target: a late answer replaced the values of the new target.

## What Changes

- After a refusal, the page shows the camera and the capture mode that the station uses.
- The Calibration page ignores an answer for a former target.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-001.

## Impact

- `web`: `CameraSettings.tsx`, `CalibrationSettings.tsx`.
