# Proposal: lane-zoom

## Why

History reads an open session again each second. Each read gave the timeline lanes a new target object with the same values. The page then built all lanes again and reset the zoom and the pan of the user each second.

## What Changes

- The lanes change only when the values of the target change.

## Capabilities

### Modified Capabilities

- `replay`: FR-REP-003.

## Impact

- `web`: `AnalysisGraphs.tsx`.
