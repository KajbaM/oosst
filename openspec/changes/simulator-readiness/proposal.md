# Readiness of a station with simulated devices

## Why

A new user can start "OOSST simulator" from the application menu. The top bar then shows "Not ready", and the checklist says "No calibration for this target. Run the calibration wizard." This is wrong: the simulated camera uses the calibration of its scenario, and a session runs correctly. The check looks only at the versions of the library, and simulator mode writes no version.

## What Changes

- The calibration item is `ok` when the simulated camera has the calibration of the scenario for the target. The item has the new field `simulated`.
- A scenario without a calibration, and a target without a scale, stay `fail`.
- The start guide of such a station shows only the demo, because no setup step is open. The demo with one click stays.

## Capabilities

### Modified Capabilities

- `profiles`: FR-PRO-003.
- `ui-general`: FR-UI-010.

## Impact

`crates/oosst-station/src/readiness_api.rs`, `web/src/readiness.ts`, `web/src/StartGuide.tsx`, `web/src/App.tsx`. A station with a real camera does not change.
