# Proposal: stored-detection-confidence

## Why

The `aim.v1` record has a confidence and a method mask for each sample (docs/16 §5.3). The station stored 255 and 0 for each camera sample. So a stored session cannot show that the detection was weak (A9). The mask of the live sample was also not complete: a cascade detection had only the bit of D2, not the bits of D1 and D2.

## What Changes

- The station stores the confidence and the method mask of each camera sample (FR-DATA-003).
- The mask of a tracker sample has the bits of all methods that made the fused position (docs/08 §8.1).
- The record format does not change. Old sessions keep 255 and 0.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-003 has a scenario for the confidence and the method mask.

## Impact

- `crates/oosst-core/src/vision/tracker.rs`, `crates/oosst-station/src/history/`, `crates/oosst-station/src/session_actor/simulator.rs`
- docs/08 §8.1, docs/16 §5.3
