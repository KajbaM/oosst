# Proposal: camera-page-values

## Why

The Camera page wrote settings that the user did not change. When the saved camera was unplugged, the page selected another connected camera and stored it. After the reconnect, the station used the wrong camera, without the calibration of the user. After the calibration wizard or the restore of a version, the page kept the former zero in its fields. The next loss of the focus of a zero field could then write the former zero back.

## What Changes

- The saved camera stays selected while it is not connected, and the page shows "not connected". The page selects a camera itself only when no camera is saved.
- The page reads the zero again after the wizard stored a version and after the restore of a version.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-001.
- `calibration`: FR-CAL-015.

## Impact

- `web`: `CameraSettings.tsx`, `CalibrationSettings.tsx`.
