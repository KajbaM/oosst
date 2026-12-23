# Proposal: camera-change-scale

## Why

A calibration version belongs to an equipment profile and a target. Its scale, its roll and its A/V offset belong to the camera that measured them, but the version did not name this camera. The selection of another camera kept the version of the former camera. Thus the aim points and the radius gate used wrong values until the next start of the station.

A change of the equipment profile had a related defect. The settings file kept the zero and the scale of the former profile. The import of the next start then put these values into the new profile.

## What Changes

- Each new calibration version names its camera (`camera_id`).
- After the selection of another camera, the newest version of that camera becomes the current one. Without such a version, the calibration of that camera in the settings file gives the scale and the zero, and the settings give the other values.
- After a change of the equipment profile, the station writes the values of its versions to the settings file, so the import of the next start adds no version.
- A version of an older station gets the selected camera once, at the start or at the change of the equipment profile.
- The readiness list reports a missing calibration when the profile has only versions of other cameras.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-015.

## Impact

- `crates/oosst-core/src/geometry/params.rs`: `CalibrationParams.camera_id`. A version without the key stays valid. A station before this change does not read a new version.
- `crates/oosst-station/src/calibration_sync.rs`: `load`, `load_equipment`, `import`.
- `crates/oosst-station/src/main.rs`, `equipment_api.rs`, `readiness_api.rs`.
- `docs/design/10-coordinates-and-calibration.md` §8, `docs/design/16-data-model-and-storage.md` §4.7a.
