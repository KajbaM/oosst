## Why

A change of a camera control value, of the mode or of the selected camera went into the current equipment profile in memory first, and then into the settings file. When the save failed, for example on a full disk, the client got an error. But the station used the refused value at the next open of the camera, until its next start.

## What Changes

- The station changes the profile in memory only after the settings file has the change.
- The two steps are one step for the other writers, so two changes at the same time cannot leave different values in the file and in the profile.

The selection of an equipment profile does not change: the profile is current also when the save of its id fails (`equipment_api.rs`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-007, a save that fails.

## Impact

- `oosst-station`: `camera.rs`.
