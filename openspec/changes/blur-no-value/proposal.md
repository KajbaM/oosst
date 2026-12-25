## Why

Some cameras do not report their exposure time. The image-quality step of the calibration wizard then showed "Motion blur at 50 mm/s: -- mm … Fail" and the advice "Set the exposure time to 2 ms or less". The station did not measure a bad value, and the user cannot follow the advice, because such a camera has no exposure control. A new user saw this on 2026-12-25 in a walk through the first setup.

## What Changes

- The blur check of a camera without a known exposure time shows "No value" and not "Fail".
- The advice says that the camera does not report its exposure time, and that much light helps.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-003, the wizard step with an unknown exposure time.

## Impact

- `web/`: `CalibrationWizard.tsx`, `i18n.ts`. No change of the station or the protocol.
