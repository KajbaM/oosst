# Clear order of the calibration page

## Why

On the page Calibration, "Find target", "Lock scale" and the zero came directly below the wizard, without a heading. The heading "Manual calibration" came after them. A new user could not see that the wizard already does these steps. The empty History told the user to select a session, but there was none.

## What Changes

- "Scale and zero by hand" has its own heading and tells that the wizard measures these values.
- "Manual calibration" is now "Orientation by hand".
- The empty History tells what it will show.

No control changes, so no requirement changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

`web/src/CameraSettings.tsx`, `web/src/HistoryView.tsx`, `web/src/i18n.ts`, docs/13 §7.5, the user page of the calibration.
