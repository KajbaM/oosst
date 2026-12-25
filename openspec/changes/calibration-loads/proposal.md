## Why

Some parts of the Settings view used a value of the station before it arrived, or after it was old. The orientation fields took input before the stored orientation arrived. One change sends all four values, so a fast change replaced the stored values with defaults. An old poll of the calibration wizard replaced the answer of a newer command.

## What Changes

- The calibration, wizard, target swap, zero, detection, tracking and sound parts read with `useLoad` (change `view-loads`).
- The orientation fields and the roll field take input only after the stored values arrive. They stay closed when the read fails.
- The page reads the list of the calibration profiles one time, not two or three times.
- The detection warnings compare only counters of the same camera.
- An error of a poll shows until the next good answer. It does not disappear at the start of each poll, and it does not stay after a good answer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-002 has one more scenario.

## Impact

- `web/src`: `CalibrationSettings.tsx`, `CalibrationProfiles.tsx`, `CalibrationWizard.tsx`, `TargetSwapDialog.tsx`, `WizardStationSteps.tsx`, `NudgePad.tsx`, `CameraPreview.tsx`, `DetectionSettings.tsx`, `TrackingSettings.tsx`, `AudioSettings.tsx`. No change of the API.
