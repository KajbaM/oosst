# Proposal: calibration-restore

## Why

The user guide says that a user can return to an earlier calibration version. The station had no route and the page had no button for it, so a user had to calibrate again after a bad correction. docs/17 §4.10 also listed three planned routes for calibration profiles.

## What Changes

- Each earlier version in the version history has the button "Use this version again".
- `PATCH /api/v1/calibration-profiles/{id}` `{restore_version_id}` stores the values of the version as a new `manual` version. Versions stay immutable.
- The planned routes to create and to delete a calibration profile are removed from docs/17. The station creates a profile when it needs it, and a profile with a version must stay. No client used or needed these routes.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-015.

## Impact

- Station: `calibration_api.rs`, one route with the class `coach`, as the manual change of the orientation.
- Web: `CalibrationProfiles.tsx`.
- Documents: docs/10 §8, docs/17 §4.3 and §4.10, the user guide, `openspec/GAPS.md`. The restore test also covers versions with another reference pixel and lens (FR-CAL-015).
