## Why

A session with a target swap has a calibration profile for each target face. A review on 2026-12-25 found two defects of these sessions.

1. A restore of an earlier calibration version in History used the version of the first face also for the shots on the second face. These shots moved to a wrong place.
2. A library has one calibration profile for each equipment and target. When the library already had its own profile for a target of a session file, the import left out the calibration versions and events of that target. A later recompute then used the version of the other face, or no version.

## What Changes

- A restore changes only the samples and the shots whose version is of the same calibration profile as the restored version. A scope without such a sample is refused with 400 `invalid_args`.
- An import adds the calibration versions of the file to the profile that the library has for the same equipment and target. The current calibration of the library does not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-014, one scenario. This delta contains the delta of the open change `held-session-reload`.
- `data-storage`: FR-DATA-005, one scenario. This delta contains the delta of the open change `held-session-reload`.

## Impact

- `crates/oosst-station/src/history/` (`recalibration.rs`, `archive.rs`). No change of the API or of the database schema.
