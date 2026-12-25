## Why

The interval of a shot is the time from the latest counted shot before it (docs/11 §2, Q-MET-5). A review on 2026-12-25 found two edits after which the Live view and the stored metrics kept the old interval until a recompute.

1. A shot changed to the kind `calibration`, which does not count, or back.
2. A deleted shot came back after the shot before it was also deleted.

## What Changes

- The station computes the interval of the next shot again after a change of the kind, and the interval of the edited shot itself when it counts.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `metrics`: FR-MET-002, one scenario.

## Impact

- `crates/oosst-station/src/session_actor/lifecycle.rs`. No change of the API, the database or the settings.
