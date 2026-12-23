# Proposal: short-outside-hold

## Why

The decision of a shot comes 60 to 110 ms after the shot. With `trace.outside_hold_ms` near its minimum of 100 ms, a target loss right after the shot ended the trace before the decision. The station then rejected the shot with `not_aiming`. The default of 1500 ms did not have this problem.

## What Changes

- A trace without a shot ends only after a loss of 300 ms or more. The hold after a shot is still the value of `trace.outside_hold_ms`.

## Capabilities

### Modified Capabilities

- `tracking`: FR-TRK-002.

## Impact

- `oosst-core`: `trace.rs`. The live view uses the same code by WASM.
- docs/08 §7, appendix A, `openspec/GAPS.md` (one item removed).
