## Why

A walk through the first setup on 2026-12-25 showed a gap after the step "Scale lock". The camera has its scale then, and the station can measure shots. But the wizard shows four more steps, the text "Calibration version stored (wizard)" and a red button "Stop wizard". A new user cannot see that these steps are optional, and the red button looks as if the calibration gets lost.

## What Changes

- After the scale lock, the wizard with all steps says that the station is ready to measure shots, and that the next steps are optional.
- From this point, the wizard has the button "Open the Live view", and "Stop wizard" becomes "Close wizard".
- One step alone, and a wizard that stores no calibration, do not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-007, a new scenario for the wizard after the scale lock.

## Impact

- `web/`: `CalibrationWizard.tsx`, `CalibrationWizard.css`, `wizardAccept.ts`, `i18n.ts`. No change of the station or the protocol.
- `docs/user/setup/calibration.md` and `docs/design/13-ui-ux-specification.md` §7.5.
