## Why

A review of the core functions with edge values found three defects.

- The correlation chart can show a correlation for a metric that has the same value for each shot. The calculated mean of equal values has a rounding error, for example the mean of six times 0.1. The core took this error for a variance. Two metrics without a change then got r = 1 or r = −1 with p = 0.
- `timer.extend` accepted each positive time. A very large time made the end time of the phase overflow, so the phase ended at once.
- A last-shot correction could store a zero outside the range of the setting `calibration.zero_mm`. Then the station refused each manual change of the zero.

## What Changes

- The correlation compares the values to find a list without a variance.
- All extensions of one phase together are at most 86400 s, the longest duration of a phase in a preset. A longer extension gets `invalid_args`.
- One function tests each new zero: the last-shot correction, the group zero and the manual change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-011, a scenario for a zero outside the range.
- `metrics`: FR-MET-006, a scenario for equal values with a rounded mean.
- `modes`: FR-MOD-007, a scenario for the limit of the extensions.

## Impact

- `oosst-core`: `correction.rs`, `metrics/stats.rs`, `session/checks.rs` and `session/events.rs`. The scoring and the data formats do not change.
- `docs/design/10` §6.6, `docs/design/11` §5 and `docs/design/17` §3.7.
