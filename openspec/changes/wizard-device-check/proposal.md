# Proposal: wizard-device-check

## Why

docs/13 §7.5 defines eight steps for the calibration wizard and a summary at its end. The build had six steps and no summary. A user could calibrate with a camera that delivers half its frame rate, or under flickering light, and the wizard did not say so before the end.

## What Changes

- New first step "Device and mode check": the frame rate and the flicker must pass. Automatic exposure and a dynamic frame rate give advice.
- New optional last step "Teach your shots" with the teach buttons of the microphone page.
- At the end, the wizard shows a summary: each calibration value that changed, before and after.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-007.

## Impact

- Core: `wizard/device.rs`, two new steps in `wizard/mod.rs`. The view has `device_check`, `taught` and `base`.
- Station: `wizard_device.rs` measures the camera; `wizard_api.rs` gives the values to the wizard. The API values `device_check` and `teach_shots` are new; the other values do not change.
- Web: `WizardStationSteps.tsx`, `WizardCheck.tsx`, `CalibrationDiffTable.tsx`.
- Documents: docs/10 §6, docs/13 §7.5, docs/17 §4.3, the user guide, `openspec/GAPS.md`.
