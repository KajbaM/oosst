# Proposal: av-offset-everywhere

## Why

The shot decision used the A/V offset of the calibration version of the session target. With a real camera, each target gets a version at the start of the station. Thus the value in Settings → Sound had no effect. An accepted tap test applied to one target only: after a change of the target, the shots used the old offset. Settings did not show the result of the tap test, but the user documentation says that it does.

## What Changes

- All targets of the equipment profile and the selected camera have the same A/V offset.
- A write of the setting `av_offset_us`, an accepted tap test and a restored version give their offset to each target and to the setting.
- At the start, and after a change of the camera or the equipment profile, the station makes the versions and the setting agree. A tap test that an older station stored for one target goes to the other targets.

## Capabilities

### Modified Capabilities

- `shot-detection`: FR-SHOT-007.

## Impact

- `crates/oosst-station/src/calibration_sync.rs`, `equipment_api.rs`, `wizard_api.rs` and `calibration_api.rs`.
- Settings with an offset that had no effect until now get an effect, when no target has a measured offset.
- No change of a stored session: each shot keeps the offset that it used.
