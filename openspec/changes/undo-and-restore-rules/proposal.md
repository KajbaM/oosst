## Why

A review on 2026-12-25 found two defects of the shot edits.

1. Undo deleted the last shot also when the user had excluded this shot. The button says "Delete the last valid shot", and the exclusion was lost after a restore.
2. A restore into a full match gave 61 counted match shots without a mark. A late shot into the same full match gets the `out_of_window` flag.

## What Changes

- Undo deletes the last shot that is not deleted and not excluded.
- In a phase without windows, the shots above the shot quota are extra shots with the `out_of_window` flag, in time order. This is the rule that a window already has. With the policy `reject`, the engine refuses the restore.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sessions`: FR-SES-006, one scenario.
- `modes`: FR-MOD-009, one sentence and one scenario.

## Impact

- `crates/oosst-core/src/session/shots.rs`. No change of the API, the database or the settings. A stored session keeps its flags.
