## Why

Settings → Calibration selects the air pistol target each time that the Settings view opens. A shooter with another target must select the target again after each change of the view, and can calibrate the wrong target. Two more places have the same defect:

- "Calibrate" in the New session dialog opens the calibration of the air pistol, not of the target of the dialog.
- After a start of the station, the readiness check tests the air pistol, not the target that the user shoots at.

## What Changes

- The Settings view starts with the target in use: the target of the current or last session. After a start of the station, it is the target of the last session of this browser (FR-SES-012).
- "Calibrate" in the New session dialog opens the calibration of the target of the dialog.
- A target that the user selects in the Settings stays until the next session.
- The readiness check uses the target in use.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `settings`: the target of the calibration settings (FR-SET-014, new requirement).

## Impact

- Web: `App.tsx`, `CameraSettings.tsx`. No change of the station.
