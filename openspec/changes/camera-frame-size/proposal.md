## Why

A review of the calibration on 2026-12-27 found cases where the station has a wrong scale or no usable scale, and does not say it:

- A scale is valid for one image size. The calibration version did not store this size. After a switch between two equipment profiles with different image sizes, the camera gave no aim and no shots.
- After a change of the image size, the readiness check was `ok` and a session started without aim. The calibration wizard waited without end and could not repair the scale.
- "Use this version again" put the scale of one camera on another camera.
- A correction of the black diameter of a custom target kept the old scale, so all positions had a wrong size.
- "Next phase" during the wizard left a wizard that took no shots.
- "Lock scale" showed the zero 0/0, and the next zero entry removed the other axis.
- The nudge pad and the Coach panel did not use the stored settings for the scope and the number of shots.

## What Changes

- The scale of a calibration version has the image size of its lock (`scale.frame_px`). The settings file takes it with the scale.
- A scale of another image size is no scale: the station refuses a camera session, and the wizard measures the scale again.
- The readiness check has the new failures `scale_missing` and `target_size`.
- The station refuses a version of another camera, and a zero entry while the wizard sets the zero.
- The next phase ends the wizard.
- "Lock scale" answers with the zero of the target. The nudge pad and the Coach panel start with the stored settings.

## Capabilities

### Modified Capabilities
- `calibration`: FR-CAL-004, FR-CAL-007, FR-CAL-010, FR-CAL-016. The rule for a version of another camera is in the open change `roll-from-hand`, which modifies FR-CAL-015.

## Impact

- Core: `CalibrationParams.scale.frame_px` (optional; an older version does not have it and keeps its behaviour), `readiness.rs`.
- Station: camera settings, calibration versions, readiness, session start and wizard.
- Web: readiness texts, nudge pad, Coach panel, calibration profiles.
- An older station cannot read a version with `frame_px` (no forward compatibility, project owner 2026-12-21).
