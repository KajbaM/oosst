# Proposal: profile-zero

## Why

After a change to an equipment profile without a calibration, the live aim points used the zero of the former profile. The next start then stored this zero as a version of the new profile. A zero belongs to one gun with its mount.

## What Changes

- At a change of the equipment profile, the station sets the zero of each camera calibration that has no version of the new profile to 0. The scale stays, because it belongs to the camera and the distance.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-015.

## Impact

- `oosst-station`: `calibration_sync.rs` (`load_equipment`), `camera/aim.rs` (`clear_former_zeros`).
- `docs/design/10` §8.
