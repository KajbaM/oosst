# Proposal: spec-limits

## Why

`openspec/GAPS.md` has three items where the tests or the implementation have a rule and the design documents have another rule or no rule: the accuracy limit of D3, the limit of the MPI zero, and the key of a stored camera control.

## What Changes

- docs/08 §4.3 gives the accuracy limit of D3 that FR-DET-003 and its tests use: 1 px, and 1.5 px for a partial disc.
- docs/10 §10 gives the limit of AT-CAL-06 that FR-CAL-010 and its tests use: exact in the core, 0.1 mm through the station.
- docs/16 §4.7 defines the stored key of a camera control as the numeric V4L2 id. The document asked for the name and the id. The id is the same on each platform, and the driver name can change between kernel versions.

## Capabilities

### Modified Capabilities

- None.

## Impact

- docs/08, docs/10, docs/16, `openspec/GAPS.md`. No code change and no change of a requirement or a test limit.
