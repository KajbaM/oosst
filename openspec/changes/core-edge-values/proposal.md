## Why

A review of the core functions with edge values found two defects.

- The correlation chart can show a correlation for a metric that has the same value for each shot. The calculated mean of equal values has a rounding error, for example the mean of six times 0.1. The core took this error for a variance. Two metrics without a change then got r = 1 or r = −1 with p = 0.
- `timer.extend` accepted each positive time. A very large time made the end time of the phase overflow, so the phase ended at once.

## What Changes

- The correlation compares the values to find a list without a variance.
- All extensions of one phase together are at most 86400 s, the longest duration of a phase in a preset. A longer extension gets `invalid_args`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `metrics`: FR-MET-006, a scenario for equal values with a rounded mean.
- `modes`: FR-MOD-007, a scenario for the limit of the extensions.

## Impact

- `oosst-core`: `metrics/stats.rs`, `session/checks.rs` and `session/events.rs`. The scoring and the data formats do not change.
- `docs/design/11` §5 and `docs/design/17` §3.7.
