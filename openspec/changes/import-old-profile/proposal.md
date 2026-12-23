# Proposal: import-old-profile

## Why

The import of a settings file failed when one of its equipment profiles had a settings key of an older station. The station that made the file keeps such keys in its rows, so it refused its own export. A second import of a file added a profile with a new name again, and a long profile name with the suffix was over the limit.

## What Changes

- The import converts the former settings keys of each profile (gates, delays, px values, retired keys), as it does for the settings layer.
- A profile that an earlier import renamed counts as stored. A further different profile gets `(imported 2)`.
- A long name becomes shorter, so the suffix fits in the 80 characters.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-011.

## Impact

- `oosst-station`: `settings_transfer.rs`.
- `docs/design/17` §4.2.
