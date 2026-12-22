# Proposal: replay-no-wrong-trace

## Why

A promoted shot of a session before 2026-11-17 showed the trace of the previous shot. The station of that time did not store the samples while it held the trace after a shot, so the samples of the promoted shot do not exist. A check on a copy of a real library found 6 valid shots of one session with a trace that ends 25 s to 131 s before the shot. The metrics of these shots used the same wrong trace.

## What Changes

- A stored trace that ends more than 1 s before its shot is not the trace of the shot. The replay then has no trace, and the History view shows "No recorded trace is available for this shot."
- The metrics of such a shot have no values from the trace. The stored values change at the next recompute (A9).
- The trace lengths `l_mm` and `l250_mm` have no value for a window without samples. The value was 0, which means an aim point that did not move.

## Capabilities

### Modified Capabilities

- `replay`: FR-REP-002.
- `metrics`: FR-MET-001.

## Impact

- `crates/oosst-station/src/history/mod.rs` (`read_points`).
- `openspec/GAPS.md`: the entry FR-REP-002 is removed.
- Newer sessions do not change: their promoted shots have their own samples (FR-TRK-002).
- `crates/oosst-core/src/metrics/analyzers.rs`, docs/11 §1.
