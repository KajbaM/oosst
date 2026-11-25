# Proposal

## Why

The station always wrote the stored camera controls when a camera opened, so `camera.reapply_on_open` had no effect (A10; a gap key of the settings coverage test).

## What Changes

- The open of the simulated camera and the control listing of a V4L2 camera write the stored values only when `camera.reapply_on_open` is true (the default). An equipment profile switch still writes them.
- The Detection and tracking form shows the key; the coverage test drops its gap exemption.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-007.

## Impact

`crates/oosst-station/src/camera/platform.rs`, `tests/device_recovery.rs`; web `settingFields.ts`, `i18n.ts`, `settingsCoverage.test.ts`.
