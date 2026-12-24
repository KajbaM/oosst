## Why

The project owner asked for an onboarding with steps that are as simple as possible (2026-12-24). A test with the real camera on a Raspberry Pi showed three obstacles in Settings → Calibration:

- The calibration wizard was at the bottom of the page, below the manual values. A new user met the manual values first.
- While the wizard ran, the page showed an empty second preview, and the manual scale lock beside the wizard.
- The banner "Calibration missing for this camera and target." was above the running wizard. Its button "Open settings" opened the page that was already open.

After the last step, the user had to find the way to the Live view.

## What Changes

- The wizard is the first section of the Calibration page. The manual tools, the manual values and the version history follow. Its first field is the target, because the scale belongs to one target.
- While the wizard runs, the page hides the second preview and the manual tools.
- The Settings view does not show the calibration banner.
- The end of the wizard has the button "Open the Live view". It closes the wizard.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-007, the place of the wizard and its end.
- `ui-general`: FR-UI-004, the views that show the calibration banner.

## Impact

- Web UI only: `CameraSettings.tsx`, `CalibrationSettings.tsx`, `CalibrationWizard.tsx` and `App.tsx`. No change of the station, the protocol or the data.
