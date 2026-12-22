# Proposal: untested-requirements

## Why

`openspec/GAPS.md` lists behaviour that the specification asks for and that no test checks. Four of these items need no hardware and no decision: the coverage limits of the D2 detector, a detection parameter that changes during tracking, the `manual` scale mode, and the safe palette in the History overlay.

## What Changes

- One test for each of the four items. The product code already does what the specification asks for, so it does not change.
- docs/08 §4.2 tells that the coverage limit always includes the minimum of 12 inliers.
- `openspec/GAPS.md` does not list the four items any more.

## Capabilities

### Modified Capabilities

- `detection`
- `calibration`
- `nfr-usability`

## Impact

- Tests only: `crates/oosst-core/src/vision/`, `crates/oosst-core/src/geometry/params.rs` and `web/e2e/traceOverlay.spec.ts`.
